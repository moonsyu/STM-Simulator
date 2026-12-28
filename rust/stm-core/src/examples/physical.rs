//! The real parts of an example: a basic part of the simplified models becomes the catalog part it stands for, with its
//! mounted holes and wires on the matching pins (`src/catalog-examples.js` before 1.63.81, feature 62 stage 8).

use super::{board_pin, text};
use crate::catalog::{all, catalog_map, entry};
use crate::js_re;
use crate::model::physical_type;
use crate::place::attachments;
use crate::raconfig::truthy;
use serde_json::{json, Value};

const GROUND: &str = "#4e647b";
const POWER: &str = "#dd654c";
const SIGNAL: &str = "#23a68a";

/// Physical pins a circuit ties to a fixed level although the simplified model has none (address, write protect,
/// backlight, unused grounds).
fn ties(id: &str) -> &'static [(u32, &'static str)] {
    match id {
        "sht31-breakout-7" => &[(5, "GND"), (6, "3V3")],
        "mpu6050-8" => &[(7, "GND")],
        "st7735-8" => &[(8, "3V3")],
        "i2c-eeprom-8" => &[(7, "GND")],
        "i2c-eeprom-5" => &[(5, "GND")],
        "spi-eeprom-8" => &[(3, "3V3"), (7, "3V3")],
        "l298n-bare-15" => &[(1, "GND"), (15, "GND")],
        "l298p-bare-20" => &[
            (2, "GND"),
            (10, "GND"),
            (11, "GND"),
            (19, "GND"),
            (20, "GND"),
        ],
        "button-module-3" => &[(2, "3V3")],
        _ => &[],
    }
}
fn pin(board: &str, name: &str) -> Value {
    board_pin(board, name).map_or(Value::Null, Value::String)
}
fn push(p: &mut Value, key: &str, item: Value) {
    if let Some(list) = p[key].as_array_mut() {
        list.push(item);
    }
}
fn wires(p: &mut Value) -> impl Iterator<Item = &mut Value> {
    p["wires"].as_array_mut().into_iter().flatten()
}
fn swap_code(p: &mut Value, from: &str, to: &str) {
    if let Some(code) = p["code"].as_str() {
        p["code"] = json!(code.replacen(from, to, 1));
    }
}
/// Moves the wires on the terminals of the part `old` to the terminals `to` gives for them.
fn move_wires(p: &mut Value, old: &str, to: &Value) {
    let prefix = format!("part:{old}:");
    for w in wires(p) {
        for end in ["from", "to"] {
            let key = w[end].as_str().and_then(|id| id.strip_prefix(&prefix));
            if let Some(key) = key.map(|k| k.split(':').next().unwrap_or("")) {
                let key = crate::mcu::js_display(to.get(key));
                w[end] = json!(format!("{prefix}{key}"));
            }
        }
    }
}
fn set_holes(part: &mut Value, holes: Vec<(String, Value)>) {
    if let Some(fields) = part.as_object_mut() {
        crate::cedit::assign_attachments(fields, holes);
    }
}
/// Wires the physical pin `n` of a part to a board signal.
pub fn tie(p: &mut Value, part: &str, n: u32, signal: &str, board: &str) {
    let plain = format!("catalogTie{n}");
    let taken = wires(p).any(|w| text(w, "id") == plain);
    let id = if taken {
        format!("catalogTie{part}{n}")
    } else {
        plain
    };
    let color = if signal == "GND" { GROUND } else { POWER };
    let to = pin(board, signal);
    push(
        p,
        "wires",
        json!({"id": id, "from": format!("part:{part}:p{n}"), "to": to, "color": color}),
    );
}
js_re!(LEVEL, r"GPIO_PIN_SET|GPIO_PIN_RESET");
/// Turns the basic part `i` of an example into the physical part `kind`: its mounted holes and wires move to the matching
/// physical pins and the extra pins are tied.
pub fn become_physical(p: &mut Value, i: usize, kind: &str, board: &str) {
    let map = catalog_map(kind);
    let v = entry(kind);
    let (model, family) = (
        v.map_or("", |v| text(v, "id")),
        v.map_or("", |v| text(v, "family")),
    );
    let part = &mut p["components"][i];
    let old = text(part, "id").to_string();
    let mounts = attachments(part);
    part["type"] = json!(kind);
    let defaults = all()["CATALOG_DEFS"][kind]["defaults"].as_object();
    for (key, value) in defaults.into_iter().flatten() {
        if part.get(key).is_none() {
            part[key] = value.clone();
        }
    }
    let mut mapped: Vec<(String, Value)> = Vec::new();
    let mut extra = Vec::new();
    for (key, hole) in mounts {
        let contact = crate::mcu::js_display(map.get(&key));
        match mapped.iter_mut().find(|(own, _)| *own == contact) {
            Some((_, own)) if truthy(own) && *own != hole => extra.push(
                json!({"id": format!("catalogMount{key}"), "from": format!("part:{old}:{contact}"), "to": hole, "color": SIGNAL}),
            ),
            Some((_, own)) => *own = hole,
            None => mapped.push((contact, hole)),
        }
    }
    set_holes(part, mapped);
    move_wires(p, &old, &map);
    for w in extra {
        push(p, "wires", w);
    }
    for (n, signal) in ties(model) {
        tie(p, &old, *n, signal, board);
    }
    let end = |key: &str| json!(format!("part:{old}:{key}"));
    if model == "spi-eeprom-8" {
        swap_code(p, "uint8_t tx[3]", "uint8_t enable[1]={6};\n  HAL_GPIO_WritePin(GPIOB,GPIO_PIN_6,GPIO_PIN_RESET); HAL_SPI_Transmit(&hspi1,enable,1,100); HAL_GPIO_WritePin(GPIOB,GPIO_PIN_6,GPIO_PIN_SET);\n  uint8_t tx[3]");
        swap_code(p, "HAL_GPIO_WritePin(GPIOB, GPIO_PIN_6, GPIO_PIN_SET);\n  HAL_GPIO_WritePin(GPIOB, GPIO_PIN_6, GPIO_PIN_RESET);", "HAL_GPIO_WritePin(GPIOB, GPIO_PIN_6, GPIO_PIN_SET);\n  HAL_Delay(5);\n  HAL_GPIO_WritePin(GPIOB, GPIO_PIN_6, GPIO_PIN_RESET);");
    }
    if model == "uart-cable-4" {
        let supply = pin(board, "5V");
        for w in wires(p).filter(|w| w["to"] == end("p1")) {
            w["from"] = supply.clone();
        }
    }
    if model.contains("common-anode") {
        let (low, high) = (pin(board, "GND"), pin(board, "3V3"));
        let common = end(if family == "rgb" { "p2" } else { "p3" });
        for w in wires(p) {
            if w["from"] == common && w["to"] == low {
                w["to"] = high.clone();
            } else if w["to"] == common && w["from"] == low {
                w["from"] = high.clone();
            }
            if family == "sevenseg" && w["to"] == end("p8") && w["from"] == low {
                w["from"] = high.clone();
            }
        }
        if let Some(code) = p["code"].as_str() {
            let turned = LEVEL.replace_all(code, |m: &regex_lite::Captures| {
                if &m[0] == "GPIO_PIN_SET" {
                    "GPIO_PIN_RESET"
                } else {
                    "GPIO_PIN_SET"
                }
            });
            p["code"] = json!(turned);
        }
    }
}
/// Splits a basic part standing for two physical parts: the DC motor with H-bridge becomes an L298N module (with the
/// 6–24 V motor supply it needs) driving a DC motor, the stepper with driver a ULN2003 board driving a 28BYJ-48.
fn split_physical(p: &mut Value, i: usize, board: &str) {
    let part = &p["components"][i];
    let old = text(part, "id").to_string();
    let stepper = part["type"] == "stepper";
    let pins = if stepper {
        json!({"p1": "p5", "p2": "p6", "p3": "p1", "p4": "p2", "p5": "p3", "p6": "p4"})
    } else {
        json!({"p1": "p3", "p2": "p2", "p3": "p4", "p4": "p5", "p5": "p6"})
    };
    move_wires(p, &old, &pins);
    let part = &mut p["components"][i];
    let (kind, name) = if stepper {
        ("ref_stepper_driver_11", "ULN2003")
    } else {
        ("ref_l298n_module_13", "L298N")
    };
    part["type"] = json!(kind);
    part["name"] = json!(name);
    set_holes(part, Vec::new());
    let place = |key: &str, by: f64| crate::raconfig::out(super::num(part, key) + by);
    let (x, y) = (part["x"].clone(), part["y"].clone());
    let (right, above) = (place("x", 160.0), place("y", -160.0));
    let motor = format!("{old}Motor");
    let wire = |id: &str, from: String, to: Value, color: &str| json!({"id": format!("{old}{id}"), "from": format!("part:{from}"), "to": to, "color": color});
    if stepper {
        push(
            p,
            "components",
            json!({"id": motor, "type": "ref_stepper_unipolar_5", "name": "28BYJ-48", "x": right, "y": y, "rotation": 0}),
        );
        for n in 0..5 {
            let to = json!(format!("part:{motor}:p{}", n + 1));
            let from = format!("{old}:p{}", n + 7);
            push(p, "wires", wire(&format!("Coil{n}"), from, to, SIGNAL));
        }
        return;
    }
    let supply = format!("{old}Supply");
    push(
        p,
        "components",
        json!({"id": motor, "type": "ref_dc_motor_2", "name": "DC 모터", "x": right, "y": y, "rotation": 0, "span": 70}),
    );
    push(
        p,
        "components",
        json!({"id": supply, "type": "ref_dc_supply_2", "name": "12 V 전원", "voltage": 12, "x": x, "y": above, "rotation": 0, "span": 98}),
    );
    for (id, from, to, color) in [
        (
            "Vm",
            format!("{supply}:p1"),
            json!(format!("part:{old}:p1")),
            POWER,
        ),
        (
            "SupplyGnd",
            format!("{supply}:p2"),
            pin(board, "GND"),
            GROUND,
        ),
        (
            "Out1",
            format!("{old}:p10"),
            json!(format!("part:{motor}:p1")),
            SIGNAL,
        ),
        (
            "Out2",
            format!("{old}:p11"),
            json!(format!("part:{motor}:p2")),
            SIGNAL,
        ),
    ] {
        push(p, "wires", wire(id, from, to, color));
    }
}
/// An example with every basic part replaced by the real part it stands for (but parts of type `keep`, the device a
/// saved circuit already holds).
pub fn physical_example(p: &mut Value, keep: Option<&str>, board: &str) {
    for i in 0..p["components"].as_array().map_or(0, Vec::len) {
        let own = text(&p["components"][i], "type").to_string();
        if Some(own.as_str()) == keep {
            continue;
        }
        match physical_type(&own).filter(|kind| !catalog_map(kind).is_null()) {
            Some(kind) => become_physical(p, i, &kind, board),
            None if own == "motor" || own == "stepper" => split_physical(p, i, board),
            None => {}
        }
    }
}
