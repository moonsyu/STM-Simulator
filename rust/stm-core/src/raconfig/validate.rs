//! The checked copy of an RA project's MCU settings.

use super::*;

pub(super) type Signals = Vec<(String, String)>;
pub(super) fn has(signals: &Signals, name: &str) -> bool {
    signals.iter().any(|(s, _)| s == name)
}
fn pin_of<'a>(signals: &'a Signals, name: &str) -> &'a str {
    signals
        .iter()
        .find(|(s, _)| s == name)
        .map_or("undefined", |(_, pin)| pin.as_str())
}
fn enabled_of(p: &Value) -> Option<bool> {
    if truthy(p) {
        p.get("enabled").and_then(Value::as_bool)
    } else {
        None
    }
}
/// A callback that may be left empty.
fn optional_callback(v: &Value) -> bool {
    v.as_str().is_some_and(|s| s.is_empty() || c_name(s))
}
fn required_callback(v: &Value) -> bool {
    v.as_str().is_some_and(c_name)
}
fn priority_error(id: &str) -> String {
    format!("{id}: 인터럽트 우선순위는 0~15입니다.")
}
fn object(entries: Vec<(&str, Value)>) -> Map<String, Value> {
    entries
        .into_iter()
        .map(|(k, v)| (k.to_string(), v))
        .collect()
}
/// `{enabled, ...defaults, ...the keys of the defaults that p sets}`.
fn with_defaults(enabled: bool, defaults: Value, p: &Value) -> Map<String, Value> {
    let mut q = Map::new();
    q.insert("enabled".into(), json!(enabled));
    for (k, v) in defaults.as_object().into_iter().flatten() {
        q.insert(k.clone(), p.get(k).cloned().unwrap_or_else(|| v.clone()));
    }
    q
}

// ADC0 (r_adc g_adc0): single or continuous scan of the pins set to Analog that have an AN channel.
fn validate_adc(p: &Value, pins: &Map<String, Value>) -> Result<Map<String, Value>, String> {
    let Some(enabled) = enabled_of(p) else {
        return Err("ADC0: 설정을 확인하세요.".into());
    };
    let mut q = object(vec![
        ("enabled", json!(enabled)),
        ("mode", or(p, "mode", json!("SINGLE"))),
        ("resolution", or(p, "resolution", json!(12))),
        ("callback", or(p, "callback", json!(""))),
        ("priority", or(p, "priority", json!(12))),
    ]);
    // Start source (feature 36): software (R_ADC_ScanStart starts a scan) or the ELC link of ELC_PERIPHERAL_ADC0.
    // Projects from before keep their shape: no field is software.
    if let Some(trigger) = p.get("trigger").filter(|t| *t != &json!("SOFTWARE")) {
        if !is_one_of(trigger, &ADC_TRIGGERS) {
            return Err("ADC0: 시작 트리거는 Software 또는 ELC입니다.".into());
        }
        q.insert("trigger".into(), trigger.clone());
        let event = or(p, "elcEvent", json!("GPT1_COUNTER_OVERFLOW"));
        let known = event
            .as_str()
            .is_some_and(|e| adc_elc_events().contains(&e));
        q.insert("elcEvent".into(), event);
        if !known {
            return Err("ADC0: ELC로 스캔을 시작할 이벤트를 고르세요.".into());
        }
        if q["mode"] == "CONTINUOUS" {
            return Err("ADC0: ELC 트리거는 Single Scan에서 씁니다.".into());
        }
    }
    if !is_one_of(&q["mode"], &["SINGLE", "CONTINUOUS"]) {
        return Err("ADC0: 동작 모드는 Single Scan 또는 Continuous Scan입니다.".into());
    }
    if !is_number_of(&q["resolution"], &[12.0, 10.0, 8.0]) {
        return Err("ADC0: 분해능은 12·10·8비트입니다.".into());
    }
    if !optional_callback(&q["callback"]) {
        return Err("ADC0: 콜백 이름은 C 식별자로 쓰세요(없으면 비워 둡니다).".into());
    }
    if !int_in(&q["priority"], 0.0, 15.0) {
        return Err(priority_error("ADC0"));
    }
    if enabled
        && !pins.iter().any(|(pin, x)| {
            x["function"] == "Analog" && ADC_CHANNELS.iter().any(|(p, _)| *p == pin.as_str())
        })
    {
        return Err(
            "ADC0: 아날로그 입력 핀(AN000~AN008, AN012, AN013)을 Analog로 정하세요.".into(),
        );
    }
    Ok(q)
}
// One IIC channel is an I2C master (r_iic_master, the default: its settings keep their shape) or an I2C slave
// (r_iic_slave, mode 'SLAVE'). `slave` is the address the master talks to, or in slave mode this board's own 7-bit
// address (0x08-0x77, outside the reserved ones).
fn validate_iic(
    id: &str,
    ch: u32,
    p: &Value,
    clock: Option<&Value>,
    signals: &Signals,
) -> Result<Map<String, Value>, String> {
    let enabled = enabled_of(p).filter(|_| IIC_CHANNELS.contains(&ch));
    let Some(enabled) = enabled else {
        return Err(format!("{id}: 지원하지 않는 주변장치입니다."));
    };
    if p.get("mode")
        .is_some_and(|m| !is_one_of(m, &["MASTER", "SLAVE"]))
    {
        return Err(format!(
            "{id}: 동작 모드는 Master(r_iic_master) 또는 Slave(r_iic_slave)입니다."
        ));
    }
    let slave_mode = p.get("mode") == Some(&json!("SLAVE"));
    let mut q = Map::new();
    q.insert("enabled".into(), json!(enabled));
    if slave_mode {
        q.insert("mode".into(), json!("SLAVE"));
    }
    q.insert("rate".into(), or(p, "rate", json!("STANDARD")));
    q.insert(
        "slave".into(),
        or(
            p,
            "slave",
            json!(if slave_mode { IIC_SLAVE_ADDRESS } else { 0x50 }),
        ),
    );
    q.insert(
        "callback".into(),
        or(
            p,
            "callback",
            json!(format!(
                "i2c_{}{ch}_callback",
                if slave_mode { "slave" } else { "master" }
            )),
        ),
    );
    q.insert("priority".into(), or(p, "priority", json!(12)));
    let rate = q["rate"]
        .as_str()
        .filter(|r| IIC_RATES.iter().any(|(k, _)| k == r));
    if rate.is_none() || (rate == Some("FASTPLUS") && ch != 0) {
        return Err(format!(
            "{id}: 속도는 Standard(100 kHz)·Fast(400 kHz){}입니다.",
            if ch == 0 {
                "·Fast-mode Plus(1 MHz)"
            } else {
                ""
            }
        ));
    }
    if slave_mode {
        if !int_in(&q["slave"], 8.0, 119.0) {
            return Err(format!("{id}: 슬레이브 모드의 자기 주소는 7비트 0x08~0x77입니다(0x00~0x07과 0x78~0x7F는 I²C 예약 주소)."));
        }
    } else if !int_in(&q["slave"], 0.0, 127.0) {
        return Err(format!("{id}: 슬레이브 주소는 7비트(0x00~0x7F)입니다."));
    }
    if !required_callback(&q["callback"]) {
        return Err(format!(
            "{id}: 콜백 이름은 C 식별자로 쓰세요({}).",
            if slave_mode {
                "r_iic_slave는 콜백에서 R_IIC_SLAVE_Read · R_IIC_SLAVE_Write를 부릅니다"
            } else {
                "r_iic_master는 콜백으로 완료를 알립니다"
            }
        ));
    }
    if !int_in(&q["priority"], 0.0, 15.0) {
        return Err(priority_error(id));
    }
    iic_clock_parts(clock_hz_of(clock, "pclkb"), q.get("rate"))?;
    if enabled && (!has(signals, &format!("{id}_SCL")) || !has(signals, &format!("{id}_SDA"))) {
        return Err(format!("{id}: SCL과 SDA 핀을 모두 정하세요."));
    }
    Ok(q)
}
// SPI master settings shared by r_spi and r_sci_spi (spi_cfg_t): bit rate, clock polarity/phase, bit order, the
// callback (both drivers assert p_callback) and one interrupt priority for RXI/TXI/TEI/ERI. The data width is not a
// setting: FSP takes it per call.
fn spi_common(
    id: &str,
    enabled: bool,
    p: &Value,
    mode: Option<&str>,
    ssl: Option<&str>,
    callback: String,
    module: &str,
) -> Result<Map<String, Value>, String> {
    let mut q = Map::new();
    q.insert("enabled".into(), json!(enabled));
    if let Some(mode) = mode {
        q.insert("mode".into(), json!(mode));
    }
    q.insert("bitrate".into(), or(p, "bitrate", json!(1_000_000)));
    q.insert("cpol".into(), or(p, "cpol", json!(0)));
    q.insert("cpha".into(), or(p, "cpha", json!(0)));
    q.insert("bitOrder".into(), or(p, "bitOrder", json!("MSB")));
    if let Some(ssl) = ssl {
        q.insert("ssl".into(), or(p, "ssl", json!(ssl)));
    }
    q.insert("callback".into(), or(p, "callback", json!(callback)));
    q.insert("priority".into(), or(p, "priority", json!(12)));
    if int(&q["bitrate"]).is_none() {
        return Err(format!("{id}: 비트레이트(bps)는 정수로 쓰세요."));
    }
    if !is_number_of(&q["cpol"], &[0.0, 1.0]) || !is_number_of(&q["cpha"], &[0.0, 1.0]) {
        return Err(format!("{id}: Clock Polarity·Clock Phase를 확인하세요."));
    }
    if !is_one_of(&q["bitOrder"], &["MSB", "LSB"]) {
        return Err(format!("{id}: Bit Order는 MSB First 또는 LSB First입니다."));
    }
    if !required_callback(&q["callback"]) {
        return Err(format!(
            "{id}: 콜백 이름은 C 식별자로 쓰세요({module}는 콜백으로 전송 완료를 알립니다)."
        ));
    }
    if !int_in(&q["priority"], 0.0, 15.0) {
        return Err(priority_error(id));
    }
    Ok(q)
}
fn validate_spi(
    id: &str,
    ch: u32,
    p: &Value,
    clock: Option<&Value>,
    signals: &Signals,
) -> Result<Map<String, Value>, String> {
    let Some(enabled) = enabled_of(p).filter(|_| SPI_CHANNELS.contains(&ch)) else {
        return Err(format!(
            "{id}: 지원하지 않는 주변장치입니다{}.",
            if ch == 0 {
                " (SPI0의 핀은 아직 확인하지 못해 SPI1만 씁니다)"
            } else {
                ""
            }
        ));
    };
    let ssl0 = has(signals, &format!("{id}_SSL0"));
    let q = spi_common(
        id,
        enabled,
        p,
        None,
        Some(if ssl0 { "SSL0" } else { "NONE" }),
        format!("spi{ch}_callback"),
        "r_spi",
    )?;
    if !is_one_of(&q["ssl"], &["SSL0", "NONE"]) {
        return Err(format!(
            "{id}: Slave Select는 SSL0(하드웨어) 또는 사용 안 함(GPIO로 CS)입니다."
        ));
    }
    let pclka = clock_hz_of(clock, "pclka");
    let bitrate = q["bitrate"].as_f64().unwrap_or(f64::NAN);
    if bitrate < 1000.0 || bitrate > pclka / 2.0 {
        return Err(format!(
            "{id}: 비트레이트는 1000 bps~PCLKA/2({} bps)입니다.",
            js_number(pclka / 2.0)
        ));
    }
    spi_bitrate(pclka, bitrate, &js_number(bitrate))?;
    if enabled {
        if !has(signals, &format!("{id}_RSPCK"))
            || (!has(signals, &format!("{id}_MOSI")) && !has(signals, &format!("{id}_MISO")))
        {
            return Err(format!("{id}: RSPCK 핀과 MOSI 또는 MISO 핀을 정하세요."));
        }
        if q["ssl"] == "SSL0" && !ssl0 {
            return Err(format!("{id}: Slave Select가 SSL0이면 SSL0 핀(P103 또는 P413)을 정하세요. GPIO로 CS를 직접 내리려면 Slave Select를 사용 안 함으로 바꾸세요."));
        }
        if q["ssl"] == "NONE" && ssl0 {
            return Err(format!(
                "{}: SSL0 핀을 쓰려면 {id}의 Slave Select를 SSL0으로 정하세요.",
                pin_of(signals, &format!("{id}_SSL0"))
            ));
        }
    }
    Ok(q)
}
fn validate_sci_spi(
    id: &str,
    ch: u32,
    p: &Value,
    clock: Option<&Value>,
    signals: &Signals,
) -> Result<Map<String, Value>, String> {
    let Some(enabled) = p
        .get("enabled")
        .and_then(Value::as_bool)
        .filter(|_| SCI_SPI_CHANNELS.contains(&ch))
    else {
        return Err(format!(
            "{id}: Simple SPI(r_sci_spi)는 SCK 핀이 있는 SCI{}에서 씁니다.",
            SCI_SPI_CHANNELS.map(|c| c.to_string()).join("·SCI")
        ));
    };
    let q = spi_common(
        id,
        enabled,
        p,
        Some("SPI"),
        None,
        format!("sci_spi{ch}_callback"),
        "r_sci_spi",
    )?;
    let pclka = clock_hz_of(clock, "pclka");
    let bitrate = q["bitrate"].as_f64().unwrap_or(f64::NAN);
    if bitrate < (pclka / 65536.0).ceil() || bitrate > pclka / 4.0 {
        return Err(format!(
            "{id}: 비트레이트는 {}~{} bps(PCLKA/4)입니다.",
            js_number((pclka / 65536.0).ceil()),
            js_number(pclka / 4.0)
        ));
    }
    if enabled
        && (!has(signals, &format!("{id}_SCK"))
            || (!has(signals, &format!("{id}_TXD")) && !has(signals, &format!("{id}_RXD"))))
    {
        return Err(format!(
            "{id}: Simple SPI는 SCK 핀과 TXD(MOSI) 또는 RXD(MISO) 핀을 정하세요."
        ));
    }
    Ok(q)
}
/// `typeof period !== 'number' || !(period > 0) || the unit is not one`.
fn period_and_unit(q: &Map<String, Value>) -> Option<(f64, &str)> {
    let period = num(&q["period"]).filter(|p| *p > 0.0)?;
    let unit = q["unit"].as_str().filter(|u| TIMER_UNITS.contains(u))?;
    Some((period, unit))
}
fn validate_agt(
    id: &str,
    ch: u32,
    p: &Value,
    clock: Option<&Value>,
) -> Result<Map<String, Value>, String> {
    let Some(enabled) = enabled_of(p).filter(|_| AGT_CHANNELS.contains(&ch)) else {
        return Err(format!("{id}: 지원하지 않는 주변장치입니다."));
    };
    let q = object(vec![
        ("enabled", json!(enabled)),
        ("period", or(p, "period", json!(100))),
        ("unit", or(p, "unit", json!("ms"))),
        (
            "callback",
            or(p, "callback", json!(format!("agt{ch}_callback"))),
        ),
        ("priority", or(p, "priority", json!(12))),
    ]);
    let Some((period, unit)) = period_and_unit(&q) else {
        return Err(format!("{id}: 주기와 단위를 확인하세요."));
    };
    if !optional_callback(&q["callback"]) {
        return Err(format!(
            "{id}: 콜백 이름은 C 식별자로 쓰세요(없으면 비워 둡니다)."
        ));
    }
    if !int_in(&q["priority"], 0.0, 15.0) {
        return Err(priority_error(id));
    }
    agt_counts(clock_hz_of(clock, "pclkb"), &ch.to_string(), period, unit)?;
    Ok(q)
}
fn validate_gpt(
    id: &str,
    ch: u32,
    p: &Value,
    clock: Option<&Value>,
    signals: &Signals,
) -> Result<Map<String, Value>, String> {
    let Some(enabled) = enabled_of(p).filter(|_| GPT_CHANNELS.contains(&ch)) else {
        return Err(format!("{id}: 지원하지 않는 주변장치입니다."));
    };
    let q = object(vec![
        ("enabled", json!(enabled)),
        ("mode", or(p, "mode", json!("PWM"))),
        ("period", or(p, "period", json!(1))),
        ("unit", or(p, "unit", json!("kHz"))),
        ("duty", or(p, "duty", json!(50))),
        ("callback", or(p, "callback", json!(""))),
        ("priority", or(p, "priority", json!(12))),
    ]);
    if !is_one_of(&q["mode"], &["PWM", "PERIODIC"]) {
        return Err(format!("{id}: 동작 모드는 PWM 또는 Periodic입니다."));
    }
    let Some((period, unit)) = period_and_unit(&q) else {
        return Err(format!("{id}: 주기와 단위를 확인하세요."));
    };
    let Some(duty) = num(&q["duty"]).filter(|d| !(*d < 0.0 || *d > 100.0)) else {
        return Err(format!("{id}: 듀티는 0~100 %입니다."));
    };
    if !optional_callback(&q["callback"]) {
        return Err(format!(
            "{id}: 콜백 이름은 C 식별자로 쓰세요(없으면 비워 둡니다)."
        ));
    }
    if !int_in(&q["priority"], 0.0, 15.0) {
        return Err(priority_error(id));
    }
    gpt_counts(
        clock_hz_of(clock, "pclkd"),
        &ch.to_string(),
        GPT_32BIT.contains(&ch),
        period,
        unit,
        duty,
    )?;
    if enabled
        && q["mode"] == "PWM"
        && !has(signals, &format!("{id}_GTIOCA"))
        && !has(signals, &format!("{id}_GTIOCB"))
    {
        return Err(format!(
            "{id}: PWM 출력 핀(GTIOC{ch}A 또는 GTIOC{ch}B)을 정하세요."
        ));
    }
    Ok(q)
}
// Watchdogs (r_wdt g_wdt0, r_iwdt g_iwdt0), pin-less stacks. The IWDT runs from OFS0 only; the WDT starts from its
// registers at the first R_WDT_Refresh, or from OFS0 at reset (Start Mode: Auto).
fn validate_wdt(id: &str, p: &Value) -> Result<Map<String, Value>, String> {
    let (timeouts, dividers, timeout, divider) = wdt_info(id).unwrap();
    let Some(enabled) = enabled_of(p) else {
        return Err(format!("{id}: 설정을 확인하세요."));
    };
    let mut q = object(vec![
        ("enabled", json!(enabled)),
        (
            "startMode",
            if id == "IWDT" {
                json!("AUTO")
            } else {
                or(p, "startMode", json!("REGISTER"))
            },
        ),
        ("timeout", or(p, "timeout", number(timeout))),
        ("clockDiv", or(p, "clockDiv", number(divider))),
        ("windowStart", or(p, "windowStart", json!(100))),
        ("windowEnd", or(p, "windowEnd", json!(0))),
        ("reset", or(p, "reset", json!("RESET"))),
        (
            "stopInSleep",
            json!(p.get("stopInSleep").is_some_and(truthy)),
        ),
        ("callback", or(p, "callback", json!(""))),
    ]);
    if id == "IWDT" && p.get("startMode").is_some_and(|m| m != "AUTO") {
        return Err(
            "IWDT: RA6E1의 IWDT는 OFS0으로 리셋 때 시작합니다(Register start mode 없음).".into(),
        );
    }
    if !is_one_of(&q["startMode"], &["REGISTER", "AUTO"]) {
        return Err(format!("{id}: 시작 방식은 Register 또는 Auto입니다."));
    }
    if !is_number_of(&q["timeout"], &timeouts) {
        return Err(format!(
            "{id}: Timeout은 {} 클록입니다.",
            timeouts.map(js_number).join(" · ")
        ));
    }
    if !is_number_of(&q["clockDiv"], &dividers) {
        return Err(format!(
            "{id}: 클록 분주는 {}입니다.",
            dividers.map(|d| format!("/{}", js_number(d))).join(" · ")
        ));
    }
    if !is_number_of(&q["windowStart"], &WDT_WINDOW_START)
        || !is_number_of(&q["windowEnd"], &WDT_WINDOW_END)
    {
        return Err(format!(
            "{id}: 새로 고침 창 시작은 100·75·50·25 %, 끝은 0·25·50·75 %입니다."
        ));
    }
    if q["windowEnd"].as_f64() >= q["windowStart"].as_f64() {
        return Err(format!(
            "{id}: 창 끝({} %)은 창 시작({} %)보다 작아야 합니다.",
            show(q.get("windowEnd")),
            show(q.get("windowStart"))
        ));
    }
    if !is_one_of(&q["reset"], &["RESET", "NMI"]) {
        return Err(format!("{id}: 시간 초과 동작은 Reset 또는 NMI입니다."));
    }
    if !optional_callback(&q["callback"]) {
        return Err(format!(
            "{id}: 콜백 이름은 C 식별자로 쓰세요(없으면 비워 둡니다)."
        ));
    }
    // r_wdt.c / r_iwdt.c parameter checking: p_callback must be NULL unless the NMI is the output, so with Reset
    // output there is no callback: a name left from an NMI setting is dropped.
    if q["reset"] == "RESET" {
        q.insert("callback".into(), json!(""));
    }
    if q["reset"] == "NMI" && q["callback"] == "" {
        return Err(format!("{id}: NMI로 알리려면 콜백 이름을 쓰세요."));
    }
    Ok(q)
}
// RTC (r_rtc g_rtc0), a pin-less stack. Interrupt priorities as RASC (null: Disabled); the carry interrupt is
// required (R_RTC_CalendarTimeGet uses it).
fn validate_rtc(p: &Value) -> Result<Map<String, Value>, String> {
    let Some(enabled) = enabled_of(p) else {
        return Err("RTC: 설정을 확인하세요.".into());
    };
    let q = with_defaults(enabled, rtc_defaults(), p);
    if !is_one_of(&q["clockSource"], &["LOCO", "SUBCLOCK"]) {
        return Err("RTC: 클록 소스는 LOCO 또는 Sub-Clock입니다.".into());
    }
    if !is_one_of(&q["start"], &["SIMULATION", "HOST_TIME"]) {
        return Err("RTC: 시작 시각은 시뮬레이션(2000-01-01) 또는 PC 시각입니다.".into());
    }
    if !int_in(&q["freqCompare"], 8.0, 510.0) {
        return Err("RTC: 주파수 비교값(RFRL)은 8~510입니다(LOCO 32.768 kHz에서 255).".into());
    }
    if !optional_callback(&q["callback"]) {
        return Err("RTC: 콜백 이름은 C 식별자로 쓰세요(없으면 비워 둡니다).".into());
    }
    for (k, label, optional) in [
        ("alarmPriority", "Alarm", true),
        ("periodicPriority", "Period", true),
        ("carryPriority", "Carry", false),
    ] {
        if !(optional && q[k].is_null()) && !int_in(&q[k], 0.0, 15.0) {
            return Err(format!(
                "RTC: {label} 인터럽트 우선순위는 0~15{}입니다.",
                if optional { "(또는 Disabled)" } else { "" }
            ));
        }
    }
    Ok(q)
}
// Data flash (r_flash_hp g_flash0), a pin-less stack. Without BGO a call returns when the operation is done and
// r_flash_hp uses no interrupt, so the callback goes with BGO.
fn validate_flash(p: &Value) -> Result<Map<String, Value>, String> {
    let Some(enabled) = enabled_of(p) else {
        return Err("FLASH: 설정을 확인하세요.".into());
    };
    let mut q = with_defaults(enabled, flash_defaults(), p);
    if !q["bgo"].is_boolean() {
        return Err("FLASH: Data Flash Background Operation은 Enabled 또는 Disabled입니다.".into());
    }
    if !optional_callback(&q["callback"]) {
        return Err("FLASH: 콜백 이름은 C 식별자로 쓰세요(없으면 비워 둡니다).".into());
    }
    for (k, label) in [
        ("readyPriority", "Flash Ready"),
        ("errorPriority", "Flash Error"),
    ] {
        if !int_in(&q[k], 0.0, 15.0) {
            return Err(format!("FLASH: {label} 인터럽트 우선순위는 0~15입니다."));
        }
    }
    if q["bgo"] == false {
        q.insert("callback".into(), json!(""));
    }
    Ok(q)
}
// USB PCDC (r_usb_basic g_basic0 with r_usb_pcdc, feature 41), a pin-less stack. One message for every setting (the
// user's decision of 2026-11-24).
fn validate_usb(p: &Value) -> Result<Map<String, Value>, String> {
    let bad = || "USB: 설정을 확인하세요.".to_string();
    let Some(enabled) = enabled_of(p) else {
        return Err(bad());
    };
    let q = with_defaults(enabled, usb_defaults(), p);
    if !optional_callback(&q["callback"])
        || !int_in(&q["priority"], 0.0, 15.0)
        || !int_in(&q["resumePriority"], 0.0, 15.0)
    {
        return Err(bad());
    }
    Ok(q)
}
// CAN (r_can g_can0 on R_CAN0, feature 40), a pin-less stack: four mailboxes in normal mailbox mode, one acceptance
// mask for the four, the bit rate from PCLKB, the interrupt priority and the callback.
fn validate_can(p: &Value, clock: Option<&Value>) -> Result<Map<String, Value>, String> {
    let bad = || "CAN: 설정을 확인하세요.".to_string();
    let Some(enabled) = enabled_of(p) else {
        return Err(bad());
    };
    let mut q = with_defaults(enabled, can_defaults(), p);
    if !is_number_of(&q["bitrate"], &CAN_BITRATES)
        || !is_one_of(&q["idMode"], &["STANDARD", "EXTENDED"])
    {
        return Err(bad());
    }
    let max = if q["idMode"] == "EXTENDED" {
        536_870_911.0
    } else {
        2047.0
    };
    let Some(boxes) = q["mailboxes"].as_array().filter(|b| b.len() == 4) else {
        return Err(bad());
    };
    let mut mailboxes = Vec::new();
    for m in boxes {
        let (kind, id) = (m.get("type"), m.get("id"));
        if !kind.is_some_and(|k| is_one_of(k, &["TRANSMIT", "RECEIVE"]))
            || !id.is_some_and(|v| int_in(v, 0.0, max))
        {
            return Err(bad());
        }
        mailboxes.push(json!({"type": kind, "id": id}));
    }
    q.insert("mailboxes".into(), Value::Array(mailboxes));
    if !int_in(&q["mask"], 0.0, max)
        || !int_in(&q["priority"], 0.0, 15.0)
        || !required_callback(&q["callback"])
    {
        return Err(bad());
    }
    if can_timing(
        clock_hz_of(clock, "pclkb"),
        q["bitrate"].as_f64().unwrap_or(f64::NAN),
    )
    .is_null()
    {
        return Err(bad());
    }
    Ok(q)
}
// Low power modes (r_lpm g_lpm0), a pin-less stack: the mode R_LPM_LowPowerModeEnter enters, the sources that end it
// and the Deep Software Standby options. R_LPM_Open returns FSP_ERR_INVALID_MODE for a source outside the RA6E1's
// masks, so the settings offer what is inside them and the simulator models.
fn lpm_list(v: Option<&Value>, all: &[String], label: &str) -> Result<Value, String> {
    let empty = json!([]);
    let v = v.filter(|x| !x.is_null()).unwrap_or(&empty);
    let Some(names) = v.as_array().filter(|a| a.iter().all(Value::is_string)) else {
        return Err(format!("LPM: {label}를 확인하세요."));
    };
    let names: Vec<&str> = names.iter().filter_map(Value::as_str).collect();
    if let Some(bad) = names.iter().find(|x| !all.iter().any(|a| a == *x)) {
        let others: Vec<&str> = all
            .iter()
            .map(String::as_str)
            .filter(|x| !x.starts_with("IRQ"))
            .collect();
        return Err(format!(
            "LPM: {label} {bad}은(는) 고를 수 없습니다({} · IRQn 중에서 고르세요).",
            others.join(" · ")
        ));
    }
    Ok(json!(all
        .iter()
        .filter(|x| names.contains(&x.as_str()))
        .collect::<Vec<_>>()))
}
fn validate_lpm_on(p: &Value) -> Result<Map<String, Value>, String> {
    let mut q = object(vec![
        ("enabled", json!(true)),
        ("mode", or(p, "mode", json!("SLEEP"))),
        (
            "wake",
            lpm_list(p.get("wake"), &LPM_WAKE, "Software Standby를 깨우는 소스")?,
        ),
        ("ioKeep", or(p, "ioKeep", json!(true))),
        ("power", or(p, "power", json!("DEEPCUT0"))),
        (
            "cancel",
            lpm_list(
                p.get("cancel"),
                &LPM_CANCEL,
                "Deep Software Standby 해제 소스",
            )?,
        ),
        ("cancelRising", json!([])),
    ]);
    if !is_one_of(&q["mode"], &LPM_MODES) {
        return Err(
            "LPM: 저전력 모드는 Sleep · Software Standby · Deep Software Standby입니다.".into(),
        );
    }
    if !q["ioKeep"].is_boolean() {
        return Err("LPM: I/O 포트 상태 유지(IOKEEP)는 켜거나 끕니다.".into());
    }
    if !q["power"]
        .as_str()
        .is_some_and(|p| LPM_POWER.iter().any(|(k, _)| *k == p))
    {
        return Err("LPM: 전원 공급은 DEEPCUT0 · DEEPCUT1 · DEEPCUT3입니다.".into());
    }
    // r_lpm.c: an edge without its source is FSP_ERR_INVALID_MODE; only the IRQn-DS pins have an edge here.
    let irqs: Vec<String> = LPM_CANCEL
        .iter()
        .filter(|x| x.starts_with("IRQ"))
        .cloned()
        .collect();
    let rising = lpm_list(p.get("cancelRising"), &irqs, "상승 엣지로 해제할 IRQn-DS")?;
    let cancel = q["cancel"].as_array().cloned().unwrap_or_default();
    if let Some(lone) = rising
        .as_array()
        .into_iter()
        .flatten()
        .find(|x| !cancel.contains(x))
        .and_then(Value::as_str)
    {
        return Err(format!(
            "LPM: {lone}-DS의 엣지를 정하려면 해제 소스에도 {lone}을(를) 넣으세요."
        ));
    }
    q.insert("cancelRising".into(), rising);
    Ok(q)
}
fn validate_lpm(p: &Value) -> Result<Map<String, Value>, String> {
    let Some(enabled) = enabled_of(p) else {
        return Err("LPM: 설정을 확인하세요.".into());
    };
    if enabled {
        return validate_lpm_on(p);
    }
    // A stack that is turned off is not generated: what it holds is not a reason to refuse the project (the defaults
    // stand in).
    let mut q = validate_lpm_on(p).unwrap_or_else(|_| {
        let mut q = Map::new();
        q.insert("enabled".into(), json!(false));
        q.extend(lpm_defaults().as_object().cloned().unwrap_or_default());
        q
    });
    q.insert("enabled".into(), json!(false));
    Ok(q)
}
// A transfer instance g_transferN (TRANSFERn): r_dtc or r_dmac with the transfer_info_t RASC's Properties set. A
// UART's transmit or receive transfer is one of these too (SCIn transferTx / transferRx names it).
fn validate_transfer(id: &str, p: &Value) -> Result<Map<String, Value>, String> {
    let Some(enabled) = enabled_of(p) else {
        return Err(format!("{id}: 설정을 확인하세요."));
    };
    let mut q = with_defaults(enabled, transfer_defaults(), p);
    if !is_one_of(&q["driver"], &["DTC", "DMAC"]) {
        return Err(format!(
            "{id}: 전송 모듈은 DTC(r_dtc) 또는 DMAC(r_dmac)입니다."
        ));
    }
    let dtc = q["driver"] == "DTC";
    if !dtc && !int_in(&q["channel"], 0.0, 7.0) {
        return Err(format!("{id}: DMAC 채널은 0~7입니다."));
    }
    let activation = q["activation"].as_str();
    if !activation.is_some_and(|a| {
        (a == "SOFTWARE" || elc_event(a).is_some())
            && a != "DTC_COMPLETE"
            && !(dtc && a.starts_with("ELC_SOFTWARE_EVENT"))
    }) {
        return Err(format!("{id}: 활성화 소스(Activation Source)를 고르세요."));
    }
    if activation == Some("SOFTWARE") && dtc {
        return Err(format!("{id}: DTC는 인터럽트 이벤트로만 움직입니다(R_DTC_SoftwareStart는 FSP_ERR_UNSUPPORTED). 소프트웨어 시작은 DMAC를 쓰세요."));
    }
    if !is_one_of(&q["mode"], &TRANSFER_MODES) {
        return Err(format!("{id}: 전송 모드는 Normal · Repeat · Block입니다(Repeat-Block은 시뮬레이터가 지원하지 않습니다)."));
    }
    if !is_number_of(&q["size"], &[1.0, 2.0, 4.0]) {
        return Err(format!("{id}: 전송 단위는 1 · 2 · 4바이트입니다."));
    }
    for k in ["srcMode", "destMode"] {
        if !is_one_of(&q[k], &TRANSFER_ADDR_MODES) {
            return Err(format!(
                "{id}: 주소 모드는 Fixed · Incremented · Decremented입니다."
            ));
        }
    }
    if !is_one_of(&q["repeatArea"], &["SOURCE", "DESTINATION"]) {
        return Err(format!(
            "{id}: Repeat Area는 Source 또는 Destination입니다."
        ));
    }
    if !is_one_of(&q["irq"], &["END", "EACH"]) {
        return Err(format!(
            "{id}: 인터럽트 시점은 전송 끝(End) 또는 매번(Each)입니다."
        ));
    }
    let max = if q["mode"] == "NORMAL" {
        65535.0
    } else if dtc {
        256.0
    } else {
        1024.0
    };
    if !int_in(&q["length"], 0.0, max) {
        return Err(format!(
            "{id}: Number of Transfers는 0~{}입니다.",
            js_number(max)
        ));
    }
    if !int_in(&q["blocks"], 0.0, 65535.0) {
        return Err(format!("{id}: Number of Blocks는 0~65535입니다."));
    }
    if dtc {
        q.insert("callback".into(), json!(""));
        q.shift_remove("channel");
    } else {
        if !optional_callback(&q["callback"]) {
            return Err(format!(
                "{id}: 콜백 이름은 C 식별자로 쓰세요(없으면 비워 둡니다)."
            ));
        }
        if !int_in(&q["priority"], 0.0, 15.0) {
            return Err(priority_error(id));
        }
    }
    Ok(q)
}
/// Whether the configuration allocates a vector (an IELSR slot) for an event, as raVectors does: a DTC activates on
/// one.
pub fn event_has_vector(mcu: &Value, event: &str) -> Result<bool, String> {
    if mcu.is_null() {
        return Err(BROKEN.into());
    }
    let empty = Map::new();
    let per = mcu
        .get("peripherals")
        .filter(|p| truthy(p))
        .and_then(Value::as_object)
        .unwrap_or(&empty);
    let on = |id: &str| {
        per.get(id)
            .and_then(|p| p.get("enabled"))
            .is_some_and(truthy)
    };
    let with_callback = |id: &str| on(id) && per[id].get("callback").is_some_and(truthy);
    let b = event.as_bytes();
    if event.starts_with("SCI") && b.len() >= 5 && b[3].is_ascii_digit() && b[4] == b'_' {
        return Ok(on(&event[..4]));
    }
    if let Some(digits) = digits_after(event, "ICU_IRQ") {
        let ch: f64 = digits.parse().unwrap_or(f64::NAN);
        for (pin, p) in mcu
            .get("pins")
            .filter(|p| truthy(p))
            .and_then(Value::as_object)
            .into_iter()
            .flatten()
        {
            if p.is_null() {
                return Err(BROKEN.into());
            }
            if p.get("function") == Some(&json!("IRQ"))
                && irq_of(pin).is_some_and(|n| f64::from(n) == ch)
            {
                return Ok(true);
            }
        }
        return Ok(false);
    }
    if event == "ADC0_SCAN_END" {
        return Ok(with_callback("ADC0"));
    }
    if (event.starts_with("GPT") || event.starts_with("AGT"))
        && b.len() >= 5
        && b[3].is_ascii_digit()
        && b[4] == b'_'
    {
        return Ok(with_callback(&event[..4]));
    }
    if let Some(ch) = event
        .strip_prefix("DMAC")
        .and_then(|rest| rest.strip_suffix("_INT"))
        .filter(|d| d.len() == 1)
        .and_then(|d| d.parse::<f64>().ok())
    {
        return Ok(per.values().any(|t| {
            t.get("enabled").is_some_and(truthy)
                && t.get("driver") == Some(&json!("DMAC"))
                && t.get("channel").and_then(Value::as_f64) == Some(ch)
                && t.get("callback").is_some_and(truthy)
        }));
    }
    Ok(false)
}
// The checks across stacks: an ADC started by the ELC needs the g_elc stack, a UART's transfer is a DTC transfer of
// its own channel's event that nothing else uses, a DTC needs a vector on its event, one DMAC channel per transfer.
fn check_transfers(config: &mut Value) -> Result<(), String> {
    let flag = |per: &Map<String, Value>, id: &str, key: &str| {
        per.get(id).and_then(|p| p.get(key)).is_some_and(truthy)
    };
    let mut owner: Vec<(String, String)> = Vec::new();
    {
        let per = config["peripherals"].as_object_mut().unwrap();
        if flag(per, "ADC0", "enabled")
            && per["ADC0"].get("trigger") == Some(&json!("ELC"))
            && !flag(per, "ELC", "enabled")
        {
            return Err("ADC0: ELC로 시작하려면 New Stack → System의 Event Link Controller(g_elc)를 추가하세요.".into());
        }
        let uarts: Vec<String> = per
            .iter()
            .filter(|(id, u)| {
                channel_of(id, "SCI").is_some()
                    && truthy(&u["enabled"])
                    && u.get("mode") != Some(&json!("SPI"))
            })
            .map(|(id, _)| id.clone())
            .collect();
        for id in uarts {
            for (key, tail, way, short) in [
                ("transferTx", "TXI", "송신", "TX"),
                ("transferRx", "RXI", "수신", "RX"),
            ] {
                let Some(t) = per[&id]
                    .get(key)
                    .filter(|t| truthy(t))
                    .and_then(Value::as_str)
                    .map(String::from)
                else {
                    continue;
                };
                if digits_after(&t, "TRANSFER").is_none() || !flag(per, &t, "enabled") {
                    return Err(format!("{id}: {way} 전송 {t}이(가) Stacks에 없습니다."));
                }
                if per[&t].get("driver") != Some(&json!("DTC")) {
                    return Err(format!("{id}: UART의 전송은 DTC(r_dtc)로 정하세요. UART + DMAC는 시뮬레이터가 확인하지 못해 지원하지 않습니다."));
                }
                if let Some((_, by)) = owner.iter().find(|(name, _)| *name == t) {
                    return Err(format!("{t}은(는) 이미 {by}의 전송입니다."));
                }
                owner.push((t.clone(), format!("{id} {short}")));
                let transfer = per.get_mut(&t).and_then(Value::as_object_mut).unwrap();
                transfer.insert("activation".into(), json!(format!("{id}_{tail}")));
                transfer.insert("owner".into(), json!(format!("{id}_{short}")));
            }
        }
    }
    let per = config["peripherals"].as_object().unwrap();
    let mut dtc_events: Vec<(String, &str)> = Vec::new();
    let mut channels: Vec<(String, &str)> = Vec::new();
    for (id, t) in per {
        if digits_after(id, "TRANSFER").is_none() || !truthy(&t["enabled"]) {
            continue;
        }
        let activation = show(t.get("activation"));
        if !t.get("owner").is_some_and(truthy) && activation.starts_with("SCI") {
            return Err(format!(
                "{id}: SCI 이벤트({activation})로 움직이는 전송은 그 UART(g_uart{})의 송신·수신 전송으로 정하세요.",
                activation.chars().nth(3).map_or(String::new(), String::from)
            ));
        }
        if t.get("driver") == Some(&json!("DTC")) {
            if let Some((_, other)) = dtc_events.iter().find(|(e, _)| *e == activation) {
                return Err(format!("{id}: {activation}에는 이미 {other}이(가) 있습니다(이벤트 하나에 DTC 전송 하나: R_DTC_Open이 FSP_ERR_IN_USE)."));
            }
            dtc_events.push((activation.clone(), id.as_str()));
            if !event_has_vector(config, &activation)? {
                return Err(format!("{id}: DTC는 인터럽트 벡터가 있는 이벤트로만 움직입니다. {activation}의 스택에서 콜백(인터럽트)을 켜세요."));
            }
        } else {
            let channel = show(t.get("channel"));
            if let Some((_, other)) = channels.iter().find(|(c, _)| *c == channel) {
                return Err(format!(
                    "{id}: DMAC 채널 {channel}은(는) 이미 {other}에서 씁니다."
                ));
            }
            channels.push((channel, id.as_str()));
        }
    }
    Ok(())
}

/// A checked copy of an RA project's MCU settings (pins, clock); the error says what is wrong.
pub fn validate_ra_mcu(given: &Value) -> Result<Value, String> {
    let bad_pins = || "RA 핀 설정을 확인하세요.".to_string();
    if !given.is_object() || marker(given).is_some() {
        return Err(bad_pins());
    }
    // A property that is `undefined` is one that is not there, but a pin or a stack that is `undefined` is still
    // listed (and refused), and the clock is merged over the defaults as it was given.
    let raw_clock = there(given.get("clock"));
    let mut plain = Map::new();
    for (key, v) in given
        .as_object()
        .into_iter()
        .flatten()
        .filter(|(_, v)| marker(v) != Some("undefined"))
    {
        let listed =
            (key == "pins" || key == "peripherals") && v.is_object() && marker(v).is_none();
        let value = if listed {
            Value::Object(
                v.as_object()
                    .into_iter()
                    .flatten()
                    .map(|(k, x)| {
                        (
                            k.clone(),
                            if marker(x) == Some("undefined") {
                                Value::Null
                            } else {
                                without_undefined(x)
                            },
                        )
                    })
                    .collect(),
            )
        } else {
            without_undefined(v)
        };
        plain.insert(key.clone(), value);
    }
    let mcu = &Value::Object(plain);
    family_check(mcu.get("family"))?;
    let Some(pins) = mcu.get("pins").and_then(Value::as_object) else {
        return Err(bad_pins());
    };
    let mut out_pins = Map::new();
    let mut labels: Vec<String> = Vec::new();
    let mut channels: Vec<(u32, String)> = Vec::new();
    let mut signals: Signals = Vec::new();
    let mut callbacks: Vec<(String, Value)> = Vec::new();
    for (pin, p) in pins {
        if !PORTS.contains(&pin.as_str()) {
            return Err(format!("{pin}: {PART}에 없는 핀입니다."));
        }
        if let Some((_, role)) = RESERVED
            .iter()
            .find(|(r, _)| *r == pin.as_str())
            .filter(|_| !["P212", "P213", "P200"].contains(&pin.as_str()))
        {
            return Err(format!("{pin}: {role} 핀이라 바꿀 수 없습니다."));
        }
        let Some(function) = p
            .get("function")
            .and_then(Value::as_str)
            .filter(|f| PIN_FUNCTIONS.contains(f))
        else {
            return Err(format!("{pin}: 지원하지 않는 핀 기능입니다."));
        };
        let mut q = Map::new();
        q.insert("function".into(), json!(function));
        if let Some(label) = p.get("label").filter(|l| *l != &json!("")) {
            let name = label
                .as_str()
                .filter(|l| c_name(l) && !labels.iter().any(|x| x.as_str() == *l));
            let Some(name) = name else {
                return Err(format!(
                    "{pin}: 핀 이름(심볼)은 겹치지 않는 C 식별자로 쓰세요."
                ));
            };
            check_name(pin, label)?;
            labels.push(name.to_string());
            q.insert("label".into(), label.clone());
        }
        if function == "GPIO_Output" {
            q.insert(
                "initial".into(),
                json!(u8::from(p.get("initial").is_some_and(truthy))),
            );
            let drive = or(p, "drive", json!("LOW"));
            let known = is_one_of(&drive, &["LOW", "MID", "HIGH"]);
            q.insert("drive".into(), drive);
            if !known {
                return Err(format!("{pin}: 출력 세기를 확인하세요."));
            }
            if let Some(kind) = p.get("outputType") {
                if !is_one_of(kind, &["CMOS", "NMOS"]) {
                    return Err(format!("{pin}: 출력 형식을 확인하세요."));
                }
                if kind == "NMOS" {
                    q.insert("outputType".into(), json!("NMOS"));
                }
            }
        }
        if function == "GPIO_Input" || function == "IRQ" {
            let pull = or(p, "pull", json!("NONE"));
            if !is_one_of(&pull, &["NONE", "PULLUP"]) {
                return Err(format!("{pin}: 풀업 설정을 확인하세요."));
            }
            q.insert("pull".into(), pull);
        }
        if function == "Peripheral" {
            let signal = p.get("signal").and_then(Value::as_str).filter(|s| {
                PERIPHERAL_PINS
                    .iter()
                    .any(|(k, list)| k == s && list.contains(&pin.as_str()))
            });
            let Some(signal) = signal else {
                let shown = match p.get("signal") {
                    Some(s) if !s.is_null() => show(Some(s)),
                    _ => "주변장치 신호".to_string(),
                };
                return Err(format!("{pin}: {shown}를 이 핀에 둘 수 없습니다."));
            };
            if has(&signals, signal) {
                return Err(format!(
                    "{signal}은 이미 {}에서 씁니다.",
                    pin_of(&signals, signal)
                ));
            }
            signals.push((signal.to_string(), pin.clone()));
            q.insert("signal".into(), json!(signal));
        }
        if function == "IRQ" {
            let Some(ch) = irq_of(pin) else {
                return Err(format!("{pin}: 외부 인터럽트(IRQ) 핀이 아닙니다."));
            };
            if let Some((_, other)) = channels.iter().find(|(c, _)| *c == ch) {
                return Err(format!("{pin}: IRQ{ch}는 이미 {other}({})에서 씁니다. {}와 같은 채널이라 함께 쓸 수 없습니다.", irq_name(other), irq_name(pin)));
            }
            channels.push((ch, pin.clone()));
            let edge = or(p, "edge", json!("FALLING"));
            if !is_one_of(&edge, &["FALLING", "RISING", "BOTH", "LOW"]) {
                return Err(format!("{pin}: 인터럽트 조건을 확인하세요."));
            }
            q.insert("edge".into(), edge);
            let priority = or(p, "priority", json!(12));
            if !int_in(&priority, 0.0, 15.0) {
                return Err(format!("{pin}: 인터럽트 우선순위는 0~15입니다."));
            }
            q.insert("priority".into(), priority);
            let callback = or(p, "callback", json!(format!("external_irq{ch}_callback")));
            if !required_callback(&callback) {
                return Err(format!("{pin}: 콜백 이름은 C 식별자로 쓰세요."));
            }
            check_name(pin, &callback)?;
            callbacks.push((pin.clone(), callback.clone()));
            q.insert("callback".into(), callback);
            if p.get("filter").is_some_and(truthy) {
                q.insert("filter".into(), json!(true));
            }
        }
        out_pins.insert(pin.clone(), Value::Object(q));
    }
    let mut config = json!({"family": FAMILY_ID, "pins": out_pins});
    let clock = raw_clock.filter(|c| truthy(c));
    // Peripherals (RASC Stacks).
    if let Some(peripherals) = mcu.get("peripherals") {
        let Some(peripherals) = peripherals
            .as_object()
            .filter(|_| marker(peripherals).is_none())
        else {
            return Err("RA 주변장치 설정을 확인하세요.".into());
        };
        let mut per = Map::new();
        for (id, p) in peripherals {
            let q = if let Some(ch) = channel_of(id, "GPT") {
                validate_gpt(id, ch, p, clock, &signals)?
            } else if id == "ADC0" {
                validate_adc(p, config["pins"].as_object().unwrap())?
            } else if let Some(ch) = channel_of(id, "IIC") {
                validate_iic(id, ch, p, clock, &signals)?
            } else if let Some(ch) = channel_of(id, "AGT") {
                validate_agt(id, ch, p, clock)?
            } else if let Some(ch) = channel_of(id, "SPI") {
                validate_spi(id, ch, p, clock, &signals)?
            } else if id == "WDT" || id == "IWDT" {
                validate_wdt(id, p)?
            } else if id == "RTC" {
                validate_rtc(p)?
            } else if id == "FLASH" {
                validate_flash(p)?
            } else if id == "LPM" {
                validate_lpm(p)?
            } else if id == "ELC" {
                let Some(enabled) = enabled_of(p) else {
                    return Err("ELC: 설정을 확인하세요.".into());
                };
                object(vec![("enabled", json!(enabled))])
            } else if id == "USB" {
                validate_usb(p)?
            } else if id == "CAN0" {
                validate_can(p, clock)?
            } else if digits_after(id, "TRANSFER")
                .is_some_and(|d| d.parse::<f64>().is_ok_and(|n| n <= 31.0))
            {
                validate_transfer(id, p)?
            } else {
                let sci = channel_of(id, "SCI").filter(|ch| SCI_CHANNELS.contains(ch));
                let (Some(ch), Some(enabled)) = (sci, enabled_of(p)) else {
                    return Err(format!("{id}: 지원하지 않는 주변장치입니다."));
                };
                // One SCI channel is either a UART (r_sci_uart, the default) or a simple SPI master (r_sci_spi); the
                // UART settings keep their shape so earlier projects stay unchanged.
                if p.get("mode")
                    .is_some_and(|m| !is_one_of(m, &["UART", "SPI"]))
                {
                    return Err(format!("{id}: 동작 모드는 UART 또는 Simple SPI입니다."));
                }
                if p.get("mode") == Some(&json!("SPI")) {
                    validate_sci_spi(id, ch, p, clock, &signals)?
                } else {
                    if has(&signals, &format!("{id}_SCK")) {
                        return Err(format!("{}: {id}_SCK는 Simple SPI(r_sci_spi) 모드에서 씁니다. {id}의 모드를 Simple SPI로 바꾸세요.", pin_of(&signals, &format!("{id}_SCK"))));
                    }
                    let mut q = object(vec![
                        ("enabled", json!(enabled)),
                        ("baud", or(p, "baud", json!(115_200))),
                        (
                            "callback",
                            or(p, "callback", json!(format!("user_uart{ch}_callback"))),
                        ),
                        ("priority", or(p, "priority", json!(12))),
                    ]);
                    if !int_in(&q["baud"], 300.0, 2_000_000.0) {
                        return Err(format!("{id}: 통신 속도는 300~2000000 bps입니다."));
                    }
                    if !required_callback(&q["callback"]) {
                        return Err(format!("{id}: 콜백 이름은 C 식별자로 쓰세요."));
                    }
                    if !int_in(&q["priority"], 0.0, 15.0) {
                        return Err(priority_error(id));
                    }
                    if enabled
                        && !has(&signals, &format!("{id}_TXD"))
                        && !has(&signals, &format!("{id}_RXD"))
                    {
                        return Err(format!("{id}: TXD 또는 RXD 핀을 정하세요."));
                    }
                    // The UART's transfer instances (p_transfer_tx / p_transfer_rx): a TRANSFERn stack name, or none.
                    for k in ["transferTx", "transferRx"] {
                        if let Some(t) = p.get(k).filter(|t| truthy(t)) {
                            if !t
                                .as_str()
                                .is_some_and(|s| digits_after(s, "TRANSFER").is_some())
                            {
                                return Err(format!("{id}: 전송 인스턴스 이름을 확인하세요."));
                            }
                            q.insert(k.into(), t.clone());
                        }
                    }
                    q
                }
            };
            per.insert(id.clone(), Value::Object(q));
        }
        config["peripherals"] = Value::Object(per);
        check_transfers(&mut config)?;
    }
    let empty = Map::new();
    let per = config
        .get("peripherals")
        .and_then(Value::as_object)
        .unwrap_or(&empty);
    for (id, q) in per {
        if let Some(callback) = q.get("callback").filter(|c| truthy(c)) {
            check_name(id, callback)?;
            callbacks.push((id.clone(), callback.clone()));
        }
    }
    // A callback is a function: it cannot have the name of a pin symbol (a macro).
    for (place, name) in &callbacks {
        if name.as_str().is_some_and(|n| labels.iter().any(|l| l == n)) {
            return Err(format!(
                "{place}: 콜백 이름 {}은(는) 핀 이름(심볼)과 같습니다. 다른 이름을 쓰세요.",
                show(Some(name))
            ));
        }
    }
    // hal_data.h declares each callback with its module's argument type: one function can serve stacks of the same
    // kind, but a name shared by modules whose arguments differ is two conflicting declarations. A disabled stack is
    // not generated, so only enabled ones count.
    let mut seen: Vec<(&Value, &str, String)> = Vec::new();
    for (place, name) in &callbacks {
        let stack = per.get(place).filter(|p| truthy(p));
        if stack.is_some_and(|p| !p.get("enabled").is_some_and(truthy)) {
            continue;
        }
        let kind = callback_arg_type(place, stack);
        match seen.iter().find(|(n, _, _)| *n == name) {
            Some((_, other, other_kind)) if *other_kind != kind => {
                return Err(format!(
                    "{place}: 콜백 이름 {}은(는) {other}의 콜백과 같지만 인자 형식이 다릅니다({kind} / {other_kind}). hal_data.h에 서로 다른 선언이 둘 생기니 다른 이름을 쓰세요.",
                    show(Some(name))
                ));
            }
            Some(_) => {}
            None => seen.push((name, place.as_str(), kind)),
        }
    }
    for (signal, pin) in &signals {
        let id = signal.split('_').next().unwrap_or("");
        if !per
            .get(id)
            .and_then(|p| p.get("enabled"))
            .is_some_and(truthy)
        {
            return Err(format!("{pin}: {id}를 켜야 {signal}로 쓸 수 있습니다."));
        }
    }
    let mut clock_out = None;
    if let Some(c) = raw_clock {
        if !truthy(c) || !(c.is_object() || c.is_array()) || marker(c).is_some() {
            return Err("RA 클록 설정을 확인하세요.".into());
        }
        let own = c.as_object();
        let field = |name: &str| -> Value {
            match own.and_then(|o| o.get(name)) {
                Some(v) => v.clone(),
                None => CLOCK_DEFAULT
                    .iter()
                    .find(|(k, _)| *k == name)
                    .map_or(Value::Null, |(_, v)| number(*v)),
            }
        };
        let (hoco, div, mul) = (field("hocoMHz"), field("pllDiv"), field("pllMul"));
        if !is_number_of(&hoco, &[16.0, 18.0, 20.0])
            || !is_number_of(&div, &[1.0, 2.0, 3.0])
            || !int_in(&mul, 10.0, 30.0)
        {
            return Err("RA 클록(HOCO·PLL) 설정을 확인하세요.".into());
        }
        let (hoco, div, mul) = (
            hoco.as_f64().unwrap(),
            div.as_f64().unwrap(),
            mul.as_f64().unwrap(),
        );
        let (pll, input) = (hoco / div * mul, hoco / div);
        if !(8.0..=24.0).contains(&input) || !(120.0..=200.0).contains(&pll) {
            return Err(format!(
                "PLL {} MHz: PLL 입력 8~24 MHz, 출력 120~200 MHz로 설정하세요.",
                js_number(pll)
            ));
        }
        let mut mhz: Vec<f64> = Vec::new();
        for k in [
            "iclkDiv", "pclkaDiv", "pclkbDiv", "pclkcDiv", "pclkdDiv", "fclkDiv",
        ] {
            if !is_number_of(&field(k), &[1.0, 2.0, 4.0, 8.0, 16.0, 32.0, 64.0]) {
                return Err("RA 클록 분주를 확인하세요.".into());
            }
        }
        // RA6E1 operating limits (User's Manual 8.1) and the ratios the clock dividers must keep.
        for (k, _) in CLOCK_LIMITS {
            mhz.push(pll / field(&format!("{k}Div")).as_f64().unwrap());
        }
        for (i, (k, max)) in CLOCK_LIMITS.iter().enumerate() {
            if mhz[i] > max + 1e-9 {
                return Err(format!(
                    "{} {} MHz: 최대 {} MHz입니다.",
                    k.to_uppercase(),
                    fixed3(mhz[i]),
                    js_number(*max)
                ));
            }
        }
        let (iclk, pclka, pclkb, pclkd, fclk) = (mhz[0], mhz[1], mhz[2], mhz[4], mhz[5]);
        if fclk < 4.0 {
            return Err(format!(
                "FCLK {} MHz: 플래시 동작에 4 MHz 이상이 필요합니다.",
                fixed3(fclk)
            ));
        }
        if !(iclk >= pclka && pclka >= pclkb && pclkd >= pclka && iclk >= fclk) {
            return Err(
                "클록 비율: ICLK ≥ PCLKA ≥ PCLKB, PCLKD ≥ PCLKA, ICLK ≥ FCLK로 정하세요.".into(),
            );
        }
        let kept: Map<String, Value> = own
            .into_iter()
            .flatten()
            .filter(|(k, _)| CLOCK_DEFAULT.iter().any(|(d, _)| *d == k.as_str()))
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        clock_out = Some(Value::Object(kept));
    }
    // BSP tab: main stack and heap sizes (bsp_cfg.h BSP_CFG_STACK_MAIN_BYTES / BSP_CFG_HEAP_BYTES).
    let mut bsp_out = None;
    if let Some(b) = mcu.get("bsp") {
        if !b.is_object() || marker(b).is_some() {
            return Err("RA BSP 설정을 확인하세요.".into());
        }
        let (stack, heap) = (
            or(b, "stackBytes", json!(0x400)),
            or(b, "heapBytes", json!(0x400)),
        );
        if !int_in(&stack, 256.0, 131_072.0) || stack.as_f64().unwrap() % 8.0 != 0.0 {
            return Err("Main stack size: 0x100~0x20000 바이트, 8의 배수로 정하세요.".into());
        }
        if !int_in(&heap, 0.0, 131_072.0) || heap.as_f64().unwrap() % 8.0 != 0.0 {
            return Err("Heap size: 0~0x20000 바이트, 8의 배수로 정하세요.".into());
        }
        bsp_out = Some(json!({"stackBytes": stack, "heapBytes": heap}));
    }
    if let Some(clock) = clock_out {
        config["clock"] = clock;
    }
    if let Some(bsp) = bsp_out {
        config["bsp"] = bsp;
    }
    Ok(config)
}
