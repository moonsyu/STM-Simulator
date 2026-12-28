//! The DAC.

use super::*;

pub const DAC_CHANNELS: [&str; 2] = ["OUT1", "OUT2"];
/// DAC_Trigger values in CubeMX's list order.
const DAC_TRIGGERS: [(&str, &str); 9] = [
    ("NONE", "None"),
    ("T6_TRGO", "Timer 6 Trigger Out event"),
    ("T8_TRGO", "Timer 8 Trigger Out event"),
    ("T7_TRGO", "Timer 7 Trigger Out event"),
    ("T5_TRGO", "Timer 5 Trigger Out event"),
    ("T2_TRGO", "Timer 2 Trigger Out event"),
    ("T4_TRGO", "Timer 4 Trigger Out event"),
    ("EXT_IT9", "External line 9"),
    ("SOFTWARE", "Software trigger"),
];
const DAC_WAVES: [(&str, &str); 3] = [
    ("NONE", "Disabled"),
    ("NOISE", "Noise wave generation"),
    ("TRIANGLE", "Triangle wave generation"),
];
fn pairs(list: &[(&str, &str)]) -> Value {
    Value::Object(
        list.iter()
            .map(|(k, v)| (k.to_string(), json!(v)))
            .collect(),
    )
}
pub fn dac_tables() -> Value {
    json!({"channels": DAC_CHANNELS, "triggers": pairs(&DAC_TRIGGERS), "waves": pairs(&DAC_WAVES)})
}
fn is_dac_trigger(name: &str) -> bool {
    DAC_TRIGGERS.iter().any(|(key, _)| *key == name)
}
/// MAMP 0..11: triangle amplitude 2^(n+1)-1 (DAC_TRIANGLEAMPLITUDE_1 .. _4095), noise LFSR bits 0..n unmasked.
pub fn dac_amplitude_name(wave: &str, n: Option<&Value>) -> String {
    let value = match n {
        None => f64::NAN,
        Some(Value::Null) => 0.0,
        Some(v) => v.as_f64().unwrap_or(f64::NAN),
    };
    if wave == "TRIANGLE" {
        format!(
            "DAC_TRIANGLEAMPLITUDE_{}",
            js_number(2f64.powf(value + 1.0) - 1.0)
        )
    } else if n.and_then(Value::as_f64) == Some(0.0) {
        "DAC_LFSRUNMASK_BIT0".into()
    } else {
        format!("DAC_LFSRUNMASK_BITS{}_0", js_display(n))
    }
}
pub fn dac_channel_of(function: &str) -> Option<&'static str> {
    DAC_CHANNELS
        .iter()
        .copied()
        .find(|ch| function.strip_prefix("DAC_") == Some(*ch))
}
fn dac_pin_channels(config: &Value) -> Vec<&'static str> {
    DAC_CHANNELS
        .iter()
        .copied()
        .filter(|ch| pins_of(config).any(|(_, p)| function_of(p) == format!("DAC_{ch}")))
        .collect()
}
/// Checked DAC channels: only what differs from CubeMX's defaults (trigger None, buffer on, no wave) is kept.
/// → the `channels` object, or `None` when nothing is kept.
pub fn validate_dac(p: &Value) -> Result<Option<Value>, String> {
    let Some(channels) = p.get("channels") else {
        return Ok(None);
    };
    let Some(entries) = channels.as_object() else {
        return Err("DAC: 채널 설정을 확인하세요.".into());
    };
    let mut out_channels = Map::new();
    for (ch, c) in entries {
        if !DAC_CHANNELS.contains(&ch.as_str()) || !(c.is_object() || c.is_array()) {
            return Err(format!("DAC {ch}: OUT1 또는 OUT2 채널입니다."));
        }
        let mut out = Map::new();
        if let Some(trigger) = c.get("trigger") {
            let name = trigger
                .as_str()
                .filter(|name| is_dac_trigger(name))
                .ok_or_else(|| {
                    format!(
                        "DAC {ch} Trigger: {} 중에서 고르세요.",
                        DAC_TRIGGERS
                            .iter()
                            .map(|(k, _)| *k)
                            .collect::<Vec<_>>()
                            .join(" / ")
                    )
                })?;
            if name != "NONE" {
                out.insert("trigger".into(), json!(name));
            }
        }
        if let Some(buffer) = c.get("buffer") {
            let on = buffer
                .as_bool()
                .ok_or_else(|| format!("DAC {ch} Output Buffer: true 또는 false입니다."))?;
            if !on {
                out.insert("buffer".into(), json!(false));
            }
        }
        if let Some(wave) = c.get("wave").filter(|wave| *wave != &json!("NONE")) {
            let name = wave
                .as_str()
                .filter(|name| DAC_WAVES.iter().any(|(key, _)| key == name))
                .ok_or_else(|| {
                    format!("DAC {ch} Wave generation: NONE / NOISE / TRIANGLE 중에서 고르세요.")
                })?;
            if !out.contains_key("trigger") {
                return Err(format!(
                    "DAC {ch}: 파형 생성(Noise/Triangle)은 트리거가 있을 때만 씁니다. Trigger를 고르세요."
                ));
            }
            let n = integer(Some(or(c.get("amplitude"), &json!(0))))
                .filter(|n| (0.0..=11.0).contains(n))
                .ok_or_else(|| format!("DAC {ch} 진폭(MAMP): 0~11입니다."))?;
            out.insert("wave".into(), json!(name));
            out.insert("amplitude".into(), number(n));
        }
        if !out.is_empty() {
            out_channels.insert(ch.clone(), Value::Object(out));
        }
    }
    Ok((!out_channels.is_empty()).then_some(Value::Object(out_channels)))
}
pub fn dac_problems(config: &Value) -> Vec<String> {
    let Some(d) = present(object(config.get("peripherals"), "DAC"))
        .filter(|d| d.get("enabled").is_some_and(js_truthy))
    else {
        return Vec::new();
    };
    let on = dac_pin_channels(config);
    if on.is_empty() {
        return vec!["DAC: 출력 핀(PA4 DAC_OUT1 또는 PA5 DAC_OUT2)을 활성화하세요.".into()];
    }
    d.get("channels")
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
        .filter(|(ch, _)| !on.contains(&ch.as_str()))
        .map(|(ch, _)| {
            format!(
                "DAC {ch}: 설정이 있지만 {} 핀이 DAC_{ch}가 아닙니다.",
                if ch == "OUT1" { "PA4" } else { "PA5" }
            )
        })
        .collect()
}
/// MX_DAC_Init body after `hdac.Instance = DAC;` (CubeMX order: HAL_DAC_Init, then each channel and its wave).
pub fn dac_init_lines(config: &Value) -> Vec<String> {
    let d = object(config.get("peripherals"), "DAC");
    let mut lines = vec![
        "  DAC_ChannelConfTypeDef sConfig = {0};".to_string(),
        "  if (HAL_DAC_Init(&hdac) != HAL_OK) Error_Handler();".to_string(),
    ];
    let empty = json!({});
    for ch in dac_pin_channels(config) {
        let c = or(object(object(d, "channels"), ch), &empty);
        let n = &ch[3..];
        lines.push(format!(
            "  sConfig.DAC_Trigger = DAC_TRIGGER_{};",
            js_display(Some(or(c.get("trigger"), &json!("NONE"))))
        ));
        lines.push(format!(
            "  sConfig.DAC_OutputBuffer = DAC_OUTPUTBUFFER_{};",
            if c.get("buffer") == Some(&json!(false)) {
                "DISABLE"
            } else {
                "ENABLE"
            }
        ));
        lines.push(format!(
            "  if (HAL_DAC_ConfigChannel(&hdac, &sConfig, DAC_CHANNEL_{n}) != HAL_OK) Error_Handler();"
        ));
        if c.get("wave").is_some_and(js_truthy) {
            let wave = js_display(c.get("wave"));
            lines.push(format!(
                "  if (HAL_DACEx_{}WaveGenerate(&hdac, DAC_CHANNEL_{n}, {}) != HAL_OK) Error_Handler();",
                if wave == "TRIANGLE" { "Triangle" } else { "Noise" },
                dac_amplitude_name(&wave, c.get("amplitude"))
            ));
        }
    }
    lines
}
/// The run of word characters (`\w+`) at the start of `text`.
pub(super) fn word(text: &str) -> &str {
    let end = text
        .char_indices()
        .find(|(_, c)| !(c.is_ascii_alphanumeric() || *c == '_'))
        .map_or(text.len(), |(i, _)| i);
    &text[..end]
}
pub(super) fn digits(text: &str) -> &str {
    let end = text
        .char_indices()
        .find(|(_, c)| !c.is_ascii_digit())
        .map_or(text.len(), |(i, _)| i);
    &text[..end]
}
/// DAC settings from CubeMX .ioc keys: DAC.DAC_Trigger (OUT1), DAC.DAC_Trigger2 (OUT2), output buffer and wave keys.
/// → the `channels` object, or `None`.
pub fn dac_from_ioc(values: &Value) -> Option<Value> {
    let mut channels = Map::new();
    for (ch, suffix) in [("OUT1", ""), ("OUT2", "2")] {
        // The channel's own keys: `DAC.<word>` ending with 2 for OUT2, not ending with 2 for OUT1.
        let own: Vec<&str> = values
            .as_object()
            .into_iter()
            .flatten()
            .filter(|(key, _)| {
                key.strip_prefix("DAC.").is_some_and(|rest| {
                    word(rest).len() == rest.len() && rest.ends_with('2') == (suffix == "2")
                })
            })
            .map(|(_, value)| value.as_str().unwrap_or(""))
            .collect();
        let own = own.join(" ");
        let mut c = Map::new();
        let trigger = ioc_text(values, &format!("DAC.DAC_Trigger{suffix}"))
            .find("DAC_TRIGGER_")
            .map(|at| {
                word(
                    &ioc_text(values, &format!("DAC.DAC_Trigger{suffix}"))
                        [at + "DAC_TRIGGER_".len()..],
                )
            })
            .filter(|name| !name.is_empty() && is_dac_trigger(name) && *name != "NONE");
        if let Some(name) = trigger {
            c.insert("trigger".into(), json!(name));
        }
        if own.contains("DAC_OUTPUTBUFFER_DISABLE") {
            c.insert("buffer".into(), json!(false));
        }
        let triangle = own
            .match_indices("DAC_TRIANGLEAMPLITUDE_")
            .map(|(at, key)| digits(&own[at + key.len()..]))
            .find(|found| !found.is_empty());
        // DAC_LFSRUNMASK_BITS<n>_0 or DAC_LFSRUNMASK_BIT0: the first place either is.
        let noise: Option<Option<&str>> =
            own.match_indices("DAC_LFSRUNMASK_BIT")
                .find_map(|(at, key)| {
                    let rest = &own[at + key.len()..];
                    if let Some(bits) = rest.strip_prefix('S') {
                        let found = digits(bits);
                        if !found.is_empty() && bits[found.len()..].starts_with("_0") {
                            return Some(Some(found));
                        }
                    }
                    rest.starts_with('0').then_some(None)
                });
        if trigger.is_some() {
            if let Some(found) = triangle {
                let amplitude = (found.parse::<f64>().unwrap_or(f64::NAN) + 1.0).log2();
                let amplitude = ((amplitude + 0.5).floor() - 1.0).max(0.0);
                c.insert("wave".into(), json!("TRIANGLE"));
                c.insert("amplitude".into(), number(amplitude));
            } else if noise.is_some() || own.contains("NOISE") {
                let amplitude = noise
                    .flatten()
                    .map_or(0.0, |found| found.parse::<f64>().unwrap_or(f64::NAN));
                c.insert("wave".into(), json!("NOISE"));
                c.insert("amplitude".into(), number(amplitude));
            }
        }
        if !c.is_empty() {
            channels.insert(ch.into(), Value::Object(c));
        }
    }
    (!channels.is_empty()).then_some(Value::Object(channels))
}
