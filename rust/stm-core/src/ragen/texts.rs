//! The C text of each instance.

use super::*;

fn callback_or_null(t: &Value) -> String {
    t.get("callback")
        .filter(|c| truthy(c))
        .map_or("NULL".to_string(), |c| show(Some(c)))
}
fn has_callback(t: &Value) -> bool {
    t.get("callback").is_some_and(truthy)
}
/// `(priority)` when the stack has a callback, else the interrupt is off.
fn ipl(t: &Value) -> String {
    if has_callback(t) {
        format!("({})", text_of(t, "priority"))
    } else {
        "(BSP_IRQ_DISABLED)".into()
    }
}
/// The declaration with the callback's prototype when one is named.
pub(super) fn decl(
    template: &str,
    prototype: &str,
    name: &str,
    t: &Value,
    more: &[(&'static str, String)],
) -> String {
    let callback = if has_callback(t) {
        fill(prototype, &[(name, t)], &[])
    } else {
        String::new()
    };
    let mut holes = vec![hole("#0", callback)];
    holes.extend(more.iter().cloned());
    fill(template, &[(name, t)], &holes)
}
fn unit_text(t: &Value) -> String {
    match t.get("unit").and_then(Value::as_str) {
        Some("Hz") => "Hz".into(),
        Some("kHz") => "kHz".into(),
        Some("s") => "seconds".into(),
        Some("ms") => "milliseconds".into(),
        Some("us") => "microseconds".into(),
        _ => "undefined".into(),
    }
}
pub(super) fn four_irqs(
    template: &str,
    values: &[(&str, &Value)],
    more: &[(&'static str, String)],
) -> String {
    ["RXI", "TXI", "TEI", "ERI"]
        .iter()
        .map(|k| {
            let mut holes = vec![hole("k", *k), hole("#0", lower(k)), hole("#1", lower(k))];
            holes.extend(more.iter().cloned());
            fill(template, values, &holes)
        })
        .collect::<Vec<_>>()
        .join("\n")
}
pub(super) fn adc_instance(a: &Value) -> String {
    let v = |k: &str, name: &str| fill(T_ADC_INSTANCE_V, &[], &[hole("k", k), hole("name", name)]);
    let is = |key: &str, value: &str| a.get(key).and_then(Value::as_str) == Some(value);
    let channels: Vec<String> = a["channels"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|c| format!("ADC_MASK_CHANNEL_{}", show(Some(c))))
        .collect();
    fill(
        T_ADC_INSTANCE,
        &[("a", a)],
        &[
            hole(
                "#0",
                if is("trigger", "ELC") {
                    "ADC_START_SOURCE_ELC_AD0"
                } else {
                    "ADC_START_SOURCE_DISABLED"
                },
            ),
            hole("#1", v("WINDOW_A", "window_a_irq")),
            hole("#2", v("WINDOW_B", "window_b_irq")),
            hole(
                "#3",
                if is("mode", "CONTINUOUS") {
                    "ADC_MODE_CONTINUOUS_SCAN"
                } else {
                    "ADC_MODE_SINGLE_SCAN"
                },
            ),
            hole("#4", callback_or_null(a)),
            hole(
                "#5",
                if has_callback(a) {
                    v("SCAN_END", "scan_end_irq")
                } else {
                    "    .scan_end_irq        = FSP_INVALID_VECTOR,".into()
                },
            ),
            hole("#6", ipl(a)),
            hole("#7", channels.join(" | ")),
        ],
    )
}
pub(super) fn agt_instance(t: &Value) -> Result<String, String> {
    let counts = t["counts"].get("counts");
    let half = there(counts)
        .and_then(crate::jsval::num)
        .map(|n| out((n / 2.0).floor()));
    Ok(fill(
        T_AGT_INSTANCE,
        &[("t", t)],
        &[
            hole("#0", unit_text(t)),
            hole("#1", format!("0x{}", base16(counts)?)),
            hole("#2", format!("0x{}", base16(half.as_ref())?)),
            hole("#3", callback_or_null(t)),
            hole("#4", ipl(t)),
        ],
    ))
}
fn rounded(v: Option<&Value>) -> String {
    js_number(js_round(to_num(v)))
}
pub(super) fn iic_instance(t: &Value, slave: bool) -> Result<String, String> {
    let c = &t["clock"];
    let address = pad_start2(base16(t.get("slave"))?);
    let (template, each) = if slave {
        (T_IIC_SLAVE_INSTANCE, T_IIC_SLAVE_INSTANCE_V)
    } else {
        (T_IIC_INSTANCE, T_IIC_INSTANCE_V)
    };
    let irqs = four_irqs(each, &[("t", t)], &[]);
    let holes = if slave {
        vec![hole("#0", address), hole("#1", irqs)]
    } else {
        vec![
            hole("#0", rounded(c.get("actual"))),
            hole("#1", rounded(c.get("duty"))),
            hole("#2", address),
            hole("#3", irqs),
        ]
    };
    Ok(fill(template, &[("t", t), ("c", c)], &holes))
}
pub(super) fn wdt_instance(w: &Value) -> String {
    fill(
        T_WDT_INSTANCE,
        &[("w", w)],
        &[
            hole(
                "#0",
                if w["stopInSleep"] == true {
                    "ENABLE"
                } else {
                    "DISABLE"
                },
            ),
            hole("#1", callback_or_null(w)),
        ],
    )
}
// RTC instance (r_rtc g_rtc0): calendar with the alarm, periodic and carry interrupts (rtc_alarm_periodic_isr serves
// the first two, rtc_carry_isr the carry, which R_RTC_CalendarTimeGet needs).
pub(super) fn rtc_instance(t: &Value) -> String {
    let off = |key: &str| t.get(key).is_none_or(Value::is_null);
    let v = |k: &str, field: &str, key: &str| {
        let name = format!("{field:<24}");
        if off(key) {
            format!("    .{name}= FSP_INVALID_VECTOR,")
        } else {
            fill(T_RTC_INSTANCE_V, &[], &[hole("k", k), hole("name", name)])
        }
    };
    let level = |key: &str| {
        if off(key) {
            "(BSP_IRQ_DISABLED)".to_string()
        } else {
            format!("({})", text_of(t, key))
        }
    };
    fill(
        T_RTC_INSTANCE,
        &[("t", t)],
        &[
            hole(
                "#0",
                if t.get("clockSource") == Some(&json!("SUBCLOCK")) {
                    "RTC_CLOCK_SOURCE_SUBCLK"
                } else {
                    "RTC_CLOCK_SOURCE_LOCO"
                },
            ),
            hole("#1", callback_or_null(t)),
            hole("#2", level("alarmPriority")),
            hole("#3", level("periodicPriority")),
            hole("#4", level("carryPriority")),
            hole("#5", v("ALARM", "alarm_irq", "alarmPriority")),
            hole("#6", v("PERIOD", "periodic_irq", "periodicPriority")),
            hole("#7", v("CARRY", "carry_irq", "carryPriority")),
        ],
    )
}
pub(super) fn flash_instance(t: &Value) -> String {
    let bgo = t.get("bgo").is_some_and(truthy);
    let v = |k: &str, field: &str| {
        let name = format!("{field:<20}");
        if bgo {
            fill(T_FLASH_INSTANCE_V, &[], &[hole("k", k), hole("name", name)])
        } else {
            format!("    .{name}= FSP_INVALID_VECTOR,")
        }
    };
    let level = |key: &str| {
        if bgo {
            format!("({})", text_of(t, key))
        } else {
            "(BSP_IRQ_DISABLED)".to_string()
        }
    };
    fill(
        T_FLASH_INSTANCE,
        &[("t", t)],
        &[
            hole("#0", if bgo { "true" } else { "false" }),
            hole("#1", callback_or_null(t)),
            hole("#2", v("FRDYI", "irq")),
            hole("#3", v("FIFERR", "err_irq")),
            hole("#4", level("errorPriority")),
            hole("#5", level("readyPriority")),
        ],
    )
}
// Low power modes instance (r_lpm g_lpm0), as RASC writes it for the RA6E1: the mode, the Software Standby wake
// sources (WUPEN), and the Deep Software Standby options (IOKEEP, DEEPCUT, the cancel sources and the edges of the
// pin sources). Snooze is not offered: its fields get the values RASC writes for "no snooze".
pub(super) fn lpm_instance(t: &Value) -> Result<String, String> {
    let names = |key: &str| -> Result<Vec<String>, String> {
        t.get(key)
            .and_then(Value::as_array)
            .map(|a| a.iter().map(|x| show(Some(x))).collect())
            .ok_or_else(|| BROKEN.to_string())
    };
    let any = |mut items: Vec<String>, kind: &str| {
        items.push(format!("({kind}) 0"));
        items.join(" | ")
    };
    let (wake, cancel) = (names("wake")?, names("cancel")?);
    // `cancelRising.includes(name)`: of a list, or of a text (then a part of it counts).
    let rising_text = t.get("cancelRising").and_then(Value::as_str);
    // It is asked only for a pin source, so what it holds does not matter without one.
    let needed = rising_text.is_none() && cancel.iter().any(|s| s.starts_with("IRQ"));
    let rising = if needed {
        names("cancelRising")?
    } else {
        Vec::new()
    };
    let is_rising = |s: &String| {
        rising_text.map_or_else(|| rising.contains(s), |text| text.contains(s.as_str()))
    };
    let edges: Vec<String> = cancel
        .iter()
        .filter(|s| s.starts_with("IRQ"))
        .map(|s| {
            format!(
                "LPM_DEEP_STANDBY_CANCEL_SOURCE_{s}_{}",
                if is_rising(s) { "RISING" } else { "FALLING" }
            )
        })
        .collect();
    Ok(fill(
        T_LPM_INSTANCE,
        &[("t", t)],
        &[
            hole(
                "#0",
                any(
                    wake.iter()
                        .map(|s| format!("LPM_STANDBY_WAKE_SOURCE_{s}"))
                        .collect(),
                    "lpm_standby_wake_source_t",
                ),
            ),
            hole(
                "#1",
                if t.get("ioKeep").is_some_and(truthy) {
                    "LPM_IO_PORT_NO_CHANGE"
                } else {
                    "LPM_IO_PORT_RESET"
                },
            ),
            hole(
                "#2",
                any(
                    cancel
                        .iter()
                        .map(|s| format!("LPM_DEEP_STANDBY_CANCEL_SOURCE_{s}"))
                        .collect(),
                    "lpm_deep_standby_cancel_source_t",
                ),
            ),
            hole("#3", any(edges, "lpm_deep_standby_cancel_edge_t")),
        ],
    ))
}
// Event Link Controller (r_elc g_elc, feature 36): its link table g_elc_cfg in ra_gen/elc_data.c as RASC writes it
// (one entry per ELC_PERIPHERAL_*: the event an ADC started by the ELC listens to, else none).
pub(super) fn elc_data(mcu: &Value) -> String {
    let links = elc_links(mcu);
    let lines: Vec<String> = rc::ELC_PERIPHERALS
        .iter()
        .map(|(k, _)| match links.get(*k).filter(|l| truthy(l)) {
            Some(event) => {
                let event = show(Some(event));
                format!(
                    "    .link[ELC_PERIPHERAL_{k}] = ELC_EVENT_{event}, /* {} */",
                    event.replace('_', " ")
                )
            }
            None => format!("    .link[ELC_PERIPHERAL_{k}] = ELC_EVENT_NONE, /* No allocation */"),
        })
        .collect();
    header("ELC source file") + &fill(T_ELC_DATA, &[], &[hole("#0", lines.join("\n"))])
}
pub(super) fn is_dtc(t: &Value) -> bool {
    t.get("driver") == Some(&json!("DTC"))
}
fn transfer_info(t: &Value) -> String {
    // r_sci_uart overwrites a UART transfer's settings word and register address in R_SCI_UART_Open.
    let own = t.get("own").filter(|o| truthy(o));
    let of_uart = own.map(|o| {
        let tx = o.get("tx").is_some_and(truthy);
        json!({"mode": "NORMAL", "size": 1, "srcMode": if tx { "INCREMENTED" } else { "FIXED" }, "destMode": if tx { "FIXED" } else { "INCREMENTED" }, "repeatArea": "SOURCE", "irq": "END"})
    });
    let m = of_uart.as_ref().unwrap_or(t);
    let size = match show(m.get("size")).as_str() {
        "1" => "TRANSFER_SIZE_1_BYTE",
        "2" => "TRANSFER_SIZE_2_BYTE",
        "4" => "TRANSFER_SIZE_4_BYTE",
        _ => "undefined",
    };
    let count = |key: &str| {
        if own.is_some() {
            "0".to_string()
        } else {
            text_of(t, key)
        }
    };
    fill(
        T_TRANSFER_INFO,
        &[("t", t), ("m", m)],
        &[
            hole(
                "#0",
                if is_dtc(t) {
                    " DTC_TRANSFER_INFO_ALIGNMENT"
                } else {
                    ""
                },
            ),
            hole("#1", size),
            hole("#2", count("blocks")),
            hole("#3", count("length")),
        ],
    )
}
pub(super) fn transfer_decl(t: &Value) -> String {
    let callback = if has_callback(t) {
        fill(T_TRANSFER_DECL_2, &[("t", t)], &[])
    } else {
        String::new()
    };
    fill(
        T_TRANSFER_DECL,
        &[("t", t)],
        &[
            hole("#0", if is_dtc(t) { "dtc" } else { "dmac" }),
            hole("#1", callback),
        ],
    )
}
pub(super) fn transfer_instance(t: &Value) -> String {
    let ext = if is_dtc(t) {
        fill(T_TRANSFER_INSTANCE_EXT, &[("t", t)], &[])
    } else {
        let activation = text_of(t, "activation");
        fill(
            T_TRANSFER_INSTANCE_EXT_2,
            &[("t", t)],
            &[
                hole("#0", ipl(t)),
                hole("#1", callback_or_null(t)),
                hole(
                    "#2",
                    if activation == "SOFTWARE" {
                        "ELC_EVENT_NONE".to_string()
                    } else {
                        format!("ELC_EVENT_{activation}")
                    },
                ),
            ],
        )
    };
    fill(
        T_TRANSFER_INSTANCE,
        &[("t", t)],
        &[
            hole("ext", ext),
            hole("#0", if is_dtc(t) { "dtc" } else { "dmac" }),
            hole("#1", transfer_info(t)),
            hole("#2", if is_dtc(t) { "cfg_extend" } else { "extend" }),
            hole("#3", lower(&text_of(t, "driver"))),
        ],
    )
}
fn padded_irq(template: &str, k: &str, field: &str, width: usize) -> String {
    let name = format!("{field:<width$}");
    fill(
        template,
        &[],
        &[hole("k", k), hole("#0", name.clone()), hole("#1", name)],
    )
}
pub(super) fn usb_instance(t: &Value) -> String {
    fill(
        T_USB_INSTANCE,
        &[("t", t)],
        &[
            hole("#0", padded_irq(T_USB_INSTANCE_V, "INT", "irq", 19)),
            hole("#1", padded_irq(T_USB_INSTANCE_V, "RESUME", "irq_r", 19)),
            hole("#2", callback_or_null(t)),
        ],
    )
}
/// PLL2 and UCLK settings that give the USB clock 48 MHz from the HOCO (`hoco_mhz` 16, 18 or 20): PLL2 input 8-24 MHz
/// and output 120-240 MHz, the UCLK dividers of bsp_clocks.h. PLL2 divider /2 first (the BSP default), then /1 and
/// /3; the largest multiplier.
pub fn usb_clock(hoco_mhz: f64) -> Option<(u32, u32, f64, f64)> {
    for div in [2u32, 1, 3] {
        for mul in (10..=30u32).rev() {
            let input = hoco_mhz / f64::from(div);
            let pll = input * f64::from(mul);
            let usb_div = pll / 48.0;
            if (8.0..=24.0).contains(&input)
                && (120.0..=240.0).contains(&pll)
                && [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 8.0, 10.0, 16.0].contains(&usb_div)
            {
                return Some((div, mul, pll, usb_div));
            }
        }
    }
    None
}
// r_can.c's Open reads mailbox_type of all 32 can_mailbox_t entries, so 32 are generated: entries 4-31 are transmit
// mailboxes with ID 0, which Open leaves cleared. It reads one mask a group of four mailboxes: entries 1-7 hold
// 0x1FFFFFFF (CAN_DEFAULT_MASK, "no mask"), never read.
pub(super) fn can_instance(t: &Value) -> Result<String, String> {
    let extended = t.get("idMode") == Some(&json!("EXTENDED"));
    let id_mode = if extended {
        "CAN_ID_MODE_EXTENDED"
    } else {
        "CAN_ID_MODE_STANDARD"
    };
    let mailbox = |id: f64, receive: bool, i: usize| {
        fill(
            T_CAN_INSTANCE_MB,
            &[],
            &[
                hole("idMode", id_mode),
                hole("i", i.to_string()),
                hole("#0", hex(id, if extended { 8 } else { 3 })),
                hole(
                    "#1",
                    if receive {
                        "CAN_MAILBOX_RECEIVE"
                    } else {
                        "CAN_MAILBOX_TRANSMIT"
                    },
                ),
            ],
        )
    };
    let Some(boxes) = t.get("mailboxes").and_then(Value::as_array) else {
        return Err(BROKEN.into());
    };
    let mut lines: Vec<String> = Vec::new();
    for (i, m) in boxes.iter().enumerate() {
        if m.is_null() {
            return Err(BROKEN.into());
        }
        lines.push(mailbox(
            to_num(m.get("id")),
            m.get("type") == Some(&json!("RECEIVE")),
            i,
        ));
    }
    lines.extend((0..28).map(|i| mailbox(0.0, false, i + 4)));
    if t["timing"].is_null() {
        return Err(BROKEN.into());
    }
    Ok(fill(
        T_CAN_INSTANCE,
        &[("t", t)],
        &[
            hole("#0", hex(to_num(t.get("mask")), 8)),
            hole("#1", lines.join("\n")),
            hole(
                "#2",
                if extended {
                    "CAN_GLOBAL_ID_MODE_EXTENDED"
                } else {
                    "CAN_GLOBAL_ID_MODE_STANDARD"
                },
            ),
            hole("#3", padded_irq(T_CAN_INSTANCE_V, "ERROR", "error_irq", 12)),
            hole(
                "#4",
                padded_irq(T_CAN_INSTANCE_V, "MAILBOX_RX", "rx_irq", 12),
            ),
            hole(
                "#5",
                padded_irq(T_CAN_INSTANCE_V, "MAILBOX_TX", "tx_irq", 12),
            ),
        ],
    ))
}
/// OFS0 as bsp_mcu_ofs_cfg.h gives it to the BSP (bsp_linker.c places it at 0x0100A100).
pub(super) fn ofs_cfg(mcu: &Value) -> String {
    let iwdt = enabled(peripheral(mcu, "IWDT"));
    let wdt = peripheral(mcu, "WDT")
        .is_some_and(|w| enabled(Some(w)) && w.get("startMode") == Some(&json!("AUTO")));
    header("configuration header file")
        + &fill(
            T_OFS_CFG,
            &[],
            &[
                hole(
                    "#0",
                    if iwdt {
                        "auto-start (IWDTSTRT = 0)"
                    } else {
                        "stopped"
                    },
                ),
                hole(
                    "#1",
                    if wdt {
                        "auto-start (WDTSTRT = 0)"
                    } else {
                        "register-start"
                    },
                ),
                hole("#2", hex(f64::from(rc::ofs0(mcu)), 8)),
            ],
        )
}
fn spi_cfg(t: &Value, event: &str, ext: String) -> String {
    let on = |key: &str| t.get(key).is_some_and(truthy);
    fill(
        T_SPI_CFG,
        &[("t", t)],
        &[
            hole("ext", ext),
            hole(
                "#0",
                four_irqs(T_SPI_CFG_V, &[("t", t)], &[hole("event", event)]),
            ),
            hole(
                "#1",
                if on("cpha") {
                    "SPI_CLK_PHASE_EDGE_EVEN"
                } else {
                    "SPI_CLK_PHASE_EDGE_ODD"
                },
            ),
            hole(
                "#2",
                if on("cpol") {
                    "SPI_CLK_POLARITY_HIGH"
                } else {
                    "SPI_CLK_POLARITY_LOW"
                },
            ),
            hole(
                "#3",
                if t.get("bitOrder") == Some(&json!("LSB")) {
                    "SPI_BIT_ORDER_LSB_FIRST"
                } else {
                    "SPI_BIT_ORDER_MSB_FIRST"
                },
            ),
            hole("#4", if event == "SPI" { "spi" } else { "sci" }),
        ],
    )
}
// RSPI: 4-wire SPI with SSL0 asserted by the peripheral, or clock synchronous (3-wire) when the program drives CS
// itself.
pub(super) fn spi_instance(t: &Value, sci: bool) -> String {
    let name = text_of(t, "name");
    let actual = rounded(t["div"].get("actual"));
    if sci {
        fill(
            T_SCI_SPI_INSTANCE,
            &[("t", t)],
            &[
                hole("#0", actual),
                hole("#1", spi_cfg(t, "SCI", format!("{name}_cfg_extend"))),
            ],
        )
    } else {
        fill(
            T_SPI_INSTANCE,
            &[("t", t)],
            &[
                hole(
                    "#0",
                    if t.get("ssl") == Some(&json!("SSL0")) {
                        "SPI_SSL_MODE_SPI"
                    } else {
                        "SPI_SSL_MODE_CLK_SYN"
                    },
                ),
                hole("#1", actual),
                hole("#2", spi_cfg(t, "SPI", format!("{name}_ext_cfg"))),
            ],
        )
    }
}
pub(super) fn gpt_decl(t: &Value) -> String {
    let text = decl(T_GPT_DECL, T_GPT_DECL_2, "t", t, &[]);
    text.strip_suffix('\n').map_or(text.clone(), String::from)
}
pub(super) fn gpt_instance(t: &Value) -> Result<String, String> {
    let v = |k: &str, name: &str| {
        fill(
            T_GPT_INSTANCE_V,
            &[("t", t)],
            &[hole("k", k), hole("name", name)],
        )
    };
    let pwm = t.get("mode") == Some(&json!("PWM"));
    // `t.a && t.mode === 'PWM'` printed: the first one that is false, or the second.
    let output = |key: &str| {
        if t[key] == true {
            pwm.to_string()
        } else {
            show(t.get(key))
        }
    };
    let compares = [
        ("CAPTURE_COMPARE_A", "capture_a_irq"),
        ("CAPTURE_COMPARE_B", "capture_b_irq"),
        ("COMPARE_C", "compare_match_c_irq"),
        ("COMPARE_D", "compare_match_d_irq"),
        ("COMPARE_E", "compare_match_e_irq"),
        ("COMPARE_F", "compare_match_f_irq"),
    ];
    Ok(fill(
        T_GPT_INSTANCE,
        &[("t", t)],
        &[
            hole("#0", output("a")),
            hole("#1", output("b")),
            hole(
                "#2",
                compares
                    .iter()
                    .map(|(k, n)| v(k, n))
                    .collect::<Vec<_>>()
                    .join("\n"),
            ),
            hole(
                "#3",
                if pwm {
                    "TIMER_MODE_PWM"
                } else {
                    "TIMER_MODE_PERIODIC"
                },
            ),
            hole("#4", unit_text(t)),
            hole("#5", format!("0x{}", base16(t["counts"].get("counts"))?)),
            hole("#6", format!("0x{}", base16(t["counts"].get("duty"))?)),
            hole("#7", callback_or_null(t)),
            hole("#8", ipl(t)),
            hole("#9", v("COUNTER_OVERFLOW", "cycle_end_irq")),
        ],
    ))
}
/// PCLKA of an RA MCU configuration in Hz (the SCI clock).
pub fn pclka(mcu: &Value) -> Result<f64, String> {
    if mcu.is_null() {
        return Err(BROKEN.into());
    }
    clock(mcu, "pclka")
}
/// SCI asynchronous baud register settings closest to `baud` (CKS, BRR, ABCS, BGDM; no modulation), as RASC computes
/// them: (abcs, bgdm, cks, brr, error, actual).
pub fn sci_baud(
    pclk: f64,
    baud: f64,
    shown: &str,
) -> Result<(u32, u32, u32, f64, f64, f64), String> {
    let mut best: Option<(u32, u32, u32, f64, f64, f64)> = None;
    for (abcs, bgdm) in [(0u32, 1u32), (1, 1), (0, 0), (1, 0)] {
        for n in 0..4u32 {
            let c = f64::from(64u32 >> (abcs + bgdm));
            let scale = 2f64.powi(2 * n as i32 - 1);
            let count = js_round(pclk / (c * scale * baud)) - 1.0;
            if !(0.0..=255.0).contains(&count) && !count.is_nan() {
                continue;
            }
            let actual = pclk / (c * scale * (count + 1.0));
            let error = (actual - baud).abs() / baud * 100.0;
            if best.is_none_or(|b| error < b.4 - 1e-9) {
                best = Some((abcs, bgdm, n, count, error, actual));
            }
        }
    }
    best.ok_or_else(|| format!("{shown} bps: SCI로 만들 수 없는 통신 속도입니다."))
}
/// The interrupt slots the vector table allocates, in RASC order (first-come numbering from 0).
pub fn vectors(mcu: &Value) -> Result<Vec<Value>, String> {
    if mcu.is_null() {
        return Err(BROKEN.into());
    }
    let mut list: Vec<(String, String, String)> = Vec::new();
    let four = |list: &mut Vec<(String, String, String)>,
                isr: &str,
                unit: &str,
                t: &Value,
                labels: [&str; 4]| {
        for (kind, label) in ["RXI", "TXI", "TEI", "ERI"].iter().zip(labels) {
            let event = format!("{unit}{}_{kind}", text_of(t, "channel"));
            list.push((
                format!("{isr}_{}_isr", lower(kind)),
                event.clone(),
                format!("{unit}{} {kind} ({label})", text_of(t, "channel")),
            ));
        }
    };
    const SCI: [&str; 4] = [
        "Receive data full",
        "Transmit data empty",
        "Transmit end",
        "Receive error",
    ];
    const IIC: [&str; 4] = [
        "Receive data full",
        "Transmit data empty",
        "Transmit end",
        "Transfer error",
    ];
    for u in uarts_of(mcu) {
        four(&mut list, "sci_uart", "SCI", &u, SCI);
    }
    for irq in irqs_of(mcu)? {
        let ch = text_of(&irq, "channel");
        list.push((
            "r_icu_isr".into(),
            format!("ICU_IRQ{ch}"),
            format!("ICU IRQ{ch} (External pin interrupt {ch})"),
        ));
    }
    if adc_of(mcu)?.is_some_and(|a| has_callback(&a)) {
        list.push((
            "adc_scan_end_isr".into(),
            "ADC0_SCAN_END".into(),
            "ADC0 SCAN END (End of A/D scanning operation)".into(),
        ));
    }
    for t in iics_of(mcu, false)? {
        four(&mut list, "iic_master", "IIC", &t, IIC);
    }
    for t in agts_of(mcu)?.iter().filter(|t| has_callback(t)) {
        let ch = text_of(t, "channel");
        list.push((
            "agt_int_isr".into(),
            format!("AGT{ch}_INT"),
            format!("AGT{ch} INT (AGT interrupt)"),
        ));
    }
    for t in gpts_of(mcu)?.iter().filter(|t| has_callback(t)) {
        let ch = text_of(t, "channel");
        list.push((
            "gpt_counter_overflow_isr".into(),
            format!("GPT{ch}_COUNTER_OVERFLOW"),
            format!("GPT{ch} COUNTER OVERFLOW (Overflow)"),
        ));
    }
    // Modules added after the first set go last, so the slots of existing projects keep their numbers.
    for t in spis_of(mcu, false)? {
        four(
            &mut list,
            "spi",
            "SPI",
            &t,
            [
                "Receive buffer full",
                "Transmit buffer empty",
                "Transmission complete event",
                "Error",
            ],
        );
    }
    for t in spis_of(mcu, true)? {
        four(&mut list, "sci_spi", "SCI", &t, SCI);
    }
    if let Some(rtc) = rtc_of(mcu) {
        for (k, isr, label, key) in [
            (
                "ALARM",
                "rtc_alarm_periodic_isr",
                "Alarm interrupt",
                "alarmPriority",
            ),
            (
                "PERIOD",
                "rtc_alarm_periodic_isr",
                "Periodic interrupt",
                "periodicPriority",
            ),
            ("CARRY", "rtc_carry_isr", "Carry interrupt", "carryPriority"),
        ] {
            if rtc.get(key).is_some_and(|p| !p.is_null()) {
                list.push((isr.into(), format!("RTC_{k}"), format!("RTC {k} ({label})")));
            }
        }
    }
    // I2C slave (r_iic_slave): the channel's four IIC events with the slave driver's ISRs (no wakeup vector).
    for t in iics_of(mcu, true)? {
        four(&mut list, "iic_slave", "IIC", &t, IIC);
    }
    // Flash (r_flash_hp) with background operation: flash ready first, then the access error.
    if flash_of(mcu).is_some_and(|f| f.get("bgo").is_some_and(truthy)) {
        for (k, label) in [
            ("FRDYI", "Flash ready interrupt"),
            ("FIFERR", "Flash access error interrupt"),
        ] {
            list.push((
                format!("fcu_{}_isr", lower(k)),
                format!("FCU_{k}"),
                format!("FCU {k} ({label})"),
            ));
        }
    }
    // DMAC channels with a callback: the transfer end interrupt, in transfer-instance order.
    for t in transfers_of(mcu)
        .iter()
        .filter(|t| !is_dtc(t) && t.get("driver") == Some(&json!("DMAC")) && has_callback(t))
    {
        let ch = text_of(t, "channel");
        list.push((
            "dmac_int_isr".into(),
            format!("DMAC{ch}_INT"),
            format!("DMAC{ch} INT (DMAC{ch} transfer end)"),
        ));
    }
    // USB PCDC (feature 41) and CAN (feature 40), appended so the slots above keep their numbers.
    if usb_of(mcu).is_some() {
        for (k, isr, label) in [
            ("INT", "usbfs_interrupt_handler", "USBFS interrupt"),
            ("RESUME", "usbfs_resume_handler", "USBFS resume interrupt"),
        ] {
            list.push((
                isr.into(),
                format!("USBFS_{k}"),
                format!("USBFS {k} ({label})"),
            ));
        }
    }
    if can_of(mcu)?.is_some() {
        for (k, isr, label) in [
            ("ERROR", "can_error_isr", "Error interrupt"),
            ("MAILBOX_RX", "can_rx_isr", "Reception complete interrupt"),
            (
                "MAILBOX_TX",
                "can_tx_isr",
                "Transmission complete interrupt",
            ),
        ] {
            list.push((
                isr.into(),
                format!("CAN0_{k}"),
                format!("CAN0 {k} ({label})"),
            ));
        }
    }
    Ok(list.into_iter().enumerate().map(|(i, (isr, event, label))| json!({"isr": isr, "event": event, "label": label, "vector": event, "index": i})).collect())
}
