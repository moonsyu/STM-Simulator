//! The RTC: clock source, prescalers, time, date and alarms.

use super::*;

pub const RTC_WEEKDAYS: [&str; 7] = [
    "MONDAY",
    "TUESDAY",
    "WEDNESDAY",
    "THURSDAY",
    "FRIDAY",
    "SATURDAY",
    "SUNDAY",
];
pub const RTC_MONTHS: [&str; 12] = [
    "JANUARY",
    "FEBRUARY",
    "MARCH",
    "APRIL",
    "MAY",
    "JUNE",
    "JULY",
    "AUGUST",
    "SEPTEMBER",
    "OCTOBER",
    "NOVEMBER",
    "DECEMBER",
];
/// RTCEx wakeup clock (F4): RTCCLK/16, /8, /4, /2 or ck_spre (1 Hz) with a 16-bit counter.
const RTC_WAKEUP_CLOCKS: [(&str, f64); 5] = [
    ("RTCCLK_DIV16", 16.0),
    ("RTCCLK_DIV8", 8.0),
    ("RTCCLK_DIV4", 4.0),
    ("RTCCLK_DIV2", 2.0),
    ("CK_SPRE_16BITS", 0.0),
];
const DAYS_IN: [f64; 12] = [
    31.0, 29.0, 31.0, 30.0, 31.0, 30.0, 31.0, 31.0, 30.0, 31.0, 30.0, 31.0,
];
pub fn rtc_tables() -> Value {
    json!({
        "clocks": {"LSE": "LSE 32.768 kHz 크리스털 (NUCLEO X2)", "LSI": "LSI 내부 RC (F446 32 kHz · F103 40 kHz)"},
        "lsi": {F4: 32000, F1: 40000},
        "weekdays": RTC_WEEKDAYS,
        "months": RTC_MONTHS,
        "wakeupClocks": Value::Object(RTC_WAKEUP_CLOCKS.iter().map(|(k, v)| (k.to_string(), number(*v))).collect()),
    })
}
pub fn rtc_defaults() -> Value {
    json!({"enabled": false, "clockSource": "LSE", "time": {"hours": 0, "minutes": 0, "seconds": 0}, "date": {"weekDay": 1, "month": 1, "date": 1, "year": 0}})
}
/// Asynchronous / synchronous prescalers for a 1 Hz calendar (F4: (A+1)(S+1) = RTC clock).
pub fn rtc_prescalers(family: &str, source: &str) -> Value {
    if source == "LSI" && family != F1 {
        json!({"asynch": 127, "synch": 249})
    } else {
        json!({"asynch": 127, "synch": 255})
    }
}
pub fn rtc_clock_hz(family: &str, source: &str) -> f64 {
    if source != "LSI" {
        32_768.0
    } else if family == F1 {
        40_000.0
    } else {
        32_000.0
    }
}
/// A checked copy of the project's RTC settings without `enabled` (the caller keeps it), or the reason it is refused.
pub fn validate_rtc(p: &Value, family: &str) -> Result<Value, String> {
    let f1 = family == F1;
    let int = |value: &Value, min: f64, max: f64, label: &str| -> Result<Value, String> {
        integer(Some(value))
            .filter(|v| (min..=max).contains(v))
            .map(number)
            .ok_or_else(|| {
                format!(
                    "RTC {label}: {}~{} 범위의 정수를 입력하세요.",
                    js_number(min),
                    js_number(max)
                )
            })
    };
    let mut q = Map::new();
    let source = or(p.get("clockSource"), &json!("LSE")).clone();
    if !matches!(source.as_str(), Some("LSE") | Some("LSI")) {
        return Err("RTC 클록 원본은 LSE 또는 LSI입니다.".into());
    }
    q.insert("clockSource".into(), source);
    let twelve = p.get("hourFormat") == Some(&json!(12));
    if let Some(format) = p.get("hourFormat") {
        if !matches!(format.as_f64(), Some(v) if v == 12.0 || v == 24.0) {
            return Err("RTC Hour Format은 24 또는 12입니다.".into());
        }
    }
    if twelve {
        if f1 {
            return Err("RTC: STM32F103의 RTC는 초 카운터라 12시간 형식이 없습니다.".into());
        }
        q.insert("hourFormat".into(), json!(12));
    }
    let zero = json!(0);
    let clock_of = |t: Option<&Value>, label: &str| -> Result<Map<String, Value>, String> {
        let t = t.filter(|t| !t.is_null());
        let field = |key: &str| or(t.and_then(|t| t.get(key)), &zero).clone();
        let mut out = Map::new();
        out.insert(
            "hours".into(),
            int(
                &field("hours"),
                if twelve { 1.0 } else { 0.0 },
                if twelve { 12.0 } else { 23.0 },
                &format!("{label} Hours"),
            )?,
        );
        out.insert(
            "minutes".into(),
            int(&field("minutes"), 0.0, 59.0, &format!("{label} Minutes"))?,
        );
        out.insert(
            "seconds".into(),
            int(&field("seconds"), 0.0, 59.0, &format!("{label} Seconds"))?,
        );
        if twelve && t.and_then(|t| t.get("hours")).is_none() {
            out.insert("hours".into(), json!(12));
        }
        if twelve && t.and_then(|t| t.get("pm")).is_some_and(js_truthy) {
            out.insert("pm".into(), json!(true));
        }
        Ok(out)
    };
    q.insert(
        "time".into(),
        Value::Object(clock_of(p.get("time"), "Time")?),
    );
    let empty = json!({});
    let dt = or(p.get("date"), &empty);
    let part = |key: &str, default: i64| or(dt.get(key), &json!(default)).clone();
    let week_day = int(&part("weekDay", 1), 1.0, 7.0, "Week Day")?;
    let month = int(&part("month", 1), 1.0, 12.0, "Month")?;
    let date = int(&part("date", 1), 1.0, 31.0, "Date")?;
    let year = int(&part("year", 0), 0.0, 99.0, "Year")?;
    let (m, d, y) = (
        month.as_f64().unwrap(),
        date.as_f64().unwrap(),
        year.as_f64().unwrap(),
    );
    if d > DAYS_IN[m as usize - 1] || (m == 2.0 && d == 29.0 && y % 4.0 != 0.0) {
        return Err(format!(
            "RTC Date: 20{:02}년 {}월에는 {}일이 없습니다.",
            y as i64, m as i64, d as i64
        ));
    }
    q.insert(
        "date".into(),
        json!({"weekDay": week_day, "month": month, "date": date, "year": year}),
    );
    const MASKS: [&str; 4] = ["maskDateWeekDay", "maskHours", "maskMinutes", "maskSeconds"];
    if let Some(a) = p
        .get("alarm")
        .filter(|a| a.get("enabled").is_some_and(js_truthy))
    {
        let mut out = Map::new();
        out.insert("enabled".into(), json!(true));
        for (key, value) in clock_of(Some(a), "Alarm A")? {
            out.insert(key, value);
        }
        if !f1 {
            for key in MASKS {
                if let Some(mask) = a.get(key).filter(|mask| js_truthy(mask)) {
                    if mask != &json!(true) {
                        return Err(format!("RTC Alarm A {key}: true 또는 false입니다."));
                    }
                    out.insert(key.into(), json!(true));
                }
            }
            out.insert(
                "date".into(),
                int(or(a.get("date"), &json!(1)), 1.0, 31.0, "Alarm A Date")?,
            );
        } else if MASKS.iter().chain(["date"].iter()).any(|key| {
            a.get(key).is_some_and(|value| {
                value != &json!(false) && !(*key == "date" && value.as_f64() == Some(1.0))
            })
        }) {
            return Err(
                "RTC: STM32F103의 알람은 시·분·초가 같을 때 한 번 울립니다(마스크·날짜 없음)."
                    .into(),
            );
        }
        q.insert("alarm".into(), Value::Object(out));
    }
    if let Some(w) = p
        .get("wakeUp")
        .filter(|w| w.get("enabled").is_some_and(js_truthy))
    {
        if f1 {
            return Err("RTC: STM32F103에는 WakeUp 타이머가 없습니다(초 인터럽트 HAL_RTCEx_SetSecond_IT를 쓰세요).".into());
        }
        let clock_name = or(w.get("clock"), &json!("CK_SPRE_16BITS")).clone();
        if !clock_name
            .as_str()
            .is_some_and(|name| RTC_WAKEUP_CLOCKS.iter().any(|(key, _)| *key == name))
        {
            return Err(format!(
                "RTC WakeUp Clock: {} 중에서 고르세요.",
                RTC_WAKEUP_CLOCKS
                    .iter()
                    .map(|(k, _)| *k)
                    .collect::<Vec<_>>()
                    .join(" / ")
            ));
        }
        let counter = int(or(w.get("counter"), &zero), 0.0, 65535.0, "WakeUp Counter")?;
        q.insert(
            "wakeUp".into(),
            json!({"enabled": true, "clock": clock_name, "counter": counter}),
        );
    }
    Ok(Value::Object(q))
}
/// Wakeup period in seconds: (counter + 1) ticks of RTCCLK/n or of the 1 Hz ck_spre. `None` without a wakeup timer.
pub fn rtc_wakeup_seconds(rtc: &Value, family: &str) -> Option<f64> {
    let w = rtc.get("wakeUp").filter(|w| js_truthy(w))?;
    let div = RTC_WAKEUP_CLOCKS
        .iter()
        .find(|(key, _)| w.get("clock").and_then(Value::as_str) == Some(*key))
        .map(|(_, div)| *div);
    let source = rtc.get("clockSource").and_then(Value::as_str).unwrap_or("");
    let scale = match div {
        Some(div) if div != 0.0 => div / rtc_clock_hz(family, source),
        _ => 1.0,
    };
    Some((num(w, "counter") + 1.0) * scale)
}
/// A value as CubeMX's BCD literal (`0x23` for 23).
pub(super) fn bcd(value: Option<&Value>) -> String {
    let n = value.and_then(Value::as_f64).unwrap_or(f64::NAN);
    let int32 = |v: f64| {
        if v.is_finite() {
            v.trunc() as i64 as i32
        } else {
            0
        }
    };
    let packed = (int32((n / 10.0).floor()) << 4) | int32(n % 10.0);
    if packed < 0 {
        format!("0x-{:X}", -(packed as i64))
    } else {
        format!("0x{packed:X}")
    }
}
/// MX_RTC_Init body lines (CubeMX order, with the clock part CubeMX puts in HAL_RTC_MspInit / SystemClock_Config).
pub fn rtc_init_lines(config: &Value) -> Vec<String> {
    let empty = json!({});
    let rtc = or(object(config.get("peripherals"), "RTC"), &empty);
    let family = text(config, "family");
    let f1 = family == F1;
    let twelve = rtc.get("hourFormat") == Some(&json!(12));
    let src = js_display(rtc.get("clockSource"));
    let nvic_on = |irq: &str| {
        object(config.get("nvic"), irq)
            .and_then(|line| line.get("enabled"))
            .is_some_and(js_truthy)
    };
    let time = or(rtc.get("time"), &empty);
    let date = or(rtc.get("date"), &empty);
    let alarm = rtc.get("alarm").filter(|a| js_truthy(a));
    let format_of = |t: &Value| {
        if t.get("pm").is_some_and(js_truthy) {
            "PM"
        } else {
            "AM"
        }
    };
    let mut lines: Vec<String> = vec![
        format!(
            "  /* RTC clock: {} */",
            if src == "LSE" {
                "LSE 32.768 kHz crystal (X2 on the NUCLEO)".to_string()
            } else {
                format!(
                    "LSI {} kHz RC",
                    js_number(rtc_clock_hz(&family, "LSI") / 1000.0)
                )
            }
        ),
        "  RCC_OscInitTypeDef osc = {0};".into(),
        format!("  osc.OscillatorType = RCC_OSCILLATORTYPE_{src};"),
        format!("  osc.{src}State = RCC_{src}_ON;"),
        "  osc.PLL.PLLState = RCC_PLL_NONE;".into(),
        "  if (HAL_RCC_OscConfig(&osc) != HAL_OK) Error_Handler();".into(),
        "  RCC_PeriphCLKInitTypeDef periph = {0};".into(),
        "  periph.PeriphClockSelection = RCC_PERIPHCLK_RTC;".into(),
        format!("  periph.RTCClockSelection = RCC_RTCCLKSOURCE_{src};"),
        "  if (HAL_RCCEx_PeriphCLKConfig(&periph) != HAL_OK) Error_Handler();".into(),
    ];
    if f1 {
        lines.extend([
            "  __HAL_RCC_PWR_CLK_ENABLE();".to_string(),
            "  HAL_PWR_EnableBkUpAccess();".into(),
            "  __HAL_RCC_BKP_CLK_ENABLE();".into(),
        ]);
    }
    let date_name = if f1 { "DateToUpdate" } else { "sDate" };
    lines.push("  __HAL_RCC_RTC_ENABLE();".into());
    lines.push("  RTC_TimeTypeDef sTime = {0};".into());
    lines.push(format!("  RTC_DateTypeDef {date_name} = {{0}};"));
    if alarm.is_some() {
        lines.push("  RTC_AlarmTypeDef sAlarm = {0};".into());
    }
    lines.push("  hrtc.Instance = RTC;".into());
    if f1 {
        lines.push("  hrtc.Init.AsynchPrediv = RTC_AUTO_1_SECOND;".into());
        lines.push("  hrtc.Init.OutPut = RTC_OUTPUTSOURCE_NONE;".into());
    } else {
        let prescalers = rtc_prescalers(&family, &src);
        lines.push(format!(
            "  hrtc.Init.HourFormat = RTC_HOURFORMAT_{};",
            if twelve { 12 } else { 24 }
        ));
        lines.push(format!(
            "  hrtc.Init.AsynchPrediv = {};",
            prescalers["asynch"]
        ));
        lines.push(format!(
            "  hrtc.Init.SynchPrediv = {};",
            prescalers["synch"]
        ));
        lines.push("  hrtc.Init.OutPut = RTC_OUTPUT_DISABLE;".into());
        lines.push("  hrtc.Init.OutPutPolarity = RTC_OUTPUT_POLARITY_HIGH;".into());
        lines.push("  hrtc.Init.OutPutType = RTC_OUTPUT_TYPE_OPENDRAIN;".into());
    }
    lines.push("  if (HAL_RTC_Init(&hrtc) != HAL_OK) Error_Handler();".into());
    lines.push(format!("  sTime.Hours = {};", bcd(time.get("hours"))));
    lines.push(format!("  sTime.Minutes = {};", bcd(time.get("minutes"))));
    lines.push(format!("  sTime.Seconds = {};", bcd(time.get("seconds"))));
    if !f1 {
        if twelve {
            lines.push(format!(
                "  sTime.TimeFormat = RTC_HOURFORMAT12_{};",
                format_of(time)
            ));
        }
        lines.push("  sTime.DayLightSaving = RTC_DAYLIGHTSAVING_NONE;".into());
        lines.push("  sTime.StoreOperation = RTC_STOREOPERATION_RESET;".into());
    }
    lines.push(
        "  if (HAL_RTC_SetTime(&hrtc, &sTime, RTC_FORMAT_BCD) != HAL_OK) Error_Handler();".into(),
    );
    let named = |list: &[&str], value: Option<&Value>| -> String {
        value
            .and_then(Value::as_f64)
            .filter(|v| v.fract() == 0.0 && *v >= 1.0 && *v <= list.len() as f64)
            .map_or("undefined".into(), |v| list[v as usize - 1].to_string())
    };
    lines.push(format!(
        "  {date_name}.WeekDay = RTC_WEEKDAY_{};",
        named(&RTC_WEEKDAYS, date.get("weekDay"))
    ));
    lines.push(format!(
        "  {date_name}.Month = RTC_MONTH_{};",
        named(&RTC_MONTHS, date.get("month"))
    ));
    lines.push(format!("  {date_name}.Date = {};", bcd(date.get("date"))));
    lines.push(format!("  {date_name}.Year = {};", bcd(date.get("year"))));
    lines.push(format!(
        "  if (HAL_RTC_SetDate(&hrtc, &{date_name}, RTC_FORMAT_BCD) != HAL_OK) Error_Handler();"
    ));
    if let Some(a) = alarm {
        lines.push(format!(
            "  sAlarm.AlarmTime.Hours = {};",
            bcd(a.get("hours"))
        ));
        lines.push(format!(
            "  sAlarm.AlarmTime.Minutes = {};",
            bcd(a.get("minutes"))
        ));
        lines.push(format!(
            "  sAlarm.AlarmTime.Seconds = {};",
            bcd(a.get("seconds"))
        ));
        if !f1 {
            let masks: Vec<String> = [
                ("maskDateWeekDay", "DATEWEEKDAY"),
                ("maskHours", "HOURS"),
                ("maskMinutes", "MINUTES"),
                ("maskSeconds", "SECONDS"),
            ]
            .iter()
            .filter(|(key, _)| a.get(*key).is_some_and(js_truthy))
            .map(|(_, name)| format!("RTC_ALARMMASK_{name}"))
            .collect();
            if twelve {
                lines.push(format!(
                    "  sAlarm.AlarmTime.TimeFormat = RTC_HOURFORMAT12_{};",
                    format_of(a)
                ));
            }
            lines.push("  sAlarm.AlarmTime.SubSeconds = 0;".into());
            lines.push("  sAlarm.AlarmTime.DayLightSaving = RTC_DAYLIGHTSAVING_NONE;".into());
            lines.push("  sAlarm.AlarmTime.StoreOperation = RTC_STOREOPERATION_RESET;".into());
            lines.push(format!(
                "  sAlarm.AlarmMask = {};",
                if masks.is_empty() {
                    "RTC_ALARMMASK_NONE".to_string()
                } else {
                    masks.join(" | ")
                }
            ));
            lines.push("  sAlarm.AlarmSubSecondMask = RTC_ALARMSUBSECONDMASK_ALL;".into());
            lines.push("  sAlarm.AlarmDateWeekDaySel = RTC_ALARMDATEWEEKDAYSEL_DATE;".into());
            lines.push(format!(
                "  sAlarm.AlarmDateWeekDay = {};",
                bcd(a.get("date"))
            ));
        }
        lines.push("  sAlarm.Alarm = RTC_ALARM_A;".into());
        lines.push(format!(
            "  if (HAL_RTC_SetAlarm{}(&hrtc, &sAlarm, RTC_FORMAT_BCD) != HAL_OK) Error_Handler();",
            if nvic_on("RTC_Alarm_IRQn") { "_IT" } else { "" }
        ));
    }
    if let Some(w) = rtc.get("wakeUp").filter(|w| js_truthy(w)) {
        lines.push(format!(
            "  if (HAL_RTCEx_SetWakeUpTimer{}(&hrtc, {}, RTC_WAKEUPCLOCK_{}) != HAL_OK) Error_Handler();",
            if nvic_on("RTC_WKUP_IRQn") { "_IT" } else { "" },
            js_display(w.get("counter")),
            js_display(w.get("clock"))
        ));
    }
    lines
}
/// RTC settings from CubeMX .ioc keys (RTC.Hours, RTC.WeekDay, RTC.Hours_A, RTC.WakeUpCounter,
/// RCC.RTCClockSelection, VP_RTC_*). Numbers are left for the caller's reader (`NUMBER`).
pub fn rtc_from_ioc(values: &Value, family: &str) -> Value {
    let f1 = family == F1;
    let lse = ioc_text(values, "RCC.RTCClockSelection").contains("LSE")
        || values.get("RCC.RTCFreq_Value") == Some(&json!("32768"));
    let mut q = Map::new();
    q.insert("enabled".into(), json!(true));
    q.insert("clockSource".into(), json!(if lse { "LSE" } else { "LSI" }));
    let twelve = values.get("RTC.HourFormat") == Some(&json!("RTC_HOURFORMAT_12")) && !f1;
    if twelve {
        q.insert("hourFormat".into(), json!(12));
    }
    let time = |suffix: &str| -> Map<String, Value> {
        let mut t = Map::new();
        t.insert(
            "hours".into(),
            ioc_number(
                values,
                &format!("RTC.Hours{suffix}"),
                if twelve { 12 } else { 0 },
            ),
        );
        t.insert(
            "minutes".into(),
            ioc_number(values, &format!("RTC.Minutes{suffix}"), 0),
        );
        t.insert(
            "seconds".into(),
            ioc_number(values, &format!("RTC.Seconds{suffix}"), 0),
        );
        if twelve && ioc_text(values, &format!("RTC.TimeFormat{suffix}")).contains("PM") {
            t.insert("pm".into(), json!(true));
        }
        t
    };
    q.insert("time".into(), Value::Object(time("")));
    // `_NAME` at the end of the value, in capitals: its place in the list, from 1.
    let named = |key: &str, list: &[&str]| -> usize {
        let text = ioc_text(values, key);
        let capitals = text
            .chars()
            .rev()
            .take_while(char::is_ascii_uppercase)
            .count();
        let name = &text[text.len() - capitals..];
        if capitals == 0 || !text[..text.len() - capitals].ends_with('_') {
            return 1;
        }
        list.iter()
            .position(|item| *item == name)
            .map_or(1, |i| i + 1)
    };
    q.insert(
        "date".into(),
        json!({
            "weekDay": named("RTC.WeekDay", &RTC_WEEKDAYS),
            "month": named("RTC.Month", &RTC_MONTHS),
            "date": ioc_number(values, "RTC.Date", 1),
            "year": ioc_number(values, "RTC.Year", 0),
        }),
    );
    let set = |key: &str| values.get(key).is_some_and(js_truthy);
    if set("VP_RTC_VS_RTC_Alarm_A_Intern.Mode")
        || values.get("RTC.Alarm") == Some(&json!("RTC_ALARM_A"))
    {
        let mut alarm = Map::new();
        alarm.insert("enabled".into(), json!(true));
        for (key, value) in time("_A") {
            alarm.insert(key, value);
        }
        if !f1 {
            // RTC.AlarmMaskDateWeekDay=RTC_ALARMMASK_DATEWEEKDAY, …: every RTC.AlarmMask* value names its mask.
            let masks: Vec<&str> = values
                .as_object()
                .into_iter()
                .flatten()
                .filter(|(key, _)| key.starts_with("RTC.AlarmMask"))
                .map(|(_, value)| value.as_str().unwrap_or(""))
                .collect();
            let masks = masks.join(" ");
            for (key, name) in [
                ("maskDateWeekDay", "DATEWEEKDAY"),
                ("maskHours", "HOURS"),
                ("maskMinutes", "MINUTES"),
                ("maskSeconds", "SECONDS"),
            ] {
                if masks.contains(&format!("RTC_ALARMMASK_{name}"))
                    || masks.contains("RTC_ALARMMASK_ALL")
                {
                    alarm.insert(key.into(), json!(true));
                }
            }
            let key = if present(values.get("RTC.AlarmDateWeekDay")).is_some() {
                "RTC.AlarmDateWeekDay"
            } else {
                "RTC.Date_A"
            };
            alarm.insert("date".into(), ioc_number(values, key, 1));
        }
        q.insert("alarm".into(), Value::Object(alarm));
    }
    if set("VP_RTC_VS_RTC_WakeUp_intern.Mode") && !f1 {
        let text = ioc_text(values, "RTC.WakeUpClock");
        let name = text
            .find("RTC_WAKEUPCLOCK_")
            .map(|at| word(&text[at + "RTC_WAKEUPCLOCK_".len()..]))
            .filter(|name| RTC_WAKEUP_CLOCKS.iter().any(|(key, _)| key == name))
            .unwrap_or("RTCCLK_DIV16");
        q.insert(
            "wakeUp".into(),
            json!({"enabled": true, "clock": name, "counter": ioc_number(values, "RTC.WakeUpCounter", 0)}),
        );
    }
    Value::Object(q)
}
