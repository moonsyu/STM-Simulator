//! The simulator's model of a catalog part (feature 62 stage 7; from `src/catalog-model.js`): which model a real part is
//! run as, which of its contacts each model terminal is, where it is plugged in and which contacts are one inside.

use crate::catalog::{self, catalog_map};
use crate::cedit::assign_attachments;
use crate::parts::terminal_keys;
use crate::place::attachments;
use serde_json::{json, Map, Value};
use std::collections::HashMap;

/// The parts whose model is not their family's: the model's type and I2C address, and the contact of each terminal.
struct Custom {
    kind: &'static str,
    address: u32,
    pins: &'static [u32],
    /// The address of the EEPROM on the same board (0: none).
    eeprom: u32,
}
const FIRST: [u32; 11] = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11];
fn custom(id: &str) -> Option<Custom> {
    let (kind, address, pins): (_, _, &'static [u32]) = match id {
        "can-transceiver-6" => ("catalog_can", 0, &FIRST[..6]),
        "max98357a-9" => ("catalog_i2s", 0, &FIRST[..9]),
        "ov2640-camera" => ("catalog_i2c", 0x30, &[1, 2, 4, 3, 17, 18, 8]),
        "ds18b20-to92-3" => ("catalog_singlewire", 0, &[3, 1, 2]),
        "ds18b20-probe-3" | "dht11-module-3" | "dht22-module-3" => {
            ("catalog_singlewire", 0, &FIRST[..3])
        }
        "urm09-trig-3" => ("catalog_singlewire", 0, &[2, 1, 3]),
        "lcd-i2c-4" => ("catalog_i2c", 0x3e, &[1, 2, 4, 3]),
        "ads1115-10" => ("catalog_i2c", 0x48, &[1, 2, 4, 3, 7, 8, 9, 10, 5, 6]),
        "mcp4725-6" => ("catalog_i2c", 0x62, &[1, 2, 4, 3, 6, 5]),
        "ds3231-8" => ("catalog_i2c", 0x68, &[1, 2, 4, 3, 5, 6, 7, 8]),
        "ds3231-zs042-10" => ("catalog_i2c", 0x68, &[5, 6, 4, 3, 1, 2]),
        "urm09-i2c-4" => ("catalog_i2c", 0x11, &FIRST[..4]),
        "motor-driver-hat" => ("catalog_i2c", 0x40, &[2, 3, 4, 5, 6, 7, 8, 9, 10]),
        "oled-configurable-7" => ("catalog_spi", 0, &[1, 2, 5, 4, 3, 6, 7]),
        "oled-configurable-8" => ("catalog_spi", 0, &[3, 1, 8, 4, 5, 7, 6]),
        "sd-storage-board" => ("catalog_spi", 0, &[1, 8, 5, 7, 6, 2, 9]),
        "rgb-neopixel-4" | "rgb-neopixel-flora-4" => ("catalog_spi", 0, &[1, 2, 4, 4, 3]),
        "rgb-gravity-3" => ("catalog_spi", 0, &[1, 2, 3, 3, 3]),
        "ldr-module-3" | "ntc-module-3" => ("catalog_analog", 0, &[2, 3, 1]),
        "ldr-comparator-4" => ("catalog_analog", 0, &FIRST[..4]),
        "slide-dpdt-6" => ("catalog_switch", 0, &FIRST[..6]),
        "slide-dp3t-8" => ("catalog_switch", 0, &FIRST[..8]),
        "sevenseg-tm1637-4" => ("catalog_tm1637", 0, &FIRST[..4]),
        "sevenseg-4digit-12" => (
            "catalog_digits",
            0,
            &[13, 9, 4, 2, 1, 12, 5, 3, 14, 11, 10, 6, 7, 8],
        ),
        "stepper-bipolar-4" => ("catalog_stepper", 0, &FIRST[..4]),
        "stepper-unipolar-5" => ("catalog_stepper", 0, &FIRST[..5]),
        "stepper-driver-11" => ("catalog_uln", 0, &FIRST),
        "isolated-rs485" => ("uart", 0, &[4, 3, 2, 1]),
        "encoder-bare-5" => ("catalog_encoder", 0, &FIRST[..5]),
        // Model terminals: VCC, GND, TXD, RXD, EN / CH_PD, STATE / RST (air.rs).
        "hc05-bluetooth-6" => ("wireless", 0, &[2, 3, 4, 5, 1, 6]),
        "hc06-bluetooth-4" => ("wireless", 0, &FIRST[..4]),
        "esp01-wifi-8" => ("wireless", 0, &[5, 1, 8, 4, 7, 6, 3, 2]),
        _ => return None,
    };
    Some(Custom {
        kind,
        address,
        pins,
        eeprom: if id == "ds3231-zs042-10" { 0x57 } else { 0 },
    })
}

/// The model of one part: what its fields become, the new name of each of its contacts and the contacts that are one.
/// None for a part that is not of the catalog, or has no model.
fn model_of(p: &Value, renamed: &mut Map<String, Value>, ties: &mut Vec<Value>) -> Option<Value> {
    let kind = p["type"].as_str()?;
    let v = catalog::entry(kind)?;
    let variant = v["id"].as_str()?;
    let own = custom(variant);
    // The contact of each model terminal, in the model's order.
    let map: Vec<(String, String)> = match (catalog_map(kind), &own) {
        (Value::Object(map), _) => map
            .into_iter()
            .map(|(k, v)| (k, v.as_str().unwrap_or("").to_string()))
            .collect(),
        (_, Some(own)) => (1..)
            .zip(own.pins)
            .map(|(i, n)| (format!("p{i}"), format!("p{n}")))
            .collect(),
        _ => return None,
    };
    let id = p["id"].as_str().unwrap_or("");
    let end = |key: &str| format!("part:{id}:{key}");
    let mut terminal: HashMap<&str, &str> = HashMap::new();
    for (model, contact) in &map {
        match terminal.get(contact.as_str()) {
            Some(first) => ties.push(json!([end(model), end(first)])),
            None => {
                terminal.insert(contact, model);
            }
        }
    }
    for n in 1..=v["pins"].as_array().map_or(0, Vec::len) {
        let to = terminal
            .get(format!("p{n}").as_str())
            .map_or_else(|| format!("extra{n}"), |t| (*t).to_string());
        renamed.insert(end(&format!("p{n}")), json!(end(&to)));
    }
    let family = v["family"].as_str().unwrap_or("");
    let mut fields = Map::new();
    fields.insert(
        "type".into(),
        json!(own.as_ref().map_or(family, |c| c.kind)),
    );
    fields.insert("catalogVariant".into(), json!(variant));
    fields.insert(
        "commonAnode".into(),
        json!(variant.contains("common-anode")),
    );
    if let Some(own) = &own {
        fields.insert("address".into(), json!(own.address));
        let pins: Vec<String> = (1..=own.pins.len()).map(|i| format!("p{i}")).collect();
        fields.insert("electricalPins".into(), json!(pins));
        if own.eeprom != 0 {
            fields.insert("eepromAddress".into(), json!(own.eeprom));
        }
    }
    let mut plugged: Vec<(String, Value)> = Vec::new();
    for (contact, hole) in attachments(p) {
        match terminal.get(contact.as_str()) {
            Some(t) => plugged.push(((*t).to_string(), hole)),
            None => {
                let number: String = contact.chars().skip(1).collect();
                ties.push(json!([end(&format!("extra{number}")), hole]));
            }
        }
    }
    let keys: Vec<String> = plugged.iter().map(|(k, _)| k.clone()).collect();
    // A two-contact physical switch still maps to the four-leg button model: the model's storage is used, not the
    // names of the physical contact map.
    assign_attachments(&mut fields, plugged);
    if map.iter().any(|(k, _)| k == "a") {
        fields.insert(
            "span".into(),
            p.get("span")
                .filter(|s| !s.is_null())
                .cloned()
                .unwrap_or(json!(70)),
        );
    }
    // A physical pin the basic model has no terminal for (servo position feedback p4) still joins its hole.
    let known = terminal_keys(&Value::Object(fields.clone()));
    let extra: Vec<String> = keys.into_iter().filter(|k| !known.contains(k)).collect();
    if !extra.is_empty() {
        fields.insert("electricalPins".into(), json!([known, extra].concat()));
    }
    Some(Value::Object(fields))
}

/// `{parts, renamed, ties}` of a project's parts: the fields each catalog part's model has (null for the others), the
/// id every physical contact has in the model, and the pairs of ids that are one inside a part.
fn catalog_model(parts: &Value) -> Value {
    let (mut renamed, mut ties) = (Map::new(), Vec::new());
    let models: Vec<Value> = parts
        .as_array()
        .into_iter()
        .flatten()
        .map(|p| model_of(p, &mut renamed, &mut ties).unwrap_or(Value::Null))
        .collect();
    json!({ "parts": models, "renamed": renamed, "ties": ties })
}

/// One of this module's functions by name (`src/rust-core.js` `rustFn`).
pub fn call(name: &str, args: &[Value]) -> Option<Result<Value, String>> {
    match name {
        "catalog_model" => Some(Ok(catalog_model(args.first().unwrap_or(&Value::Null)))),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_part_with_its_own_contacts_becomes_its_model() {
        let got = catalog_model(&json!([
            { "id": "a", "type": "resistor" },
            { "id": "r", "type": "ref_rgb_neopixel_4", "attachments": { "p1": "bb:a1", "p3": "bb:a3" } }
        ]));
        assert!(got["parts"][0].is_null());
        assert_eq!(got["parts"][1]["type"], "catalog_spi");
        assert_eq!(
            got["parts"][1]["attachments"],
            json!({ "p1": "bb:a1", "p5": "bb:a3" })
        );
        assert_eq!(got["renamed"]["part:r:p3"], "part:r:p5");
        // Two terminals of the model on one contact.
        assert_eq!(got["ties"], json!([["part:r:p4", "part:r:p3"]]));
    }
}
