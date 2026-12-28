//! What the circuit of a project is to be warned about: supplies tied together, a part without its supply or ground, a
//! bus line left open, two I²C parts of one address, pin settings that do not fit, a header pin above its rating, a
//! handler CubeIDE writes too, and what the solve itself reported.
//!
//! Moved here from `src/circuit-diagnostics.js` (feature 62 stage 8). The nets and voltages come from the caller, who
//! holds the solved circuit: a net is a number here.

use crate::ends::board_pins;
use crate::examples::board_pin;
use crate::jsre;
use crate::mcu::js_display;
use crate::parts::{terminal_keys, terminal_label, PART_DEFS};
use crate::raconfig::{num, there, truthy, NF};
use crate::{irqdup, mcuconfig, tolerance};
use serde_json::{json, Value};
use std::collections::HashSet;

/// The supply signals of the header, with their voltages.
const SOURCES: [(&str, f64); 7] = [
    ("GND", 0.0),
    ("3V3", 3.3),
    ("VDD", 3.3),
    ("AVDD", 3.3),
    ("IOREF", 3.3),
    ("5V", 5.0),
    ("U5V", 5.0),
];
const SUPPLIES: [&str; 6] = ["VCC", "VM", "VDD", "VSS", "GND", "5V"];
const LINES: [&str; 16] = [
    "SDA", "SCL", "SCK", "MOSI", "MISO", "TX", "RX", "PWM", "TRIG", "ECHO", "ENA", "ENB", "IN1",
    "IN2", "IN3", "IN4",
];

fn list<'a>(v: &'a Value, key: &str) -> &'a [Value] {
    v.get(key)
        .and_then(Value::as_array)
        .map_or(&[], Vec::as_slice)
}
fn has_l298(text: &str) -> bool {
    text.to_lowercase().contains("l298")
}
/// `v.toString(16)` of an address.
fn hex(v: &Value) -> String {
    v.as_i64()
        .map_or_else(|| js_display(Some(v)), |n| format!("{n:x}"))
}

/// A part with the nets and voltages of its terminals, in the order of its keys.
struct Part<'a> {
    id: String,
    name: String,
    kind: &'a str,
    variant: &'a str,
    given: &'a Value,
    keys: Vec<String>,
    nets: Vec<Option<u64>>,
}
impl Part<'_> {
    /// The net of the terminal with this label, by the labels of the part's definition.
    fn bus(&self, label: &str) -> Option<u64> {
        let at = list(&PART_DEFS[self.kind], "labels")
            .iter()
            .position(|l| l == label)?;
        *self.nets.get(at)?
    }
}

struct Issues {
    board: String,
    out: Vec<Value>,
}
impl Issues {
    fn add(&mut self, id: String, message: String, target: Value, error: bool) {
        let severity = if error { "error" } else { "warning" };
        self.out
            .push(json!({"id": id, "message": message, "target": target, "severity": severity}));
    }
    /// The header pin of a signal as a target; a board without it has the target with no id.
    fn header(&self, name: &str) -> Value {
        let id = board_pin(&self.board, name).map_or(json!({NF: "undefined"}), Value::String);
        json!({"type": "endpoint", "id": id})
    }
}

/// `given`: {board, components, wires (the nets of the wire ends), sources (the nets of SOURCES), pins (the nets of the
/// connected header pins), signals (signal → voltage), fault, l298 (id → {powered, invalid}), mcu, files, diagnostics,
/// warnings}; a component has {id, name, type, catalogVariant, address, electricalPins, nets, volts}.
/// → [{id, message, target, severity}].
pub fn diagnostics(given: &Value) -> Result<Vec<Value>, String> {
    let mut issues = Issues {
        board: js_display(given.get("board")),
        out: Vec::new(),
    };
    let fault = given.get("fault").is_some_and(truthy);
    let nets = |v: &Value, key: &str| list(v, key).iter().map(Value::as_u64).collect::<Vec<_>>();
    let mut shorts = HashSet::new();
    let sources = nets(given, "sources");
    for (i, (a, av)) in SOURCES.iter().enumerate() {
        for (j, (b, bv)) in SOURCES.iter().enumerate() {
            if av < bv && sources.get(i) == sources.get(j) && shorts.insert(sources[i]) {
                let target = issues.header(a);
                issues.add(
                    format!("short:{a}"),
                    format!("{a}와 {b} 전원이 직접 연결되어 있습니다. 강조된 배선에서 단락을 제거하세요."),
                    target,
                    true,
                );
            }
        }
    }
    let linked: HashSet<Option<u64>> = nets(given, "wires").into_iter().collect();
    let header: HashSet<Option<u64>> = nets(given, "pins").into_iter().collect();
    let parts: Vec<Part> = list(given, "components")
        .iter()
        .map(|p| Part {
            id: js_display(p.get("id")),
            name: js_display(p.get("name")),
            kind: p.get("type").and_then(Value::as_str).unwrap_or(""),
            variant: p
                .get("catalogVariant")
                .and_then(Value::as_str)
                .unwrap_or(""),
            given: p,
            keys: terminal_keys(p),
            nets: nets(p, "nets"),
        })
        .collect();
    for p in &parts {
        // L298 VSS is its 5 V logic supply (not ground); a motor HAT makes its own 5 V from VIN, so its 5V pin may
        // stay open.
        let l298 = has_l298(p.kind) || has_l298(p.variant);
        let hat = jsre::re("motor[-_]driver[-_]hat").is_match(&format!("{}{}", p.kind, p.variant));
        for (i, key) in p.keys.iter().enumerate() {
            let Some(label) = terminal_label(p.kind, key) else {
                continue;
            };
            let label = label.as_str();
            let id = format!("part:{}:{key}", p.id);
            let net = p.nets.get(i).copied().flatten();
            let endpoint = json!({"type": "endpoint", "id": id});
            if SUPPLIES.contains(&label) && !(label == "5V" && hat) && !fault {
                let v = list(p.given, "volts").get(i).and_then(num);
                let ground = label == "GND" || label == "VSS" && !l298;
                let wrong = match v {
                    None => Some("전원 기준이 없습니다"),
                    Some(v) if ground => (v.abs() > 0.3).then_some("공통 GND가 올바르지 않습니다"),
                    Some(v) => (v < 0.5).then_some("공급 전압이 부족합니다"),
                };
                if let Some(wrong) = wrong {
                    issues.add(
                        format!("power:{id}"),
                        format!(
                            "{}: {label} {wrong}. 전원까지 이어지는 배선을 확인하세요.",
                            p.name
                        ),
                        endpoint.clone(),
                        false,
                    );
                }
            }
            if LINES.contains(&label)
                && !linked.contains(&net)
                && !header.contains(&net)
                && !parts.iter().any(|q| q.id != p.id && q.nets.contains(&net))
            {
                issues.add(
                    format!("open:{id}"),
                    format!("{}: {label} 신호 핀이 연결되지 않았습니다.", p.name),
                    endpoint,
                    false,
                );
            }
        }
    }
    for p in parts.iter().filter(|p| p.kind == "l298n") {
        let read = &given["l298"][&p.id];
        let target = json!({"type": "part", "id": p.id});
        if !fault && !read.get("powered").is_some_and(truthy) {
            issues.add(
                format!("l298-power:{}", p.id),
                format!(
                    "{}: VM 6~24 V, 5V 4.5~5.5 V와 보드 공통 GND를 확인하세요.",
                    p.name
                ),
                target.clone(),
                false,
            );
        }
        if read.get("invalid").is_some_and(truthy) {
            issues.add(
                format!("l298-logic:{}", p.id),
                format!("{}: 입력은 LOW 0~1.5 V / HIGH 2.3 V 이상이어야 합니다. PWM 파형 설정을 확인하세요.", p.name),
                target,
                false,
            );
        }
    }
    let i2c: Vec<(&Part, &Value)> = parts
        .iter()
        .filter(|p| {
            list(&PART_DEFS[p.kind], "labels")
                .iter()
                .any(|l| l == "SDA")
        })
        .filter_map(|p| Some((p, there(p.given.get("address"))?)))
        .collect();
    let same = |a: Option<u64>, b: Option<u64>| a.is_some() && a == b;
    for (i, (a, address)) in i2c.iter().enumerate() {
        for (b, other) in &i2c[i + 1..] {
            if address == other
                && same(a.bus("SDA"), b.bus("SDA"))
                && same(a.bus("SCL"), b.bus("SCL"))
            {
                issues.add(
                    format!("address:{}:{}", a.id, b.id),
                    format!("{} / {}: 같은 I²C 버스에서 주소 0x{}가 중복됩니다. 부품 속성에서 주소를 변경하세요.", a.name, b.name, hex(address)),
                    json!({"type": "part", "id": b.id}),
                    true,
                );
            }
        }
    }
    let mcu = given.get("mcu").filter(|m| truthy(m));
    if let Some(mcu) = mcu {
        let family = mcu.get("family").unwrap_or(&Value::Null);
        let ra = tolerance::is_ra(family);
        if !ra {
            for (i, message) in mcuconfig::config_problems(mcu)?.into_iter().enumerate() {
                let target = jsre::re(r"\bP[ABCDH]\d+\b")
                    .find(&message)
                    .map_or(Value::Null, |m| issues.header(m.as_str()));
                issues.add(format!("config:{i}"), message, target, true);
            }
        }
        // A header pin above its rating (5 V on a TT pin, more than 5.5 V on an FT pin, an FT pin in analog mode above
        // 3.6 V).
        if !fault {
            let mut seen = HashSet::new();
            let mut rows = Vec::new();
            for pin in board_pins(&issues.board) {
                let signal = pin["signal"].as_str().unwrap_or("").to_string();
                if tolerance::pin_structure(family, &pin["signal"]).is_none()
                    || !seen.insert(signal.clone())
                {
                    continue;
                }
                let function = &mcu["pins"][&signal]["function"];
                rows.push(json!([
                    pin["id"],
                    signal,
                    function,
                    given["signals"][&signal]
                ]));
            }
            for o in tolerance::over_voltage_pins(family, &rows) {
                issues.add(
                    format!("overvoltage:{}", js_display(o.get("pin"))),
                    js_display(o.get("message")),
                    json!({"type": "endpoint", "id": o["endpoint"]}),
                    true,
                );
            }
        }
        // A handler main.c defines that CubeIDE also generates in stm32xxxx_it.c: fine here, a link error in CubeIDE.
        if !ra {
            for d in irqdup::duplicates(mcu, list(given, "files")) {
                issues.add(
                    format!("irq-duplicate:{}", js_display(d.get("name"))),
                    irqdup::message(&d),
                    json!({"type": "code", "file": d["file"], "line": d["line"]}),
                    false,
                );
            }
        }
    }
    let details = list(given, "diagnostics");
    for (i, detail) in details.iter().enumerate() {
        let target = detail
            .get("target")
            .cloned()
            .unwrap_or(json!({NF: "undefined"}));
        issues.add(
            format!("runtime:{i}"),
            js_display(detail.get("message")),
            target,
            true,
        );
    }
    for (i, message) in list(given, "warnings").iter().enumerate() {
        let text = js_display(Some(message));
        if text.starts_with("전원 단락") && !shorts.is_empty()
            || details.iter().any(|d| d.get("message") == Some(message))
        {
            continue;
        }
        issues.add(format!("runtime-general:{i}"), text, Value::Null, true);
    }
    Ok(issues.out)
}

pub fn call(name: &str, args: &[Value]) -> Option<Result<Value, String>> {
    (name == "circuit_diagnostics")
        .then(|| diagnostics(args.first().unwrap_or(&Value::Null)).map(Value::Array))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn supplies_on_one_net_are_a_short_said_once() {
        let given = json!({"board": "nucleo-f446re", "sources": [1, 1, 1, 2, 3, 4, 5]});
        let found = diagnostics(&given).unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(found[0]["id"], "short:GND");
        assert_eq!(found[0]["severity"], "error");
    }

    #[test]
    fn two_parts_of_one_address_on_one_bus() {
        let kind = PART_DEFS
            .as_object()
            .unwrap()
            .iter()
            .find(|(_, d)| {
                let labels = list(d, "labels");
                labels.iter().any(|l| l == "SDA") && labels.iter().any(|l| l == "SCL")
            })
            .unwrap()
            .0;
        let nets: Vec<usize> = (0..list(&PART_DEFS[kind.as_str()], "labels").len()).collect();
        let part = |id: &str, address: u32| json!({"id": id, "name": id, "type": kind, "address": address, "nets": nets, "volts": []});
        let of = |a: u32, b: u32| {
            let given = json!({"board": "nucleo-f446re", "fault": true, "sources": [100, 101, 102, 103, 104, 105, 106], "components": [part("m1", a), part("m2", b)]});
            diagnostics(&given).unwrap()
        };
        let found = of(80, 80);
        assert_eq!(found[0]["id"], "address:m1:m2");
        assert!(found[0]["message"].as_str().unwrap().contains("0x50"));
        assert!(of(80, 81).is_empty());
    }
}
