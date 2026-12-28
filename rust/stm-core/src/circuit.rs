//! The nets of a circuit and its DC solution: which pins, holes and part terminals are one net, and the voltage of
//! each net and the current through each part for the pins a program drives.
//!
//! Moved here from `src/engine.js`, `src/circuit-topology.js`, `src/catalog-topology.js`,
//! `src/catalog-electrical.js` and the functions of `src/l298n.js` (feature 62). The nets of a circuit change only
//! when the circuit does, and a run solves the same circuit many times a step, so the nets stay here between solves
//! (`nets` answers a handle); a solve then sends only what changes while a program runs — the pins, the pressed
//! buttons, the settings of the parts.

use crate::devdefs::{ldr_resistance, ntc_resistance};
use crate::jsval::{js_number, num, out, show, there, to_num, truthy, NF};
use serde_json::{json, Map, Value};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

mod branches;
mod kept;
mod l298n;
mod nets;
mod solve;
use branches::*;
pub use kept::*;
use l298n::*;
pub use nets::*;
use solve::*;

type R<T> = Result<T, String>;
const BROKEN: &str = "Cannot read properties of undefined";

fn get<'a>(v: &'a Value, key: &str) -> Option<&'a Value> {
    there(v.get(key))
}
/// `v[key]` where it is there and not null (`??`).
fn set<'a>(v: &'a Value, key: &str) -> Option<&'a Value> {
    get(v, key).filter(|x| !x.is_null())
}
fn text<'a>(v: &'a Value, key: &str) -> &'a str {
    v.get(key).and_then(Value::as_str).unwrap_or("")
}
fn n(v: &Value, key: &str) -> f64 {
    to_num(get(v, key))
}
fn on(v: &Value, key: &str) -> bool {
    get(v, key).is_some_and(truthy)
}
fn undefined() -> Value {
    json!({NF: "undefined"})
}
/// `Math.max` of two numbers: NaN when either is.
fn most(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else {
        a.max(b)
    }
}
/// `v.toFixed(1)` of a number that is not negative.
fn fixed1(v: f64) -> String {
    if !v.is_finite() {
        return js_number(v);
    }
    // A double is exactly half-way between two tenths only when it is an odd number of twentieths.
    let twentieths = v * 20.0;
    if twentieths.fract() == 0.0 && twentieths % 2.0 == 1.0 && v * 10.0 == (v * 10.0).floor() + 0.5
    {
        format!("{:.1}", ((v * 10.0).floor() + 1.0) / 10.0)
    } else {
        format!("{v:.1}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn circuit() -> Value {
        json!({
            "boardId": "nucleo-f446re",
            "surfaces": {"board": {"hidden": false}, "breadboard": {"hidden": false}},
            "components": [
                {"id": "r1", "type": "resistor", "name": "R1", "value": 330},
                {"id": "led", "type": "led", "name": "LED", "color": "red"},
                {"id": "sw", "type": "button", "name": "SW"},
            ],
            "wires": [
                {"from": "board:CN10:11", "to": "part:r1:a"},
                {"from": "part:r1:b", "to": "part:led:a"},
                {"from": "part:led:b", "to": "board:CN7:8"},
            ],
        })
    }

    #[test]
    fn nets_follow_the_wires_and_the_pressed_button() {
        let project = circuit();
        let mut nets = topology(&project, &json!({})).unwrap();
        assert_eq!(nets.find("part:r1:b"), nets.find("part:led:a"));
        assert_eq!(nets.find("board:CN10:11"), nets.find("signal:PA5"));
        assert_ne!(nets.find("part:sw:a"), nets.find("part:sw:b"));
        let mut pressed = topology(&project, &json!({"sw": true})).unwrap();
        assert_eq!(pressed.find("part:sw:a"), pressed.find("part:sw:b"));
        assert_eq!(nets.find("bb:a:1"), nets.find("bb:e:1"));
    }

    #[test]
    fn a_driven_pin_lights_the_led() {
        let project = circuit();
        let mut nets = topology(&project, &json!({})).unwrap();
        let run = Run {
            project: &project,
            active: board_pins(None),
            nrst: false,
        };
        let gpio = json!({"PA5": {"mode": "OUTPUT", "value": 3.3}});
        let s = solve_circuit(&run, &mut nets, &gpio, &json!({}), &json!({"dt": 0.001})).unwrap();
        assert!(!s.fault);
        assert_eq!(s.parts["led"]["on"], true);
        let i = s.parts["led"]["current"].as_f64().unwrap();
        assert!(i > 0.003 && i < 0.005, "{i}");
        let off = solve_circuit(
            &run,
            &mut nets,
            &json!({}),
            &json!({}),
            &json!({"dt": 0.001}),
        )
        .unwrap();
        assert_eq!(off.parts["led"]["on"], false);
        assert_eq!(fixed1(2.25), "2.3");
        assert_eq!(fixed1(20.04), "20.0");
    }
}
