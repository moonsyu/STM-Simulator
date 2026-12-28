//! The example projects: the recipes they are made from, the real parts in their circuits, the port to the STM32F103RB, and
//! what an example goes through before it opens (one statement per line, a file pair per peripheral, the UART console,
//! the layout on the breadboards). Feature 62 stage 8.

pub mod physical;
pub mod port;
pub mod prepare;
pub mod recipe;

use crate::js_re;
use crate::jsval::without_undefined;
use crate::layout::{arrange::arrange, circuit_of};
use serde_json::{json, Value};

type R<T> = Result<T, String>;

pub(crate) fn text<'a>(v: &'a Value, key: &str) -> &'a str {
    v[key].as_str().unwrap_or("")
}
pub(crate) fn num(v: &Value, key: &str) -> f64 {
    v[key].as_f64().unwrap_or(f64::NAN)
}
/// The header pin a signal or a label is on (`boardPin` of pins.js), on the board being edited.
pub(crate) fn board_pin(board: &str, name: &str) -> Option<String> {
    crate::layout::arrange::board_pin(board, name)
}
/// The signal of a header pin of the board being edited.
pub(crate) fn header_signal(board: &str, id: &str) -> Option<String> {
    let pins = crate::ends::board_pins(board);
    let pin = pins.iter().find(|p| p["id"] == id)?;
    pin["signal"].as_str().map(str::to_string)
}

/// An example for a board, built from the real parts: written for the NUCLEO-F446RE and ported to the STM32F103RB for a
/// NUCLEO-F103RB. `keep`: the type of the device a saved circuit already holds.
pub(crate) fn example_for(kind: &str, f1: bool, keep: Option<&str>, board: &Boards) -> R<Value> {
    let mut p = recipe::example(kind, board.wiring)?;
    physical::physical_example(&mut p, keep, board.active);
    if f1 {
        port::port_example(&p, board.active)
    } else {
        Ok(p)
    }
}
/// The board being edited, and the one whose header pins an example is wired to: an RA board has none of them, so the
/// default NUCLEO takes its place there.
pub struct Boards<'a> {
    pub active: &'a str,
    pub wiring: &'a str,
}
js_re!(FIRST_COMMENT, r"(?m)^// (.+)$");
js_re!(PIN, r"\bP[A-H]\d+\b");
/// One-line guide of an example on a board: the code's first comment when it is a wiring line (not just the device name
/// or a calculation note), else the guide table; with signals the F103 port moved (TIM2_CH1 PA5 → PA0) shown at their
/// new pins.
fn guide_for(kind: &str, f1: bool, board: &Boards) -> R<String> {
    let name = recipe::name_of(kind);
    let name = name.strip_prefix("HAL · ").unwrap_or(name);
    let p = example_for(kind, f1, None, board)?;
    let comment = FIRST_COMMENT
        .captures(text(&p, "code"))
        .and_then(|m| m.get(1))
        .map(|m| m.as_str());
    let own = recipe::guide_of(kind);
    let guide = comment
        .filter(|c| *c != name && (c.contains('→') || own.is_none_or(str::is_empty)))
        .or(own)
        .unwrap_or("");
    if !f1 {
        return Ok(guide.to_string());
    }
    let ported = port::port_mcu(&recipe::example(kind, board.wiring)?["mcu"])?;
    let moved = PIN.replace_all(guide, |m: &regex_lite::Captures| {
        ported.moved_to(&m[0]).unwrap_or(&m[0]).to_string()
    });
    Ok(moved.into_owned())
}
/// An example as it opens in a project: laid out on the breadboards.
fn opened(kind: &str, f1: bool, console: bool, board: &Boards) -> R<Value> {
    let mut p = example_for(kind, f1, None, board)?;
    prepare::tidy(&mut p);
    if let Some(divided) = prepare::divided(&p) {
        p = divided;
    }
    if let Some(printing) = console.then(|| prepare::with_console(&p)).flatten() {
        p = printing;
    }
    let (done, _) = arrange(circuit_of(&p, &json!(board.active)), &Value::Null)?;
    p["components"] = Value::Array(done.components);
    p["wires"] = Value::Array(done.wires);
    if !done.surfaces.is_null() {
        p["surfaces"] = done.surfaces;
    }
    Ok(p)
}
js_re!(C_SOURCE, r"(?i)\.(c|h|cpp)$");
/// The leading indentation of a program's C, as the HAL examples have it.
fn indent(p: &mut Value) {
    let done = |v: &mut Value| {
        if let Some(code) = v.as_str() {
            *v = json!(crate::cformat::reindent_c(code, 4.0));
        }
    };
    if let Some(code) = p.get_mut("code") {
        done(code);
    }
    for f in prepare::files_mut(p) {
        if C_SOURCE.is_match(text(f, "name")) {
            done(&mut f["text"]);
        }
    }
}
fn prepared(p: Value) -> Value {
    let p = prepare::divided(&p).unwrap_or(p);
    prepare::with_console(&p).unwrap_or(p)
}
/// A board-to-board example as a new project. The STM32 programs print on USART2 (the ST-LINK virtual COM port) where it
/// is free, as the HAL examples do; the main board's program and the boards' programs open divided into files.
fn opened_boards(id: &str, board: &str) -> R<Value> {
    let mut p = crate::project::validate_project(&recipe::board_example(id, board)?)?;
    indent(&mut p);
    if p["surfaces"]["board"]["hidden"] != true {
        p = prepared(p);
    } else if let Some(divided) = prepare::divided(&p) {
        p = divided;
    }
    for part in p["components"].as_array_mut().into_iter().flatten() {
        if part["type"] != "devboard" {
            continue;
        }
        indent(part);
        if part["firmware"]["mode"] == "hal" && part.get("mcu").is_some_and(crate::jsval::truthy) {
            let own = prepared(
                json!({"firmware": part["firmware"], "mcu": part["mcu"], "code": part["code"]}),
            );
            for key in ["mcu", "code", "firmware"] {
                part[key] = own[key].clone();
            }
        }
    }
    crate::project::validate_project(&p)
}

/// What the example list says of each example, by id: whether it runs as an ARM program (`native`) and whether the
/// STM32F103RB can run it (`f1`).
fn example_list(board: &str) -> R<Value> {
    let table = recipe::table();
    let ids = table["names"].as_object().into_iter().flatten();
    let row = |(id, _): (&String, &Value)| {
        let p = recipe::example(id, board)?;
        let native = p["ide"]["native"]["target"] == "arm";
        Ok(json!({"id": id, "native": native, "f1": port::unavailable(&p).is_empty()}))
    };
    ids.map(row).collect()
}

/// One of this module's functions by name, with its arguments in order.
pub fn call(name: &str, args: &[Value]) -> Option<Result<Value, String>> {
    let null = Value::Null;
    let args: Vec<Value> = match name {
        "example_table"
        | "example_list"
        | "board_examples"
        | "ra_examples"
        | "hal_example"
        | "hal_example_for"
        | "hal_guide_for"
        | "opened_example"
        | "opened_board_example"
        | "catalog_example"
        | "physical_example"
        | "port_example"
        | "port_unavailable"
        | "tidy_example"
        | "divided_example"
        | "console_example" => args.iter().map(without_undefined).collect(),
        _ => return None,
    };
    let v = |i: usize| args.get(i).unwrap_or(&null);
    let s = |i: usize| v(i).as_str().unwrap_or("");
    let on = |i: usize| *v(i) == json!(true);
    let boards = |i: usize| Boards {
        active: s(i),
        wiring: s(i + 1),
    };
    Some(match name {
        "example_table" => Ok(recipe::table()),
        // [the board its wires go to]
        "example_list" => example_list(s(0)),
        "board_examples" => Ok(recipe::board_examples()),
        "ra_examples" => recipe::ra_examples(),
        // [id, the board its wires go to]
        "hal_example" => recipe::example(s(0), s(1)),
        "catalog_example" => recipe::catalog_example(s(0), s(1)),
        // [id, for the F103, kept type, active board, wiring board]
        "hal_example_for" => example_for(s(0), on(1), v(2).as_str(), &boards(3)),
        "hal_guide_for" => guide_for(s(0), on(1), &boards(2)).map(Value::String),
        // [id, for the F103, with the console, active board, wiring board]
        "opened_example" => opened(s(0), on(1), on(2), &boards(3)),
        "opened_board_example" => opened_boards(s(0), s(1)),
        // [project, kept type, active board]
        "physical_example" => {
            let mut p = v(0).clone();
            physical::physical_example(&mut p, v(1).as_str(), s(2));
            Ok(p)
        }
        "port_example" => port::port_example(v(0), s(1)),
        "port_unavailable" => Ok(json!(port::unavailable(v(0)))),
        "tidy_example" => {
            let mut p = v(0).clone();
            prepare::tidy(&mut p);
            Ok(p)
        }
        // null: the project stays as it is
        "divided_example" => Ok(prepare::divided(v(0)).unwrap_or(Value::Null)),
        "console_example" => Ok(prepare::with_console(v(0)).unwrap_or(Value::Null)),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const F4: Boards = Boards {
        active: "nucleo-f446re",
        wiring: "nucleo-f446re",
    };
    /// Every recipe finds the pieces of the generated code it edits, and its settings are valid.
    #[test]
    fn every_example_can_be_made() {
        let table = recipe::table();
        let names = table["names"].as_object().unwrap();
        assert_eq!(names.len(), 134);
        assert_eq!(table["menu"].as_object().unwrap().len(), 124);
        for (kind, name) in names {
            let p = recipe::example(kind, F4.wiring).unwrap_or_else(|e| panic!("{kind}: {e}"));
            assert_eq!(p["name"], *name, "{kind}");
            assert!(!text(&p, "code").contains("\n@"), "{kind}: shared code");
            for w in p["wires"].as_array().unwrap() {
                assert!(w["from"].is_string() && w["to"].is_string(), "{kind}: {w}");
            }
        }
        for e in recipe::board_examples().as_array().unwrap() {
            assert!(opened_boards(text(e, "id"), F4.wiring).is_ok());
        }
        assert_eq!(
            recipe::example("nothing", F4.wiring),
            Err("HAL 예제를 확인하세요.".into())
        );
    }
    /// The F103 port moves the PWM pin, scales the timer and says what the part cannot do.
    #[test]
    fn ports_to_the_f103() {
        let p = example_for("servo", true, None, &F4).unwrap();
        assert_eq!(p["boardId"], "nucleo-f103rb");
        assert_eq!(p["mcu"]["family"], port::F1);
        assert_eq!(p["mcu"]["pins"]["PA0"]["function"], "TIM2_CH1");
        let camera = example_for("camera_tft", true, None, &F4);
        assert!(camera.unwrap_err().contains("DCMI"));
    }
    /// The guide names the pins of the board; an opened example prints on USART2 and is divided into files.
    #[test]
    fn opens_for_a_board() {
        assert!(guide_for("servo", true, &F4).unwrap().contains("PA0"));
        assert!(guide_for("servo", false, &F4).unwrap().contains("PA5"));
        let p = opened("blink", false, true, &F4).unwrap();
        assert_eq!(p["mcu"]["coupleFiles"], true);
        assert_eq!(p["mcu"]["pins"]["PA2"]["function"], "USART2_TX");
        assert!(text(&p, "code").contains("MX_USART2_UART_Init();"));
        let plain = opened("blink", false, false, &F4).unwrap();
        assert!(plain["mcu"]["peripherals"].get("USART2").is_none());
    }
}
