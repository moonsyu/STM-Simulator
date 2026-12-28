//! bxCAN in the Pinout (feature 65): CAN1 of both families and CAN2 of the F446 — the mode and bit timing CubeMX's
//! Parameter Settings have, what is checked of them, the bit rate they give, the body of `MX_CANx_Init`, and the
//! `.ioc` keys.
//!
//! The settings of an instance: `{enabled, mode, prescaler, bs1, bs2, sjw}`. One bit is `1 + bs1 + bs2` time quanta
//! of `prescaler / PCLK1` each. The F103's only instance is the register block CAN1. CubeMX names it `CAN` there
//! (`hcan`, `MX_CAN_Init`, IP `CAN` in the `.ioc`); the simulator calls it CAN1 on both families and generates
//! `hcan1` / `MX_CAN1_Init` for both, so that one example and one main.c serve either board (an example is written
//! for the F446 and carried over to the F103). Only the `.ioc` uses CubeMX's F103 name.

use crate::clock;
use crate::jsval::{js_display, js_truthy, number};
use crate::mcu::{F1, F4};
use serde_json::{json, Map, Value};

pub const CAN_IDS: [&str; 2] = ["CAN1", "CAN2"];
/// The operating modes in CubeMX's list order: key, CubeMX's name.
const MODES: [(&str, &str); 4] = [
    ("NORMAL", "Normal"),
    ("LOOPBACK", "Loopback"),
    ("SILENT", "Silent"),
    ("SILENT_LOOPBACK", "Loopback combined with Silent"),
];
/// The numbers of the bit timing: key, CubeMX's default, least, most.
const TIMING: [(&str, f64, f64, f64); 4] = [
    ("prescaler", 16.0, 1.0, 1024.0),
    ("bs1", 1.0, 1.0, 16.0),
    ("bs2", 1.0, 1.0, 8.0),
    ("sjw", 1.0, 1.0, 4.0),
];
/// The fastest bit rate of the CAN bus (ISO 11898-2 high speed).
const MAX_BIT_RATE: f64 = 1_000_000.0;

pub fn is_can(id: &str) -> bool {
    CAN_IDS.contains(&id)
}
/// The CAN instance a pin function belongs to (CAN2_RX → CAN2).
pub fn can_of(function: &str) -> Option<&'static str> {
    let (id, signal) = function.split_once('_')?;
    let id = CAN_IDS.iter().copied().find(|known| *known == id)?;
    matches!(signal, "RX" | "TX").then_some(id)
}
/// The four interrupt lines of an instance. The F103 shares the first two vectors with USB.
pub fn can_irqs(family: &str, id: &str) -> Vec<String> {
    if family == F1 {
        return [
            "USB_HP_CAN1_TX_IRQn",
            "USB_LP_CAN1_RX0_IRQn",
            "CAN1_RX1_IRQn",
            "CAN1_SCE_IRQn",
        ]
        .map(String::from)
        .to_vec();
    }
    ["TX", "RX0", "RX1", "SCE"]
        .iter()
        .map(|line| format!("{id}_{line}_IRQn"))
        .collect()
}
/// The instance an interrupt line belongs to (`CAN2_RX0_IRQn`, `USB_LP_CAN1_RX0_IRQn` → its instance).
pub fn can_of_irq(irq: &str) -> Option<&'static str> {
    let name = irq.strip_suffix("_IRQn")?;
    let name = name
        .strip_prefix("USB_HP_")
        .or_else(|| name.strip_prefix("USB_LP_"))
        .unwrap_or(name);
    let (id, line) = name.split_once('_')?;
    let id = CAN_IDS.iter().copied().find(|known| *known == id)?;
    matches!(line, "TX" | "RX0" | "RX1" | "SCE").then_some(id)
}
/// The handle: `hcan1` / `hcan2` (on both families; CubeMX's F103 code says `hcan`).
pub fn can_handle(_family: &str, id: &str) -> String {
    format!("h{}", id.to_lowercase())
}
/// The init function: `MX_CAN1_Init` / `MX_CAN2_Init` (on both families; CubeMX's F103 code says `MX_CAN_Init`).
pub fn can_init_name(_family: &str, id: &str) -> String {
    format!("MX_{id}_Init")
}
/// The name of the IP in a `.ioc`: `CAN1` / `CAN2`, and `CAN` on the F103.
pub fn can_ioc_name(family: &str, id: &str) -> String {
    if family == F1 {
        "CAN".into()
    } else {
        id.into()
    }
}
/// What `src/can-config.js` exports as data.
pub fn tables() -> Value {
    let modes: Map<String, Value> = MODES
        .iter()
        .map(|(key, label)| (key.to_string(), json!(label)))
        .collect();
    let timing: Vec<Value> = TIMING
        .iter()
        .map(|(key, default, min, max)| json!({"key": key, "default": default, "min": min, "max": max}))
        .collect();
    json!({"ids": CAN_IDS, "modes": modes, "timing": timing, "maxBitRate": MAX_BIT_RATE})
}
fn integer(value: &Value) -> Option<f64> {
    value.as_f64().filter(|v| v.is_finite() && v.fract() == 0.0)
}
/// The checked settings of an instance (without `enabled`): `{mode, prescaler, bs1, bs2, sjw}`, CubeMX's defaults for
/// what is not given.
pub fn validate(id: &str, p: &Value) -> Result<Value, String> {
    let mut out = Map::new();
    let mode = match p.get("mode").filter(|m| !m.is_null()) {
        None => "NORMAL",
        Some(m) => m
            .as_str()
            .filter(|m| MODES.iter().any(|(key, _)| key == m))
            .ok_or_else(|| {
                format!(
                    "{id}.mode: {} 중에서 고르세요.",
                    MODES
                        .iter()
                        .map(|(key, _)| *key)
                        .collect::<Vec<_>>()
                        .join(" / ")
                )
            })?,
    };
    out.insert("mode".into(), json!(mode));
    for (key, default, min, max) in TIMING {
        let v = match p.get(key).filter(|v| !v.is_null()) {
            None => default,
            Some(v) => integer(v)
                .filter(|n| (min..=max).contains(n))
                .ok_or_else(|| format!("{id}.{key}: {min}~{max} 범위의 정수를 입력하세요."))?,
        };
        out.insert(key.into(), number(v));
    }
    Ok(Value::Object(out))
}
/// PCLK1 of the settings: from the clock tree, or the tree the single APB1 timer clock stands for.
pub fn pclk1_hz(config: &Value) -> f64 {
    let family = config.get("family").and_then(Value::as_str).unwrap_or(F4);
    let tree = match config.get("clock").and_then(Value::as_object) {
        Some(tree) => tree.clone(),
        None => clock::tree_from_timer_hz(
            family,
            config
                .get("timerClockHz")
                .and_then(Value::as_f64)
                .unwrap_or_else(|| clock::hsi_hz(family)),
        ),
    };
    clock::frequencies(family, &tree).pclk1
}
fn field(p: &Value, key: &str) -> f64 {
    let default = TIMING
        .iter()
        .find(|(k, ..)| *k == key)
        .map_or(f64::NAN, |t| t.1);
    p.get(key).and_then(Value::as_f64).unwrap_or(default)
}
/// The time quanta of one bit: the synchronisation segment and the two bit segments.
pub fn quanta(p: &Value) -> f64 {
    1.0 + field(p, "bs1") + field(p, "bs2")
}
/// The bit rate the settings give at this PCLK1.
pub fn bit_rate(pclk1: f64, p: &Value) -> f64 {
    pclk1 / (field(p, "prescaler") * quanta(p))
}
/// Where the bit is sampled, in percent of the bit time.
pub fn sample_point(p: &Value) -> f64 {
    (1.0 + field(p, "bs1")) / quanta(p) * 100.0
}
/// `{bitRate, quanta, samplePoint, pclk1}` of an instance, for the Pinout's display.
pub fn timing_of(config: &Value, id: &str) -> Value {
    let empty = json!({});
    let p = config
        .get("peripherals")
        .and_then(|list| list.get(id))
        .unwrap_or(&empty);
    let pclk1 = pclk1_hz(config);
    json!({"bitRate": bit_rate(pclk1, p), "quanta": quanta(p), "samplePoint": sample_point(p), "pclk1": pclk1})
}
fn rate_text(hz: f64) -> String {
    if hz >= 1e6 {
        format!(
            "{} Mbit/s",
            crate::jsval::js_number((hz / 1e3).round() / 1e3)
        )
    } else {
        format!(
            "{} kbit/s",
            crate::jsval::js_number((hz / 10.0).round() / 100.0)
        )
    }
}
/// What is wrong with the enabled instances beyond their pins: a bit rate the bus cannot carry, a jump width longer
/// than the second segment.
pub fn problems(config: &Value) -> Vec<String> {
    let mut errors = Vec::new();
    let pclk1 = pclk1_hz(config);
    for id in CAN_IDS {
        let Some(p) = config
            .get("peripherals")
            .and_then(|list| list.get(id))
            .filter(|p| p.get("enabled").is_some_and(js_truthy))
        else {
            continue;
        };
        let rate = bit_rate(pclk1, p);
        if rate > MAX_BIT_RATE + 0.5 {
            errors.push(format!(
                "{id}: 비트 속도 {}는 CAN의 최대 1 Mbit/s를 넘습니다. Prescaler나 Bit Segment를 키우세요.",
                rate_text(rate)
            ));
        }
        if field(p, "sjw") > field(p, "bs2") {
            errors.push(format!(
                "{id}: ReSynchronization Jump Width는 Bit Segment 2({} tq) 이하로 설정하세요.",
                js_display(p.get("bs2"))
            ));
        }
    }
    errors
}
/// The body of `MX_CANx_Init` after `hcan.Instance = CANx;` (CubeMX's order).
pub fn init_lines(family: &str, id: &str, p: &Value) -> Vec<String> {
    let name = can_handle(family, id);
    let int = |key: &str| crate::jsval::js_number(field(p, key));
    let mut lines: Vec<String> = [
        ("Prescaler", int("prescaler")),
        (
            "Mode",
            format!(
                "CAN_MODE_{}",
                p.get("mode").and_then(Value::as_str).unwrap_or("NORMAL")
            ),
        ),
        ("SyncJumpWidth", format!("CAN_SJW_{}TQ", int("sjw"))),
        ("TimeSeg1", format!("CAN_BS1_{}TQ", int("bs1"))),
        ("TimeSeg2", format!("CAN_BS2_{}TQ", int("bs2"))),
        ("TimeTriggeredMode", "DISABLE".into()),
        ("AutoBusOff", "DISABLE".into()),
        ("AutoWakeUp", "DISABLE".into()),
        ("AutoRetransmission", "DISABLE".into()),
        ("ReceiveFifoLocked", "DISABLE".into()),
        ("TransmitFifoPriority", "DISABLE".into()),
    ]
    .into_iter()
    .map(|(key, value)| format!("  {name}.Init.{key} = {value};"))
    .collect();
    lines.push(format!(
        "  if (HAL_CAN_Init(&{name}) != HAL_OK) Error_Handler();"
    ));
    lines
}
/// The number at the end of a `.ioc` value such as `CAN_BS1_13TQ` or `2`.
fn ioc_number(text: &str) -> Option<f64> {
    let digits: String = text
        .trim()
        .trim_end_matches("TQ")
        .chars()
        .rev()
        .take_while(char::is_ascii_digit)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    digits.parse().ok()
}
/// The settings of an instance from CubeMX `.ioc` keys (`CAN1.Prescaler`, `CAN1.BS1`, `CAN1.BS2`, `CAN1.SJW`,
/// `CAN1.Mode`; `CAN.` on the F103): what is written there and within range, the rest left to the defaults.
pub fn from_ioc(values: &Value, family: &str, id: &str) -> Value {
    let ip = can_ioc_name(family, id);
    let text = |key: &str| {
        values
            .get(format!("{ip}.{key}"))
            .and_then(Value::as_str)
            .unwrap_or("")
    };
    let mut out = Map::new();
    let mode = text("Mode");
    if let Some((key, _)) = MODES
        .iter()
        .rev()
        .find(|(key, _)| mode == format!("CAN_MODE_{key}"))
    {
        out.insert("mode".into(), json!(key));
    }
    for (key, ioc) in [
        ("prescaler", "Prescaler"),
        ("bs1", "BS1"),
        ("bs2", "BS2"),
        ("sjw", "SJW"),
    ] {
        let (_, _, min, max) = TIMING.iter().find(|t| t.0 == key).unwrap();
        if let Some(n) = ioc_number(text(ioc)).filter(|n| (*min..=*max).contains(n)) {
            out.insert(key.into(), number(n));
        }
    }
    Value::Object(out)
}
/// The `.ioc` keys of an enabled instance, with CubeMX's `IPParameters` list.
pub fn ioc_values(config: &Value, family: &str, id: &str) -> Vec<(String, String)> {
    let empty = json!({});
    let p = config
        .get("peripherals")
        .and_then(|list| list.get(id))
        .unwrap_or(&empty);
    let ip = can_ioc_name(family, id);
    let int = |key: &str| crate::jsval::js_number(field(p, key));
    let pclk1 = pclk1_hz(config);
    let quantum_ns = field(p, "prescaler") / pclk1 * 1e9;
    let mut out = vec![
        (format!("{ip}.BS1"), format!("CAN_BS1_{}TQ", int("bs1"))),
        (format!("{ip}.BS2"), format!("CAN_BS2_{}TQ", int("bs2"))),
        (
            format!("{ip}.CalculateBaudRate"),
            crate::jsval::js_number(bit_rate(pclk1, p).round()),
        ),
        (
            format!("{ip}.CalculateTimeBit"),
            crate::jsval::js_number((quantum_ns * quanta(p)).round()),
        ),
        (
            format!("{ip}.CalculateTimeQuantum"),
            crate::jsval::js_number((quantum_ns * 1e6).round() / 1e6),
        ),
        (
            format!("{ip}.IPParameters"),
            "CalculateTimeQuantum,CalculateTimeBit,CalculateBaudRate,Prescaler,BS1,BS2,SJW,Mode"
                .into(),
        ),
        (
            format!("{ip}.Mode"),
            format!(
                "CAN_MODE_{}",
                p.get("mode").and_then(Value::as_str).unwrap_or("NORMAL")
            ),
        ),
        (format!("{ip}.Prescaler"), int("prescaler")),
        (format!("{ip}.SJW"), format!("CAN_SJW_{}TQ", int("sjw"))),
    ];
    out.sort();
    out
}

/// One of this module's functions by name, with its arguments in order (`src/rust-core.js` `rustFn`).
pub fn call(name: &str, args: &[Value]) -> Option<Result<Value, String>> {
    let s = |i: usize| args.get(i).and_then(Value::as_str).unwrap_or("");
    let null = Value::Null;
    let v = |i: usize| args.get(i).unwrap_or(&null);
    Some(Ok(match name {
        "can_tables" => tables(),
        "can_timing" => timing_of(v(0), s(1)),
        "can_irqs" => json!(can_irqs(s(0), s(1))),
        "can_handle" => json!(can_handle(s(0), s(1))),
        "can_init_name" => json!(can_init_name(s(0), s(1))),
        "can_of" => json!(can_of(s(0))),
        "can_problems" => json!(problems(v(0))),
        _ => return None,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_lines_and_instances() {
        assert!(is_can("CAN1") && is_can("CAN2") && !is_can("CAN3") && !is_can("CAN"));
        assert_eq!(can_of("CAN2_RX"), Some("CAN2"));
        assert_eq!(can_of("CAN1_CK"), None);
        assert_eq!(
            can_irqs(F4, "CAN2"),
            [
                "CAN2_TX_IRQn",
                "CAN2_RX0_IRQn",
                "CAN2_RX1_IRQn",
                "CAN2_SCE_IRQn"
            ]
        );
        assert_eq!(can_irqs(F1, "CAN1")[1], "USB_LP_CAN1_RX0_IRQn");
        assert_eq!(can_of_irq("USB_LP_CAN1_RX0_IRQn"), Some("CAN1"));
        assert_eq!(can_of_irq("CAN2_SCE_IRQn"), Some("CAN2"));
        assert_eq!(can_of_irq("CAN1_IRQn"), None);
        assert_eq!(
            (can_handle(F4, "CAN2"), can_handle(F1, "CAN1")),
            ("hcan2".into(), "hcan1".into())
        );
        assert_eq!(
            (can_init_name(F4, "CAN1"), can_init_name(F1, "CAN1")),
            ("MX_CAN1_Init".into(), "MX_CAN1_Init".into())
        );
    }

    #[test]
    fn settings_are_checked_and_default_to_cubemx() {
        assert_eq!(
            validate("CAN1", &json!({"enabled": true})).unwrap(),
            json!({"mode": "NORMAL", "prescaler": 16, "bs1": 1, "bs2": 1, "sjw": 1})
        );
        assert_eq!(
            validate(
                "CAN1",
                &json!({"mode": "LOOPBACK", "prescaler": 2, "bs1": 13, "bs2": 2, "sjw": 1})
            )
            .unwrap(),
            json!({"mode": "LOOPBACK", "prescaler": 2, "bs1": 13, "bs2": 2, "sjw": 1})
        );
        assert_eq!(
            validate("CAN2", &json!({"mode": "FAST"})).unwrap_err(),
            "CAN2.mode: NORMAL / LOOPBACK / SILENT / SILENT_LOOPBACK 중에서 고르세요."
        );
        assert_eq!(
            validate("CAN1", &json!({"bs1": 17})).unwrap_err(),
            "CAN1.bs1: 1~16 범위의 정수를 입력하세요."
        );
        assert!(validate("CAN1", &json!({"prescaler": 1.5})).is_err());
    }

    #[test]
    fn the_bit_rate_follows_pclk1() {
        // The F446 at its 16 MHz HSI: 16 MHz / (2 × 16 tq) = 500 kbit/s, sampled at 87.5 %.
        let config = json!({"family": F4, "timerClockHz": 16000000, "peripherals": {"CAN1": {"enabled": true, "prescaler": 2, "bs1": 13, "bs2": 2, "sjw": 1}}});
        assert_eq!(
            timing_of(&config, "CAN1"),
            json!({"bitRate": 500000.0, "quanta": 16.0, "samplePoint": 87.5, "pclk1": 16000000.0})
        );
        assert!(problems(&config).is_empty());
        // Too fast, and a jump width longer than the second segment.
        let fast = json!({"family": F4, "timerClockHz": 16000000, "peripherals": {"CAN1": {"enabled": true, "prescaler": 1, "bs1": 4, "bs2": 3, "sjw": 4}}});
        assert_eq!(
            problems(&fast),
            [
                "CAN1: 비트 속도 2 Mbit/s는 CAN의 최대 1 Mbit/s를 넘습니다. Prescaler나 Bit Segment를 키우세요.",
                "CAN1: ReSynchronization Jump Width는 Bit Segment 2(3 tq) 이하로 설정하세요."
            ]
        );
        // An instance that is off is not checked.
        let off = json!({"family": F4, "timerClockHz": 16000000, "peripherals": {"CAN1": {"enabled": false, "prescaler": 1}}});
        assert!(problems(&off).is_empty());
    }

    #[test]
    fn init_lines_and_ioc_keys() {
        let p = json!({"mode": "LOOPBACK", "prescaler": 2, "bs1": 13, "bs2": 2, "sjw": 1});
        let lines = init_lines(F4, "CAN1", &p);
        assert_eq!(lines[0], "  hcan1.Init.Prescaler = 2;");
        assert_eq!(lines[1], "  hcan1.Init.Mode = CAN_MODE_LOOPBACK;");
        assert_eq!(lines[3], "  hcan1.Init.TimeSeg1 = CAN_BS1_13TQ;");
        assert_eq!(
            lines.last().unwrap(),
            "  if (HAL_CAN_Init(&hcan1) != HAL_OK) Error_Handler();"
        );
        assert_eq!(init_lines(F1, "CAN1", &p)[0], "  hcan1.Init.Prescaler = 2;");
        let values = json!({"CAN.Mode": "CAN_MODE_LOOPBACK", "CAN.BS1": "CAN_BS1_13TQ", "CAN.BS2": "CAN_BS2_2TQ", "CAN.Prescaler": "2", "CAN.SJW": "CAN_SJW_9TQ"});
        assert_eq!(
            from_ioc(&values, F1, "CAN1"),
            json!({"mode": "LOOPBACK", "prescaler": 2, "bs1": 13, "bs2": 2})
        );
        assert_eq!(from_ioc(&json!({}), F4, "CAN1"), json!({}));
        let config = json!({"family": F4, "timerClockHz": 16000000, "peripherals": {"CAN1": p}});
        let keys = ioc_values(&config, F4, "CAN1");
        assert!(
            keys.contains(&("CAN1.CalculateBaudRate".into(), "500000".into())),
            "{keys:?}"
        );
        assert!(
            keys.contains(&("CAN1.CalculateTimeQuantum".into(), "125".into())),
            "{keys:?}"
        );
        assert!(keys.contains(&("CAN1.BS1".into(), "CAN_BS1_13TQ".into())));
    }
}
