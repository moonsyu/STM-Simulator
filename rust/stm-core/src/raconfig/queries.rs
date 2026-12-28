//! What the generator and the emulator ask about the settings.

use super::*;

/// The FPB-RA6E1's pin configuration as a new project starts (RASC board template: LEDs out low, S1 on IRQ1).
pub fn default_mcu(family: Option<&Value>) -> Result<Value, String> {
    let family = there(family);
    if family.is_some() {
        family_check(family)?;
    }
    Ok(json!({"family": FAMILY_ID, "pins": {
        "P408": {"function": "GPIO_Output", "initial": 0, "drive": "HIGH", "label": "LED1"},
        "P407": {"function": "GPIO_Output", "initial": 0, "drive": "HIGH", "label": "LED2"},
        "P205": {"function": "IRQ", "edge": "FALLING", "pull": "PULLUP", "priority": 12, "label": "SW1", "callback": "external_irq1_callback"},
    }}))
}
/// A 64-bit source mask as [low 32 bits, high bits] from source names and their bit table.
pub fn lpm_mask(names: Option<&Value>, bits: &Value) -> Value {
    let (mut lo, mut hi) = (0u32, 0u32);
    for n in names.and_then(Value::as_array).into_iter().flatten() {
        let Some(b) = there(bits.get(show(Some(n)))).filter(|b| !b.is_null()) else {
            continue;
        };
        let b = to_num(Some(b));
        // `1 << b`: the count is taken modulo 32.
        let shift = |by: f64| {
            if by.is_finite() {
                1u32.wrapping_shl((by.trunc() as i64) as u32)
            } else {
                1
            }
        };
        if b < 32.0 {
            lo |= shift(b);
        } else {
            hi |= shift(b - 32.0);
        }
    }
    json!([lo, hi])
}
/// A watchdog's count clock, timeout clocks and timeout in ms for a configuration ("WDT": PCLKB / divider; "IWDT":
/// 15 kHz / divider).
pub fn wdt_timing(mcu: &Value, id: &str) -> Result<Value, String> {
    let Some((_, _, timeout, divider)) = wdt_info(id) else {
        return Err(BROKEN.into());
    };
    let own = mcu
        .get("peripherals")
        .and_then(|p| p.get(id))
        .filter(|p| truthy(p))
        .and_then(Value::as_object);
    let field = |name: &str, default: f64| {
        own.and_then(|o| o.get(name))
            .cloned()
            .unwrap_or_else(|| number(default))
    };
    let (timeout, divider) = (field("timeout", timeout), field("clockDiv", divider));
    let source = if id == "IWDT" {
        IWDT_HZ
    } else {
        clock_hz(mcu, Some(&json!("pclkb")))?
    };
    let hz = source / to_num(Some(&divider));
    Ok(json!({"hz": out(hz), "clocks": timeout, "ms": out(to_num(Some(&timeout)) / hz * 1000.0)}))
}
/// OFS0 (BSP_CFG_OPTION_SETTING_OFS0) for a configuration: erased (0xFFFFFFFF) but for an auto-started watchdog. Bit
/// positions: r_iwdt.c IWDT_PRV_OFS0_* (IWDTSTRT b1, TOPS b3:2, CKS b7:4, RSTIRQS b12) and r_wdt.c WDT_PRV_OFSX_* (the
/// WDT fields from b16); the IWDT window and stop bits (RPES b9:8, RPSS b11:10, STPCTL b14) mirror them.
pub fn ofs0(mcu: &Value) -> u32 {
    let mut ofs: i32 = -1;
    for (id, base) in [("IWDT", 0u32), ("WDT", 16)] {
        // The same defaults the check fills in, so an unvalidated configuration gives the same OFS0.
        let Some(raw) = mcu.get("peripherals").and_then(|p| p.get(id)) else {
            continue;
        };
        if !raw.get("enabled").is_some_and(truthy)
            || (id == "WDT" && raw.get("startMode") != Some(&json!("AUTO")))
        {
            continue;
        }
        let (timeouts, _, timeout, divider) = wdt_info(id).unwrap();
        let field = |name: &str, default: Value| raw.get(name).cloned().unwrap_or(default);
        let code = |table: &[(&str, i32)], v: &Value| {
            table
                .iter()
                .find(|(k, _)| *k == show(Some(v)))
                .map_or(0, |(_, c)| *c)
        };
        let tops = field("timeout", number(timeout))
            .as_f64()
            .and_then(|t| timeouts.iter().position(|x| *x == t))
            .map_or(-1, |i| i as i32);
        let reset = i32::from(field("reset", json!("RESET")) == "RESET");
        let stop = i32::from(raw.get("stopInSleep").is_some_and(truthy));
        let value = tops.wrapping_shl(2)
            | code(&WDT_DIVISION_CODE, &field("clockDiv", number(divider))).wrapping_shl(4)
            | code(&WDT_END_CODE, &field("windowEnd", json!(0))).wrapping_shl(8)
            | code(&WDT_START_CODE, &field("windowStart", json!(100))).wrapping_shl(10)
            | (reset << 12)
            | (stop << 14);
        // Bits 0, 13 and 15 of each half are reserved (stay 1).
        ofs = (ofs & !(0x5ffe << base)) | value.wrapping_shl(base);
    }
    ofs as u32
}
/// PSEL of a peripheral signal ("SCI9_TXD" → 5).
pub fn psel(signal: &str) -> Result<u32, String> {
    js_re!(GPT, r"^GPT\d_GTIOC[AB]$");
    js_re!(IIC, r"^IIC\d_(SCL|SDA)$");
    js_re!(SPI, r"^SPI\d_(RSPCK|MOSI|MISO|SSL\d)$");
    let b = signal.as_bytes();
    if signal.starts_with("SCI") && b.len() >= 5 && b[3].is_ascii_digit() && b[4] == b'_' {
        return Ok(if matches!(b[3], b'0' | b'2' | b'4') {
            4
        } else {
            5
        });
    }
    if GPT.is_match(signal) {
        return Ok(3);
    }
    if IIC.is_match(signal) {
        return Ok(7);
    }
    if SPI.is_match(signal) {
        return Ok(6);
    }
    Err(format!("{signal}: 지원하지 않는 주변장치 신호입니다."))
}
/// Events a transfer may start on: a DTC on an interrupt that has a vector, a DMAC on any of them or by software.
/// An SCI event belongs to the UART's own transfer, so a stand-alone transfer does not offer it; DTC_COMPLETE is not
/// offered (neither engine raises it), and a DTC cannot take a software event (it has no vector).
pub fn transfer_events(driver: Option<&str>) -> Vec<&'static str> {
    let (dmac, dtc) = (driver == Some("DMAC"), driver == Some("DTC"));
    let mut events: Vec<&'static str> = if dmac { vec!["SOFTWARE"] } else { Vec::new() };
    events.extend(ELC_EVENTS.iter().map(|(k, _)| k.as_str()).filter(|k| {
        !k.starts_with("SCI")
            && *k != "DTC_COMPLETE"
            && !(dtc
                && (k.starts_with("DMAC") || k.starts_with("DTC") || k.starts_with("ELC_SOFT")))
    }));
    events
}

/// One of this module's functions by name, with its arguments in order (`src/rust-core.js` `rustFn`).
pub fn call(name: &str, args: &[Value]) -> Option<Result<Value, String>> {
    let null = Value::Null;
    let v = |i: usize| {
        args.get(i)
            .filter(|x| marker(x) != Some("undefined"))
            .unwrap_or(&null)
    };
    let a = |i: usize| there(args.get(i));
    let text = |i: usize| show(a(i));
    Some(match name {
        "ra_tables" => Ok(tables()),
        "ra_irq_name" => Ok(json!(irq_name(&text(0)))),
        "ra_pin_name" => Ok(json!(pin_name(a(0)))),
        "ra_port_bit" => port_bit(a(0)).map(|(port, bit)| json!({"port": port, "bit": bit})),
        "ra_default_mcu" => default_mcu(a(0)),
        "ra_name_problem" => Ok(json!(name_problem(a(0)))),
        "ra_uart_channels" => Ok(json!(uart_channels(v(0)))),
        "validate_ra_mcu" => validate_ra_mcu(v(0)),
        "ra_spi_bitrate" => spi_bitrate(to_num(a(0)), to_num(a(1)), &text(1)),
        "ra_sci_spi_bitrate" => sci_spi_bitrate(to_num(a(0)), to_num(a(1)), &text(1)),
        "ra_iic_clock" => iic_clock(to_num(a(0)), a(1)),
        "ra_iic_slave_clock" => iic_slave_clock(to_num(a(0)), a(1)),
        "ra_agt_counts" => agt_counts(to_num(a(0)), &text(1), to_num(a(2)), &text(3)),
        "ra_gpt_counts" => gpt_counts(
            to_num(a(0)),
            &text(1),
            a(1).and_then(Value::as_f64)
                .is_some_and(|c| c == 1.0 || c == 2.0),
            to_num(a(2)),
            &text(3),
            a(4).map_or(50.0, |d| to_num(Some(d))),
        ),
        "ra_clock_hz" => {
            if a(0).is_none() || v(0).is_null() {
                family_check(None).map(|()| Value::Null)
            } else {
                clock_hz(v(0), a(1)).map(out)
            }
        }
        "ra_can_timing" => Ok(can_timing(to_num(a(0)), to_num(a(1)))),
        "ra_ds_pin" => Ok(a(0)
            .and_then(Value::as_f64)
            .and_then(|ch| ds_pin(ch as u32).filter(|_| ch.fract() == 0.0 && ch >= 0.0))
            .map_or(Value::Null, |pin| json!(pin))),
        "ra_elc_event_name" => Ok(a(0)
            .and_then(Value::as_f64)
            .and_then(elc_event_name)
            .map_or(Value::Null, Value::from)),
        "ra_transfer_events" => Ok(json!(transfer_events(a(0).and_then(Value::as_str)))),
        "ra_event_has_vector" => event_has_vector(v(0), &text(1)).map(|b| json!(b)),
        "ra_lpm_mask" => Ok(lpm_mask(a(0), v(1))),
        "ra_wdt_timing" => wdt_timing(v(0), &text(1)),
        "ra_ofs0" => Ok(json!(ofs0(v(0)))),
        "ra_psel" => psel(&text(0)).map(|n| json!(n)),
        _ => return None,
    })
}
