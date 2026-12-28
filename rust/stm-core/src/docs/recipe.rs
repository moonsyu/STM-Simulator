//! The example a device's Docs show and apply: which one it is, the nets its circuit needs, and what the Docs panel lists
//! of it (`src/device-docs-data.js` before 1.63.82, feature 62).

use super::snippets::{main_only, text};
use crate::circuit::wiring_topology;
use crate::examples::{self, Boards};
use crate::js_re;
use crate::parts::{terminal_keys, terminal_label};
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::sync::LazyLock;

type R<T> = Result<T, String>;

/// Device type → example id, in the order the Docs list them.
static RECIPES: LazyLock<Map<String, Value>> = LazyLock::new(|| {
    let mut out = Map::new();
    for (kind, id) in [
        ("board", "blink"),
        ("breadboard", "blink"),
        ("resistor", "adc"),
        ("led", "blink"),
        ("button", "button"),
        ("capacitor", "pwm"),
        ("dc_motor", "l298n"),
        ("dc_supply", "l298n"),
    ] {
        out.insert(kind.into(), json!(id));
    }
    // A part that has an example of its own name.
    let table = examples::recipe::table();
    let parts = crate::parts::tables();
    let basic = [
        "board",
        "resistor",
        "led",
        "button",
        "lcd",
        "breadboard",
        "breadboard_full",
    ];
    let types = parts["PART_DEFS"].as_object().into_iter().flatten();
    for kind in basic.into_iter().chain(types.map(|(k, _)| k.as_str())) {
        if table["menu"].get(kind).is_some() {
            out.insert(kind.into(), json!(kind));
        }
    }
    out.insert("uart".into(), json!("uart_external"));
    out.insert("encoder".into(), json!("timer_encoder"));
    out
});
pub fn recipe_id(kind: &str) -> Option<&'static str> {
    RECIPES.get(kind).and_then(Value::as_str)
}
/// The recipes and what each HAL function does, for the Docs panel.
pub fn tables() -> Value {
    let help: Value = serde_json::from_str(include_str!("../data/docs/api-help.json"))
        .expect("api-help.json is valid");
    json!({"recipes": *RECIPES, "help": help})
}
/// The example of a device type, for the F103 when `f1`, its callbacks turned into polling.
pub fn recipe_for(kind: &str, f1: bool, boards: &Boards) -> R<Value> {
    let id = recipe_id(kind).ok_or("이 장치의 예제를 찾을 수 없습니다.")?;
    let mut sample = examples::example_for(id, f1, Some(kind), boards)?;
    main_only(&mut sample)?;
    Ok(sample)
}
pub fn parts(project: &Value) -> &[Value] {
    project["components"].as_array().map_or(&[], Vec::as_slice)
}
pub fn primary_part<'a>(sample: &'a Value, kind: &str) -> Option<&'a Value> {
    parts(sample).iter().find(|p| p["type"] == kind)
}
pub fn terminal(id: &str, key: &str) -> String {
    format!("part:{id}:{key}")
}
/// The part and the terminal of `part:<id>:<key>`.
pub fn part_end(end: &str) -> Option<(&str, &str)> {
    let mut words = end.strip_prefix("part:")?.split(':');
    Some((words.next()?, words.next().unwrap_or("undefined")))
}

/// The header pins of the board being edited.
pub struct Pins {
    /// (id, signal), in the order of the header.
    pub list: Vec<(String, String)>,
    /// Signal by id, the pins of the other header layout included.
    by_id: HashMap<String, String>,
    board: String,
}
js_re!(CIRCUIT_SIGNAL, r"^(P[A-H]\d+|3V3|5V|GND)$");
impl Pins {
    pub fn new(board: &str) -> Pins {
        let of = |board: &str| -> Vec<(String, String)> {
            crate::ends::board_pins(board)
                .iter()
                .map(|p| (text(p, "id").to_string(), text(p, "signal").to_string()))
                .collect()
        };
        let list = of(board);
        let mut by_id: HashMap<String, String> = HashMap::new();
        for other in ["fpb-ra6e1", "nucleo-f446re"] {
            by_id.extend(of(other));
        }
        by_id.extend(list.iter().cloned());
        Pins {
            list,
            by_id,
            board: board.to_string(),
        }
    }
    pub fn signal(&self, id: &str) -> Option<&str> {
        self.by_id.get(id).map(String::as_str)
    }
    pub fn board(&self) -> &str {
        &self.board
    }
    /// `boardPin(name)`.
    pub fn at(&self, name: &str) -> Option<String> {
        examples::board_pin(&self.board, name)
    }
}
/// The nets of an example that hold a part and something else: header pins first, then the terminals.
pub fn expected_nets(sample: &Value, pins: &Pins) -> R<Vec<Vec<String>>> {
    let mut nets = wiring_topology(sample)?;
    let mut groups: Vec<Vec<String>> = Vec::new();
    let mut at: HashMap<usize, usize> = HashMap::new();
    let header = pins
        .list
        .iter()
        .filter(|(_, signal)| CIRCUIT_SIGNAL.is_match(signal))
        .map(|(id, _)| id.clone());
    let ends = parts(sample).iter().flat_map(|p| {
        terminal_keys(p)
            .into_iter()
            .map(|key| terminal(text(p, "id"), &key))
    });
    for id in header.chain(ends) {
        let root = nets.find(&id);
        let i = *at.entry(root).or_insert_with(|| {
            groups.push(Vec::new());
            groups.len() - 1
        });
        groups[i].push(id);
    }
    groups.retain(|net| net.len() > 1 && net.iter().any(|id| id.starts_with("part:")));
    Ok(groups)
}
js_re!(API_NAME, r"\b(HAL_[A-Za-z0-9_]+|__HAL_TIM_[A-Z_]+)\s*\(");
/// What the Docs panel shows of a device: its example, the terminals with what each is wired to, and the HAL functions
/// the example calls.
pub fn device_docs(kind: &str, f1: bool, boards: &Boards) -> R<Value> {
    let pins = Pins::new(boards.active);
    let sample = recipe_for(kind, f1, boards)?;
    let nets = expected_nets(&sample, &pins)?;
    let mut wiring = Vec::new();
    for p in parts(&sample) {
        for key in terminal_keys(p) {
            let end = terminal(text(p, "id"), &key);
            let mut to: Vec<&str> = Vec::new();
            for id in nets.iter().find(|n| n.contains(&end)).into_iter().flatten() {
                let name = pins.list.iter().find(|(own, _)| own == id);
                let name = name.map_or(id.as_str(), |(_, signal)| signal);
                if *id != end && !to.contains(&name) {
                    to.push(name);
                }
            }
            let to = if to.is_empty() {
                "미연결 (이 예제에서 사용하지 않음)".to_string()
            } else {
                to.join(", ")
            };
            let mut row = json!({"part": p["id"], "name": p["name"]});
            if let Some(label) = terminal_label(text(p, "type"), &key) {
                row["pin"] = json!(label);
            }
            row["endpoint"] = json!(end);
            row["to"] = json!(to);
            wiring.push(row);
        }
    }
    let mut calls: Vec<String> = Vec::new();
    for m in API_NAME.captures_iter(text(&sample, "code")) {
        let api = m[1].to_string();
        if !api.ends_with("MspInit") && !api.ends_with("Callback") && !calls.contains(&api) {
            calls.push(api);
        }
    }
    let part = primary_part(&sample, kind).cloned();
    Ok(json!({"sample": sample, "part": part, "wiring": wiring, "calls": calls}))
}
