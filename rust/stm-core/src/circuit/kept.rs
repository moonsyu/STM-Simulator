//! The nets kept between solves, and the calls of the JavaScript side.

use super::*;

/// A circuit whose nets are kept: what a solve needs of it that does not change while the nets stand.
pub(super) struct Kept {
    pub(super) handle: u64,
    pub(super) nets: Nets,
    pub(super) board: Value,
    /// Each part's id, kind and what else its kind of part is told by (the settings come with each solve).
    pub(super) parts: Vec<Value>,
    pub(super) nrst: bool,
    /// What the last solves were asked for, each at the place the JavaScript side gave it (engine.js `stateOf`).
    pub(super) states: Vec<Option<State>>,
}
/// The parts with their settings, the pins and the pressed buttons of a solve.
pub(super) struct State {
    project: Value,
    gpio: Value,
    pressed: Value,
}
thread_local! {
    /// The circuits being solved, by handle (the newest 24 are kept).
    static KEPT: RefCell<(u64, Vec<Kept>)> = const { RefCell::new((0, Vec::new())) };
}
impl Kept {
    fn state(&self, sent: &[Value]) -> State {
        let object = |i: usize| {
            there(sent.get(i))
                .filter(|x| !x.is_null())
                .cloned()
                .unwrap_or(json!({}))
        };
        let live = sent.first().and_then(Value::as_array);
        let live = live.map_or(&[][..], Vec::as_slice);
        let parts: Vec<Value> = self
            .parts
            .iter()
            .enumerate()
            .map(|(i, fixed)| {
                let mut p = fixed.as_object().cloned().unwrap_or_default();
                for (key, value) in live.get(i).and_then(Value::as_object).into_iter().flatten() {
                    p.insert(key.clone(), value.clone());
                }
                Value::Object(p)
            })
            .collect();
        State {
            project: json!({"boardId": self.board, "components": parts}),
            gpio: object(1),
            pressed: object(2),
        }
    }
}
const GONE: &str = "circuit nets: gone";
fn keep(nets: Nets, project: &Value) -> R<u64> {
    let parts = components(project)?
        .iter()
        .map(|p| {
            let mut fixed = Map::new();
            for key in ["id", "type", "model", "catalogVariant"] {
                if let Some(v) = get(p, key) {
                    fixed.insert(key.into(), v.clone());
                }
            }
            Value::Object(fixed)
        })
        .collect();
    let nrst = nrst_wired(project)?;
    let board = get(project, "boardId").cloned().unwrap_or(Value::Null);
    Ok(KEPT.with(|kept| {
        let mut kept = kept.borrow_mut();
        kept.0 += 1;
        let handle = kept.0;
        if kept.1.len() >= 24 {
            kept.1.remove(0);
        }
        kept.1.push(Kept {
            handle,
            nets,
            board,
            parts,
            nrst,
            states: Vec::new(),
        });
        handle
    }))
}
/// Whether a value holds a number JSON cannot carry or an `undefined` (they travel as markers).
fn marked(v: &Value) -> bool {
    match v {
        Value::Object(o) => o.contains_key(NF) || o.values().any(marked),
        Value::Array(items) => items.iter().any(marked),
        _ => false,
    }
}
/// A read's `on` that is `undefined` (a part that is neither an LED nor a buzzer) goes as null: it is never null
/// otherwise, and the JavaScript side puts `undefined` back.
fn plain_on(read: &mut Value) {
    if read.get("on").is_some_and(|on| there(Some(on)).is_none()) {
        read["on"] = Value::Null;
    }
    if let Some(channels) = read.get_mut("channels").and_then(Value::as_object_mut) {
        for channel in channels.values_mut() {
            if channel
                .get("on")
                .is_some_and(|on| there(Some(on)).is_none())
            {
                channel["on"] = Value::Null;
            }
        }
    }
}
/// The answer of a solve for the JavaScript side: the reads, and the voltage of every grounded root as
/// `[index of the root's id, volts, …]` (null for a voltage that is not a number).
pub(super) fn answer(s: Solved, nets: &Nets, seen: usize) -> Value {
    let mut parts = s.parts;
    for read in parts.values_mut() {
        plain_on(read);
    }
    let mut out_map = Map::new();
    out_map.insert("fault".into(), json!(s.fault));
    out_map.insert("warnings".into(), json!(s.warnings));
    out_map.insert("parts".into(), Value::Object(parts));
    out_map.insert("current".into(), out(s.current));
    if !s.shorted {
        out_map.insert("diagnostics".into(), Value::Array(s.diagnostics));
        out_map.insert("capacitors".into(), Value::Object(s.capacitors));
        out_map.insert("hasLed".into(), json!(s.has_led));
    }
    if out_map.values().any(marked) {
        out_map.insert("inexact".into(), json!(true));
    }
    let mut volts = Vec::with_capacity(s.volts.len() * 2);
    for (root, v) in &s.volts {
        volts.push(json!(root));
        volts.push(if v.is_finite() {
            json!(v)
        } else {
            json!(js_number(*v))
        });
    }
    out_map.insert("volts".into(), Value::Array(volts));
    // Ids the solve met for the first time: the JavaScript side's nets learn them in the same order.
    if nets.ids.len() > seen {
        out_map.insert("met".into(), json!(nets.ids[seen..]));
    }
    Value::Object(out_map)
}

/// One of this module's functions by name, with its arguments in order (`src/rust-core.js` `rustFn`).
pub fn call(name: &str, args: &[Value]) -> Option<Result<Value, String>> {
    let null = Value::Null;
    let none = json!({});
    let v = |i: usize| there(args.get(i)).unwrap_or(&null);
    let object = |i: usize| there(args.get(i)).filter(|x| !x.is_null()).unwrap_or(&none);
    Some(match name {
        // [project] → {ids, parent}
        "wiring_topology" => wiring_topology(v(0)).map(|nets| nets.listed()),
        // [model project, pressed] → {ids, parent}
        "circuit_topology" => topology(v(0), object(1)).map(|nets| nets.listed()),
        // [model project, pressed] → {handle, ids, parent}: the nets, kept for the solves that follow
        "circuit_nets" => topology(v(0), object(1)).and_then(|nets| {
            let mut listed = nets.listed();
            listed["handle"] = json!(keep(nets, v(0))?);
            Ok(listed)
        }),
        // [handle, place, state, transient, active board id] → the solution. The state is [the settings of each part,
        // gpio, pressed], or null for the one that came to this place before.
        "circuit_solve" => {
            let handle = v(0).as_u64().unwrap_or(0);
            let taken = KEPT.with(|kept| {
                let mut kept = kept.borrow_mut();
                kept.1
                    .iter()
                    .position(|k| k.handle == handle)
                    .map(|at| kept.1.remove(at))
            });
            let Some(mut kept) = taken else {
                return Some(Err(GONE.into()));
            };
            let seen = kept.nets.ids.len();
            let place = v(1).as_u64().unwrap_or(0) as usize;
            if let Some(state) = v(2).as_array() {
                if kept.states.len() <= place {
                    kept.states.resize_with(place + 1, || None);
                }
                kept.states[place] = Some(kept.state(state));
            }
            let result = match kept.states.get(place) {
                Some(Some(state)) => {
                    let run = Run {
                        project: &state.project,
                        active: board_pins(there(args.get(4))),
                        nrst: kept.nrst,
                    };
                    let (gpio, pressed) = (&state.gpio, &state.pressed);
                    solve_circuit(&run, &mut kept.nets, gpio, pressed, object(3))
                        .map(|s| answer(s, &kept.nets, seen))
                }
                _ => Err(GONE.into()),
            };
            KEPT.with(|all| all.borrow_mut().1.push(kept));
            result
        }
        // [catalog part] → [[a, b]]
        "catalog_ties" => Ok(catalog_ties(v(0))
            .into_iter()
            .map(|(a, b)| json!([a, b]))
            .collect()),
        _ => return None,
    })
}
