//! Device Docs: the example of a device, applying it to the project (its parts, wires, pins, peripherals and code) and
//! taking it out again, and what the Docs panel shows. The regions themselves are written by `docs_regions.rs`. Feature 62
//! stage 8.

pub mod apply;
pub mod circuit;
pub mod legacy;
pub mod recipe;
pub mod snippets;

use crate::raconfig::{there, without_undefined};
use serde_json::{json, Value};

/// The MCU family of a project's board; the default board's when it names none.
pub(crate) fn family_of(project: &Value) -> &'static str {
    let board = crate::project::board(project.get("boardId").filter(|id| !id.is_null()));
    match board.map(|b| &b["mcuFamily"]) {
        Some(family) => family.as_str().unwrap_or(""),
        None => crate::mcu::DEFAULT_FAMILY,
    }
}
fn is_f1(project: &Value) -> bool {
    family_of(project) == crate::examples::port::F1
}

/// One of this module's functions by name, with its arguments in order.
pub fn call(name: &str, args: &[Value]) -> Option<Result<Value, String>> {
    if !matches!(
        name,
        "device_docs_tables"
            | "device_recipe"
            | "device_nets"
            | "device_docs"
            | "device_apply"
            | "device_remove"
            | "device_preview"
            | "device_statements"
            | "device_register_cards"
            | "device_register_text"
            | "device_old_code"
    ) {
        return None;
    }
    let null = Value::Null;
    let args: Vec<Value> = args.iter().map(without_undefined).collect();
    let v = |i: usize| args.get(i).unwrap_or(&null);
    let s = |i: usize| v(i).as_str().unwrap_or("");
    let given = |i: usize| there(args.get(i)).filter(|v| !v.is_null());
    let boards = |i: usize| crate::examples::Boards {
        active: s(i),
        wiring: s(i + 1),
    };
    let context = |i: usize| apply::Context::new(s(i), s(i + 1));
    Some(match name {
        "device_docs_tables" => Ok(recipe::tables()),
        // [type, for the F103, active board, wiring board]
        "device_recipe" => recipe::recipe_for(s(0), *v(1) == json!(true), &boards(2)),
        "device_docs" => recipe::device_docs(s(0), *v(1) == json!(true), &boards(2)),
        // [example, active board]
        "device_nets" => recipe::expected_nets(v(0), &recipe::Pins::new(s(1))).map(|n| json!(n)),
        // [project, target, {api, mode}, active board, wiring board]
        "device_apply" => apply::apply(v(0), v(1), v(2), &context(3)),
        // [project, target, with the circuit, active board, wiring board]
        "device_remove" => apply::remove(v(0), v(1), crate::raconfig::truthy(v(2)), &context(3)),
        // [Pinout settings, type, HAL function, applied example, I2C address, active board, wiring board]
        "device_preview" => {
            apply::preview(v(0), s(1), s(2), given(3), given(4), &context(5)).map(Value::String)
        }
        // [example, HAL function, prefix] → {globals, init, step, preview}
        "device_statements" => snippets::example_statements(v(0), s(1), s(2)).map(
            |t| json!({"globals": t.globals, "init": t.init, "step": t.step, "preview": t.preview}),
        ),
        // [Pinout settings, type, example]
        "device_register_cards" => Ok(Value::Array(snippets::register_cards(v(0), s(1), v(2)))),
        "device_register_text" => snippets::shown_registers(s(0)).map(Value::String),
        // [what to do, text] with the code of versions before per-device markers
        "device_old_code" => match s(0) {
            "strip" => legacy::strip(s(1)).map(Value::String),
            "checksum" => legacy::managed_checksum(s(1)).map(Value::String),
            "hooks" => legacy::remove_hooks(s(1)).map(Value::String),
            _ => Err("장치 Docs 옛 코드 요청을 확인하세요.".into()),
        },
        _ => return None,
    })
}
