//! FSP project files for a Renesas RA board, as the RA Smart Configurator (RASC) / e² studio FSP Configurator writes
//! them: ra_cfg/fsp_cfg (BSP and module configuration headers), ra_gen (clock, pins, instances, vectors, main.c,
//! linker init tables) and script (linker scripts). The user's code is src/hal_entry.c; the app builds these with the
//! FSP sources (BSP + r_* drivers) and ARM GCC, then runs the ELF on the RA6E1 emulator. Formats follow RASC output
//! for FSP 5.x/6.x (only what the FPB-RA6E1 configurations here need).
//!
//! Moved here from `src/ra-generator.js` (feature 62). The texts are in `ragen_text.rs`.

use crate::jsval::{js_number, js_round, out, show, there, to_num, truthy};
use crate::raconfig::{self as rc, or};
use crate::ragen_text::*;
use serde_json::{json, Map, Value};

mod files;
mod instances;
mod texts;
pub use files::*;
pub use instances::*;
pub use texts::*;

const BROKEN: &str = "Cannot read properties of undefined";

/// The text with its holes filled: `⟦#0⟧` and `⟦name⟧` from `holes`, `⟦t.name⟧` from the value named `t`.
fn fill(template: &str, values: &[(&str, &Value)], holes: &[(&str, String)]) -> String {
    let mut text = String::with_capacity(template.len() + 256);
    let mut rest = template;
    while let Some(at) = rest.find('\u{27e6}') {
        text.push_str(&rest[..at]);
        let after = &rest[at + 3..];
        let end = after.find('\u{27e7}').unwrap_or(after.len());
        let label = &after[..end];
        if let Some((_, value)) = holes.iter().find(|(k, _)| *k == label) {
            text.push_str(value);
        } else {
            let mut keys = label.split('.');
            let root = keys.next().unwrap_or("");
            let mut value = values.iter().find(|(k, _)| *k == root).map(|(_, v)| *v);
            for key in keys {
                value = value.and_then(|v| v.get(key));
            }
            text.push_str(&show(value));
        }
        rest = after.get(end + 3..).unwrap_or("");
    }
    text.push_str(rest);
    text
}
fn hole(label: &'static str, value: impl Into<String>) -> (&'static str, String) {
    (label, value.into())
}
fn header(kind: &str) -> String {
    fill(T_HEADER, &[], &[hole("kind", kind)])
}
/// `n >>> 0`.
fn to_u32(v: f64) -> u32 {
    if v.is_finite() {
        (v.trunc() as i128).rem_euclid(1 << 32) as u32
    } else {
        0
    }
}
/// `'0x' + (n >>> 0).toString(16).toUpperCase().padStart(w, '0')`.
fn hex(v: f64, width: usize) -> String {
    format!("0x{:0width$X}", to_u32(v))
}
/// `n.toString(16)` of a whole number.
fn base16(v: Option<&Value>) -> Result<String, String> {
    if let Some(text) = v.and_then(Value::as_str) {
        return Ok(text.to_string());
    }
    if let Some(flag) = v.and_then(Value::as_bool) {
        return Ok(flag.to_string());
    }
    let Some(n) = there(v).and_then(crate::jsval::num) else {
        return Err(BROKEN.into());
    };
    Ok(if n.is_finite() && n.fract() == 0.0 {
        format!("{}{:x}", if n < 0.0 { "-" } else { "" }, n.abs() as u128)
    } else {
        js_number(n)
    })
}
fn pad_start2(text: String) -> String {
    format!("{text:0>2}")
}
/// `p[key] || default`.
fn or_else(p: &Value, key: &str, default: Value) -> Value {
    match p.get(key) {
        Some(v) if truthy(v) => v.clone(),
        _ => default,
    }
}
fn object(entries: Vec<(&str, Value)>) -> Value {
    Value::Object(
        entries
            .into_iter()
            .map(|(k, v)| (k.to_string(), v))
            .collect(),
    )
}
/// `{...base, ...over}`.
fn spread(base: &Value, over: &Value) -> Map<String, Value> {
    let mut merged = base.as_object().cloned().unwrap_or_default();
    for (k, v) in over.as_object().into_iter().flatten() {
        merged.insert(k.clone(), v.clone());
    }
    merged
}
fn enabled(p: Option<&Value>) -> bool {
    p.and_then(|p| p.get("enabled")).is_some_and(truthy)
}
fn peripheral<'a>(mcu: &'a Value, id: &str) -> Option<&'a Value> {
    mcu.get("peripherals").and_then(|p| p.get(id))
}
fn pins(mcu: &Value) -> impl Iterator<Item = (&String, &Value)> {
    mcu.get("pins")
        .filter(|p| truthy(p))
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
}
fn text_of(v: &Value, key: &str) -> String {
    show(v.get(key))
}
fn lower(text: &str) -> String {
    text.to_lowercase()
}

/// "P408" → "BSP_IO_PORT_04_PIN_08".
pub fn io_name(pin: Option<&Value>) -> Result<String, String> {
    let (port, bit) = rc::port_bit(pin)?;
    Ok(format!("BSP_IO_PORT_{port:02}_PIN_{bit:02}"))
}
/// The pin configuration word for ioport_pin_cfg_t (r_ioport.h ioport_cfg_options_t).
pub fn pin_cfg_word(pin: Option<&Value>) -> Result<String, String> {
    let empty = json!({});
    let p = pin.filter(|p| truthy(p)).unwrap_or(&empty);
    let is = |key: &str, value: &str| p.get(key).and_then(Value::as_str) == Some(value);
    let mut parts: Vec<&str> = Vec::new();
    if is("function", "GPIO_Output") {
        parts.push("IOPORT_CFG_PORT_DIRECTION_OUTPUT");
        parts.push(if p.get("initial").is_some_and(truthy) {
            "IOPORT_CFG_PORT_OUTPUT_HIGH"
        } else {
            "IOPORT_CFG_PORT_OUTPUT_LOW"
        });
        if is("drive", "MID") {
            parts.push("IOPORT_CFG_DRIVE_MID");
        } else if is("drive", "HIGH") {
            parts.push("IOPORT_CFG_DRIVE_HIGH");
        }
        if is("outputType", "NMOS") {
            parts.push("IOPORT_CFG_NMOS_ENABLE");
        }
    } else if is("function", "GPIO_Input") {
        parts.push("IOPORT_CFG_PORT_DIRECTION_INPUT");
        if is("pull", "PULLUP") {
            parts.push("IOPORT_CFG_PULLUP_ENABLE");
        }
    } else if is("function", "IRQ") {
        parts.push("IOPORT_CFG_IRQ_ENABLE");
        parts.push("IOPORT_CFG_PORT_DIRECTION_INPUT");
        if is("pull", "PULLUP") {
            parts.push("IOPORT_CFG_PULLUP_ENABLE");
        }
    } else if is("function", "Analog") {
        parts.push("IOPORT_CFG_ANALOG_ENABLE");
    } else if is("function", "Peripheral") {
        let signal = text_of(p, "signal");
        parts.push(if signal.starts_with("IIC") {
            "IOPORT_CFG_DRIVE_MID"
        } else {
            "IOPORT_CFG_DRIVE_HIGH"
        });
        parts.push("IOPORT_CFG_PERIPHERAL_PIN");
        parts.push(match rc::psel(&signal)? {
            3 => "IOPORT_PERIPHERAL_GPT1",
            4 => "IOPORT_PERIPHERAL_SCI0_2_4_6_8",
            5 => "IOPORT_PERIPHERAL_SCI1_3_5_7_9",
            6 => "IOPORT_PERIPHERAL_SPI",
            _ => "IOPORT_PERIPHERAL_IIC",
        });
        if is("pull", "PULLUP") {
            parts.push("IOPORT_CFG_PULLUP_ENABLE");
        }
        if is("outputType", "NMOS") {
            parts.push("IOPORT_CFG_NMOS_ENABLE");
        }
        if is("drive", "MID") {
            parts.push("IOPORT_CFG_DRIVE_MID");
        }
    } else {
        let name = p
            .get("name")
            .filter(|n| truthy(n))
            .map_or("핀".to_string(), |n| show(Some(n)));
        return Err(format!("{name}: 지원하지 않는 핀 기능입니다."));
    }
    Ok(format!(
        "((uint32_t) {})",
        parts
            .iter()
            .map(|x| format!("(uint32_t) {x}"))
            .collect::<Vec<_>>()
            .join(" | ")
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_hole_of_a_full_project_is_filled() {
        let mcu = json!({
            "family": rc::FAMILY_ID,
            "pins": {"P408": {"function": "GPIO_Output", "initial": 0, "drive": "HIGH", "label": "LED1"}, "P205": {"function": "IRQ", "pull": "PULLUP", "label": "SW1"}, "P000": {"function": "Analog"},
                "P109": {"function": "Peripheral", "signal": "SCI9_TXD"}, "P105": {"function": "Peripheral", "signal": "GPT1_GTIOCA"}, "P400": {"function": "Peripheral", "signal": "IIC0_SCL"},
                "P401": {"function": "Peripheral", "signal": "IIC0_SDA"}, "P102": {"function": "Peripheral", "signal": "SPI1_RSPCK"}, "P101": {"function": "Peripheral", "signal": "SPI1_MOSI"}},
            "peripherals": {"SCI9": {"enabled": true, "transferTx": "TRANSFER0"}, "GPT1": {"enabled": true, "callback": "t1"}, "ADC0": {"enabled": true, "callback": "adc_done"}, "AGT0": {"enabled": true},
                "IIC0": {"enabled": true}, "SPI1": {"enabled": true, "ssl": "NONE"}, "WDT": {"enabled": true}, "IWDT": {"enabled": true}, "RTC": {"enabled": true}, "FLASH": {"enabled": true, "bgo": true, "callback": "f"},
                "LPM": {"enabled": true, "wake": ["IRQ1"], "cancel": ["IRQ1"], "cancelRising": ["IRQ1"]}, "ELC": {"enabled": true}, "USB": {"enabled": true}, "CAN0": {"enabled": true},
                "TRANSFER0": {"enabled": true}, "TRANSFER1": {"enabled": true, "driver": "DMAC", "channel": 1, "activation": "SOFTWARE", "callback": "d"}},
        });
        let files = generate_files(&mcu, false).unwrap();
        for (path, text) in files.as_object().unwrap() {
            let text = text.as_str().unwrap();
            assert!(
                !text.contains('\u{27e6}') && !text.contains("undefined"),
                "{path}"
            );
        }
        assert!(files["ra_gen/hal_data.c"]
            .as_str()
            .unwrap()
            .contains("const uart_instance_t g_uart9"));
        assert_eq!(
            io_name(Some(&json!("P408"))).unwrap(),
            "BSP_IO_PORT_04_PIN_08"
        );
        assert!(hal_entry(true).len() > hal_entry(false).len());
    }
}
