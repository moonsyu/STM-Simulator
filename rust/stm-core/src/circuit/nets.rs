//! The nets of the wires and the boards.

use super::*;

/// Sets of ids that are one net. The representative of a set and the order the ids were first seen in are as the
/// JavaScript's (`UnionFind` of engine.js), so the same ids answer the same roots.
#[derive(Clone, Default)]
pub struct Nets {
    pub(super) ids: Vec<String>,
    pub(super) index: HashMap<String, usize>,
    pub(super) parent: Vec<usize>,
}
impl Nets {
    pub(super) fn at(&mut self, id: &str) -> usize {
        if let Some(i) = self.index.get(id) {
            return *i;
        }
        let i = self.ids.len();
        self.ids.push(id.to_string());
        self.index.insert(id.to_string(), i);
        self.parent.push(i);
        i
    }
    pub(super) fn root(&mut self, mut i: usize) -> usize {
        let mut top = i;
        while self.parent[top] != top {
            top = self.parent[top];
        }
        while self.parent[i] != top {
            let next = self.parent[i];
            self.parent[i] = top;
            i = next;
        }
        top
    }
    /// The root of an id (an id not seen before is its own).
    pub fn find(&mut self, id: &str) -> usize {
        let i = self.at(id);
        self.root(i)
    }
    pub fn join(&mut self, a: &str, b: &str) {
        let (x, y) = (self.find(a), self.find(b));
        self.parent[x] = y;
    }
    pub fn name(&self, root: usize) -> &str {
        &self.ids[root]
    }
    /// The ids in the order they were first seen and, for each, where its parent is in that list: what the
    /// JavaScript side makes its own `UnionFind` of.
    pub(super) fn listed(&self) -> Value {
        json!({"ids": self.ids, "parent": self.parent})
    }
}

pub(super) static PINS: LazyLock<Value> = LazyLock::new(crate::pins::tables);
/// The header pins of a board (`boardPins` of pins.js).
pub(super) fn board_pins(board: Option<&Value>) -> &'static [Value] {
    let id = board.and_then(Value::as_str).unwrap_or("");
    let list = if id == "fpb-ra6e1" {
        &PINS["FPB_PINS"]
    } else {
        PINS["BOARD_PINS"].get(id).unwrap_or(&PINS["NUCLEO_PINS"])
    };
    list.as_array().map_or(&[], Vec::as_slice)
}
/// (id, bus) of the holes of a breadboard: the 400-point board, or the 830-point one.
static HOLES: LazyLock<[Vec<(String, String)>; 2]> = LazyLock::new(|| {
    [crate::pins::half_holes(), crate::pins::full_holes()].map(|list| {
        list.iter()
            .map(|h| (text(h, "id").to_string(), text(h, "bus").to_string()))
            .collect()
    })
});
/// (key, signal) of the pins of a board part's model, by the model's id.
static BOARD_PARTS: LazyLock<HashMap<String, Vec<(String, String)>>> = LazyLock::new(|| {
    crate::boards::catalog()
        .as_array()
        .into_iter()
        .flatten()
        .filter(|b| b.get("vendor").and_then(Value::as_str) != Some("renesas"))
        .filter_map(|b| b["id"].as_str())
        .map(|id| {
            let pins = crate::devboards::model_pins(id, 0.0, 0.0)
                .iter()
                .map(|p| (text(p, "key").to_string(), text(p, "signal").to_string()))
                .collect();
            (id.to_string(), pins)
        })
        .collect()
});
pub(super) fn board_part(p: &Value) -> Option<&'static Vec<(String, String)>> {
    BOARD_PARTS.get(&show(get(p, "model")))
}
static TWO_PIN: LazyLock<HashSet<String>> = LazyLock::new(|| {
    crate::parts::tables()["TWO_PIN_TYPES"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|k| k.as_str().map(String::from))
        .collect()
});
fn catalog_two_pin(kind: &str) -> bool {
    crate::catalog::all()["CATALOG_TWO_PIN"]
        .as_array()
        .is_some_and(|t| t.iter().any(|x| x == kind))
}
/// What a terminal of a part is attached to (`attachments(p)[key]` of components.js), when it is.
fn attached<'a>(p: &'a Value, key: &str) -> Option<&'a Value> {
    let kind = text(p, "type");
    if TWO_PIN.contains(kind) {
        let keys = if catalog_two_pin(kind) {
            ["p1", "p2"]
        } else {
            ["a", "b"]
        };
        let field = if key == keys[0] {
            "attachA"
        } else if key == keys[1] {
            "attachB"
        } else {
            return None;
        };
        return get(p, field).filter(|a| truthy(a));
    }
    get(p, "attachments")
        .filter(|a| truthy(a))
        .and_then(|a| get(a, key))
        .filter(|a| truthy(a))
}
pub(super) fn components(project: &Value) -> R<&[Value]> {
    project
        .get("components")
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .ok_or_else(|| BROKEN.to_string())
}
pub(super) fn part_id(p: &Value) -> String {
    show(get(p, "id"))
}
pub(super) fn hidden(project: &Value, surface: &str) -> bool {
    get(project, "surfaces")
        .and_then(|s| get(s, surface))
        .is_some_and(|s| on(s, "hidden"))
}
/// The holes of the circuit joined to their strips: the built-in breadboard's (unless it is hidden) and each
/// breadboard part's.
fn join_holes(nets: &mut Nets, project: &Value) -> R<()> {
    if !hidden(project, "breadboard") {
        for (id, bus) in &HOLES[0] {
            nets.join(id, bus);
        }
    }
    for p in components(project)? {
        if p.is_null() {
            return Err(BROKEN.into());
        }
        if text(p, "type") != "breadboard" {
            continue;
        }
        let prefix = format!("breadboard:{}:", part_id(p));
        let full = p.get("variant") == Some(&json!("full"));
        for (id, bus) in &HOLES[usize::from(full)] {
            nets.join(&format!("{prefix}{id}"), &format!("{prefix}{bus}"));
        }
    }
    Ok(())
}
/// The pairs of pins a catalog part ties inside (`catalogTies` of catalog-topology.js).
pub fn catalog_ties(p: &Value) -> Vec<(String, String)> {
    let Some(v) = crate::catalog::entry(text(p, "type")) else {
        return Vec::new();
    };
    let variant = text(v, "id");
    let mut pairs: Vec<(usize, usize)> = match variant {
        "button-4" => vec![(1, 3), (2, 4)],
        "matrix-10" => vec![(1, 6), (2, 7), (4, 9), (5, 10)],
        "l298p-bare-20" => vec![(1, 10), (1, 11), (1, 20)],
        "sevenseg-common-cathode-10" | "sevenseg-common-anode-10" => vec![(3, 8)],
        "stepper-driver-11" => vec![(5, 7)],
        _ => Vec::new(),
    };
    if variant == "motor-driver-hat" {
        pairs = vec![(3, 11)];
        let labels: Vec<&str> = v["pins"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|l| l.as_str().unwrap_or(""))
            .collect();
        for (i, label) in labels.iter().enumerate().skip(11) {
            let signal = label.split(':').nth(1);
            if let Some(at) = signal.and_then(|s| labels.iter().position(|l| *l == s)) {
                pairs.push((at + 1, i + 1));
            }
        }
    }
    let id = part_id(p);
    pairs
        .into_iter()
        .map(|(a, b)| (format!("part:{id}:p{a}"), format!("part:{id}:p{b}")))
        .collect()
}
/// The nets of a circuit as it is wired, without what a switch or a pressed button closes (`wiringTopology`).
pub fn wiring_topology(project: &Value) -> R<Nets> {
    let mut nets = Nets::default();
    if !hidden(project, "board") {
        for p in board_pins(get(project, "boardId")) {
            let signal = text(p, "signal");
            if signal != "NC" {
                let net = if signal == "AGND" { "GND" } else { signal };
                nets.join(text(p, "id"), &format!("signal:{net}"));
            }
        }
    }
    join_holes(&mut nets, project)?;
    let parts = components(project)?;
    for p in parts {
        let id = part_id(p);
        for key in crate::parts::terminal_keys(p) {
            let terminal = format!("part:{id}:{key}");
            nets.find(&terminal);
            if let Some(anchor) = attached(p, &key) {
                nets.join(&terminal, &show(Some(anchor)));
            }
        }
        match text(p, "type") {
            "button" => {
                nets.join(&format!("part:{id}:a"), &format!("part:{id}:c"));
                nets.join(&format!("part:{id}:b"), &format!("part:{id}:d"));
            }
            "sevenseg" => nets.join(&format!("part:{id}:p3"), &format!("part:{id}:p8")),
            _ => {}
        }
    }
    join_wires(&mut nets, project)?;
    for p in parts {
        for (a, b) in catalog_ties(p) {
            nets.join(&a, &b);
        }
    }
    Ok(nets)
}
fn join_wires(nets: &mut Nets, project: &Value) -> R<()> {
    let wires = project
        .get("wires")
        .and_then(Value::as_array)
        .ok_or(BROKEN)?;
    for w in wires {
        if w.is_null() {
            return Err(BROKEN.into());
        }
        nets.join(&show(get(w, "from")), &show(get(w, "to")));
    }
    Ok(())
}
/// The nets of a circuit (a project whose catalog parts are already their models), with the switches where they
/// stand and the buttons that are pressed (`topology` of engine.js).
pub fn topology(project: &Value, pressed: &Value) -> R<Nets> {
    let mut nets = Nets::default();
    if !hidden(project, "board") {
        for p in board_pins(get(project, "boardId")) {
            let (id, signal) = (text(p, "id"), text(p, "signal"));
            nets.find(id);
            if signal != "NC" {
                let net = if signal == "AGND" { "GND" } else { signal };
                nets.join(id, &format!("signal:{net}"));
            }
        }
    }
    join_holes(&mut nets, project)?;
    let parts = components(project)?;
    // Other STM32 boards: each pin is its own net, power pins join the common rails.
    for p in parts {
        if text(p, "type") != "devboard" {
            continue;
        }
        let (id, model) = (part_id(p), board_part(p));
        for (key, signal) in model.into_iter().flatten() {
            let pin = format!("devboard:{id}:{key}");
            nets.find(&pin);
            if let Some(net) = crate::devboards::net(true, &id, signal) {
                nets.join(&pin, &net);
            }
            let hole = get(p, "attachments")
                .filter(|a| !a.is_null())
                .and_then(|a| get(a, key))
                .filter(|h| truthy(h));
            if let Some(hole) = hole {
                nets.join(&pin, &show(Some(hole)));
            }
        }
    }
    for p in parts {
        let id = part_id(p);
        let t = |key: &str| format!("part:{id}:{key}");
        for key in crate::parts::terminal_keys(p) {
            let terminal = t(&key);
            nets.find(&terminal);
            if let Some(anchor) = attached(p, &key) {
                nets.join(&terminal, &show(Some(anchor)));
            }
        }
        let position = get(p, "position");
        let stands = position.is_some_and(truthy);
        match text(p, "type") {
            "button" => {
                nets.join(&t("a"), &t("c"));
                nets.join(&t("b"), &t("d"));
                if get(pressed, &id).is_some_and(truthy) {
                    nets.join(&t("a"), &t("b"));
                }
            }
            "catalog_switch" => {
                let variant = get(p, "catalogVariant")
                    .and_then(Value::as_str)
                    .ok_or(BROKEN)?;
                if variant.contains("dp3t") {
                    let at = position
                        .filter(|v| !v.is_null())
                        .map_or(0.0, |v| to_num(Some(v)));
                    nets.join(&t("p4"), &t(&format!("p{}", js_number(1.0 + at))));
                    nets.join(&t("p8"), &t(&format!("p{}", js_number(5.0 + at))));
                } else {
                    nets.join(&t("p2"), &t(if stands { "p3" } else { "p1" }));
                    nets.join(&t("p5"), &t(if stands { "p6" } else { "p4" }));
                }
            }
            "slide" => nets.join(&t("p2"), &t(if stands { "p3" } else { "p1" })),
            "sevenseg" => nets.join(&t("p3"), &t("p8")),
            _ => {}
        }
    }
    join_wires(&mut nets, project)?;
    if let Some(ties) = get(project, "catalogTies").filter(|t| truthy(t)) {
        for pair in ties.as_array().ok_or(BROKEN)? {
            nets.join(&show(there(pair.get(0))), &show(there(pair.get(1))));
        }
    }
    Ok(nets)
}
