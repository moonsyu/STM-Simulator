//! Laying out a circuit on the breadboards: the plan of a complete example from its netlist (`plan.rs`), the general
//! arranger and the modules wired from beside the boards (`arrange.rs`), and the wires between them (`wires.rs`).
//! `src/example-layout.js`, `example-breadboard.js` and `example-wire-route.js` before 1.63.81 (feature 62 stage 8).

pub mod arrange;
pub mod plan;
pub mod wires;

use crate::circuit::{wiring_topology, Nets};
use crate::ends::{End, Ends};
use crate::geom::{matrix_of, surface_point, vector};
use crate::model::display_model;
use crate::parts::part_shape;
pub(crate) use crate::place::BB;
use crate::place::{attachments, frame_of, holes, kind};
use crate::raconfig::{out, to_num, truthy, without_undefined};
use serde_json::{json, Value};
use std::cmp::Ordering;
use std::collections::HashMap;

type R<T> = Result<T, String>;
pub(crate) const BROKEN: &str = "Cannot read properties of undefined";
pub(crate) const GROUND: &str = "#4e647b";
pub(crate) const POWER: &str = "#dd654c";
pub(crate) const SIGNAL: &str = "#23a68a";
pub(crate) const SIGNAL_COLORS: [&str; 17] = [
    "#ebbd2b", "#2786d7", "#23a68a", "#8064d8", "#ee8735", "#df68ac", "#8b603e", "#a9d6ed",
    "#b8dfa4", "#f6c28b", "#cdb4e8", "#f4a6a6", "#a4d8c5", "#f5e6a1", "#b4bbed", "#edbad5",
    "#d8c5b4",
];
const SUPPLIES: [&str; 10] = [
    "GND", "3V3", "5V", "VDD", "VIN", "E5V", "U5V", "AVDD", "IOREF", "VBAT",
];
pub(crate) fn is_supply(signal: &str) -> bool {
    SUPPLIES.contains(&signal)
}
pub(crate) fn plain(signal: &str) -> &str {
    if signal == "AGND" {
        "GND"
    } else {
        signal
    }
}

/// A box in the workspace.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Area {
    pub left: f64,
    pub right: f64,
    pub top: f64,
    pub bottom: f64,
}
impl Area {
    pub(crate) fn of(points: &[(f64, f64)]) -> Area {
        Area {
            left: least(points.iter().map(|p| p.0)),
            right: most(points.iter().map(|p| p.0)),
            top: least(points.iter().map(|p| p.1)),
            bottom: most(points.iter().map(|p| p.1)),
        }
    }
    pub(crate) fn holds(&self, x: f64, y: f64, margin: f64) -> bool {
        x > self.left - margin
            && x < self.right + margin
            && y > self.top - margin
            && y < self.bottom + margin
    }
    pub(crate) fn meets(&self, b: &Area, margin: f64) -> bool {
        self.left < b.right + margin
            && self.right > b.left - margin
            && self.top < b.bottom + margin
            && self.bottom > b.top - margin
    }
    pub(crate) fn corners(&self) -> [(f64, f64); 4] {
        [
            (self.left, self.top),
            (self.right, self.top),
            (self.left, self.bottom),
            (self.right, self.bottom),
        ]
    }
    pub(crate) fn sides(&self) -> (f64, f64, f64, f64) {
        (self.left, self.right, self.top, self.bottom)
    }
    pub(crate) fn json(&self) -> Value {
        json!({"left": out(self.left), "right": out(self.right), "top": out(self.top), "bottom": out(self.bottom)})
    }
}
pub(crate) fn least(values: impl Iterator<Item = f64>) -> f64 {
    values.fold(f64::INFINITY, f64::min)
}
pub(crate) fn most(values: impl Iterator<Item = f64>) -> f64 {
    values.fold(f64::NEG_INFINITY, f64::max)
}
/// How `Array.sort` takes a comparator's number.
pub(crate) fn by(difference: f64) -> Ordering {
    difference.partial_cmp(&0.0).unwrap_or(Ordering::Equal)
}
pub(crate) fn gap(a: (f64, f64), b: (f64, f64)) -> f64 {
    crate::jsmath::hypot_fast(a.0 - b.0, a.1 - b.1)
}
pub(crate) fn text<'a>(v: &'a Value, key: &str) -> &'a str {
    v.get(key).and_then(Value::as_str).unwrap_or("")
}
pub(crate) fn num(v: &Value, key: &str) -> f64 {
    to_num(v.get(key))
}
pub(crate) fn is_breadboard(p: &Value) -> bool {
    kind(p) == "breadboard"
}
pub(crate) fn end_name(p: &Value, key: &str) -> String {
    format!("part:{}:{key}", text(p, "id"))
}
fn listed(v: &Value) -> impl Iterator<Item = String> + '_ {
    v.as_array()
        .into_iter()
        .flatten()
        .map(|k| k.as_str().unwrap_or("").to_string())
}
/// The terminals of a part: (key, x, y) in the workspace, as it stands without its holes.
pub(crate) fn nominal(p: &Value) -> Vec<(String, f64, f64)> {
    let shape = part_shape(p);
    let at: Vec<f64> = shape["nominal"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|v| to_num(Some(v)))
        .collect();
    listed(&shape["at"])
        .zip(at.chunks_exact(2))
        .map(|(key, q)| (key, q[0], q[1]))
        .collect()
}
/// The contacts wired directly, and those that plug into breadboard holes.
pub(crate) fn contacts(p: &Value) -> (Vec<String>, Vec<String>) {
    let shape = part_shape(p);
    (
        listed(&shape["wired"]).collect(),
        listed(&shape["plugged"]).collect(),
    )
}
pub(crate) fn mounted(p: &Value) -> Vec<(String, String)> {
    attachments(p)
        .into_iter()
        .map(|(key, hole)| (key, crate::mcu::js_display(Some(&hole))))
        .collect()
}
pub(crate) fn attach(p: &mut Value, holes: Vec<(String, String)>) {
    if let Some(fields) = p.as_object_mut() {
        let map = holes.into_iter().map(|(k, h)| (k, Value::String(h)));
        crate::cedit::assign_attachments(fields, map.collect());
    }
}
/// The body box a part has around its own centre: at its datasheet size, or the footprint at drawing size.
pub(crate) fn body(p: &Value, datasheet: bool) -> Area {
    display_model(p, datasheet).map_or(
        Area {
            left: -30.0,
            right: 30.0,
            top: -25.0,
            bottom: 25.0,
        },
        |m| Area {
            left: m.bounds.left,
            right: m.bounds.right,
            top: m.bounds.top,
            bottom: m.bounds.bottom,
        },
    )
}
/// The footprint of a part (its package at drawing size): the holes it blocks on the breadboard.
pub(crate) fn body_bounds(p: &Value) -> Area {
    body_at(p, &body(p, false), num(p, "x"), num(p, "y"))
}
pub(crate) fn body_at(p: &Value, local: &Area, x: f64, y: f64) -> Area {
    let (rotation, sx, sy, skew) = frame_of(p);
    let m = matrix_of(rotation, sx, sy, skew);
    Area::of(&local.corners().map(|c| {
        let v = vector(m, c.0, c.1);
        (x + v.0, y + v.1)
    }))
}

#[derive(Clone, Debug)]
pub(crate) struct Hole {
    pub id: String,
    pub x: f64,
    pub y: f64,
    pub bus: String,
}
impl Hole {
    pub fn at(&self) -> (f64, f64) {
        (self.x, self.y)
    }
    pub fn rail(&self) -> bool {
        self.id.contains("rail:")
    }
}
fn holes_of(components: &[Value], surfaces: &Value) -> Vec<Hole> {
    holes(components, surfaces)
        .into_iter()
        .map(|(id, x, y, bus)| Hole { id, x, y, bus })
        .collect()
}
/// A breadboard of the circuit: the built-in one is `surface`.
pub(crate) struct Board {
    pub id: String,
    pub full: bool,
    pub bounds: Area,
    pub holes: Vec<Hole>,
}
/// A jumper or a hookup wire's ends.
pub(crate) fn ends_of(w: &Value) -> [&str; 2] {
    [text(w, "from"), text(w, "to")]
}

/// The circuit being laid out.
#[derive(Clone)]
pub struct Circuit {
    pub components: Vec<Value>,
    pub wires: Vec<Value>,
    pub surfaces: Value,
    pub board: Value,
    /// The board being edited, whose header pins the layout reads.
    pub active: String,
}
impl Circuit {
    pub(crate) fn part(&self, id: &str) -> Option<usize> {
        self.components.iter().position(|p| text(p, "id") == id)
    }
    /// Every part but the breadboards.
    pub(crate) fn parts(&self) -> impl Iterator<Item = &Value> {
        self.components.iter().filter(|p| !is_breadboard(p))
    }
    fn hidden(&self, name: &str) -> bool {
        self.surfaces
            .get(name)
            .and_then(|s| s.get("hidden"))
            .is_some_and(truthy)
    }
    pub(crate) fn board_hidden(&self) -> bool {
        self.hidden("board")
    }
    pub(crate) fn nets(&self) -> R<Nets> {
        self.nets_with(self.wires.clone())
    }
    pub(crate) fn nets_with(&self, wires: Vec<Value>) -> R<Nets> {
        wiring_topology(
            &json!({"boardId": self.board, "surfaces": self.surfaces, "components": self.components, "wires": wires}),
        )
    }
    pub(crate) fn ends(&self) -> Ends<'_> {
        Ends::new(&self.components, &self.surfaces, &self.active)
    }
    /// The header pins of the board being edited: their ids and signals (also while the board is hidden).
    pub(crate) fn header(&self) -> Vec<(String, String)> {
        crate::ends::board_pins(&self.active)
            .iter()
            .map(|p| (text(p, "id").to_string(), text(p, "signal").to_string()))
            .collect()
    }
    pub(crate) fn holes(&self) -> Vec<Hole> {
        holes_of(&self.components, &self.surfaces)
    }
    /// A surface's box in the workspace.
    fn surface(&self, name: &str, base: (f64, f64, f64, f64)) -> Area {
        let null = Value::Null;
        let s = self.surfaces.get(name).unwrap_or(&null);
        let (rotation, sx, sy, skew) = frame_of(s);
        let origin = |key: &str, own: f64| match s.get(key).filter(|v| !v.is_null()) {
            Some(v) => to_num(Some(v)),
            None => own,
        };
        let turned = s.get("rotation").is_some_and(truthy);
        let (ox, oy) = (origin("x", base.0), origin("y", base.1));
        let all = Area {
            left: base.0,
            right: base.0 + base.2,
            top: base.1,
            bottom: base.1 + base.3,
        };
        Area::of(&all.corners().map(|(x, y)| {
            surface_point(x, y, base.0, base.1, ox, oy, turned, rotation, sx, sy, skew)
        }))
    }
    /// The box of the main board.
    pub(crate) fn main_board(&self) -> Area {
        self.surface("board", crate::ends::board_frame(&self.active))
    }
    pub(crate) fn breadboards(&self) -> Vec<Board> {
        let mut boards = Vec::new();
        if !self.hidden("breadboard") {
            boards.push(Board {
                id: "surface".into(),
                full: false,
                bounds: self.surface("breadboard", BB),
                holes: holes_of(&[], &self.surfaces),
            });
        }
        let none = json!({"breadboard": {"hidden": true}});
        for p in self.components.iter().filter(|p| is_breadboard(p)) {
            let b = crate::place::breadboard_bounds(p);
            boards.push(Board {
                id: text(p, "id").to_string(),
                full: text(p, "variant") == "full",
                bounds: Area {
                    left: b.0,
                    right: b.1,
                    top: b.2,
                    bottom: b.3,
                },
                holes: holes_of(std::slice::from_ref(p), &none),
            });
        }
        boards
    }
    pub(crate) fn next_id(&self, prefix: &str) -> String {
        let taken: std::collections::HashSet<&str> = self
            .components
            .iter()
            .chain(&self.wires)
            .map(|p| text(p, "id"))
            .collect();
        (1..)
            .map(|n| format!("{prefix}{n}"))
            .find(|id| !taken.contains(id.as_str()))
            .unwrap_or_default()
    }
}
/// Holes by their id.
pub(crate) fn by_id(holes: &[Hole]) -> HashMap<&str, usize> {
    let mut map = HashMap::with_capacity(holes.len());
    for (i, h) in holes.iter().enumerate() {
        map.insert(h.id.as_str(), i);
    }
    map
}
pub(crate) fn spot(end: &Option<End>) -> R<(f64, f64)> {
    end.as_ref()
        .map(|e| (e.x, e.y))
        .ok_or_else(|| BROKEN.into())
}

pub(crate) fn circuit_of(project: &Value, active: &Value) -> Circuit {
    let list = |key: &str| project[key].as_array().cloned().unwrap_or_default();
    Circuit {
        components: list("components"),
        wires: list("wires"),
        surfaces: project["surfaces"].clone(),
        board: project["boardId"].clone(),
        active: active.as_str().unwrap_or("").to_string(),
    }
}
/// One of this module's functions by name, with its arguments in order.
pub fn call(name: &str, args: &[Value]) -> Option<Result<Value, String>> {
    if !matches!(
        name,
        "arrange_on_breadboards" | "example_body_bounds" | "example_breadboards"
    ) {
        return None;
    }
    let null = Value::Null;
    let args: Vec<Value> = args.iter().map(without_undefined).collect();
    let v = |i: usize| args.get(i).unwrap_or(&null);
    Some(match name {
        // [project, active board, {partIds, preferredBoard}]
        "arrange_on_breadboards" => {
            arrange::arrange(circuit_of(v(0), v(1)), v(2)).map(|(done, report)| {
                json!({"components": done.components, "wires": done.wires, "surfaces": done.surfaces,
                    "addedWires": report.added_wires, "mountedParts": report.mounted_parts})
            })
        }
        "example_body_bounds" => Ok(body_bounds(v(0)).json()),
        "example_breadboards" => Ok(Value::Array(
            circuit_of(v(0), v(1))
                .breadboards()
                .iter()
                .map(|b| json!({"id": b.id, "variant": if b.full { "full" } else { "half" }, "bounds": b.bounds.json()}))
                .collect(),
        )),
        _ => return None,
    })
}
