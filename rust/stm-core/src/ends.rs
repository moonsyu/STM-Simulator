//! Wire endpoints of a circuit — header pins, breadboard holes, the pins of more boards and part terminals — and the
//! jumper wire ends on them (`wire-ends.js` and the lookups of `pins.js` it used, before 1.63.22; feature 62).
//!
//! One wire per hole, pin or part terminal, as on a real breadboard. The screen still looks endpoints up on the
//! JavaScript side (`pins.js` keeps the answers of this crate by part); what works on a whole circuit when it is
//! edited — where a wire end may go, the free place of the same net, the router's obstacles — asks here.

use crate::geom::surface_point;
use crate::jsmath::hypot_fast;
use crate::mcu::js_display;
use crate::parts::{part_shape, terminal_keys};
use crate::place::{attachments, frame_of, holes, kind};
use crate::raconfig::{there, to_num, truthy, without_undefined};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};

/// The main board's own place (`BOARD` of geometry.js) and size as a board part's model has it.
const BOARD: (f64, f64, f64, f64) = (45.0, 48.0, 385.83, 454.72);

/// A wire endpoint: where it is, and what joins it to others — the breadboard strip (`bus`) or the signal of a header
/// pin.
#[derive(Clone, Debug)]
pub struct End {
    pub id: String,
    pub x: f64,
    pub y: f64,
    pub bus: Option<String>,
    pub signal: Option<String>,
}

/// The main board's place and the size of its outline.
pub(crate) fn board_frame(board: &str) -> (f64, f64, f64, f64) {
    let size = &crate::pins::shared()["BOARD_SIZES"][board];
    let side = |key: &str, own: f64| size.get(key).and_then(Value::as_f64).unwrap_or(own);
    (BOARD.0, BOARD.1, side("w", BOARD.2), side("h", BOARD.3))
}
/// The header pins of a board (`boardPins` of pins.js).
pub(crate) fn board_pins(board: &str) -> Vec<Value> {
    let tables = crate::pins::shared();
    let list = if board == "fpb-ra6e1" {
        &tables["FPB_PINS"]
    } else {
        tables["BOARD_PINS"]
            .get(board)
            .unwrap_or(&tables["NUCLEO_PINS"])
    };
    list.as_array().cloned().unwrap_or_default()
}
/// The pins of a board part's model, from the centre of the board; kept by model.
fn model_pins(model: &str) -> std::rc::Rc<Vec<Value>> {
    thread_local! {
        static KEPT: std::cell::RefCell<HashMap<String, std::rc::Rc<Vec<Value>>>> = std::cell::RefCell::new(HashMap::new());
    }
    KEPT.with(|kept| {
        kept.borrow_mut()
            .entry(model.to_string())
            .or_insert_with(|| {
                std::rc::Rc::new(crate::devboards::model_pins(
                    model,
                    BOARD.0 + BOARD.2 / 2.0,
                    BOARD.1 + BOARD.3 / 2.0,
                ))
            })
            .clone()
    })
}
fn hidden(surfaces: &Value, name: &str) -> bool {
    surfaces
        .get(name)
        .and_then(|s| s.get("hidden"))
        .is_some_and(truthy)
}
fn text(v: &Value, key: &str) -> Option<String> {
    v.get(key).and_then(Value::as_str).map(str::to_string)
}

/// The endpoints of a circuit that are places of their own (not part terminals), and the parts.
pub struct Ends<'a> {
    components: &'a [Value],
    /// Header pins of the board being edited, then the holes, then the pins of the board parts.
    fixed: Vec<End>,
    /// How many of `fixed` are the main board's header pins.
    pins: usize,
    by_id: HashMap<String, usize>,
    /// Header pins of the other board layouts: found by id, not listed.
    extra: Vec<End>,
}
impl<'a> Ends<'a> {
    pub fn new(components: &'a [Value], surfaces: &Value, board: &str) -> Self {
        let mut fixed = Vec::new();
        let mut by_id: HashMap<String, usize> = HashMap::new();
        let null = Value::Null;
        let place = |p: &Value| {
            let s = surfaces.get("board").unwrap_or(&null);
            let (rotation, sx, sy, skew) = frame_of(s);
            let origin = |key: &str, base: f64| match s.get(key).filter(|v| !v.is_null()) {
                Some(v) => to_num(Some(v)),
                None => base,
            };
            surface_point(
                to_num(p.get("x")),
                to_num(p.get("y")),
                BOARD.0,
                BOARD.1,
                origin("x", BOARD.0),
                origin("y", BOARD.1),
                s.get("rotation").is_some_and(truthy),
                rotation,
                sx,
                sy,
                skew,
            )
        };
        let mut pins = 0;
        // The pins of the other layouts are known by id only (`PIN_BY_ID` of pins.js knows every layout's): they
        // are not among the circuit's endpoints.
        let mut extra = Vec::new();
        if !hidden(surfaces, "board") {
            let active = board_pins(board);
            pins = active.len();
            let others = ["fpb-ra6e1", ""].into_iter().flat_map(board_pins);
            for (k, p) in active.iter().cloned().chain(others).enumerate() {
                let Some(id) = text(&p, "id") else { continue };
                if by_id.contains_key(&id) || extra.iter().any(|e: &End| e.id == id) {
                    continue;
                }
                let (x, y) = place(&p);
                let end = End {
                    id: id.clone(),
                    x,
                    y,
                    bus: None,
                    signal: text(&p, "signal"),
                };
                if k < pins {
                    by_id.insert(id, fixed.len());
                    fixed.push(end);
                } else {
                    extra.push(end);
                }
            }
            pins = fixed.len();
        }
        for (id, x, y, bus) in holes(components, surfaces) {
            by_id.entry(id.clone()).or_insert(fixed.len());
            fixed.push(End {
                id,
                x,
                y,
                bus: Some(bus),
                signal: None,
            });
        }
        for part in components.iter().filter(|p| kind(p) == "devboard") {
            let Some(model) = part.get("model").and_then(Value::as_str) else {
                continue;
            };
            if !crate::boards::catalog().as_array().is_some_and(|list| {
                list.iter()
                    .any(|b| b["id"] == model && b["vendor"] != "renesas")
            }) {
                continue;
            }
            let model_pins = model_pins(model);
            let at = crate::devboards::part_pins(part, &model_pins);
            let prefix = format!("devboard:{}:", js_display(part.get("id")));
            for (i, p) in model_pins.iter().enumerate() {
                let id = format!("{prefix}{}", p["key"].as_str().unwrap_or(""));
                by_id.entry(id.clone()).or_insert(fixed.len());
                fixed.push(End {
                    id,
                    x: to_num(at["places"].get(2 * i)),
                    y: to_num(at["places"].get(2 * i + 1)),
                    bus: None,
                    signal: text(p, "signal"),
                });
            }
        }
        Ends {
            components,
            fixed,
            pins,
            by_id,
            extra,
        }
    }
    /// The header pins of the board being edited, in the workspace.
    pub fn pins(&self) -> &[End] {
        &self.fixed[..self.pins]
    }
    /// `endpointInfo(id, components, surfaces)`: where the endpoint is, or none for an id that names nothing.
    pub fn info(&self, id: &str) -> Option<End> {
        if let Some(i) = self.by_id.get(id) {
            return Some(self.fixed[*i].clone());
        }
        if let Some(end) = self.extra.iter().find(|e| e.id == id) {
            return Some(end.clone());
        }
        // /^part:([^:]+):([a-d]|p\d+)$/
        let rest = id.strip_prefix("part:")?;
        let (owner, key) = rest.split_once(':')?;
        let b = key.as_bytes();
        let named = matches!(b, [b'a'..=b'd'])
            || (b.len() > 1 && b[0] == b'p' && b[1..].iter().all(u8::is_ascii_digit));
        if owner.is_empty() || !named {
            return None;
        }
        let part = self
            .components
            .iter()
            .find(|c| c.get("id").and_then(Value::as_str) == Some(owner))?;
        if !terminal_keys(part).iter().any(|k| k == key) {
            return None;
        }
        let anchored = attachments(part)
            .into_iter()
            .find(|(k, a)| k == key && truthy(a))
            .and_then(|(_, a)| self.info(&js_display(Some(&a))));
        let (x, y) = match anchored {
            Some(point) => (point.x, point.y),
            None => {
                let shape = part_shape(part);
                let at = shape["at"]
                    .as_array()
                    .and_then(|keys| keys.iter().position(|k| k == key));
                match at {
                    Some(i) => (
                        to_num(shape["nominal"].get(2 * i)),
                        to_num(shape["nominal"].get(2 * i + 1)),
                    ),
                    None => (f64::NAN, f64::NAN),
                }
            }
        };
        Some(End {
            id: id.to_string(),
            x,
            y,
            bus: None,
            signal: None,
        })
    }
    /// `endpoints(components, surfaces)` without the ids that name nothing: the header pins, the holes, the pins of
    /// the board parts, then every part's terminals.
    pub fn all(&self) -> Vec<End> {
        let mut out: Vec<End> = self.fixed.clone();
        out.extend(self.leads());
        out
    }
    /// The terminals of every part.
    pub fn leads(&self) -> Vec<End> {
        self.components
            .iter()
            .flat_map(|p| {
                let id = js_display(p.get("id"));
                terminal_keys(p)
                    .into_iter()
                    .filter_map(move |k| self.info(&format!("part:{id}:{k}")))
            })
            .collect()
    }
    /// The hole a part's lead is in (`part:<id>:<key>` of a mounted part), or none.
    pub(crate) fn lead_hole(&self, end: &str) -> Option<String> {
        let (owner, key) = end.strip_prefix("part:")?.split_once(':')?;
        if owner.is_empty() || key.is_empty() {
            return None;
        }
        let part = self
            .components
            .iter()
            .find(|c| c.get("id").and_then(Value::as_str) == Some(owner))?;
        attachments(part)
            .into_iter()
            .find(|(k, a)| k == key && truthy(a))
            .map(|(_, a)| js_display(Some(&a)))
    }
}

pub(crate) fn occupied(components: &[Value]) -> HashSet<String> {
    match crate::place::call("occupied_holes", &[Value::Array(components.to_vec())]) {
        Some(Ok(Value::Array(list))) => list.iter().map(|v| js_display(Some(v))).collect(),
        _ => HashSet::new(),
    }
}
fn wire_end<'v>(w: &'v Value, key: &str) -> Option<&'v str> {
    w.get(key).and_then(Value::as_str)
}

const TAKEN: &str = "이미 배선이 연결된 칸입니다. 한 칸에는 점퍼선 하나만 꽂을 수 있습니다. 빵판의 같은 줄 다른 구멍을 사용하세요.";
const LEAD: &str = "이미 부품 다리가 꽂힌 구멍입니다. 빵판의 같은 줄 다른 구멍을 사용하세요.";
const MOUNTED: &str = "부품 다리가 빵판 구멍에 꽂혀 있습니다. 같은 줄의 다른 구멍에 배선하세요.";

/// Why `id` cannot take a new wire end (none when it can). `ignore` is the wire being moved.
pub fn endpoint_blocked(
    components: &[Value],
    wires: &[Value],
    id: &str,
    ignore: Option<&Value>,
) -> Option<&'static str> {
    if wires.iter().any(|w| {
        w.get("id") != ignore && (wire_end(w, "from") == Some(id) || wire_end(w, "to") == Some(id))
    }) {
        return Some(TAKEN);
    }
    if occupied(components).contains(id) {
        return Some(LEAD);
    }
    // A lead pushed into a hole fills that hole: wire to another hole of the same row instead.
    let (owner, key) = id.strip_prefix("part:")?.split_once(':')?;
    if owner.is_empty() || key.is_empty() {
        return None;
    }
    let part = components
        .iter()
        .find(|c| c.get("id").and_then(Value::as_str) == Some(owner))?;
    attachments(part)
        .iter()
        .any(|(k, a)| k == key && truthy(a))
        .then_some(MOUNTED)
}

/// The endpoint nearest to (x, y) within `radius` (circuit units), or none. Of two as near, the later one.
pub fn endpoint_at(ends: &Ends, x: f64, y: f64, radius: f64) -> Option<String> {
    let (mut best, mut best_d) = (None, radius);
    for e in ends.all() {
        let d = hypot_fast(e.x - x, e.y - y);
        if d <= best_d {
            best_d = d;
            best = Some(e.id);
        }
    }
    best
}

/// A free endpoint on the same net as `id` for a new wire end: `id` itself when free, else another hole of the same
/// breadboard strip (a mounted lead's own row, or the row a taken board pin is wired to) or another header pin with
/// the same signal. `taken` holds the wire ends already used; none when the net has no free place.
pub fn free_equivalent(
    ends: &Ends,
    wires: &[Value],
    id: &str,
    taken: &HashSet<String>,
    avoid: Option<&str>,
) -> Option<String> {
    let all = ends.all();
    // A later endpoint of the same id is the one a lookup by id finds.
    let by_id: HashMap<&str, &End> = all.iter().map(|e| (e.id.as_str(), e)).collect();
    let held = occupied(ends.components);
    let free = |end: &str| {
        Some(end) != avoid
            && !taken.contains(end)
            && !held.contains(end)
            && ends.lead_hole(end).is_none()
    };
    if free(id) {
        return Some(id.to_string());
    }
    let find = |end: &str| {
        let hole = ends.lead_hole(end);
        by_id.get(hole.as_deref().unwrap_or(end)).copied()
    };
    let here = find(id)?;
    let mut bus = here.bus.clone().filter(|b| !b.is_empty());
    if bus.is_none() {
        if let Some(signal) = here
            .signal
            .as_deref()
            .filter(|s| !s.is_empty() && *s != "NC")
        {
            if let Some(same) = all
                .iter()
                .find(|e| e.signal.as_deref() == Some(signal) && free(&e.id))
            {
                return Some(same.id.clone());
            }
            let peer = wires
                .iter()
                .find(|w| wire_end(w, "from") == Some(id) || wire_end(w, "to") == Some(id));
            let other = peer.and_then(|w| {
                if wire_end(w, "from") == Some(id) {
                    wire_end(w, "to")
                } else {
                    wire_end(w, "from")
                }
            });
            bus = other
                .filter(|o| !o.is_empty())
                .and_then(find)
                .and_then(|e| e.bus.clone())
                .filter(|b| !b.is_empty());
        }
    }
    let bus = bus?;
    let mut places: Vec<&End> = all
        .iter()
        .filter(|e| e.bus.as_deref() == Some(bus.as_str()) && free(&e.id))
        .collect();
    let far = |e: &End| hypot_fast(e.x - here.x, e.y - here.y);
    places.sort_by(|a, b| {
        (far(a) - far(b))
            .partial_cmp(&0.0)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    places.first().map(|e| e.id.clone())
}

/// The ends of the wires `ids` that share a pin or hole, or sit on a mounted lead, moved to free places of the same
/// net: `[wire index, "from" | "to", place]` for each end that moves, in the order they were moved.
pub fn legalize_wire_ends(ends: &Ends, wires: &[Value], ids: &[Value]) -> Vec<Value> {
    let picked = |w: &Value| w.get("id").is_some_and(|id| ids.contains(id));
    let mut taken: HashSet<String> = wires
        .iter()
        .filter(|w| !picked(w))
        .flat_map(|w| [js_display(w.get("from")), js_display(w.get("to"))])
        .collect();
    let mut now: Vec<Value> = wires.to_vec();
    let mut moves = Vec::new();
    for i in 0..now.len() {
        if !picked(&now[i]) {
            continue;
        }
        for (end, other) in [("from", "to"), ("to", "from")] {
            let (at, avoid) = (js_display(now[i].get(end)), js_display(now[i].get(other)));
            let place = free_equivalent(ends, &now, &at, &taken, Some(&avoid));
            if let Some(place) = place.as_ref().filter(|p| **p != at) {
                now[i][end] = json!(place);
                moves.push(json!([i, end, place]));
            }
            taken.insert(place.unwrap_or(at));
        }
    }
    moves
}

/// What the router needs of a circuit: the two ends of each wire to route (none when an end names nothing), the ends
/// of the wires that stay, the header pins and the part terminals.
type Obstacles = (
    Option<Vec<((f64, f64), (f64, f64))>>,
    Vec<(f64, f64)>,
    Vec<(f64, f64)>,
    Vec<(f64, f64)>,
);
fn obstacles(ends: &Ends, routed: &[Value], fixed: &[Value]) -> Obstacles {
    let at = |w: &Value, key: &str| ends.info(&js_display(w.get(key))).map(|e| (e.x, e.y));
    let wires = routed
        .iter()
        .map(|w| Some((at(w, "from")?, at(w, "to")?)))
        .collect();
    let stay = fixed
        .iter()
        .flat_map(|w| [at(w, "from"), at(w, "to")])
        .flatten()
        .collect();
    let pins = ends.pins().iter().map(|e| (e.x, e.y)).collect();
    let leads = ends.leads().iter().map(|e| (e.x, e.y)).collect();
    (wires, stay, pins, leads)
}

/// Routes the wires `routed` of a circuit around its pins, leads and `bodies`, and around the wires that stay.
pub(crate) fn route_project(
    circuit: &Ends,
    routed: &[Value],
    stay: &[Value],
    bodies: &[(f64, f64, f64, f64)],
    origin: (f64, f64),
    passes: f64,
) -> Result<crate::route::Routed, String> {
    let (wires, stay, pins, leads) = obstacles(circuit, routed, stay);
    let wires = wires.ok_or("배선 끝점을 찾지 못했습니다.")?;
    crate::route::route_wires(&wires, &stay, &pins, &leads, bodies, origin, passes)
}

/// One of this module's functions by name, with its arguments in order (`src/rust-core.js` `rustExact`). A circuit
/// comes as `[components, surfaces, board id]` first (the parts as `wire-ends.js` sends them).
pub fn call(name: &str, given: &[Value]) -> Option<Result<Value, String>> {
    if !matches!(
        name,
        "endpoint_blocked"
            | "endpoint_at"
            | "move_wire_end"
            | "free_equivalent"
            | "legalize_wire_ends"
            | "route_project"
            | "circuit_endpoints"
    ) {
        return None;
    }
    let cleaned: Vec<Value> = given.iter().map(without_undefined).collect();
    let null = Value::Null;
    let v = |i: usize| there(cleaned.get(i)).unwrap_or(&null);
    let items = |i: usize| v(i).as_array().map_or(&[][..], Vec::as_slice);
    let word = |i: usize| js_display(cleaned.get(i));
    let ends = || Ends::new(items(0), v(1), v(2).as_str().unwrap_or(""));
    let id_or_null = |id: Option<String>| id.map_or(Value::Null, Value::String);
    Some(match name {
        // [components, surfaces, board] → every endpoint as [id, x, y, bus, signal]
        "circuit_endpoints" => Ok(Value::Array(
            ends()
                .all()
                .into_iter()
                .map(|e| {
                    json!([
                        e.id,
                        crate::raconfig::out(e.x),
                        crate::raconfig::out(e.y),
                        e.bus,
                        e.signal
                    ])
                })
                .collect(),
        )),
        // [components, wires, id, ignoreWire]
        "endpoint_blocked" => Ok(json!(endpoint_blocked(
            items(0),
            items(1),
            &word(2),
            there(cleaned.get(3))
        ))),
        // [components, surfaces, board, x, y, radius]
        "endpoint_at" => {
            let radius = if v(5).is_null() {
                8.0
            } else {
                to_num(Some(v(5)))
            };
            Ok(id_or_null(endpoint_at(
                &ends(),
                to_num(cleaned.get(3)),
                to_num(cleaned.get(4)),
                radius,
            )))
        }
        // [components, wires, wireId, end, id] → whether the end moves (the caller writes it)
        "move_wire_end" => {
            let wires = items(1);
            let end = v(3).as_str().filter(|e| matches!(*e, "from" | "to"));
            let wire = wires
                .iter()
                .find(|w| w.get("id") == Some(v(2)) && !v(2).is_null());
            let (Some(w), Some(end)) = (wire, end) else {
                return Some(Err("배선을 찾을 수 없습니다.".to_string()));
            };
            if !truthy(v(4)) {
                return Some(Err("핀 또는 빵판 구멍 위에 놓으세요.".to_string()));
            }
            let id = word(4);
            if w.get(end) == Some(v(4)) {
                return Some(Ok(json!(false)));
            }
            if w.get(if end == "from" { "to" } else { "from" }) == Some(v(4)) {
                return Some(Err(
                    "배선의 양 끝을 같은 칸에 연결할 수 없습니다.".to_string()
                ));
            }
            match endpoint_blocked(items(0), wires, &id, w.get("id")) {
                Some(why) => Err(why.to_string()),
                None => Ok(json!(true)),
            }
        }
        // [components, surfaces, board, wires, id, taken, avoid]
        "free_equivalent" => {
            let taken: HashSet<String> = items(5).iter().map(|t| js_display(Some(t))).collect();
            let avoid = there(cleaned.get(6))
                .filter(|a| !a.is_null())
                .map(|a| js_display(Some(a)));
            Ok(id_or_null(free_equivalent(
                &ends(),
                items(3),
                &word(4),
                &taken,
                avoid.as_deref(),
            )))
        }
        // [components, surfaces, board, wires, wire ids]
        "legalize_wire_ends" => Ok(Value::Array(legalize_wire_ends(
            &ends(),
            items(3),
            items(4),
        ))),
        // [components, surfaces, board, wires to route, wires that stay, bodies, origin x, origin y, passes]
        "route_project" => {
            let bodies: Vec<(f64, f64, f64, f64)> = items(5)
                .chunks_exact(4)
                .map(|c| {
                    (
                        to_num(Some(&c[0])),
                        to_num(Some(&c[1])),
                        to_num(Some(&c[2])),
                        to_num(Some(&c[3])),
                    )
                })
                .collect();
            route_project(
                &ends(),
                items(3),
                items(4),
                &bodies,
                (to_num(cleaned.get(6)), to_num(cleaned.get(7))),
                to_num(cleaned.get(8)),
            )
            .map(crate::route::answer)
        }
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn led() -> Vec<Value> {
        vec![
            json!({"id": "d1", "type": "led", "x": 739.0, "y": 128.0, "rotation": 0, "attachA": "bb:a:1", "attachB": "bb:a:3"}),
        ]
    }

    #[test]
    fn pins_holes_and_leads() {
        let parts = led();
        let ends = Ends::new(&parts, &Value::Null, "nucleo-f446re");
        assert_eq!(ends.pins().len(), 108);
        let hole = ends.info("bb:a:1").unwrap();
        assert_eq!(hole.bus.as_deref(), Some("bb:L:1"));
        // A mounted lead is where its hole is.
        let lead = ends.info("part:d1:a").unwrap();
        assert_eq!((lead.x, lead.y), (hole.x, hole.y));
        assert!(ends.info("part:d1:z").is_none());
        assert!(ends.info("part:nobody:a").is_none());
        assert_eq!(ends.all().len(), 108 + 400 + 2);
        // The pins of the other layout are known by id but are not endpoints of this circuit.
        assert!(Ends::new(&[], &Value::Null, "fpb-ra6e1")
            .info("board:CN7:1")
            .is_some());
        assert_eq!(
            Ends::new(&[], &Value::Null, "fpb-ra6e1").all().len(),
            32 + 400
        );
        let hidden = json!({"board": {"hidden": true}});
        assert!(Ends::new(&[], &hidden, "").info("board:CN7:1").is_none());
    }

    #[test]
    fn one_wire_per_place() {
        let parts = led();
        let wires = vec![json!({"id": "w1", "from": "board:CN7:1", "to": "bb:b:1"})];
        assert_eq!(
            endpoint_blocked(&parts, &wires, "bb:b:1", None),
            Some(TAKEN)
        );
        assert_eq!(
            endpoint_blocked(&parts, &wires, "bb:b:1", Some(&json!("w1"))),
            None
        );
        assert_eq!(endpoint_blocked(&parts, &wires, "bb:a:1", None), Some(LEAD));
        assert_eq!(
            endpoint_blocked(&parts, &wires, "part:d1:a", None),
            Some(MOUNTED)
        );
        assert_eq!(endpoint_blocked(&parts, &wires, "bb:c:1", None), None);
        let ends = Ends::new(&parts, &Value::Null, "");
        let taken: HashSet<String> = ["bb:b:1".to_string()].into();
        // The lead's own row: the nearest free hole of the strip.
        assert_eq!(
            free_equivalent(&ends, &wires, "part:d1:a", &taken, None).as_deref(),
            Some("bb:c:1")
        );
        assert_eq!(
            free_equivalent(&ends, &wires, "bb:e:9", &taken, None).as_deref(),
            Some("bb:e:9")
        );
        let hole = ends.info("bb:c:7").unwrap();
        assert_eq!(
            endpoint_at(&ends, hole.x + 2.0, hole.y - 1.0, 8.0).as_deref(),
            Some("bb:c:7")
        );
        assert_eq!(endpoint_at(&ends, -500.0, -500.0, 8.0), None);
    }
}
