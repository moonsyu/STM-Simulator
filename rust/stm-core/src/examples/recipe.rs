//! The examples as recipes: the settings, the parts, the wires and what each one writes into the main.c generated from its
//! settings (`data/examples/*.json`), and the project they make (`src/hal-examples.js`, `basic-hal-examples.js`,
//! `device-examples.js`, `timer-examples.js`, `advanced-examples.js`, `catalog-protocol-examples.js`,
//! `wireless-examples.js` … before 1.63.81, feature 62 stage 8).

use super::{board_pin, physical, text, R};
use crate::catalog::{all, catalog_type, entry};
use crate::mcuconfig::{default_mcu, validate_mcu};
use crate::pfiles::generate_hal;
use serde_json::{json, Map, Value};
use std::sync::LazyLock;

const FAMILY: &str = "STM32F446RE";
const BROKEN: &str = "예제 자료를 읽을 수 없습니다.";

fn list(name: &str, text: &str) -> Vec<Value> {
    serde_json::from_str(text).unwrap_or_else(|e| panic!("{name}: {e}"))
}
macro_rules! recipes {
    ($name:ident, $file:literal) => {
        static $name: LazyLock<Vec<Value>> =
            LazyLock::new(|| list($file, include_str!(concat!("../data/examples/", $file))));
    };
}
recipes!(CORE, "core.json");
recipes!(BASIC, "basic.json");
recipes!(DEVICE, "device.json");
recipes!(TIMER, "timer.json");
recipes!(ADVANCED, "advanced.json");
recipes!(PROTOCOL, "protocol.json");
recipes!(BOARDS, "boards.json");
recipes!(RA, "ra.json");
/// C functions several examples use: a line `@name` of a recipe stands for them.
static SHARED: LazyLock<Value> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../data/examples/shared.json")).expect("shared.json")
});

fn lines(v: &Value) -> String {
    let mut out: Vec<&str> = Vec::new();
    for line in v.as_array().into_iter().flatten().filter_map(Value::as_str) {
        match line.strip_prefix('@').and_then(|name| SHARED.get(name)) {
            Some(shared) => out.extend(
                shared
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str),
            ),
            None => out.push(line),
        }
    }
    out.join("\n")
}
/// The settings of a recipe: only what differs from the family's defaults is written down.
fn mcu_of(recipe: &Value) -> R<Value> {
    if let Some(exact) = recipe.get("exact") {
        return Ok(exact.clone());
    }
    let mut mcu = default_mcu(recipe["family"].as_str().unwrap_or(FAMILY))?;
    for (key, value) in recipe.as_object().into_iter().flatten() {
        mcu[key] = value.clone();
    }
    validate_mcu(&mcu)
}
/// The code of a recipe: the generated main.c with its USER CODE sections filled, its edits (text put before, after or
/// in place of a piece that occurs once) and what follows it.
fn code_of(recipe: &Value, mcu: &Value) -> R<String> {
    let mut code = generate_hal(mcu, recipe["base"] == "minimal", false)?;
    for (name, body) in recipe["sections"].as_object().into_iter().flatten() {
        let (begin, end) = (
            format!("/* USER CODE BEGIN {name} */"),
            format!("/* USER CODE END {name} */"),
        );
        let from = code.find(&begin).ok_or(BROKEN)? + begin.len();
        let to = from + code[from..].find(&end).ok_or(BROKEN)?;
        let line = code[..to].rfind('\n').map_or(0, |i| i + 1);
        code = format!("{}\n{}\n{}", &code[..from], lines(body), &code[line..]);
    }
    for edit in recipe["edits"].as_array().into_iter().flatten() {
        let at = text(edit, "at");
        let from = code.find(at).ok_or(BROKEN)?;
        let (before, after) = (&code[..from], &code[from + at.len()..]);
        code = if let Some(new) = edit.get("before") {
            format!("{before}{}\n{at}{after}", lines(new))
        } else if let Some(new) = edit.get("after") {
            format!("{before}{at}\n{}{after}", lines(new))
        } else {
            format!("{before}{}{after}", lines(&edit["with"]))
        };
    }
    code.push_str(&lines(&recipe["tail"]));
    Ok(code)
}
/// An end of a wire: `@PA5` is the header pin of a signal, `=bb:a:8` an id as it is, else a part's terminal.
fn end_of(v: &Value, board: &str) -> Value {
    let end = v.as_str().unwrap_or("");
    if let Some(signal) = end.strip_prefix('@') {
        return board_pin(board, signal).map_or(Value::Null, Value::String);
    }
    json!(end
        .strip_prefix('=')
        .map_or_else(|| format!("part:{end}"), str::to_string))
}
fn wire_of(row: &Value, board: &str) -> Value {
    let color = match row[3].as_str() {
        Some("ground") => json!("#4e647b"),
        Some("power") => json!("#dd654c"),
        Some("signal") => json!("#23a68a"),
        _ => row[3].clone(),
    };
    let mut wire = json!({"id": row[0], "from": end_of(&row[1], board), "to": end_of(&row[2], board), "color": color});
    for (key, value) in row[4].as_object().into_iter().flatten() {
        wire[key] = value.clone();
    }
    wire
}
/// The project a recipe makes, wired to the header pins of `board`.
fn project_of(recipe: &Value, name: &str, board: &str) -> R<Value> {
    let mut p = crate::project::example_project()?;
    p["name"] = json!(name);
    p["mcu"] = mcu_of(&recipe["mcu"])?;
    p["code"] = json!(code_of(&recipe["code"], &p["mcu"])?);
    let mut parts = recipe["parts"].as_array().cloned().unwrap_or_default();
    for part in &mut parts {
        // Another board of the circuit runs a program of its own.
        let own = part.as_object_mut().and_then(|o| o.shift_remove("program"));
        if let Some(program) = own {
            if let Some(mcu) = program.get("mcu") {
                part["mcu"] = mcu_of(mcu)?;
                part["code"] = json!(code_of(&program["code"], &part["mcu"])?);
            }
        }
    }
    p["components"] = Value::Array(parts);
    let wires = recipe["wires"].as_array().into_iter().flatten();
    p["wires"] = wires.map(|row| wire_of(row, board)).collect();
    if let Some(simulation) = recipe.get("simulation") {
        p["simulation"] = simulation.clone();
    }
    for (key, value) in recipe["project"].as_object().into_iter().flatten() {
        p[key] = value.clone();
    }
    Ok(p)
}

fn catalog() -> impl Iterator<Item = &'static Value> {
    all()["DEVICE_CATALOG"].as_array().into_iter().flatten()
}
fn catalog_name(v: &Value) -> &str {
    all()["PART_DATASHEETS"][text(v, "id")]["name"]
        .as_str()
        .unwrap_or_else(|| text(v, "name"))
}
fn pins_of(v: &Value) -> Vec<&str> {
    let pins = v["pins"].as_array().into_iter().flatten();
    pins.filter_map(Value::as_str).collect()
}
/// `{menu, names, guides}`: the examples of the historical menu, and the names and guide lines of every example with
/// those that need the interpreter's DMA, NVIC, camera … models after them.
pub fn table() -> Value {
    let (mut names, mut guides) = (Map::new(), Map::new());
    for v in catalog() {
        let kind = catalog_type(text(v, "id"));
        let scope = all()["CATALOG_SCOPE"][text(v, "id")].as_str().unwrap_or("");
        let guide = format!(
            "{} · {} · {} {scope}",
            text(v, "interface"),
            pins_of(v).join(" / "),
            text(v, "appearance"),
        );
        names.insert(kind.clone(), json!(format!("HAL · {}", catalog_name(v))));
        guides.insert(kind, json!(guide));
    }
    let mut menu = Value::Null;
    for (i, group) in [&BASIC, &DEVICE, &TIMER, &CORE, &ADVANCED]
        .into_iter()
        .enumerate()
    {
        if i == 4 {
            menu = Value::Object(names.clone());
        }
        for e in group.iter() {
            names.insert(text(e, "id").into(), e["name"].clone());
            guides.insert(text(e, "id").into(), e["guide"].clone());
        }
    }
    json!({"menu": menu, "names": names, "guides": guides})
}
static TABLE: LazyLock<Value> = LazyLock::new(table);
pub fn name_of(kind: &str) -> &'static str {
    TABLE["names"][kind].as_str().unwrap_or("")
}
pub fn guide_of(kind: &str) -> Option<&'static str> {
    TABLE["guides"][kind].as_str()
}

/// The example whose circuit shows a part of this family.
fn family_example(family: &str) -> &str {
    match family {
        "uart" => "uart_external",
        "board" | "breadboard" | "led" => "blink",
        "resistor" => "adc",
        "capacitor" => "pwm",
        "dc_motor" | "dc_supply" => "l298n",
        "encoder" => "timer_encoder",
        own => own,
    }
}
/// The example of a catalog part: its own, or the one of its family with the part in the place of the basic one.
pub fn catalog_example(kind: &str, board: &str) -> R<Value> {
    let v = entry(kind)
        .or_else(|| catalog().find(|v| catalog_type(text(v, "id")) == kind))
        .ok_or("장치 모델을 찾을 수 없습니다.")?;
    let name = format!("HAL · {}", catalog_name(v));
    if let Some(own) = PROTOCOL.iter().find(|e| text(e, "id") == kind) {
        return project_of(own, &name, board);
    }
    let family = text(v, "family");
    let mut p = example(family_example(family), board)?;
    p["name"] = json!(name);
    if matches!(family, "board" | "breadboard") {
        return Ok(p);
    }
    let parts = p["components"].as_array();
    let i = parts
        .and_then(|parts| parts.iter().position(|c| c["type"] == family))
        .ok_or_else(|| format!("예제의 주 장치가 없습니다: {}", catalog_name(v)))?;
    physical::become_physical(&mut p, i, kind, board);
    p["components"][i]["name"] = json!(catalog_name(v));
    let pins: Vec<String> = pins_of(v)
        .iter()
        .enumerate()
        .map(|(i, pin)| format!("{}: {pin}", i + 1))
        .collect();
    let head = format!("// {}\n// {}\n", catalog_name(v), pins.join(", "));
    p["code"] = json!(head + text(&p, "code"));
    Ok(p)
}
/// An example by its id, written for the NUCLEO-F446RE.
pub fn example(kind: &str, board: &str) -> R<Value> {
    let mut groups = [&ADVANCED, &BASIC, &DEVICE, &TIMER, &CORE]
        .into_iter()
        .flat_map(|group| group.iter());
    if let Some(own) = groups.find(|e| text(e, "id") == kind) {
        return project_of(own, text(own, "name"), board);
    }
    if TABLE["names"].get(kind).is_none() {
        return Err("HAL 예제를 확인하세요.".into());
    }
    catalog_example(kind, board)
}

/// The board-to-board examples as the list shows them.
pub fn board_examples() -> Value {
    let shown = |e: &Value| {
        let mut row = Map::new();
        for key in ["id", "code", "kind", "boards", "title", "ref", "how"] {
            let value = if key == "code" { &e["number"] } else { &e[key] };
            if !value.is_null() {
                row.insert(key.into(), value.clone());
            }
        }
        Value::Object(row)
    };
    BOARDS.iter().map(shown).collect()
}
/// The project of a board-to-board example.
pub fn board_example(id: &str, board: &str) -> R<Value> {
    let own = BOARDS.iter().find(|e| text(e, "id") == id);
    let own = own.ok_or("강의 예제를 찾을 수 없습니다.")?;
    project_of(own, text(own, "name"), board)
}

/// The FSP examples of the FPB-RA6E1: hal_entry.c with the settings it needs, and the circuit of those that have one.
pub fn ra_examples() -> R<Value> {
    let default = crate::raconfig::default_mcu(None)?;
    let mut out = RA.clone();
    for e in &mut out {
        let mut mcu = default.clone();
        for (key, value) in e["mcu"].as_object().into_iter().flatten() {
            mcu[key] = value.clone();
        }
        e["mcu"] = mcu;
        e["code"] = json!(lines(&e["code"]));
    }
    Ok(Value::Array(out))
}
