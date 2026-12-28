//! The instances hal_data.c defines, read from the settings.

use super::*;

// External IRQ instances (r_icu): one per pin set to IRQ, named g_external_irqN like RASC.
pub(super) fn irqs_of(mcu: &Value) -> Result<Vec<Value>, String> {
    let mut list = Vec::new();
    for (pin, p) in pins(mcu) {
        if p.is_null() {
            return Err(BROKEN.into());
        }
        if p.get("function") != Some(&json!("IRQ")) {
            continue;
        }
        let Some(channel) = rc::irq_of(pin) else {
            return Err(format!("{pin}: IRQ 핀이 아닙니다."));
        };
        list.push(object(vec![
            ("pin", json!(pin)),
            ("channel", json!(channel)),
            (
                "name",
                or_else(p, "instance", json!(format!("g_external_irq{channel}"))),
            ),
            (
                "callback",
                or_else(
                    p,
                    "callback",
                    json!(format!("external_irq{channel}_callback")),
                ),
            ),
            ("trigger", or_else(p, "edge", json!("FALLING"))),
            ("priority", or(p, "priority", json!(12))),
            ("filter", json!(p.get("filter").is_some_and(truthy))),
        ]));
    }
    Ok(list)
}
fn is_spi_mode(p: &Value) -> bool {
    p.get("mode") == Some(&json!("SPI"))
}
// SCI UART instances (r_sci_uart), g_uartN on each enabled SCI channel.
pub(super) fn uarts_of(mcu: &Value) -> Vec<Value> {
    let mut list = Vec::new();
    for ch in rc::SCI_CHANNELS {
        let Some(p) =
            peripheral(mcu, &format!("SCI{ch}")).filter(|p| enabled(Some(p)) && !is_spi_mode(p))
        else {
            continue;
        };
        list.push(object(vec![
            ("channel", json!(ch)),
            ("name", json!(format!("g_uart{ch}"))),
            ("baud", or(p, "baud", json!(115_200))),
            (
                "callback",
                or_else(p, "callback", json!(format!("user_uart{ch}_callback"))),
            ),
            ("priority", or(p, "priority", json!(12))),
            ("transferTx", or_else(p, "transferTx", json!(""))),
            ("transferRx", or_else(p, "transferRx", json!(""))),
        ]));
    }
    list
}
pub(super) fn clock(mcu: &Value, key: &str) -> Result<f64, String> {
    rc::clock_hz(mcu, Some(&json!(key)))
}
// GPT timer instances (r_gpt), g_timerN on each enabled GPT channel: saw-wave PWM on the GTIOC pins set to it, or a
// periodic timer; the cycle-end (overflow) interrupt only when a callback is named, as RASC leaves it disabled
// otherwise.
pub(super) fn gpts_of(mcu: &Value) -> Result<Vec<Value>, String> {
    let mut list = Vec::new();
    for ch in rc::GPT_CHANNELS {
        let Some(p) = peripheral(mcu, &format!("GPT{ch}")).filter(|p| enabled(Some(p))) else {
            continue;
        };
        let mut used: Vec<&Value> = Vec::new();
        for (_, q) in pins(mcu) {
            if q.is_null() {
                return Err(BROKEN.into());
            }
            if q.get("function") == Some(&json!("Peripheral")) {
                used.extend(q.get("signal"));
            }
        }
        let has = |signal: String| used.contains(&&json!(signal));
        let (period, unit, duty) = (
            or(p, "period", json!(1)),
            or_else(p, "unit", json!("kHz")),
            or(p, "duty", json!(50)),
        );
        let counts = rc::gpt_counts(
            clock(mcu, "pclkd")?,
            &ch.to_string(),
            rc::GPT_32BIT.contains(&ch),
            to_num(Some(&period)),
            &show(Some(&unit)),
            to_num(Some(&duty)),
        )?;
        list.push(object(vec![
            ("channel", json!(ch)),
            ("name", json!(format!("g_timer{ch}"))),
            ("mode", or_else(p, "mode", json!("PWM"))),
            ("period", period),
            ("unit", unit),
            ("duty", duty),
            ("callback", or_else(p, "callback", json!(""))),
            ("priority", or(p, "priority", json!(12))),
            ("a", json!(has(format!("GPT{ch}_GTIOCA")))),
            ("b", json!(has(format!("GPT{ch}_GTIOCB")))),
            ("counts", counts),
        ]));
    }
    Ok(list)
}
// ADC instance (r_adc), g_adc0 with g_adc0_channel_cfg scanning the Analog pins' channels.
pub(super) fn adc_of(mcu: &Value) -> Result<Option<Value>, String> {
    let Some(p) = peripheral(mcu, "ADC0").filter(|p| enabled(Some(p))) else {
        return Ok(None);
    };
    let mut a = p.as_object().cloned().unwrap_or_default();
    a.insert("mode".into(), or_else(p, "mode", json!("SINGLE")));
    a.insert("resolution".into(), or(p, "resolution", json!(12)));
    a.insert("callback".into(), or_else(p, "callback", json!("")));
    a.insert("priority".into(), or(p, "priority", json!(12)));
    let mut channels: Vec<u32> = Vec::new();
    for (pin, q) in pins(mcu) {
        if q.is_null() {
            return Err(BROKEN.into());
        }
        if q.get("function") == Some(&json!("Analog")) {
            channels.extend(
                rc::ADC_CHANNELS
                    .iter()
                    .find(|(p, _)| *p == pin.as_str())
                    .map(|(_, c)| *c),
            );
        }
    }
    channels.sort_unstable();
    a.insert("channels".into(), json!(channels));
    Ok(Some(Value::Object(a)))
}
// AGT timer instances (r_agt), g_agtN periodic timers; the AGTn_INT (underflow) interrupt when a callback is named.
pub(super) fn agts_of(mcu: &Value) -> Result<Vec<Value>, String> {
    let mut list = Vec::new();
    for ch in rc::AGT_CHANNELS {
        let Some(p) = peripheral(mcu, &format!("AGT{ch}")).filter(|p| enabled(Some(p))) else {
            continue;
        };
        let (period, unit) = (or(p, "period", json!(100)), or_else(p, "unit", json!("ms")));
        let counts = rc::agt_counts(
            clock(mcu, "pclkb")?,
            &ch.to_string(),
            to_num(Some(&period)),
            &show(Some(&unit)),
        )?;
        list.push(object(vec![
            ("channel", json!(ch)),
            ("name", json!(format!("g_agt{ch}"))),
            ("period", period),
            ("unit", unit),
            (
                "callback",
                or(p, "callback", json!(format!("agt{ch}_callback"))),
            ),
            ("priority", or(p, "priority", json!(12))),
            ("counts", counts),
        ]));
    }
    Ok(list)
}
// I2C instances: masters (r_iic_master, g_i2c_masterN) and slaves (r_iic_slave, g_i2c_slaveN) — an IIC channel in
// slave mode. One priority for RXI/TXI/TEI and for ERI.
pub(super) fn iics_of(mcu: &Value, slave: bool) -> Result<Vec<Value>, String> {
    let mut list = Vec::new();
    for ch in rc::IIC_CHANNELS {
        let Some(p) = peripheral(mcu, &format!("IIC{ch}"))
            .filter(|p| enabled(Some(p)) && (p.get("mode") == Some(&json!("SLAVE"))) == slave)
        else {
            continue;
        };
        let kind = if slave { "slave" } else { "master" };
        let rate = or_else(p, "rate", json!("STANDARD"));
        let pclkb = clock(mcu, "pclkb")?;
        let timing = if slave {
            rc::iic_slave_clock(pclkb, Some(&rate))?
        } else {
            rc::iic_clock(pclkb, Some(&rate))?
        };
        list.push(object(vec![
            ("channel", json!(ch)),
            ("name", json!(format!("g_i2c_{kind}{ch}"))),
            ("rate", rate),
            (
                "slave",
                or(
                    p,
                    "slave",
                    json!(if slave { rc::IIC_SLAVE_ADDRESS } else { 0x50 }),
                ),
            ),
            (
                "callback",
                or_else(p, "callback", json!(format!("i2c_{kind}{ch}_callback"))),
            ),
            ("priority", or(p, "priority", json!(12))),
            ("clock", timing),
        ]));
    }
    Ok(list)
}
// Watchdog instances (r_wdt g_wdt0, r_iwdt g_iwdt0). No vector: an NMI goes through the BSP's NMI_Handler, which
// calls the driver's group-IRQ callback and so the user's.
pub(super) fn wdts_of(mcu: &Value) -> Vec<Value> {
    let mut list = Vec::new();
    for id in ["WDT", "IWDT"] {
        let Some(given) = peripheral(mcu, id).filter(|p| enabled(Some(p))) else {
            continue;
        };
        let (_, _, timeout, divider) = rc::wdt_info(id).unwrap();
        let p = Value::Object(spread(
            &json!({"timeout": timeout, "clockDiv": divider}),
            given,
        ));
        let kind = lower(id);
        list.push(object(vec![
            ("id", json!(id)),
            ("kind", json!(kind)),
            ("name", json!(format!("g_{kind}0"))),
            ("ctrl", json!(format!("{kind}_instance_ctrl_t"))),
            ("api", json!(format!("g_wdt_on_{kind}"))),
            (
                "startMode",
                if id == "IWDT" {
                    json!("AUTO")
                } else {
                    or_else(&p, "startMode", json!("REGISTER"))
                },
            ),
            ("timeout", p["timeout"].clone()),
            ("clockDiv", p["clockDiv"].clone()),
            ("windowStart", or(&p, "windowStart", json!(100))),
            ("windowEnd", or(&p, "windowEnd", json!(0))),
            ("reset", or_else(&p, "reset", json!("RESET"))),
            (
                "stopInSleep",
                json!(p.get("stopInSleep").is_some_and(truthy)),
            ),
            ("callback", or_else(&p, "callback", json!(""))),
        ]));
    }
    list
}
/// `{...defaults, ...the stack's settings, name}` of a stack that is on.
fn stack_of(mcu: &Value, id: &str, defaults: Value, name: &str) -> Option<Map<String, Value>> {
    let p = peripheral(mcu, id).filter(|p| enabled(Some(p)))?;
    let mut q = spread(&defaults, p);
    q.insert("name".into(), json!(name));
    Some(q)
}
pub(super) fn rtc_of(mcu: &Value) -> Option<Value> {
    stack_of(mcu, "RTC", rc::rtc_defaults(), "g_rtc0").map(Value::Object)
}
// Flash instance (r_flash_hp g_flash0) for the data flash. With Data Flash Background Operation the flash-ready and
// flash-error interrupts and the callback are generated; without it neither.
pub(super) fn flash_of(mcu: &Value) -> Option<Value> {
    let mut q = stack_of(mcu, "FLASH", rc::flash_defaults(), "g_flash0")?;
    if !q.get("bgo").is_some_and(truthy) {
        q.insert("callback".into(), json!(""));
    }
    Some(Value::Object(q))
}
pub(super) fn lpm_of(mcu: &Value) -> Option<Value> {
    stack_of(mcu, "LPM", rc::lpm_defaults(), "g_lpm0").map(Value::Object)
}
pub(super) fn usb_of(mcu: &Value) -> Option<Value> {
    stack_of(mcu, "USB", rc::usb_defaults(), "g_basic0").map(Value::Object)
}
pub(super) fn elc_of(mcu: &Value) -> Option<Value> {
    enabled(peripheral(mcu, "ELC")).then(|| json!({"name": "g_elc"}))
}
/// The event an ADC started by the ELC listens to.
pub(super) fn elc_links(mcu: &Value) -> Value {
    match peripheral(mcu, "ADC0")
        .filter(|a| enabled(Some(a)) && a.get("trigger") == Some(&json!("ELC")))
    {
        Some(adc) => json!({"ADC0": or_else(adc, "elcEvent", json!("GPT1_COUNTER_OVERFLOW"))}),
        None => json!({}),
    }
}
// Transfer instances (r_dtc / r_dmac, g_transferN). A UART's transfer is set up again by r_sci_uart (R_SCI_UART_Open
// writes its mode, size and register address), as with RASC.
pub(super) fn transfers_of(mcu: &Value) -> Vec<Value> {
    let Some(per) = mcu
        .get("peripherals")
        .filter(|p| truthy(p))
        .and_then(Value::as_object)
    else {
        return Vec::new();
    };
    let digits = |id: &str| {
        id.strip_prefix("TRANSFER")
            .filter(|d| !d.is_empty() && d.bytes().all(|b| b.is_ascii_digit()))
            .map(String::from)
    };
    let mut list: Vec<(f64, Value)> = Vec::new();
    for (id, p) in per {
        let Some(number) = digits(id).filter(|_| enabled(Some(p))) else {
            continue;
        };
        let mut q = spread(&rc::transfer_defaults(), p);
        let owner = per.iter().find(|(k, u)| {
            k.len() == 4
                && k.starts_with("SCI")
                && k.as_bytes()[3].is_ascii_digit()
                && enabled(Some(u))
                && !is_spi_mode(u)
                && (u.get("transferTx") == Some(&json!(id))
                    || u.get("transferRx") == Some(&json!(id)))
        });
        let own = owner.map(|(k, u)| (k.clone(), u.get("transferTx") == Some(&json!(id))));
        let dmac = q.get("driver") == Some(&json!("DMAC"));
        let callback = if dmac {
            q.get("callback")
                .filter(|c| truthy(c))
                .cloned()
                .unwrap_or(json!(""))
        } else {
            json!("")
        };
        let n: f64 = number.parse().unwrap_or(f64::NAN);
        q.insert("id".into(), json!(id));
        q.insert("n".into(), out(n));
        q.insert("name".into(), json!(format!("g_transfer{number}")));
        q.insert("callback".into(), callback);
        if let Some((uart, tx)) = &own {
            q.insert(
                "activation".into(),
                json!(format!("{uart}_{}", if *tx { "TXI" } else { "RXI" })),
            );
        } else if !q.contains_key("activation") {
            q.insert("activation".into(), Value::Null);
        }
        q.insert(
            "own".into(),
            own.map_or(Value::Null, |(uart, tx)| json!({"uart": uart, "tx": tx})),
        );
        list.push((n, Value::Object(q)));
    }
    list.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
    list.into_iter().map(|(_, t)| t).collect()
}
// CAN (r_can g_can0 on R_CAN0, feature 40): normal mailbox mode (no FIFO), the clock PCLKB, four mailboxes and one
// mask.
pub(super) fn can_of(mcu: &Value) -> Result<Option<Value>, String> {
    let Some(mut q) = stack_of(mcu, "CAN0", rc::can_defaults(), "g_can0") else {
        return Ok(None);
    };
    let timing = rc::can_timing(clock(mcu, "pclkb")?, to_num(q.get("bitrate")));
    q.insert("timing".into(), timing);
    Ok(Some(Value::Object(q)))
}
// SPI masters: r_spi on RSPI (g_spiN) and r_sci_spi on an SCI channel in simple SPI mode (g_sci_spiN). Both use
// spi_cfg_t with their own extended configuration; transfers end in the callback.
pub(super) fn spis_of(mcu: &Value, sci: bool) -> Result<Vec<Value>, String> {
    let mut list = Vec::new();
    let channels: &[u32] = if sci {
        &rc::SCI_SPI_CHANNELS
    } else {
        &rc::SPI_CHANNELS
    };
    for ch in channels {
        let id = format!("{}{ch}", if sci { "SCI" } else { "SPI" });
        let Some(p) = peripheral(mcu, &id).filter(|p| enabled(Some(p)) && (!sci || is_spi_mode(p)))
        else {
            continue;
        };
        let name = if sci {
            format!("g_sci_spi{ch}")
        } else {
            format!("g_spi{ch}")
        };
        let bitrate = or(p, "bitrate", json!(1_000_000));
        let mut t = vec![
            ("channel", json!(ch)),
            ("name", json!(name)),
            ("bitrate", bitrate.clone()),
            ("cpol", or(p, "cpol", json!(0))),
            ("cpha", or(p, "cpha", json!(0))),
            ("bitOrder", or_else(p, "bitOrder", json!("MSB"))),
            ("priority", or(p, "priority", json!(12))),
            (
                "callback",
                or_else(
                    p,
                    "callback",
                    json!(format!(
                        "{}{ch}_callback",
                        if sci { "sci_spi" } else { "spi" }
                    )),
                ),
            ),
        ];
        let (pclka, rate, shown) = (
            clock(mcu, "pclka")?,
            to_num(Some(&bitrate)),
            show(Some(&bitrate)),
        );
        if sci {
            t.push(("div", rc::sci_spi_bitrate(pclka, rate, &shown)?));
        } else {
            t.push(("ssl", or_else(p, "ssl", json!("SSL0"))));
            t.push(("div", rc::spi_bitrate(pclka, rate, &shown)?));
        }
        list.push(object(t));
    }
    Ok(list)
}
/// The FSP instances hal_data.c defines for an RA configuration, as the built-in interpreter declares them.
pub fn instances(mcu: &Value) -> Result<Value, String> {
    if mcu.is_null() {
        return Err(BROKEN.into());
    }
    let list = |v: Vec<Value>| Value::Array(v);
    let one = |v: Option<Value>| v.unwrap_or(Value::Null);
    Ok(object(vec![
        ("irqs", list(irqs_of(mcu)?)),
        ("uarts", list(uarts_of(mcu))),
        ("gpts", list(gpts_of(mcu)?)),
        ("adc", one(adc_of(mcu)?)),
        ("agts", list(agts_of(mcu)?)),
        ("iics", list(iics_of(mcu, false)?)),
        ("spis", list(spis_of(mcu, false)?)),
        ("sciSpis", list(spis_of(mcu, true)?)),
        ("wdts", list(wdts_of(mcu))),
        ("rtc", one(rtc_of(mcu))),
        ("iicSlaves", list(iics_of(mcu, true)?)),
        ("lpm", one(lpm_of(mcu))),
        ("flash", one(flash_of(mcu))),
        ("elc", one(elc_of(mcu))),
        ("elcLinks", elc_links(mcu)),
        ("transfers", list(transfers_of(mcu))),
        ("usb", one(usb_of(mcu))),
        ("can", one(can_of(mcu)?)),
    ]))
}
