//! The regular group of ADC1.

use super::*;

/// F446RE triggers: TIM2 / TIM3 / TIM8 TRGO (rising edge); F103RB: TIM3 TRGO.
pub fn adc_triggers(family: &str) -> Option<&'static [&'static str]> {
    match family {
        F4 => Some(&["SOFTWARE", "T2_TRGO", "T3_TRGO", "T8_TRGO"]),
        F1 => Some(&["SOFTWARE", "T3_TRGO"]),
        _ => None,
    }
}
pub fn adc_tables() -> Value {
    json!({
        "triggers": {F4: adc_triggers(F4), F1: adc_triggers(F1)},
        "labels": {"SOFTWARE": "Regular Conversion launched by software", "T2_TRGO": "Timer 2 Trigger Out event", "T3_TRGO": "Timer 3 Trigger Out event", "T8_TRGO": "Timer 8 Trigger Out event"},
    })
}
/// `T<digit>_TRGO` → the digit.
fn trgo_digit(trigger: &str) -> Option<char> {
    match after_digit(trigger, "T") {
        Some((digit, "_TRGO")) => Some(digit),
        _ => None,
    }
}
/// The timer of a trigger ('T3_TRGO' → 'TIM3'), or `None` for software.
pub fn adc_trigger_timer(trigger: &str) -> Option<String> {
    trgo_digit(trigger).map(|digit| format!("TIM{digit}"))
}
/// `ADC1_IN<digits>` → the channel.
fn adc_channel(function: &str) -> Option<f64> {
    let digits = function.strip_prefix("ADC1_IN")?;
    (!digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit()))
        .then(|| digits.parse().unwrap_or(f64::NAN))
}
/// ADC1 channels that have a pin (ADC1_INn), ascending.
pub fn adc_pin_channels(config: &Value) -> Vec<f64> {
    let mut out: Vec<f64> = pins_of(config)
        .filter_map(|(_, p)| adc_channel(function_of(p)))
        .collect();
    out.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    out
}
fn adc1(config: &Value) -> Option<&Value> {
    present(object(config.get("peripherals"), "ADC1"))
}
/// Channel of each rank: the configured one, else the pins' channels in ascending order (the last one repeats).
pub fn adc_ranks(config: &Value) -> Vec<Value> {
    let p = adc1(config);
    let pins = adc_pin_channels(config);
    let n = match present(p.and_then(|p| p.get("conversions"))) {
        None => 1.0,
        Some(v) => v.as_f64().unwrap_or(0.0),
    };
    let n = if n.is_finite() && n > 0.0 {
        n.trunc() as usize
    } else {
        0
    };
    let ranks = p.and_then(|p| p.get("ranks")).and_then(Value::as_array);
    (0..n.min(1 << 16))
        .map(|i| {
            if let Some(rank) = present(ranks.and_then(|list| list.get(i))) {
                return rank.clone();
            }
            match pins.len() {
                0 => json!(0),
                len => number(pins[i.min(len - 1)]),
            }
        })
        .collect()
}
/// What a checked ADC group adds to the settings: `{conversions?, ranks?, trigger?}`. `already`: the Number Of
/// Conversion the settings have so far.
pub fn validate_adc_group(
    p: &Value,
    already: Option<&Value>,
    family: &str,
) -> Result<Value, String> {
    let mut out = Map::new();
    adc_group_into(p, already, family, &mut out).map(|()| Value::Object(out))
}
/// The same, field by field into `out`: what was checked before a bad field stays in `out` (the caller's settings
/// keep it, as they did when this was JavaScript).
pub fn adc_group_into(
    p: &Value,
    already: Option<&Value>,
    family: &str,
    out: &mut Map<String, Value>,
) -> Result<(), String> {
    let max_channel = if family == F1 { 17.0 } else { 18.0 };
    let mut conversions = present(already).cloned();
    if let Some(value) = p.get("conversions") {
        let n = integer(Some(value))
            .filter(|n| (1.0..=16.0).contains(n))
            .ok_or("ADC1 Number Of Conversion: 1~16 범위의 정수를 입력하세요.")?;
        if n > 1.0 {
            out.insert("conversions".into(), number(n));
            conversions = Some(number(n));
        }
    }
    if let Some(value) = p.get("ranks") {
        let good = value.as_array().filter(|list| {
            list.len() <= 16
                && list.iter().all(|c| {
                    c.is_null()
                        || integer(Some(c)).is_some_and(|c| (0.0..=max_channel).contains(&c))
                })
        });
        let Some(list) = good else {
            return Err(format!(
                "ADC1 Rank: 채널 0~{}을 Rank마다 하나씩 고르세요.",
                js_number(max_channel)
            ));
        };
        let keep = conversions.as_ref().and_then(Value::as_f64).unwrap_or(1.0);
        let keep = if keep.is_finite() && keep > 0.0 {
            keep.trunc() as usize
        } else {
            0
        };
        let mut ranks: Vec<Value> = list.iter().take(keep).cloned().collect();
        while ranks.last().is_some_and(Value::is_null) {
            ranks.pop();
        }
        if ranks.iter().any(|c| !c.is_null()) {
            out.insert("ranks".into(), Value::Array(ranks));
        }
    }
    if let Some(value) = p.get("trigger") {
        let list =
            adc_triggers(family).ok_or_else(|| format!("지원하지 않는 MCU입니다: {family}"))?;
        let trigger = value.as_str().filter(|t| list.contains(t)).ok_or_else(|| {
            format!(
                "ADC1 External Trigger: {} 중에서 고르세요.",
                list.join(" / ")
            )
        })?;
        if trigger != "SOFTWARE" {
            out.insert("trigger".into(), json!(trigger));
        }
    }
    Ok(())
}
pub fn adc_group_problems(config: &Value) -> Vec<String> {
    let mut errors = Vec::new();
    let Some(p) = adc1(config).filter(|p| p.get("enabled").is_some_and(js_truthy)) else {
        return errors;
    };
    let pins = adc_pin_channels(config);
    for (i, rank) in adc_ranks(config).iter().enumerate() {
        let Some(ch) = rank.as_f64() else { continue };
        if ch < 16.0 && !pins.contains(&ch) {
            let ch = js_number(ch);
            errors.push(format!(
                "ADC1 Rank {}: IN{ch} 핀을 ADC1_IN{ch}로 활성화하세요.",
                i + 1
            ));
        }
    }
    let trigger = p.get("trigger").and_then(Value::as_str).unwrap_or("");
    if let Some(timer) = adc_trigger_timer(trigger) {
        let t = object(config.get("peripherals"), &timer);
        let ready = t.is_some_and(|t| {
            t.get("enabled").is_some_and(js_truthy) && t.get("trgo") == Some(&json!("UPDATE"))
        });
        if !ready {
            errors.push(format!("ADC1 External Trigger {trigger}: {timer}를 켜고 Trigger Event Selection(TRGO)을 Update Event로 두어야 변환이 시작됩니다."));
        }
    }
    errors
}
/// .ioc: ADC1.NbrOfConversion, ADC1.Channel-N\#ChannelRegularConversion=ADC_CHANNEL_n, ADC1.ExternalTrigConv.
/// → `{ops: [["set", key, value] | ["delete", key]], internal: [name]}`: what to do to the ADC1 settings, in order.
/// A rank on an internal channel (temperature sensor, VREFINT, VBAT) has no pin and no model here: it is left out, the
/// ranks after it move up, and the names are returned for the import's note.
pub fn adc_group_from_ioc(
    values: &Value,
    family: &str,
    already: Option<&Value>,
) -> Result<Value, String> {
    let mut ops: Vec<Value> = Vec::new();
    let mut conversions: Option<f64> = present(already).and_then(Value::as_f64);
    let n = clock_number(
        ioc_text(values, "ADC1.NbrOfConversion"),
        values.get("ADC1.NbrOfConversion"),
    );
    if n.fract() == 0.0 && n > 1.0 && n <= 16.0 {
        ops.push(json!(["set", "conversions", number(n)]));
        conversions = Some(n);
    }
    #[derive(Clone, PartialEq)]
    enum Rank {
        Hole,
        Channel(f64),
        Internal,
    }
    let mut ranks: Vec<Rank> = Vec::new();
    let mut internal: Vec<String> = Vec::new();
    for (key, value) in values.as_object().into_iter().flatten() {
        let Some(index) = key
            .strip_prefix("ADC1.Channel-")
            .and_then(|rest| {
                rest.strip_suffix("\\#ChannelRegularConversion")
                    .or_else(|| rest.strip_suffix("#ChannelRegularConversion"))
            })
            .filter(|digits| !digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit()))
            .and_then(|digits| digits.parse::<f64>().ok())
        else {
            continue;
        };
        if index >= conversions.unwrap_or(1.0) {
            continue;
        }
        let index = index as usize;
        let text = value.as_str().unwrap_or("");
        let entry = if let Some(ch) = text
            .strip_prefix("ADC_CHANNEL_")
            .filter(|digits| !digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit()))
        {
            Rank::Channel(ch.parse().unwrap_or(f64::NAN))
        } else if ["TEMPSENSOR", "VREFINT", "VBAT"]
            .iter()
            .any(|name| text.starts_with(&format!("ADC_CHANNEL_{name}")))
        {
            internal.push(text.replacen("ADC_CHANNEL_", "", 1));
            Rank::Internal
        } else {
            continue;
        };
        if ranks.len() <= index {
            ranks.resize(index + 1, Rank::Hole);
        }
        ranks[index] = entry;
    }
    if !internal.is_empty() {
        ranks.retain(|rank| *rank != Rank::Internal);
        let left = conversions.unwrap_or(1.0) - internal.len() as f64;
        if left > 1.0 {
            ops.push(json!(["set", "conversions", number(left)]));
        } else {
            ops.push(json!(["delete", "conversions"]));
        }
    }
    if ranks.is_empty() {
        ops.push(json!(["delete", "ranks"]));
    } else {
        let list: Vec<Value> = ranks
            .iter()
            .map(|rank| match rank {
                Rank::Channel(ch) => number(*ch),
                _ => Value::Null,
            })
            .collect();
        ops.push(json!(["set", "ranks", list]));
    }
    if let Some(trigger) = ioc_text(values, "ADC1.ExternalTrigConv")
        .strip_prefix("ADC_EXTERNALTRIGCONV_")
        .filter(|t| trgo_digit(t).is_some())
    {
        let list =
            adc_triggers(family).ok_or_else(|| format!("지원하지 않는 MCU입니다: {family}"))?;
        if list.contains(&trigger) {
            ops.push(json!(["set", "trigger", trigger]));
        }
    }
    Ok(json!({"ops": ops, "internal": internal}))
}
/// JavaScript's `Number(value)` of a .ioc value: NaN when the key is missing or the text is not a number.
fn clock_number(text: &str, value: Option<&Value>) -> f64 {
    if value.is_none() {
        return f64::NAN;
    }
    js_to_number(text)
}
