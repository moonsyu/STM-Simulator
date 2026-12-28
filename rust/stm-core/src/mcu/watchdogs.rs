//! The independent and the window watchdog.

use super::*;

pub const IWDG_PRESCALERS: [f64; 7] = [4.0, 8.0, 16.0, 32.0, 64.0, 128.0, 256.0];
pub const WWDG_PRESCALERS: [f64; 4] = [1.0, 2.0, 4.0, 8.0];
pub fn lsi_hz(family: &str) -> f64 {
    if family == F1 {
        40_000.0
    } else {
        32_000.0
    }
}
/// APB1 clock: from the Clock tab, otherwise from the single APB1 timer clock (APB1 is divided above 45 / 36 MHz).
/// `None`: the project has neither.
pub fn pclk1_hz(config: &Value) -> Option<f64> {
    let family = text(config, "family");
    if let Some(tree) = config.get("clock").filter(|tree| js_truthy(tree)) {
        let tree = tree.as_object().cloned().unwrap_or_default();
        return Some(clock::frequencies(&family, &tree).pclk1);
    }
    let hz = config.get("timerClockHz").and_then(Value::as_f64)?;
    let max = if family == F1 { 36e6 } else { 45e6 };
    Some(if hz > max { hz / 2.0 } else { hz })
}
fn ranged(value: &Value, min: f64, max: f64, label: &str) -> Result<Value, String> {
    integer(Some(value))
        .filter(|v| (min..=max).contains(v))
        .map(number)
        .ok_or_else(|| {
            format!(
                "{label}: {}~{} 범위의 정수를 입력하세요.",
                js_number(min),
                js_number(max)
            )
        })
}
fn one_of(value: &Value, list: &[f64], label: &str) -> Result<Value, String> {
    if value.as_f64().is_some_and(|v| list.contains(&v)) {
        Ok(value.clone())
    } else {
        Err(format!(
            "{label}: {} 중에서 고르세요.",
            list.iter()
                .map(|v| js_number(*v))
                .collect::<Vec<_>>()
                .join(" / ")
        ))
    }
}
/// → `{prescaler, reload}` (the caller keeps `enabled`).
pub fn validate_iwdg(p: &Value) -> Result<Value, String> {
    let prescaler = one_of(
        or(p.get("prescaler"), &json!(4)),
        &IWDG_PRESCALERS,
        "IWDG Prescaler",
    )?;
    let reload = or(p.get("reload"), &json!(4095)).clone();
    ranged(&reload, 0.0, 4095.0, "IWDG Down-counter reload value")?;
    Ok(json!({"prescaler": prescaler, "reload": reload}))
}
/// → `{prescaler, window, counter, ewi?}`.
pub fn validate_wwdg(p: &Value) -> Result<Value, String> {
    let prescaler = one_of(
        or(p.get("prescaler"), &json!(1)),
        &WWDG_PRESCALERS,
        "WWDG Prescaler",
    )?;
    let window = or(p.get("window"), &json!(64)).clone();
    let counter = or(p.get("counter"), &json!(64)).clone();
    ranged(&window, 64.0, 127.0, "WWDG Window value")?;
    ranged(&counter, 64.0, 127.0, "WWDG Free-running downcounter value")?;
    let mut out = json!({"prescaler": prescaler, "window": window, "counter": counter});
    if let Some(ewi) = p.get("ewi") {
        let on = ewi
            .as_bool()
            .ok_or("WWDG Early wakeup interrupt: true 또는 false입니다.")?;
        if on {
            out["ewi"] = json!(true);
        }
    }
    Ok(out)
}
pub(super) fn num(value: &Value, key: &str) -> f64 {
    to_num(value.get(key))
}
/// IWDG timeout in ms: (Reload + 1) × Prescaler / LSI.
pub fn iwdg_timeout_ms(p: &Value, family: &str) -> f64 {
    // `reload + 1` of a text joins the two (the settings are numbers once they are checked).
    let reload_plus_one = match p.get("reload") {
        Some(Value::String(s)) => js_to_number(&format!("{s}1")),
        other => to_num(other) + 1.0,
    };
    reload_plus_one * num(p, "prescaler") / lsi_hz(family) * 1000.0
}
/// WWDG timing in ms: one count, the earliest allowed refresh after a refresh, and the reset.
pub fn wwdg_timing(p: &Value, config: &Value) -> Value {
    let tick = 4096.0 * num(p, "prescaler") / pclk1_hz(config).unwrap_or(f64::NAN) * 1000.0;
    let open = (num(p, "counter") - num(p, "window")).max(0.0) * tick;
    // Math.max(0, NaN) is NaN.
    let open = if (num(p, "counter") - num(p, "window")).is_nan() {
        f64::NAN
    } else {
        open
    };
    json!({"tickMs": tick, "openMs": open, "resetMs": (num(p, "counter") - 63.0) * tick})
}
pub fn iwdg_init_lines(p: &Value) -> Vec<String> {
    vec![
        "  hiwdg.Instance = IWDG;".into(),
        format!(
            "  hiwdg.Init.Prescaler = IWDG_PRESCALER_{};",
            js_display(p.get("prescaler"))
        ),
        format!("  hiwdg.Init.Reload = {};", js_display(p.get("reload"))),
        "  if (HAL_IWDG_Init(&hiwdg) != HAL_OK) Error_Handler();".into(),
    ]
}
pub fn wwdg_init_lines(p: &Value) -> Vec<String> {
    vec![
        format!(
            "  hwwdg.Init.Prescaler = WWDG_PRESCALER_{};",
            js_display(p.get("prescaler"))
        ),
        format!("  hwwdg.Init.Window = {};", js_display(p.get("window"))),
        format!("  hwwdg.Init.Counter = {};", js_display(p.get("counter"))),
        format!(
            "  hwwdg.Init.EWIMode = WWDG_EWI_{};",
            if p.get("ewi").is_some_and(js_truthy) {
                "ENABLE"
            } else {
                "DISABLE"
            }
        ),
        "  if (HAL_WWDG_Init(&hwwdg) != HAL_OK) Error_Handler();".into(),
    ]
}
/// The digits after `key` in a .ioc value (`IWDG_PRESCALER_32` → 32), or the default when the key is not there.
fn named_number(text: &str, key: &str, default: f64) -> f64 {
    text.match_indices(key)
        .map(|(at, _)| digits(&text[at + key.len()..]))
        .find(|found| !found.is_empty())
        .map_or(default, |found| found.parse().unwrap_or(f64::NAN))
}
/// CubeMX .ioc keys: IWDG.Prescaler=IWDG_PRESCALER_32, IWDG.Reload=…
pub fn iwdg_from_ioc(values: &Value) -> Value {
    let prescaler = named_number(ioc_text(values, "IWDG.Prescaler"), "IWDG_PRESCALER_", 4.0);
    json!({
        "enabled": true,
        "prescaler": number(if IWDG_PRESCALERS.contains(&prescaler) { prescaler } else { 4.0 }),
        "reload": ioc_number(values, "IWDG.Reload", 4095),
    })
}
/// WWDG.Prescaler, WWDG.Window, WWDG.Counter, WWDG.EWIMode.
pub fn wwdg_from_ioc(values: &Value) -> Value {
    let prescaler = named_number(ioc_text(values, "WWDG.Prescaler"), "WWDG_PRESCALER_", 1.0);
    let mut out = json!({
        "enabled": true,
        "prescaler": number(if WWDG_PRESCALERS.contains(&prescaler) { prescaler } else { 1.0 }),
        "window": ioc_number(values, "WWDG.Window", 64),
        "counter": ioc_number(values, "WWDG.Counter", 64),
    });
    if ioc_text(values, "WWDG.EWIMode").contains("ENABLE") {
        out["ewi"] = json!(true);
    }
    out
}
