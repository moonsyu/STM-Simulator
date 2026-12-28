//! Editing a circuit by selection: the box selection, a new bend of a wire, pasting copied parts and wires
//! (`circuit-edit.js` before 1.63.22; feature 62).
//!
//! The selection itself (which ids are selected) and what is drawn stay on the JavaScript side. Copying and the net of
//! an endpoint follow with the catalog model they read (stage 7).

use crate::devboards::{next_name, MAX_DEVBOARDS};
use crate::ends::{free_equivalent, occupied, Ends};
use crate::jsmath::hypot_fast;
use crate::mcu::js_display;
use crate::parts::terminal_keys;
use crate::place::{attachments, kind, two_pin_keys};
use crate::raconfig::{num, there, to_num, truthy, without_undefined};
use serde_json::{json, Map, Value};
use std::collections::{HashMap, HashSet};

type R<T> = Result<T, String>;

fn objects(list: &[Value]) -> Vec<Value> {
    list.iter().filter(|p| p.is_object()).cloned().collect()
}
/// The points a wire is drawn through: its ends and its bends, or the two bends of a wire that has none of its own
/// (`wirePoints`). `None` for a point that is not an object of numbers; empty when an end names nothing.
fn wire_points(ends: &Ends, wire: &Value) -> Vec<Option<(f64, f64)>> {
    let end = |key: &str| ends.info(&js_display(wire.get(key))).map(|e| (e.x, e.y));
    let (Some(a), Some(b)) = (end("from"), end("to")) else {
        return Vec::new();
    };
    match wire.get("points").and_then(Value::as_array) {
        Some(points) => {
            let own = points
                .iter()
                .map(|p| Some((num(p.get("x")?)?, num(p.get("y")?)?)));
            std::iter::once(Some(a))
                .chain(own)
                .chain(std::iter::once(Some(b)))
                .collect()
        }
        None => {
            let x = a.0 + (b.0 - a.0) * 0.47;
            vec![Some(a), Some((x, a.1)), Some((x, b.1)), Some(b)]
        }
    }
}
/// `Math.min(a, b)` / `Math.max(a, b)` of two numbers that are not NaN.
fn low(a: f64, b: f64) -> f64 {
    if b < a {
        b
    } else {
        a
    }
}
fn high(a: f64, b: f64) -> f64 {
    if b > a {
        b
    } else {
        a
    }
}

/// The parts whose centre and the wires whose every point lie in the box: `{parts, wires}` (ids).
pub fn box_selection(
    components: &[Value],
    surfaces: &Value,
    board: &str,
    wires: &[Value],
    rect: &Value,
) -> Value {
    let side = |key: &str| rect.get(key).and_then(num).filter(|v| v.is_finite());
    let (Some(x0), Some(y0), Some(x1), Some(y1)) =
        (side("minX"), side("minY"), side("maxX"), side("maxY"))
    else {
        return json!({"parts": [], "wires": []});
    };
    let (min_x, max_x, min_y, max_y) = (low(x0, x1), high(x0, x1), low(y0, y1), high(y0, y1));
    let inside = |x: f64, y: f64| {
        x.is_finite() && y.is_finite() && x >= min_x && x <= max_x && y >= min_y && y <= max_y
    };
    let parts = objects(components);
    let picked: Vec<&Value> = parts
        .iter()
        .filter(
            |p| match (p.get("x").and_then(num), p.get("y").and_then(num)) {
                (Some(x), Some(y)) => inside(x, y),
                _ => false,
            },
        )
        .map(|p| p.get("id").unwrap_or(&Value::Null))
        .collect();
    let ends = Ends::new(&parts, surfaces, board);
    let mut inside_wires = Vec::new();
    for wire in wires {
        if !wire.get("from").is_some_and(Value::is_string)
            || !wire.get("to").is_some_and(Value::is_string)
            || wire.get("points").is_some_and(|p| !p.is_array())
        {
            continue;
        }
        let points = wire_points(&ends, wire);
        if points.len() >= 2 && points.iter().all(|p| p.is_some_and(|(x, y)| inside(x, y))) {
            inside_wires.push(wire.get("id").cloned().unwrap_or(Value::Null));
        }
    }
    json!({"parts": picked, "wires": inside_wires})
}

/// Where a new bend at (x, y) goes among a wire's points: `{index, bends}` — the bend is put before the wire's bend
/// `index - 1`, and `bends` are the two bends a wire without its own starts with — or `{missing: true}` when an end of
/// the wire names nothing.
pub fn insert_wire_point(ends: &Ends, wire: &Value, x: f64, y: f64) -> R<Value> {
    let points: Vec<(f64, f64)> = wire_points(ends, wire)
        .into_iter()
        .map(|p| p.unwrap_or((f64::NAN, f64::NAN)))
        .collect();
    if points.len() >= 34 {
        return Err("배선 꺾임점은 32개까지 추가할 수 있습니다.".to_string());
    }
    if points.is_empty() {
        return Ok(json!({"missing": true}));
    }
    let (mut best, mut index) = (f64::INFINITY, 1);
    for i in 1..points.len() {
        let (a, b) = (points[i - 1], points[i]);
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let length = dx * dx + dy * dy;
        let over = if length == 0.0 || length.is_nan() {
            1.0
        } else {
            length
        };
        let raw = ((x - a.0) * dx + (y - a.1) * dy) / over;
        // Math.max(0, Math.min(1, raw))
        let t = if raw.is_nan() {
            f64::NAN
        } else if raw > 1.0 {
            1.0
        } else if raw > 0.0 {
            raw
        } else {
            0.0
        };
        let d = hypot_fast(x - a.0 - t * dx, y - a.1 - t * dy);
        if d < best {
            best = d;
            index = i;
        }
    }
    let bends = if wire.get("points").is_some_and(Value::is_array) {
        Value::Null
    } else {
        json!([[points[1].0, points[1].1], [points[2].0, points[2].1]])
    };
    Ok(json!({"index": index, "bends": bends}))
}

/// `name.slice(0, 72)`: the first 72 UTF-16 units.
fn first_units(name: &str, count: usize) -> String {
    let units: Vec<u16> = name.encode_utf16().take(count).collect();
    String::from_utf16_lossy(&units)
}
/// `assignAttachments(part, map)`: the part detached, then attached as the map says.
pub(crate) fn assign_attachments(part: &mut Map<String, Value>, map: Vec<(String, Value)>) {
    for key in ["attachA", "attachB", "attachments"] {
        part.shift_remove(key);
    }
    let kind = part
        .get("type")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    if let Some(keys) = two_pin_keys(&kind) {
        for (field, key) in [("attachA", keys[0]), ("attachB", keys[1])] {
            if let Some((_, hole)) = map.iter().rev().find(|(k, hole)| k == key && truthy(hole)) {
                part.insert(field.to_string(), hole.clone());
            }
        }
    } else if !map.is_empty() {
        part.insert(
            "attachments".to_string(),
            Value::Object(map.into_iter().collect()),
        );
    }
}
fn is_stm32_board(part: &Value) -> bool {
    kind(part) == "devboard"
        && part
            .get("model")
            .and_then(Value::as_str)
            .is_some_and(|model| {
                crate::boards::catalog().as_array().is_some_and(|list| {
                    list.iter()
                        .any(|b| b["id"] == model && b["vendor"] != "renesas")
                })
            })
}

/// The parts and wires of `clip` as they go into the project: with the ids given, names not used yet, moved by
/// `offset`, attached and wired to what was copied with them. `{components, wires, skipped}`.
pub fn paste_selection(
    project: &Value,
    clip: &Value,
    part_ids: &[Value],
    wire_ids: &[Value],
    offset: f64,
    board: &str,
) -> R<Value> {
    let list = |v: &'_ Value, key: &str| {
        v.get(key)
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default()
    };
    let (parts, wires) = (list(project, "components"), list(project, "wires"));
    let (clip_parts, clip_wires) = (list(clip, "components"), list(clip, "wires"));
    if parts.len() + clip_parts.len() > 100 || wires.len() + clip_wires.len() > 500 {
        return Err("부품 100개, 배선 500개 한도를 넘습니다.".to_string());
    }
    let count = |of: &[Value], what: &dyn Fn(&Value) -> bool| of.iter().filter(|p| what(p)).count();
    let both = |what: &dyn Fn(&Value) -> bool| count(&parts, what) + count(&clip_parts, what);
    if both(&|p| kind(p) == "breadboard") > 8 {
        return Err("추가 빵판은 8개까지 지원합니다.".to_string());
    }
    if both(&|p| kind(p) == "devboard") > MAX_DEVBOARDS {
        return Err(format!("보드는 {MAX_DEVBOARDS}개까지 추가할 수 있습니다."));
    }
    if both(&is_stm32_board) > 3 {
        return Err("STM32 보드는 한 회로에 4개까지 놓을 수 있습니다.".to_string());
    }
    let id_of = |p: &Value| js_display(p.get("id"));
    let ids: HashMap<String, &Value> = clip_parts.iter().map(id_of).zip(part_ids).collect();
    let new_id = |old: &str| ids.get(old).map(|v| js_display(Some(v)));
    let remap = |id: &str| -> String {
        if let Some(rest) = id.strip_prefix("part:") {
            // id.split(':'): the part and the key are the second and third pieces
            let mut pieces = rest.split(':');
            let (part, key) = (pieces.next().unwrap_or(""), pieces.next());
            return match new_id(part) {
                Some(now) => format!("part:{now}:{}", key.unwrap_or("undefined")),
                None => id.to_string(),
            };
        }
        for p in &clip_parts {
            for (what, word) in [("breadboard", "breadboard"), ("devboard", "devboard")] {
                let prefix = format!("{word}:{}:", id_of(p));
                if kind(p) == what {
                    if let Some(rest) = id.strip_prefix(&prefix) {
                        return format!("{word}:{}:{rest}", new_id(&id_of(p)).unwrap_or_default());
                    }
                }
            }
        }
        id.to_string()
    };
    let surfaces = project.get("surfaces").cloned().unwrap_or(Value::Null);
    let main = surfaces.get("board");
    let main_name = if main.and_then(|b| b.get("hidden")).is_some_and(truthy) {
        String::new()
    } else {
        main.and_then(|b| b.get("name"))
            .filter(|n| truthy(n))
            .map_or("STM32-1".to_string(), |n| js_display(Some(n)))
    };
    let mut taken: Vec<String> = Vec::new();
    for p in &parts {
        let name = js_display(p.get("name"));
        if !taken.contains(&name) {
            taken.push(name);
        }
    }
    let mut pasted: Vec<Value> = Vec::new();
    for p in &clip_parts {
        let mut q = p.as_object().cloned().unwrap_or_default();
        q.insert(
            "id".to_string(),
            ids.get(&id_of(p)).map_or(Value::Null, |v| (*v).clone()),
        );
        let name = if kind(p) == "devboard" {
            if !is_stm32_board(p) {
                return Err("Cannot read properties of undefined (reading 'short')".to_string());
            }
            let names: Vec<Value> = parts
                .iter()
                .map(|c| c.get("name").cloned().unwrap_or(Value::Null))
                .chain(taken.iter().map(|n| json!(n)))
                .chain(std::iter::once(json!(main_name)))
                .collect();
            next_name(&names, "STM32")
        } else {
            let base = format!("{} 복사", first_units(&js_display(p.get("name")), 72));
            if taken.contains(&base) {
                let mut n = 2;
                while taken.contains(&format!("{base} {n}")) {
                    n += 1;
                }
                format!("{base} {n}")
            } else {
                base
            }
        };
        if !taken.contains(&name) {
            taken.push(name.clone());
        }
        q.insert("name".to_string(), json!(name));
        let (x, y) = (to_num(q.get("x")) + offset, to_num(q.get("y")) + offset);
        if !x.is_finite() || !y.is_finite() {
            return Err("복사할 위치가 올바르지 않습니다.".to_string());
        }
        q.insert("x".to_string(), json!(x));
        q.insert("y".to_string(), json!(y));
        let moved: Vec<(String, Value)> = attachments(&Value::Object(q.clone()))
            .into_iter()
            .filter_map(|(key, hole)| {
                let (was, now) = (js_display(Some(&hole)), remap(&js_display(Some(&hole))));
                (now != was).then(|| (key, json!(now)))
            })
            .collect();
        assign_attachments(&mut q, moved);
        pasted.push(Value::Object(q));
    }
    let after: Vec<Value> = parts.iter().chain(&pasted).cloned().collect();
    let circuit = Ends::new(&after, &surfaces, board);
    let mut endpoints: HashSet<String> = circuit.all().into_iter().map(|e| e.id).collect();
    for p in &after {
        for k in terminal_keys(p) {
            endpoints.insert(format!("part:{}:{k}", id_of(p)));
        }
    }
    let candidates: Vec<Value> = clip_wires
        .iter()
        .zip(wire_ids)
        .filter_map(|(w, id)| {
            let mut q = w.as_object().cloned().unwrap_or_default();
            let (from, to) = (remap(&js_display(w.get("from"))), remap(&js_display(w.get("to"))));
            q.insert("id".to_string(), id.clone());
            q.insert("from".to_string(), json!(from));
            q.insert("to".to_string(), json!(to));
            if let Some(points) = w.get("points").filter(|p| truthy(p)).and_then(Value::as_array) {
                let shifted: Vec<Value> = points
                    .iter()
                    .map(|p| json!({"x": crate::raconfig::out(to_num(p.get("x")) + offset), "y": crate::raconfig::out(to_num(p.get("y")) + offset)}))
                    .collect();
                q.insert("points".to_string(), Value::Array(shifted));
            }
            (endpoints.contains(&from) && endpoints.contains(&to)).then_some(Value::Object(q))
        })
        .collect();
    // One wire end or part lead per pin/hole: a pasted wire whose end is already taken (e.g. the original board pin)
    // is left out. A copied wire on a mounted lead moves to a free hole of that lead's row.
    let mut used: HashSet<String> = wires
        .iter()
        .flat_map(|w| [js_display(w.get("from")), js_display(w.get("to"))])
        .collect();
    let leads = occupied(&after);
    let mut kept = Vec::new();
    for mut w in candidates.iter().cloned() {
        let (was_from, was_to) = (js_display(w.get("from")), js_display(w.get("to")));
        if [&was_from, &was_to]
            .iter()
            .any(|id| used.contains(*id) || leads.contains(*id))
        {
            continue;
        }
        let Some(from) = free_equivalent(&circuit, &wires, &was_from, &used, Some(&was_to)) else {
            continue;
        };
        let mut with_from = used.clone();
        with_from.insert(from.clone());
        let Some(to) = free_equivalent(&circuit, &wires, &was_to, &with_from, Some(&from)) else {
            continue;
        };
        if from != was_from || to != was_to {
            if let Some(q) = w.as_object_mut() {
                q.insert("from".to_string(), json!(from));
                q.insert("to".to_string(), json!(to));
                q.shift_remove("points");
            }
        }
        used.insert(from);
        used.insert(to);
        kept.push(w);
    }
    let skipped = candidates.len() - kept.len();
    Ok(json!({"components": pasted, "wires": kept, "skipped": skipped}))
}

/// One of this module's functions by name, with its arguments in order (`src/rust-core.js` `rustExact`).
pub fn call(name: &str, given: &[Value]) -> Option<Result<Value, String>> {
    if !matches!(
        name,
        "box_selection" | "insert_wire_point" | "paste_selection"
    ) {
        return None;
    }
    let cleaned: Vec<Value> = given.iter().map(without_undefined).collect();
    let null = Value::Null;
    let v = |i: usize| there(cleaned.get(i)).unwrap_or(&null);
    let items = |i: usize| v(i).as_array().map_or(&[][..], Vec::as_slice);
    let board = |i: usize| v(i).as_str().unwrap_or("").to_string();
    Some(match name {
        // [components, surfaces, board, wires, rect]
        "box_selection" => Ok(box_selection(items(0), v(1), &board(2), items(3), v(4))),
        // [components, surfaces, board, wire, x, y]
        "insert_wire_point" => insert_wire_point(
            &Ends::new(items(0), v(1), &board(2)),
            v(3),
            to_num(cleaned.get(4)),
            to_num(cleaned.get(5)),
        ),
        // [project, clip, part ids, wire ids, offset, board]
        "paste_selection" => paste_selection(
            v(0),
            v(1),
            items(2),
            items(3),
            to_num(cleaned.get(4)),
            &board(5),
        ),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn project() -> Value {
        json!({
            "components": [
                {"id": "d1", "type": "led", "name": "LED", "x": 739.0, "y": 128.0, "rotation": 0, "attachA": "bb:a:1", "attachB": "bb:a:3"},
                {"id": "r1", "type": "resistor", "name": "R", "x": 900.0, "y": 600.0, "rotation": 0}
            ],
            "wires": [{"id": "w1", "from": "board:CN7:1", "to": "bb:b:1"}, {"id": "w2", "from": "part:r1:a", "to": "part:r1:b", "points": [{"x": 880, "y": 640}]}]
        })
    }

    #[test]
    fn a_box_takes_parts_and_whole_wires() {
        let p = project();
        let parts = p["components"].as_array().unwrap();
        let wires = p["wires"].as_array().unwrap();
        let rect = json!({"minX": 1000, "minY": 700, "maxX": 850, "maxY": 550});
        assert_eq!(
            box_selection(parts, &Value::Null, "", wires, &rect),
            json!({"parts": ["r1"], "wires": ["w2"]})
        );
        let open = json!({"minX": 0, "minY": 0, "maxX": 850});
        assert_eq!(
            box_selection(parts, &Value::Null, "", wires, &open),
            json!({"parts": [], "wires": []})
        );
    }

    #[test]
    fn a_new_bend_goes_on_the_nearest_stretch() {
        let p = project();
        let parts = p["components"].as_array().unwrap();
        let ends = Ends::new(parts, &Value::Null, "");
        let own = insert_wire_point(&ends, &p["wires"][1], 880.0, 660.0).unwrap();
        assert_eq!(own["bends"], Value::Null);
        assert!(own["index"] == 1 || own["index"] == 2);
        let plain = insert_wire_point(&ends, &p["wires"][0], 0.0, 0.0).unwrap();
        assert_eq!(plain["bends"].as_array().unwrap().len(), 2);
        let nowhere = json!({"from": "x", "to": "y"});
        assert_eq!(
            insert_wire_point(&ends, &nowhere, 0.0, 0.0).unwrap(),
            json!({"missing": true})
        );
    }

    #[test]
    fn pasted_parts_get_new_ids_names_and_places() {
        let p = project();
        let clip =
            json!({"components": [p["components"][1].clone()], "wires": [p["wires"][1].clone()]});
        let pasted =
            paste_selection(&p, &clip, &[json!("pNEW")], &[json!("wNEW")], 28.0, "").unwrap();
        let part = &pasted["components"][0];
        assert_eq!(
            (
                part["id"].as_str(),
                part["name"].as_str(),
                part["x"].as_f64()
            ),
            (Some("pNEW"), Some("R 복사"), Some(928.0))
        );
        let wire = &pasted["wires"][0];
        assert_eq!(
            (
                wire["id"].as_str(),
                wire["from"].as_str(),
                wire["to"].as_str()
            ),
            (Some("wNEW"), Some("part:pNEW:a"), Some("part:pNEW:b"))
        );
        assert_eq!(wire["points"], json!([{"x": 908, "y": 668}]));
        assert_eq!(pasted["skipped"], 0);
        let many = json!({"components": vec![p["components"][1].clone(); 99], "wires": []});
        assert!(paste_selection(&p, &many, &[], &[], 28.0, "").is_err());
    }
}
