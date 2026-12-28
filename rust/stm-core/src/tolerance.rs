//! Input voltage limits of the STM32 pins on the NUCLEO headers, by I/O structure in the datasheet pin tables
//! (`pin-tolerance.js` before 1.63.21; feature 62).
//!
//! FT pins are 5 V tolerant (VIN up to 5.5 V), except in analog mode (ADC input), where they take VDDA + 0.3 V like
//! the TT/TTa pins (3.3 V only). STM32F446RE (DS10693, LQFP64): every port pin is FT but PA4/PA5 (TTa, DAC outputs).
//! STM32F103RB (DS5319, LQFP64): PA0-PA7, PB0, PB1, PB5, PC0-PC5 and PC13-PC15 are not FT. A pin below VSS - 0.3 V is
//! over its rating on either part. (Written from the datasheet tables; see docs/WORKLOG.md.)

use crate::jsval::{num, out, show, there, truthy};
use crate::raconfig::FAMILY_ID;
use serde_json::{json, Value};

pub const VDD: f64 = 3.3;
pub const TT_MAX: f64 = 3.6;
pub const FT_MAX: f64 = 5.5;
pub const VIN_MIN: f64 = -0.3;
const F446_TTA: [&str; 2] = ["PA4", "PA5"];
const F103_NOT_FT: [&str; 20] = [
    "PA0", "PA1", "PA2", "PA3", "PA4", "PA5", "PA6", "PA7", "PB0", "PB1", "PB5", "PC0", "PC1",
    "PC2", "PC3", "PC4", "PC5", "PC13", "PC14", "PC15",
];

/// `isRaFamily(family)`.
pub(crate) fn is_ra(family: &Value) -> bool {
    truthy(family) && show(Some(family)) == FAMILY_ID
}
/// `/^P[A-H]\d+$/`.
fn port_pin(pin: &str) -> bool {
    let b = pin.as_bytes();
    b.len() >= 3
        && b[0] == b'P'
        && (b'A'..=b'H').contains(&b[1])
        && b[2..].iter().all(u8::is_ascii_digit)
}
/// I/O structure of a port pin: "FT" (5 V tolerant), "TTa" (3.3 V, analog) or "TT" (3.3 V); none for a pin of a part
/// that is not an STM32 and for a name that is not a port pin.
pub fn pin_structure(family: &Value, pin: &Value) -> Option<&'static str> {
    let pin = pin.as_str().filter(|p| port_pin(p))?;
    if is_ra(family) {
        return None;
    }
    Some(if family.as_str() == Some("STM32F103RB") {
        if F103_NOT_FT.contains(&pin) {
            "TT"
        } else {
            "FT"
        }
    } else if F446_TTA.contains(&pin) {
        "TTa"
    } else {
        "FT"
    })
}
/// `/^ADC\d?_IN|^GPIO_Analog$|^DAC/` of a pin's function.
fn analog(function: &Value) -> bool {
    let Some(f) = function.as_str() else {
        return false;
    };
    let adc = f.strip_prefix("ADC").is_some_and(|rest| {
        rest.starts_with("_IN")
            || (rest.as_bytes().first().is_some_and(u8::is_ascii_digit)
                && rest[1..].starts_with("_IN"))
    });
    adc || f == "GPIO_Analog" || f.starts_with("DAC")
}
/// The highest input voltage the pin takes as configured (`function` is the pin's function in the Pinout settings),
/// with the reason for the message: (kind, max, why).
pub fn pin_limit(
    family: &Value,
    function: &Value,
    pin: &Value,
) -> Option<(&'static str, f64, String)> {
    let kind = pin_structure(family, pin)?;
    Some(if kind == "FT" && !analog(function) {
        (kind, FT_MAX, "5 V 허용(FT) 핀도 5.5 V까지".to_string())
    } else if kind == "FT" {
        (
            kind,
            TT_MAX,
            "아날로그(ADC) 모드에서는 5 V 허용(FT) 핀도 VDDA + 0.3 V = 3.6 V까지".to_string(),
        )
    } else {
        (
            kind,
            TT_MAX,
            format!("5 V 비허용({kind}) 핀이라 VDD + 0.3 V = 3.6 V까지"),
        )
    })
}
/// `v.toFixed(2)`: two decimals, halves away from zero.
fn to_fixed2(v: f64) -> String {
    if !v.is_finite() || v.abs() >= 1e21 {
        return crate::jsval::js_number(v);
    }
    // A double is exactly half-way between two hundredths only when it is an odd number of eighths.
    let eighths = v * 8.0;
    let text = if eighths.fract() == 0.0 && (eighths.abs() % 2.0) == 1.0 {
        format!("{:.2}", ((v.abs() * 100.0).floor() + 1.0) / 100.0)
    } else {
        format!("{:.2}", v.abs())
    };
    if v < 0.0 {
        format!("-{text}")
    } else {
        text
    }
}
/// The Arduino header name of a port pin (PA0 → A0, PA5 → D13) for the message.
fn arduino(pin: &str) -> String {
    crate::pins::ALIASES
        .iter()
        .filter(|(_, v)| *v == pin)
        .map(|(k, _)| *k)
        .collect::<Vec<_>>()
        .join("/")
}
/// The header pins whose solved voltage is outside the pin's rating, as `{pin, label, endpoint, voltage, max,
/// message}`. `rows` are `[endpoint, pin, function, voltage]` of the pins that have a rating, each pin once.
pub fn over_voltage_pins(family: &Value, rows: &[Value]) -> Vec<Value> {
    let null = Value::Null;
    let mut found = Vec::new();
    for row in rows {
        let at = |i: usize| there(row.get(i)).unwrap_or(&null);
        let Some((_, max, why)) = pin_limit(family, at(2), at(1)) else {
            continue;
        };
        let (Some(pin), Some(v)) = (at(1).as_str(), num(at(3))) else {
            continue;
        };
        let alias = arduino(pin);
        let name = if alias.is_empty() {
            pin.to_string()
        } else {
            format!("{pin}({alias})")
        };
        let message = if v > max + 1e-3 {
            format!(
                "{name}: {} V가 걸려 있습니다. {why} 허용되어 핀이 손상될 수 있습니다. 분압 저항이나 레벨 변환기로 낮추세요.",
                to_fixed2(v)
            )
        } else if v < VIN_MIN - 1e-3 {
            format!(
                "{name}: {} V가 걸려 있습니다. 핀 전압은 VSS - 0.3 V(\u{2212}0.3 V)보다 낮으면 안 됩니다. GND 기준과 전원 극성을 확인하세요.",
                to_fixed2(v)
            )
        } else {
            continue;
        };
        found.push(json!({
            "pin": pin,
            "label": name,
            "endpoint": at(0),
            "voltage": out(v),
            "max": max,
            "message": message,
        }));
    }
    found
}

/// One of this module's functions by name, with its arguments in order (`src/rust-core.js` `rustFn`, `rustExact`).
pub fn call(name: &str, args: &[Value]) -> Option<Result<Value, String>> {
    let null = Value::Null;
    let v = |i: usize| there(args.get(i)).unwrap_or(&null);
    Some(Ok(match name {
        "pin_tolerance_tables" => {
            json!({"VDD": VDD, "TT_MAX": TT_MAX, "FT_MAX": FT_MAX, "VIN_MIN": VIN_MIN})
        }
        "pin_structure" => json!(pin_structure(v(0), v(1))),
        "pin_limit" => match pin_limit(v(0), v(1), v(2)) {
            Some((kind, max, why)) => json!({"kind": kind, "max": max, "why": why}),
            None => Value::Null,
        },
        "over_voltage_pins" => Value::Array(over_voltage_pins(
            v(0),
            v(1).as_array().map_or(&[][..], Vec::as_slice),
        )),
        _ => return None,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn structures_and_limits() {
        let (f446, f103) = (json!("STM32F446RE"), json!("STM32F103RB"));
        assert_eq!(pin_structure(&f446, &json!("PA0")), Some("FT"));
        assert_eq!(pin_structure(&f446, &json!("PA5")), Some("TTa"));
        assert_eq!(pin_structure(&f103, &json!("PA0")), Some("TT"));
        assert_eq!(pin_structure(&f103, &json!("PA9")), Some("FT"));
        assert_eq!(pin_structure(&json!("R7FA6E10F"), &json!("PA0")), None);
        for name in ["5V", "P000", "PA", "PI3", "PA0 ", "xPA0"] {
            assert_eq!(pin_structure(&f446, &json!(name)), None, "{name}");
        }
        assert_eq!(
            pin_limit(&f446, &Value::Null, &json!("PA0")).unwrap().1,
            5.5
        );
        for function in ["ADC1_IN0", "ADC_IN3", "GPIO_Analog", "DAC_OUT1"] {
            assert_eq!(
                pin_limit(&f446, &json!(function), &json!("PA0")).unwrap().1,
                3.6,
                "{function}"
            );
        }
        for function in ["ADC12_IN0", "GPIO_Analog2", "GPIO_Output", "xDAC"] {
            assert_eq!(
                pin_limit(&f446, &json!(function), &json!("PA0")).unwrap().1,
                5.5,
                "{function}"
            );
        }
    }

    #[test]
    fn two_decimals_as_javascript() {
        for (v, text) in [
            (5.0, "5.00"),
            (0.125, "0.13"),
            (-0.125, "-0.13"),
            (2.675, "2.67"),
            (1.005, "1.00"),
            (-1.0, "-1.00"),
            (-0.001, "-0.00"),
            (-0.0, "0.00"),
            (1234.375, "1234.38"),
        ] {
            assert_eq!(to_fixed2(v), text, "{v}");
        }
    }

    #[test]
    fn messages() {
        let rows = [
            json!(["board:a", "PA0", null, 5]),
            json!(["board:b", "PA5", null, 5]),
            json!(["board:c", "PB8", null, -1]),
            json!(["board:d", "PA1", null, null]),
            json!(["board:e", "GND", null, 9]),
        ];
        let found = over_voltage_pins(&json!("STM32F446RE"), &rows);
        assert_eq!(found.len(), 2);
        assert_eq!(found[0]["pin"], "PA5");
        assert_eq!(found[0]["label"], "PA5(D13/LED_BUILTIN)");
        assert_eq!(found[0]["endpoint"], "board:b");
        assert!(found[0]["message"]
            .as_str()
            .unwrap()
            .starts_with("PA5(D13/LED_BUILTIN): 5.00 V가 걸려 있습니다. 5 V 비허용(TTa) 핀이라 VDD + 0.3 V = 3.6 V까지 허용되어"));
        assert!(found[1]["message"]
            .as_str()
            .unwrap()
            .contains("VSS - 0.3 V(\u{2212}0.3 V)"));
        assert!(over_voltage_pins(&json!("R7FA6E10F"), &rows).is_empty());
    }
}
