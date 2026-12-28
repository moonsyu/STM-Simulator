//! The circuit and the pins of an applied device: the parts its example needs, the free pins and peripherals it gets, and
//! the wires between them.

use super::recipe::{expected_nets, part_end, parts, primary_part, terminal, Pins};
use super::snippets::{entries, function_of, text};
use crate::cedit::assign_attachments;
use crate::circuit::{wiring_topology, Nets};
use crate::js_re;
use crate::jsre::utf16_prefix;
use crate::mcu::{js_display, number};
use crate::parts::terminal_keys;
use crate::place::attachments;
use crate::raconfig::{js_round, to_num, truthy};
use serde_json::{json, Map, Value};
use std::collections::{HashMap, HashSet};

type R<T> = Result<T, String>;

/// What applying an example did, as the panel tells it.
#[derive(Default)]
pub struct Report {
    pub added_parts: usize,
    pub reused: usize,
    pub added_wires: usize,
    pub removed_wires: usize,
    pub detached: usize,
    pub preserved: usize,
    pub mounted_parts: usize,
    pub warnings: Vec<String>,
}
impl Report {
    /// How often the circuit's wiring was changed.
    pub fn changes(&self) -> usize {
        self.added_wires + self.removed_wires + self.detached
    }
    pub fn json(&self) -> Value {
        let mut out = json!({"addedParts": self.added_parts, "reused": self.reused, "addedWires": self.added_wires,
            "removedWires": self.removed_wires, "detached": self.detached, "preserved": self.preserved, "warnings": self.warnings});
        if self.mounted_parts > 0 {
            out["mountedParts"] = json!(self.mounted_parts);
        }
        out
    }
}
pub fn wires(project: &Value) -> &[Value] {
    project["wires"].as_array().map_or(&[], Vec::as_slice)
}
pub fn list_mut<'a>(v: &'a mut Value, key: &str) -> R<&'a mut Vec<Value>> {
    v.get_mut(key)
        .and_then(Value::as_array_mut)
        .ok_or_else(|| "프로젝트 회로를 확인하세요.".to_string())
}
/// The texts of an object's values (`Object.values`).
pub fn values(v: &Value, key: &str) -> Vec<String> {
    entries(v, key).map(|(_, x)| js_display(Some(x))).collect()
}
fn new_id(project: &Value, prefix: &str) -> String {
    let used: HashSet<&str> = parts(project)
        .iter()
        .chain(wires(project))
        .map(|o| text(o, "id"))
        .collect();
    (1..)
        .map(|i| format!("{prefix}{i}"))
        .find(|id| !used.contains(id.as_str()))
        .unwrap_or_default()
}
/// `a === b` of two settings: numbers, texts and flags; two lists are never the same one.
fn same(a: Option<&Value>, b: Option<&Value>) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(Value::Number(x)), Some(Value::Number(y))) => x.as_f64() == y.as_f64(),
        (Some(Value::Array(_) | Value::Object(_)), _)
        | (_, Some(Value::Array(_) | Value::Object(_))) => false,
        (Some(x), Some(y)) => x == y,
        _ => false,
    }
}
js_re!(MCU_PIN, r"^P[A-H]\d+$");
js_re!(BOARD_NET, r"^(P[A-H]\d+|3V3|5V|GND|VDD|AVDD|IOREF|U5V)$");

/// The device an example is applied to: the part's id (none for the board and the built-in breadboard) and its type.
pub struct Target<'a> {
    pub id: Option<&'a str>,
    pub kind: &'a str,
}
/// Every part of the example by its id there: the part of the circuit that serves as it, found or added.
pub fn bind_parts(
    p: &mut Value,
    sample: &Value,
    target: &Target,
    prior: Option<&Value>,
    pins: &Pins,
    report: &mut Report,
) -> R<Map<String, Value>> {
    let mut map: Map<String, Value> = prior
        .and_then(|b| b["parts"].as_object().cloned())
        .unwrap_or_default();
    if let (Some(primary), Some(id)) = (primary_part(sample, target.kind), target.id) {
        map.insert(text(primary, "id").to_string(), json!(id));
    }
    let mut uf = wiring_topology(p)?;
    let nets = expected_nets(sample, pins)?;
    let power: HashSet<usize> = pins
        .list
        .iter()
        .filter(|(_, signal)| !MCU_PIN.is_match(signal))
        .map(|(id, _)| uf.find(id))
        .collect();
    let claimed: HashSet<String> = p["deviceDocs"]["bindings"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|b| prior.is_none_or(|own| own["key"] != b["key"]))
        .flat_map(|b| values(b, "parts"))
        .collect();
    for template in parts(sample) {
        let id = text(template, "id");
        let kind = text(template, "type");
        if map.get(id).is_some_and(|own| {
            parts(p)
                .iter()
                .any(|c| c["id"] == *own && c["type"] == *kind)
        }) {
            continue;
        }
        let mine = format!("part:{id}:");
        let mut peers: HashSet<usize> = HashSet::new();
        for net in nets
            .iter()
            .filter(|net| net.iter().any(|end| end.starts_with(&mine)))
        {
            for end in net {
                if let Some((part, key)) = part_end(end) {
                    if let Some(own) = map.get(part).and_then(Value::as_str) {
                        peers.insert(uf.find(&terminal(own, key)));
                    }
                }
                // Reset discards example code ownership; unchanged wiring is recovered from its configured GPIO nets.
                // Labels are user-facing aliases, not circuit ownership: the electrical connection counts even after
                // a pin has been renamed.
                let config = pins
                    .signal(end)
                    .and_then(|signal| sample["mcu"]["pins"].get(signal));
                if let Some(config) = config {
                    for (pin, c) in entries(&p["mcu"], "pins") {
                        if same(c.get("function"), config.get("function"))
                            && same(c.get("pull"), config.get("pull"))
                        {
                            if let Some(at) = pins.at(pin) {
                                peers.insert(uf.find(&at));
                            }
                        }
                    }
                }
            }
        }
        let held: HashSet<&str> = map.values().filter_map(Value::as_str).collect();
        let fits = |part: &Value| {
            if kind != "resistor" && kind != "capacitor" {
                return true;
            }
            let (own, wanted) = (to_num(part.get("value")), to_num(template.get("value")));
            same(part.get("value"), template.get("value"))
                || kind == "resistor"
                    && ["led", "rgb", "sevenseg", "relay", "lcd"].contains(&target.kind)
                    && own >= wanted
                    && own <= wanted * 4.0
        };
        let mut candidate = None;
        for part in parts(p) {
            let own = text(part, "id");
            if text(part, "type") != kind
                || held.contains(own)
                || claimed.contains(own)
                || !fits(part)
            {
                continue;
            }
            let roots: Vec<usize> = terminal_keys(part)
                .iter()
                .map(|key| uf.find(&terminal(own, key)))
                .filter(|root| !power.contains(root))
                .collect();
            // Any signal (non-power) net shared with a part outside this device means the part serves that circuit.
            let mut foreign = false;
            for other in parts(p) {
                let id = text(other, "id");
                if Some(id) == target.id
                    || id == own
                    || text(other, "type") == "breadboard"
                    || held.contains(id)
                {
                    continue;
                }
                if terminal_keys(other)
                    .iter()
                    .any(|key| roots.contains(&uf.find(&terminal(id, key))))
                {
                    foreign = true;
                    break;
                }
            }
            if !foreign && roots.iter().any(|root| peers.contains(root)) {
                candidate = Some(own.to_string());
                break;
            }
        }
        if let Some(own) = candidate {
            map.insert(id.to_string(), json!(own));
            report.reused += 1;
            continue;
        }
        let own = new_id(p, "docsPart");
        let mut added = template.clone();
        added["id"] = json!(own);
        added["name"] = json!(format!("{} · Docs", js_display(template.get("name"))));
        let fields = added.as_object_mut().ok_or("예제의 부품을 확인하세요.")?;
        for key in ["attachA", "attachB", "attachments"] {
            fields.shift_remove(key);
        }
        let anchor = target
            .id
            .and_then(|id| parts(p).iter().find(|c| c["id"] == id));
        if let Some(anchor) = anchor {
            let n = report.added_parts;
            let at = |key: &str, off: usize| number(to_num(anchor.get(key)) + off as f64);
            fields.insert("x".into(), at("x", 210 + n % 3 * 125));
            fields.insert("y".into(), at("y", n / 3 * 125));
        }
        if target.kind == "breadboard" {
            mount_as_template(p, template, anchor.and(target.id), fields, pins)?;
        }
        list_mut(p, "components")?.push(added);
        map.insert(id.to_string(), json!(own));
        report.added_parts += 1;
    }
    Ok(map)
}
/// A two-lead part in the holes it has in the example, when both are free on the chosen breadboard.
fn mount_as_template(
    p: &Value,
    template: &Value,
    board: Option<&str>,
    fields: &mut Map<String, Value>,
    pins: &Pins,
) -> R<()> {
    let mounted: Vec<(String, Value)> = attachments(template)
        .into_iter()
        .map(|(key, hole)| {
            let hole = js_display(Some(&hole));
            let at = board.map_or(hole.clone(), |id| format!("breadboard:{id}:{hole}"));
            (key, json!(at))
        })
        .collect();
    let used: Vec<Value> = parts(p)
        .iter()
        .flat_map(|part| attachments(part).into_iter().map(|(_, hole)| hole))
        .collect();
    if mounted.len() != 2 || mounted.iter().any(|(_, hole)| used.contains(hole)) {
        return Ok(());
    }
    let ends = crate::ends::Ends::new(parts(p), &p["surfaces"], pins.board());
    let place = |i: usize| ends.info(mounted[i].1.as_str().unwrap_or(""));
    if let (Some(a), Some(b)) = (place(0), place(1)) {
        let (dx, dy) = (b.x - a.x, b.y - a.y);
        let turn = crate::jsmath::atan2(dy, dx) * 180.0 / std::f64::consts::PI;
        fields.insert("x".into(), number((a.x + b.x) / 2.0));
        fields.insert("y".into(), number((a.y + b.y) / 2.0));
        fields.insert("span".into(), number(crate::jsmath::hypot(dx, dy)));
        fields.insert("rotation".into(), number((turn + 360.0) % 360.0));
        assign_attachments(fields, mounted);
    }
    Ok(())
}

/// The pins and peripherals an example gets in a project.
pub struct Allocation {
    /// Pin of the example → pin of the project.
    pub pins: Map<String, Value>,
    pub peripherals: Map<String, Value>,
    /// The Pinout settings with them.
    pub config: Value,
}
js_re!(
    NATIVE_ONLY,
    r"HAL_(CAN_Init|I2S_Init|RCC_MCOConfig)|HAL_GPIO_WritePin\(GPIO[A-H],\s*1U\s*<<"
);
/// The roots of the circuit's nets as the pins are asked for them.
struct Contacts<'a> {
    nets: Nets,
    pins: &'a Pins,
    /// The nets a part outside the device is on.
    others: HashSet<usize>,
}
impl Contacts<'_> {
    fn root(&mut self, pin: &str) -> Option<usize> {
        let id = self.pins.at(pin)?;
        Some(self.nets.find(&id))
    }
    fn elsewhere(&mut self, pin: &str) -> bool {
        self.root(pin).is_some_and(|r| self.others.contains(&r))
    }
    fn wired(&mut self, pin: &str, roots: &HashSet<usize>) -> bool {
        self.root(pin).is_some_and(|r| roots.contains(&r))
    }
}
fn scaled_prescaler(setting: &Value, config: &Value, sample: &Value) -> Value {
    let hz = |v: &Value| to_num(v.get("timerClockHz"));
    let ticks = (to_num(setting.get("prescaler")) + 1.0) * hz(config) / hz(&sample["mcu"]);
    number((js_round(ticks) - 1.0).max(0.0))
}
fn names(v: &Value) -> Vec<String> {
    v.as_object()
        .into_iter()
        .flatten()
        .map(|(k, _)| k.clone())
        .collect()
}
fn list_of(v: &Value) -> Vec<String> {
    v.as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(str::to_string)
        .collect()
}
pub fn allocate_pins(
    p: &Value,
    sample: &Value,
    map: &Map<String, Value>,
    prior: Option<&Value>,
    pins: &Pins,
) -> R<Allocation> {
    let mut config = if truthy(&p["mcu"]) {
        p["mcu"].clone()
    } else {
        crate::mcuconfig::default_mcu(super::family_of(p))?
    };
    // Pins, routes, timers and UARTs of the project's MCU (NUCLEO-F103RB: AFIO remap routes, TIM2-4, USART1-3).
    let family = config["family"]
        .as_str()
        .unwrap_or(crate::mcu::DEFAULT_FAMILY)
        .to_string();
    let profile = crate::mcu::profile(&family)?;
    let routes = crate::mcu::routes_of(&profile);
    let gpio = list_of(&profile["gpioPins"]);
    let serials = names(&profile["serial"]);
    let timers: Vec<String> = names(&profile["timers"])
        .into_iter()
        .filter(|t| !crate::periph::is_basic_timer(t))
        .collect();
    let null = Value::Null;
    let prior = prior.unwrap_or(&null);
    let own_parts: HashSet<&str> = map.values().filter_map(Value::as_str).collect();
    let mut nets = wiring_topology(p)?;
    let (mut others, mut device) = (HashSet::new(), HashSet::new());
    for c in parts(p) {
        let id = text(c, "id");
        let own = own_parts.contains(id);
        if !own && text(c, "type") == "breadboard" {
            continue;
        }
        for key in terminal_keys(c) {
            let root = nets.find(&terminal(id, &key));
            if own {
                device.insert(root);
            } else {
                others.insert(root);
            }
        }
    }
    let mut at = Contacts { nets, pins, others };
    let fixed =
        sample["ide"]["native"]["target"] == "arm" || NATIVE_ONLY.is_match(text(sample, "code"));
    let owned: HashSet<String> = values(prior, "pins").into_iter().collect();
    let mut assigned: HashSet<String> = HashSet::new();
    let free = |pin: &str, config: &Value, assigned: &HashSet<String>, at: &mut Contacts| {
        !assigned.contains(pin)
            && config["pins"]
                .get(pin)
                .is_none_or(|c| function_of(c) == "Reset" || owned.contains(pin))
            && !at.elsewhere(pin)
    };
    let mut peripherals: Map<String, Value> = Map::new();
    for (id, setting) in entries(&sample["mcu"], "peripherals") {
        let prefix = format!("{id}_");
        let is_timer = id.starts_with("TIM");
        let current = config["peripherals"]
            .get(id)
            .cloned()
            .unwrap_or(Value::Null);
        let on = |config: &Value, id: &str| {
            config["peripherals"]
                .get(id)
                .and_then(|c| c.get("enabled"))
                .is_some_and(truthy)
        };
        let used: Vec<String> = entries(&config, "pins")
            .filter(|(_, v)| function_of(v).starts_with(&prefix))
            .map(|(pin, _)| pin.clone())
            .collect();
        let reusable = !used.is_empty()
            && used
                .iter()
                .all(|pin| at.wired(pin, &device) && !at.elsewhere(pin))
            && setting.as_object().into_iter().flatten().all(|(k, v)| {
                if k == "prescaler" {
                    let wanted = scaled_prescaler(setting, &config, sample);
                    same(current.get("prescaler"), Some(&wanted))
                } else {
                    same(current.get(k), Some(v))
                }
            });
        let had = prior["peripherals"]
            .get(id)
            .filter(|v| truthy(v))
            .and_then(Value::as_str);
        let mut next = id.clone();
        if is_timer && !values(prior, "peripherals").contains(id) && on(&config, id) && !reusable {
            let signals: Vec<&str> = entries(&sample["mcu"], "pins")
                .map(|(_, v)| function_of(v))
                .filter(|f| f.starts_with(&prefix))
                .map(|f| f.split('_').nth(1).unwrap_or(""))
                .collect();
            let period = to_num(setting.get("period"));
            next = timers
                .iter()
                .find(|t| {
                    !on(&config, t)
                        && period <= f64::from(crate::mcu::family_timer_max(&family, t))
                        && signals.iter().all(|signal| {
                            list_of(&routes[t.as_str()][*signal])
                                .iter()
                                .any(|pin| free(pin, &config, &assigned, &mut at))
                        })
                })
                .cloned()
                .ok_or("이 예제에 사용할 빈 타이머/채널이 없습니다. Pinout에서 사용하지 않는 타이머를 비활성화하세요.")?;
        }
        if serials.contains(id) && on(&config, id) && !reusable && had.is_none() {
            next = serials
                .iter()
                .find(|serial| {
                    !on(&config, serial)
                        && routes[serial.as_str()]
                            .as_object()
                            .into_iter()
                            .flatten()
                            .all(|(_, own)| {
                                list_of(own).iter().any(|pin| {
                                    free(pin, &config, &assigned, &mut at) && pins.at(pin).is_some()
                                })
                            })
                })
                .cloned()
                .ok_or("사용 가능한 UART TX/RX 핀 조합이 없습니다.")?;
        }
        if let Some(had) = had {
            next = had.to_string();
        }
        peripherals.insert(id.clone(), json!(next));
        if !is_timer && on(&config, &next) {
            let now = &config["peripherals"][next.as_str()];
            let differs: Vec<String> = setting
                .as_object()
                .into_iter()
                .flatten()
                .filter(|(k, v)| {
                    *k != "enabled" && now.get(*k).is_some() && !same(now.get(*k), Some(v))
                })
                .map(|(k, v)| {
                    format!(
                        "{k} 현재 {}, 예제 {}",
                        js_display(now.get(k)),
                        js_display(Some(v))
                    )
                })
                .collect();
            if !differs.is_empty() {
                return Err(format!("{next}가 다른 통신 설정으로 사용 중입니다 ({}). Pinout에서 같은 값으로 맞춘 뒤 다시 적용하세요.", differs.join(", ")));
            }
        }
        let mut own = setting.clone();
        if is_timer {
            own["prescaler"] = scaled_prescaler(setting, &config, sample);
        }
        config["peripherals"][next.as_str()] = own;
    }
    // Alternate functions are allocated before general GPIO so their scarce routes stay available.
    let mut wanted: Vec<(&String, &Value)> = entries(&sample["mcu"], "pins").collect();
    wanted.sort_by_key(|(_, c)| function_of(c).starts_with("GPIO"));
    let nets = expected_nets(sample, pins)?;
    let mut chosen_pins: Map<String, Value> = Map::new();
    for (old, cfg) in wanted {
        let function = function_of(cfg);
        let periph = function.split('_').next().unwrap_or("");
        let role = function.get(periph.len() + 1..).unwrap_or("");
        let is_adc = function.starts_with("ADC1_");
        let given = peripherals.get(periph).and_then(Value::as_str);
        let actual = given.unwrap_or(periph);
        let routed = routes.get(periph).is_some();
        let mut candidates: Vec<String> = if is_adc {
            routes["ADC1"]
                .as_object()
                .into_iter()
                .flatten()
                .flat_map(|(_, own)| list_of(own))
                .collect()
        } else if routed {
            list_of(&routes[actual][role])
        } else {
            gpio.iter()
                .filter(|pin| {
                    !["PA13", "PA14", "PH0", "PH1", "PC14", "PC15"].contains(&pin.as_str())
                })
                .cloned()
                .collect()
        };
        if fixed {
            candidates = vec![old.clone()];
        }
        let shared = (routed && periph != "ADC1" && !timers.iter().any(|t| t == periph))
            .then(|| {
                let signal = format!("{actual}_{role}");
                entries(&config, "pins")
                    .find(|(_, c)| function_of(c) == signal)
                    .map(|(pin, _)| pin.clone())
            })
            .flatten();
        let mut contacts: HashSet<usize> = HashSet::new();
        for end in nets
            .iter()
            .find(|net| net.iter().any(|id| pins.signal(id) == Some(old)))
            .into_iter()
            .flatten()
        {
            if let Some((part, key)) = part_end(end) {
                let id = js_display(map.get(part));
                contacts.insert(at.nets.find(&terminal(&id, key)));
            }
        }
        // A pin wired to a part needs a header pin (PA2/PA3, PC14/PC15 and PH0 sit behind open solder bridges).
        if !contacts.is_empty() && !fixed {
            candidates.retain(|pin| pins.at(pin).is_some());
        }
        let had = prior["pins"].get(old).and_then(Value::as_str);
        let preferred = had.unwrap_or(old).to_string();
        let as_wanted = |pin: &str, config: &Value| {
            let own = config["pins"].get(pin);
            own.is_some_and(|c| function_of(c) == function)
        };
        // A shared pin is taken as it is; the rest only when free or already wired for this.
        let mut chosen = shared.filter(|_| !fixed);
        if chosen.is_none() {
            let mut order: Vec<String> = Vec::new();
            if !prior.is_null() {
                order.push(preferred.clone());
            }
            for pin in &candidates {
                if at.wired(pin, &contacts) {
                    order.push(pin.clone());
                }
            }
            order.push(preferred);
            order.extend(candidates.iter().cloned());
            chosen = order
                .iter()
                .find(|pin| {
                    if !candidates.contains(pin) {
                        return false;
                    }
                    if free(pin, &config, &assigned, &mut at) {
                        return true;
                    }
                    let own = config["pins"].get(pin.as_str());
                    !assigned.contains(*pin)
                        && (as_wanted(pin, &config)
                            || is_adc && own.is_some_and(|c| function_of(c).starts_with("ADC1_")))
                        && same(own.and_then(|c| c.get("pull")), cfg.get("pull"))
                        && !at.elsewhere(pin)
                        && at.wired(pin, &contacts)
                })
                .cloned();
        }
        if chosen.is_none() {
            chosen = candidates
                .iter()
                .find(|pin| {
                    !assigned.contains(*pin) && as_wanted(pin, &config) && !at.elsewhere(pin)
                })
                .cloned();
        }
        let chosen = chosen
            .ok_or_else(|| format!("{old}에 필요한 {function}의 사용 가능한 핀이 없습니다."))?;
        if function == "GPIO_EXTI"
            && entries(&config, "pins").any(|(name, c)| {
                *name != chosen && function_of(c) == "GPIO_EXTI" && name.get(2..) == chosen.get(2..)
            })
        {
            return Err(format!("{chosen}의 EXTI 번호가 이미 사용 중입니다."));
        }
        chosen_pins.insert(old.clone(), json!(chosen));
        assigned.insert(chosen.clone());
        let mut next = cfg.clone();
        if is_adc {
            let channel = routes["ADC1"]
                .as_object()
                .into_iter()
                .flatten()
                .find(|(_, own)| list_of(own).contains(&chosen))
                .map(|(channel, _)| channel.as_str())
                .unwrap_or("");
            next["function"] = json!(format!("ADC1_{channel}"));
        } else if let Some(given) = given {
            next["function"] = json!(format!("{given}_{role}"));
        }
        if let Some(label) = config["pins"]
            .get(&chosen)
            .and_then(|c| c.get("label"))
            .filter(|l| truthy(l))
        {
            next["label"] = label.clone();
        }
        let labels: HashSet<String> = entries(&config, "pins")
            .filter(|(pin, _)| **pin != chosen)
            .filter_map(|(_, c)| c.get("label").and_then(Value::as_str))
            .map(str::to_string)
            .collect();
        let label = text(&next, "label").to_string();
        if !label.is_empty() && labels.contains(&label) {
            let base = format!("{}_{chosen}", utf16_prefix(&label, 28));
            let mut own = base.clone();
            let mut suffix = 2;
            while labels.contains(&own) {
                own = format!("{base}_{suffix}");
                suffix += 1;
            }
            next["label"] = json!(own);
        }
        config["pins"][chosen.as_str()] = next;
        if function == "GPIO_EXTI" {
            config["nvic"][crate::mcuconfig::irq_for_pin(&chosen)] =
                json!({"enabled": true, "priority": 0});
        }
    }
    for (irq, value) in entries(&sample["mcu"], "nvic") {
        if irq.starts_with("EXTI") {
            continue;
        }
        let own = irq.replacen("_IRQn", "", 1);
        let own = peripherals
            .get(&own)
            .and_then(Value::as_str)
            .unwrap_or(&own);
        config["nvic"][format!("{own}_IRQn")] = value.clone();
    }
    Ok(Allocation {
        pins: chosen_pins,
        peripherals,
        config: crate::mcuconfig::validate_mcu(&config)?,
    })
}

/// An end of the example in the project: the header pin its signal is on now, or the terminal of the part that serves.
/// A pin without a header pin, and a part that is not there, have none.
pub fn convert(end: &str, pins: &Pins, moved: &Value, parts: &Value) -> Option<String> {
    if let Some(name) = pins.signal(end) {
        return pins.at(moved.get(name).and_then(Value::as_str).unwrap_or(name));
    }
    let (part, key) = part_end(end)?;
    let own = parts.get(part).filter(|v| truthy(v))?;
    Some(terminal(&js_display(Some(own)), key))
}
fn ends_of(w: &Value) -> [String; 2] {
    [js_display(w.get("from")), js_display(w.get("to"))]
}
/// The part a wire end is on.
pub fn part_of(end: &str) -> Option<&str> {
    part_end(end).map(|(part, _)| part)
}
/// Wires the device as its example needs: wrong leads go, a valid wire keeps its id and route, missing ones are added.
pub fn repair_wiring(
    p: &mut Value,
    sample: &Value,
    map: &Map<String, Value>,
    moved: &Map<String, Value>,
    pins: &Pins,
    report: &mut Report,
) -> R<()> {
    let (parts_map, moved) = (Value::Object(map.clone()), Value::Object(moved.clone()));
    let mut groups: Vec<Vec<String>> = Vec::new();
    for net in expected_nets(sample, pins)? {
        let mut group: Vec<String> = Vec::new();
        for id in &net {
            let end = convert(id, pins, &moved, &parts_map).unwrap_or_else(|| "undefined".into());
            if !group.contains(&end) {
                group.push(end);
            }
        }
        groups.push(group);
    }
    // The net each end belongs to; an end keeps its first place in the order and its last net.
    let mut desired: HashMap<String, usize> = HashMap::new();
    let mut terminals: Vec<String> = Vec::new();
    for (i, group) in groups.iter().enumerate() {
        for id in group {
            if desired.insert(id.clone(), i).is_none() && id.starts_with("part:") {
                terminals.push(id.clone());
            }
        }
    }
    let label = |id: &str| -> Option<usize> {
        match pins.signal(id) {
            Some(signal) => {
                let at = pins.at(if signal == "AGND" { "GND" } else { signal })?;
                desired.get(&at).copied()
            }
            None => desired.get(id).copied(),
        }
    };
    let owned: HashSet<&str> = map.values().filter_map(Value::as_str).collect();
    // First remove explicit wrong leads.
    let list = list_mut(p, "wires")?;
    let before = list.len();
    list.retain(|w| {
        let ends = ends_of(w);
        let touches = ends
            .iter()
            .any(|e| part_of(e).is_some_and(|id| owned.contains(id)));
        !(touches && matches!((label(&ends[0]), label(&ends[1])), (Some(a), Some(b)) if a != b))
    });
    report.removed_wires += before - list.len();
    let header: Vec<(&String, Option<usize>)> = pins
        .list
        .iter()
        .filter(|(_, signal)| BOARD_NET.is_match(signal))
        .map(|(id, _)| (id, label(id)))
        .collect();
    let mut uf = wiring_topology(p)?;
    for id in &terminals {
        let (root, want) = (uf.find(id), desired[id]);
        let wrong = header
            .iter()
            .any(|(pin, own)| *own != Some(want) && uf.find(pin) == root)
            || terminals
                .iter()
                .any(|other| desired[other] != want && uf.find(other) == root);
        if !wrong {
            continue;
        }
        let Some((part, key)) = part_end(id) else {
            continue;
        };
        if let Some(own) = list_mut(p, "components")?
            .iter_mut()
            .find(|c| c["id"] == part)
        {
            let mut map = attachments(own);
            if let Some(i) = map.iter().position(|(k, hole)| k == key && truthy(hole)) {
                map.remove(i);
                if let Some(fields) = own.as_object_mut() {
                    assign_attachments(fields, map);
                }
                report.detached += 1;
            }
        }
        let list = list_mut(p, "wires")?;
        let before = list.len();
        list.retain(|w| !ends_of(w).contains(id));
        report.removed_wires += before - list.len();
        uf = wiring_topology(p)?;
    }
    for group in &groups {
        let first = &group[0];
        let color = if pins.signal(first) == Some("GND") {
            "#4e647b"
        } else {
            "#23a68a"
        };
        for next in &group[1..] {
            if uf.find(first) == uf.find(next) {
                report.preserved += 1;
                continue;
            }
            add_wire(p, first, next, color)?;
            uf.join(first, next);
            report.added_wires += 1;
        }
    }
    let mut roots: HashSet<usize> = HashSet::new();
    if groups.iter().all(|g| roots.insert(uf.find(&g[0]))) {
        return Ok(());
    }
    // Construct a constrained spanning forest: a wire cannot merge two required signal nets. Wires stay as they are;
    // only the electrical shorting edges are removed.
    let all = std::mem::replace(&mut p["wires"], json!([]));
    let mut uf = wiring_topology(p)?;
    let mut labels: HashMap<usize, usize> = HashMap::new();
    for (i, group) in groups.iter().enumerate() {
        for id in group {
            if labels.insert(uf.find(id), i).is_some_and(|own| own != i) {
                return Err("장착된 접점 두 개가 같은 빵판 버스에 있습니다. 부품을 다른 행으로 이동한 뒤 적용하세요.".into());
            }
        }
    }
    let mut kept = Vec::new();
    for w in all.as_array().into_iter().flatten() {
        let [from, to] = ends_of(w);
        let (a, b) = (uf.find(&from), uf.find(&to));
        let (la, lb) = (labels.get(&a).copied(), labels.get(&b).copied());
        if a != b && la.is_some() && lb.is_some() && la != lb {
            report.removed_wires += 1;
            continue;
        }
        uf.join(&from, &to);
        if let Some(own) = la.or(lb) {
            labels.insert(uf.find(&from), own);
        }
        kept.push(w.clone());
    }
    p["wires"] = Value::Array(kept);
    for group in &groups {
        for next in &group[1..] {
            if uf.find(&group[0]) != uf.find(next) {
                add_wire(p, &group[0], next, "#23a68a")?;
                uf.join(&group[0], next);
                report.added_wires += 1;
            }
        }
    }
    Ok(())
}
fn add_wire(p: &mut Value, from: &str, to: &str, color: &str) -> R<()> {
    let id = new_id(p, "docsWire");
    list_mut(p, "wires")?.push(json!({"id": id, "from": from, "to": to, "color": color}));
    Ok(())
}
