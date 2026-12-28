//! The generated files (ra_gen, ra_cfg, script).

use super::*;

fn clock_cfg(c: &Value, mcu: &Value) -> String {
    // With the USB stack (feature 41) PLL2 runs from the HOCO and is the USB clock (UCLK 48 MHz); without it the
    // lines are as before.
    let usb = if usb_of(mcu).is_some() {
        usb_clock(to_num(c.get("hocoMHz")))
    } else {
        None
    };
    let hoco = match show(c.get("hocoMHz")).as_str() {
        "16" => "0",
        "18" => "1",
        "20" => "2",
        _ => "undefined",
    };
    let pll2 = match usb {
        Some((div, mul, _, _)) => fill(
            T_CLOCK_CFG_2,
            &[],
            &[
                hole("usb.pllDiv", div.to_string()),
                hole("usb.pllMul", mul.to_string()),
                hole("#0", format!("BSP_CLOCKS_PLL_DIV_{div}")),
            ],
        ),
        None => T_CLOCK_CFG_3.to_string(),
    };
    let usb_div = usb.map_or("5".to_string(), |u| js_number(u.3));
    let sub_clock = peripheral(mcu, "RTC")
        .is_some_and(|r| enabled(Some(r)) && r.get("clockSource") == Some(&json!("SUBCLOCK")));
    header("configuration header file")
        + &fill(
            T_CLOCK_CFG,
            &[("c", c)],
            &[
                hole("#0", hoco),
                hole("#1", pll2),
                hole(
                    "#2",
                    if usb.is_some() {
                        "#define BSP_CFG_UCLK_SOURCE (BSP_CLOCKS_SOURCE_CLOCK_PLL2) /* UCLK Src: PLL2 */"
                    } else {
                        "#define BSP_CFG_UCLK_SOURCE (BSP_CLOCKS_CLOCK_DISABLED) /* UCLK Disabled */"
                    },
                ),
                hole("#3", usb_div.clone()),
                hole("#4", usb_div),
                hole("#5", if sub_clock { T_CLOCK_CFG_4 } else { "" }),
            ],
        )
}
fn bsp_cfg(mcu: &Value) -> Result<String, String> {
    let size = |key: &str| {
        base16(Some(
            &mcu.get("bsp")
                .and_then(|b| b.get(key))
                .filter(|v| !v.is_null())
                .cloned()
                .unwrap_or(json!(0x400)),
        ))
    };
    Ok(header("configuration header file")
        + &fill(
            T_BSP_CFG,
            &[],
            &[
                hole(
                    "#0",
                    if enabled(peripheral(mcu, "RTC")) {
                        "1"
                    } else {
                        "0"
                    },
                ),
                hole("#1", size("stackBytes")?),
                hole("#2", size("heapBytes")?),
            ],
        ))
}
fn pin_cfg_h(mcu: &Value) -> Result<String, String> {
    let mut labels: Vec<String> = Vec::new();
    for (pin, p) in pins(mcu) {
        if p.is_null() {
            return Err(BROKEN.into());
        }
        if let Some(label) = p.get("label").filter(|l| truthy(l)) {
            labels.push(format!(
                "#define {} ({})",
                show(Some(label)),
                io_name(Some(&json!(pin)))?
            ));
        }
    }
    Ok(header("configuration header file")
        + &fill(
            T_PIN_CFG_H,
            &[],
            &[
                hole("#0", labels.join("\n")),
                hole("#1", if labels.is_empty() { "" } else { "\n" }),
            ],
        ))
}
fn pin_data(mcu: &Value) -> Result<String, String> {
    let mut list: Vec<(String, &String, &Value)> = pins(mcu)
        .map(|(pin, p)| (rc::pin_name(Some(&json!(pin))), pin, p))
        .collect();
    list.sort_by(|a, b| a.0.cmp(&b.0));
    let mut lines: Vec<String> = Vec::new();
    for (_, pin, p) in list {
        let mut named = p.as_object().cloned().unwrap_or_default();
        named.insert("name".into(), json!(pin));
        lines.push(fill(
            T_PIN_DATA_2,
            &[],
            &[
                hole("#0", io_name(Some(&json!(pin)))?),
                hole("#1", pin_cfg_word(Some(&Value::Object(named)))?),
            ],
        ));
    }
    Ok(header("pin source file") + &fill(T_PIN_DATA, &[], &[hole("#0", lines.join("\n"))]))
}
fn vector_h(list: &[Value]) -> String {
    let mut isrs: Vec<String> = Vec::new();
    for v in list {
        let isr = text_of(v, "isr");
        if !isrs.contains(&isr) {
            isrs.push(isr);
        }
    }
    let entries: Vec<String> = list
        .iter()
        .map(|v| fill(T_VECTOR_H_2, &[("v", v)], &[]))
        .collect();
    header("vector header file")
        + &fill(
            T_VECTOR_H,
            &[],
            &[
                hole("vectors.length", list.len().to_string()),
                hole("#0", list.len().max(1).to_string()),
                hole(
                    "#1",
                    isrs.iter()
                        .map(|f| format!("void {f}(void);"))
                        .collect::<Vec<_>>()
                        .join("\n"),
                ),
                hole("#2", entries.join("\n")),
            ],
        )
}
fn vector_c(list: &[Value]) -> String {
    let table: Vec<String> = list
        .iter()
        .enumerate()
        .map(|(i, v)| {
            format!(
                "    [{i}] = {}, /* {} */",
                text_of(v, "isr"),
                text_of(v, "label")
            )
        })
        .collect();
    let events: Vec<String> = list
        .iter()
        .enumerate()
        .map(|(i, v)| {
            format!(
                "    [{i}] = BSP_PRV_VECT_ENUM(EVENT_{},GROUP{}), /* {} */",
                text_of(v, "event"),
                i % 8,
                text_of(v, "label")
            )
        })
        .collect();
    header("vector source file")
        + &fill(
            T_VECTOR_C,
            &[],
            &[hole("#0", table.join("\n")), hole("#1", events.join("\n"))],
        )
}
fn hal_data_h(mcu: &Value) -> Result<String, String> {
    let (irqs, uarts) = (irqs_of(mcu)?, uarts_of(mcu));
    let (gpts, adc, iics, agts) = (
        gpts_of(mcu)?,
        adc_of(mcu)?,
        iics_of(mcu, false)?,
        agts_of(mcu)?,
    );
    let (spis, sci_spis, wdts, rtc, slaves) = (
        spis_of(mcu, false)?,
        spis_of(mcu, true)?,
        wdts_of(mcu),
        rtc_of(mcu),
        iics_of(mcu, true)?,
    );
    let (lpm, flash, transfers, elc, usb, can) = (
        lpm_of(mcu),
        flash_of(mcu),
        transfers_of(mcu),
        elc_of(mcu),
        usb_of(mcu),
        can_of(mcu)?,
    );
    let mut includes = String::new();
    let mut include = |on: bool, text: &str| {
        if on {
            includes.push_str(text);
        }
    };
    include(
        !irqs.is_empty(),
        "#include \"r_icu.h\"\n#include \"r_external_irq_api.h\"\n",
    );
    include(
        !uarts.is_empty(),
        "#include \"r_sci_uart.h\"\n#include \"r_uart_api.h\"\n",
    );
    include(
        !gpts.is_empty(),
        "#include \"r_gpt.h\"\n#include \"r_timer_api.h\"\n",
    );
    include(
        adc.is_some(),
        "#include \"r_adc.h\"\n#include \"r_adc_api.h\"\n",
    );
    include(
        !iics.is_empty(),
        "#include \"r_iic_master.h\"\n#include \"r_i2c_master_api.h\"\n",
    );
    include(!agts.is_empty(), "#include \"r_agt.h\"\n");
    include(
        !agts.is_empty() && gpts.is_empty(),
        "#include \"r_timer_api.h\"\n",
    );
    include(!spis.is_empty(), "#include \"r_spi.h\"\n");
    include(!sci_spis.is_empty(), "#include \"r_sci_spi.h\"\n");
    include(
        !spis.is_empty() || !sci_spis.is_empty(),
        "#include \"r_spi_api.h\"\n",
    );
    for w in &wdts {
        include(true, &fill(T_HAL_DATA_H_INCLUDES, &[("w", w)], &[]));
    }
    include(!wdts.is_empty(), "#include \"r_wdt_api.h\"\n");
    include(
        rtc.is_some(),
        "#include \"r_rtc.h\"\n#include \"r_rtc_api.h\"\n",
    );
    include(
        !slaves.is_empty(),
        "#include \"r_iic_slave.h\"\n#include \"r_i2c_slave_api.h\"\n",
    );
    include(
        lpm.is_some(),
        "#include \"r_lpm.h\"\n#include \"r_lpm_api.h\"\n",
    );
    include(
        flash.is_some(),
        "#include \"r_flash_hp.h\"\n#include \"r_flash_api.h\"\n",
    );
    include(transfers.iter().any(is_dtc), "#include \"r_dtc.h\"\n");
    include(
        transfers
            .iter()
            .any(|t| t.get("driver") == Some(&json!("DMAC"))),
        "#include \"r_dmac.h\"\n",
    );
    include(!transfers.is_empty(), "#include \"r_transfer_api.h\"\n");
    include(
        elc.is_some(),
        "#include \"r_elc.h\"\n#include \"r_elc_api.h\"\n",
    );
    include(usb.is_some(), "#include \"r_usb_basic.h\"\n#include \"r_usb_basic_api.h\"\n#include \"r_usb_pcdc_api.h\"\n");
    include(
        can.is_some(),
        "#include \"r_can.h\"\n#include \"r_can_api.h\"\n",
    );
    let mut decls: Vec<String> = transfers.iter().map(transfer_decl).collect();
    decls.extend(
        irqs.iter()
            .map(|i| fill(T_HAL_DATA_H_DECLS, &[("i", i)], &[])),
    );
    decls.extend(
        uarts
            .iter()
            .map(|u| fill(T_HAL_DATA_H_DECLS_2, &[("u", u)], &[])),
    );
    decls.extend(gpts.iter().map(gpt_decl));
    decls.extend(
        adc.iter()
            .map(|a| decl(T_ADC_DECL, T_ADC_DECL_2, "a", a, &[])),
    );
    decls.extend(
        agts.iter()
            .map(|t| decl(T_AGT_DECL, T_AGT_DECL_2, "t", t, &[])),
    );
    decls.extend(iics.iter().map(|t| fill(T_IIC_DECL, &[("t", t)], &[])));
    decls.extend(spis.iter().map(|t| {
        fill(
            T_SPI_DECL,
            &[("t", t)],
            &[hole("kind", "SPI"), hole("ctrl", "spi_instance_ctrl_t")],
        )
    }));
    decls.extend(sci_spis.iter().map(|t| {
        fill(
            T_SPI_DECL,
            &[("t", t)],
            &[hole("kind", "SCI"), hole("ctrl", "sci_spi_instance_ctrl_t")],
        )
    }));
    decls.extend(
        wdts.iter()
            .map(|w| decl(T_WDT_DECL, T_WDT_DECL_2, "w", w, &[])),
    );
    decls.extend(
        rtc.iter()
            .map(|t| decl(T_RTC_DECL, T_RTC_DECL_2, "t", t, &[])),
    );
    decls.extend(
        slaves
            .iter()
            .map(|t| fill(T_IIC_SLAVE_DECL, &[("t", t)], &[])),
    );
    decls.extend(lpm.iter().map(|t| fill(T_LPM_DECL, &[("t", t)], &[])));
    decls.extend(
        flash
            .iter()
            .map(|t| decl(T_FLASH_DECL, T_FLASH_DECL_2, "t", t, &[])),
    );
    decls.extend(elc.iter().map(|_| T_ELC_DECL.to_string()));
    decls.extend(
        usb.iter()
            .map(|t| decl(T_USB_DECL, T_USB_DECL_2, "t", t, &[])),
    );
    decls.extend(can.iter().map(|t| fill(T_CAN_DECL, &[("t", t)], &[])));
    let decls = decls.join("\n");
    let gap = if decls.is_empty() { "" } else { "\n" };
    Ok(header("HAL header file")
        + &fill(
            T_HAL_DATA_H,
            &[],
            &[
                hole("includes", includes),
                hole("#0", gap),
                hole("decls", decls),
            ],
        ))
}
fn hal_data_c(mcu: &Value) -> Result<String, String> {
    let irqs = irqs_of(mcu)?;
    let transfers = transfers_of(mcu);
    // `t.driver.toLowerCase()`: a driver that is not a text stopped the JavaScript here.
    if transfers
        .iter()
        .any(|t| !t.get("driver").is_some_and(Value::is_string))
    {
        return Err(BROKEN.into());
    }
    let mut body: Vec<String> = transfers.iter().map(transfer_instance).collect();
    for i in &irqs {
        let trigger = match i.get("trigger").and_then(Value::as_str) {
            Some("RISING") => "EXTERNAL_IRQ_TRIGGER_RISING",
            Some("BOTH") => "EXTERNAL_IRQ_TRIGGER_BOTH_EDGE",
            Some("LOW") => "EXTERNAL_IRQ_TRIGGER_LEVEL_LOW",
            _ => "EXTERNAL_IRQ_TRIGGER_FALLING",
        };
        body.push(fill(
            T_HAL_DATA_C_BODY,
            &[("i", i)],
            &[
                hole("#0", trigger),
                hole("#1", if i["filter"] == true { "true" } else { "false" }),
            ],
        ));
    }
    for u in uarts_of(mcu) {
        let (abcs, bgdm, cks, brr, error, _) =
            sci_baud(pclka(mcu)?, to_num(u.get("baud")), &text_of(&u, "baud"))?;
        let b = json!({"abcs": abcs, "bgdm": bgdm, "cks": cks, "brr": out(brr)});
        // `u.transferTx.slice(8)`: of a text, or of a list (then joined).
        let mut refs = Vec::new();
        for key in ["transferTx", "transferRx"] {
            refs.push(match u.get(key).filter(|t| truthy(t)) {
                Some(Value::String(t)) => {
                    format!("&g_transfer{}", t.chars().skip(8).collect::<String>())
                }
                Some(Value::Array(items)) => format!(
                    "&g_transfer{}",
                    show(Some(&Value::Array(items.iter().skip(8).cloned().collect())))
                ),
                Some(_) => return Err(BROKEN.into()),
                None => "NULL".to_string(),
            });
        }
        body.push(fill(
            T_HAL_DATA_C_BODY_2,
            &[("u", &u), ("b", &b)],
            &[
                hole("#0", crate::jsval::to_fixed3(error)),
                hole("#1", refs[0].clone()),
                hole("#2", refs[1].clone()),
                hole("#3", four_irqs(T_HAL_DATA_C_BODY_IRQ, &[("u", &u)], &[])),
            ],
        ));
    }
    for t in gpts_of(mcu)? {
        body.push(gpt_instance(&t)?);
    }
    body.extend(adc_of(mcu)?.iter().map(adc_instance));
    for t in agts_of(mcu)? {
        body.push(agt_instance(&t)?);
    }
    for t in iics_of(mcu, false)? {
        body.push(iic_instance(&t, false)?);
    }
    body.extend(spis_of(mcu, false)?.iter().map(|t| spi_instance(t, false)));
    body.extend(spis_of(mcu, true)?.iter().map(|t| spi_instance(t, true)));
    body.extend(wdts_of(mcu).iter().map(wdt_instance));
    body.extend(rtc_of(mcu).iter().map(rtc_instance));
    for t in iics_of(mcu, true)? {
        body.push(iic_instance(&t, true)?);
    }
    if let Some(t) = lpm_of(mcu) {
        body.push(lpm_instance(&t)?);
    }
    body.extend(flash_of(mcu).iter().map(flash_instance));
    body.extend(elc_of(mcu).iter().map(|_| T_ELC_INSTANCE.to_string()));
    body.extend(usb_of(mcu).iter().map(usb_instance));
    if let Some(t) = can_of(mcu)? {
        body.push(can_instance(&t)?);
    }
    let body = body.join("\n");
    let gap = if body.is_empty() { "" } else { "\n" };
    Ok(
        header("HAL source file")
            + &fill(T_HAL_DATA_C, &[], &[hole("#0", gap), hole("body", body)]),
    )
}
const KB: f64 = 1024.0;
const FLASH_KB: f64 = 1024.0;
const RAM_KB: f64 = 256.0;
const DATA_FLASH_KB: f64 = 8.0;
fn module_cfg(guard: &str, macros: &[String]) -> String {
    header("configuration header file")
        + &fill(
            T_GENERATE_RA_FILES_MODULE_CFG,
            &[],
            &[hole("guard", guard), hole("#0", macros.join("\n"))],
        )
}

/// Every generated file of an RA project, as {path: text} (paths relative to the build folder).
pub fn generate_files(mcu: &Value, fsp_board: bool) -> Result<Value, String> {
    if mcu.is_null() {
        return Err(BROKEN.into());
    }
    rc::family_check(mcu.get("family"))?;
    let slots = vectors(mcu)?;
    let fam = &rc::tables()["RA_FAMILIES"][rc::FAMILY_ID];
    let c = Value::Object(spread(
        &fam["clock"],
        mcu.get("clock")
            .filter(|c| truthy(c))
            .unwrap_or(&Value::Null),
    ));
    let mut files = Map::new();
    let mut cfg = |name: &str, text: String| {
        files.insert(format!("ra_cfg/fsp_cfg/{name}"), json!(text));
    };
    let check = "(BSP_CFG_PARAM_CHECKING_ENABLE)";
    let module = |guard: &str, prefix: &str, more: &[&str]| {
        let mut macros = vec![format!(
            "#define {prefix}_CFG_PARAM_CHECKING_ENABLE {check}"
        )];
        macros.extend(more.iter().map(|m| (*m).to_string()));
        module_cfg(guard, &macros)
    };
    let per = |id: &str| peripheral(mcu, id).filter(|p| enabled(Some(p)));
    cfg("bsp/bsp_cfg.h", bsp_cfg(mcu)?);
    cfg(
        "bsp/bsp_mcu_device_cfg.h",
        header("configuration header file") + &fill(T_GENERATE_RA_FILES, &[("fam", fam)], &[]),
    );
    cfg(
        "bsp/bsp_mcu_device_pn_cfg.h",
        header("configuration header file")
            + &fill(
                T_GENERATE_RA_FILES_2,
                &[("fam", fam)],
                &[
                    hole("#0", js_number(FLASH_KB * KB)),
                    hole("#1", js_number(RAM_KB * KB)),
                    hole("#2", js_number(DATA_FLASH_KB * KB)),
                ],
            ),
    );
    cfg(
        "bsp/bsp_mcu_family_cfg.h",
        header("configuration header file")
            + &fill(
                T_FAMILY_CFG,
                &[("fam", fam)],
                &[hole("#0", js_number(16.0 + to_num(fam.get("ielsr"))))],
            ),
    );
    cfg("bsp/bsp_mcu_ofs_cfg.h", ofs_cfg(mcu));
    cfg("bsp/bsp_pin_cfg.h", pin_cfg_h(mcu)?);
    cfg(
        "bsp/board_cfg.h",
        header("configuration header file")
            + &fill(
                T_GENERATE_RA_FILES_3,
                &[],
                &[hole("#0", if fsp_board { "board.h" } else { "bsp_api.h" })],
            ),
    );
    cfg("r_ioport_cfg.h", module("R_IOPORT_CFG_H_", "IOPORT", &[]));
    cfg("r_icu_cfg.h", module("R_ICU_CFG_H_", "ICU", &[]));
    cfg(
        "r_iic_master_cfg.h",
        module(
            "R_IIC_MASTER_CFG_H_",
            "IIC_MASTER",
            &[
                "#define IIC_MASTER_CFG_DTC_ENABLE (0)",
                "#define IIC_MASTER_CFG_ADDR_MODE_10_BIT_ENABLE (0)",
            ],
        ),
    );
    cfg(
        "r_iic_slave_cfg.h",
        module(
            "R_IIC_SLAVE_CFG_H_",
            "IIC_SLAVE",
            &["#define IIC_SLAVE_CFG_DTC_ENABLE (0)"],
        ),
    );
    cfg(
        "r_agt_cfg.h",
        module(
            "R_AGT_CFG_H_",
            "AGT",
            &[
                "#define AGT_CFG_OUTPUT_SUPPORT_ENABLE (0)",
                "#define AGT_CFG_INPUT_SUPPORT_ENABLE (0)",
            ],
        ),
    );
    cfg("r_adc_cfg.h", module("R_ADC_CFG_H_", "ADC", &[]));
    cfg(
        "r_gpt_cfg.h",
        module(
            "R_GPT_CFG_H_",
            "GPT",
            &[
                "#define GPT_CFG_OUTPUT_SUPPORT_ENABLE (1)",
                "#define GPT_CFG_WRITE_PROTECT_ENABLE (0)",
                "#define GPT_CFG_GPTCLK_BYPASS (0)",
            ],
        ),
    );
    cfg(
        "r_spi_cfg.h",
        module(
            "R_SPI_CFG_H_",
            "SPI",
            &[
                "#define SPI_DMA_SUPPORT_ENABLE (0)",
                "#define SPI_TRANSMIT_FROM_RXI_ISR (0)",
                "/* DEPRECATED: Use SPI_DMA_SUPPORT_ENABLE instead. */",
                "#define SPI_DTC_SUPPORT_ENABLE (SPI_DMA_SUPPORT_ENABLE)",
            ],
        ),
    );
    cfg(
        "r_sci_spi_cfg.h",
        module(
            "R_SCI_SPI_CFG_H_",
            "SCI_SPI",
            &["#define SCI_SPI_DTC_SUPPORT_ENABLE (0)"],
        ),
    );
    // RTC_CFG_OPEN_SET_CLOCK_SOURCE: RASC's "Set Source Clock in Open" — off for the start time "PC 시각" (the
    // default, also when `start` is absent), on for "시뮬레이션" and without the RTC stack.
    let host_time = per("RTC").is_some_and(|r| r.get("start") != Some(&json!("SIMULATION")));
    cfg(
        "r_rtc_cfg.h",
        module(
            "R_RTC_CFG_H_",
            "RTC",
            &[&format!(
                "#define RTC_CFG_OPEN_SET_CLOCK_SOURCE ({})",
                if host_time { 0 } else { 1 }
            )],
        ),
    );
    // r_flash_hp for the data flash only: code flash programming is not in the build.
    cfg(
        "r_flash_hp_cfg.h",
        module(
            "R_FLASH_HP_CFG_H_",
            "FLASH_HP",
            &[
                "#define FLASH_HP_CFG_CODE_FLASH_PROGRAMMING_ENABLE (0)",
                "#define FLASH_HP_CFG_DATA_FLASH_PROGRAMMING_ENABLE (1)",
            ],
        ),
    );
    let wdt_nmi = per("WDT").is_some_and(|w| w.get("reset") == Some(&json!("NMI")));
    cfg(
        "r_wdt_cfg.h",
        module(
            "R_WDT_CFG_H_",
            "WDT",
            &[&format!(
                "#define WDT_CFG_REGISTER_START_NMI_SUPPORTED ({})",
                u8::from(wdt_nmi)
            )],
        ),
    );
    // LPM_CFG_STANDBY_LIMIT 0 (RASC's default): R_LPM_Open leaves SBYCR.SSBY set for a standby mode, so a bare
    // __WFI() enters it too.
    cfg(
        "r_lpm_cfg.h",
        module(
            "R_LPM_CFG_H_",
            "LPM",
            &["#define LPM_CFG_STANDBY_LIMIT (0)"],
        ),
    );
    cfg(
        "r_iwdt_cfg.h",
        module(
            "R_IWDT_CFG_H_",
            "IWDT",
            &["#define IWDT_CFG_REGISTER_START_NMI_SUPPORTED (0)"],
        ),
    );
    let uart_dtc = uarts_of(mcu)
        .iter()
        .any(|u| u["transferTx"] != "" || u["transferRx"] != "");
    cfg(
        "r_sci_uart_cfg.h",
        module(
            "R_SCI_UART_CFG_H_",
            "SCI_UART",
            &[
                "#define SCI_UART_CFG_FIFO_SUPPORT (0)",
                &format!(
                    "#define SCI_UART_CFG_DTC_SUPPORTED ({})",
                    u8::from(uart_dtc)
                ),
                "#define SCI_UART_CFG_FLOW_CONTROL_SUPPORT (0)",
                "#define SCI_UART_CFG_RS485_SUPPORT (0)",
                "#define SCI_UART_CFG_IRDA_SUPPORT (0)",
            ],
        ),
    );
    // Feature 36: the DTC vector table goes in its own 1 KB-aligned RAM section (fsp.ld), as RASC's r_dtc_cfg.h
    // names it.
    cfg(
        "r_dtc_cfg.h",
        module(
            "R_DTC_CFG_H_",
            "DTC",
            &["#define DTC_CFG_VECTOR_TABLE_SECTION_NAME \".fsp_dtc_vector_table\""],
        ),
    );
    cfg("r_dmac_cfg.h", module("R_DMAC_CFG_H_", "DMAC", &[]));
    cfg("r_elc_cfg.h", module("R_ELC_CFG_H_", "ELC", &[]));
    if elc_of(mcu).is_some() {
        // `links[k].replace(...)`: an event that is not a text stopped the JavaScript here.
        if elc_links(mcu).get("ADC0").is_some_and(|e| !e.is_string()) {
            return Err(BROKEN.into());
        }
        files.insert("ra_gen/elc_data.c".into(), json!(elc_data(mcu)));
    }
    let mut cfg = |name: &str, text: String| {
        files.insert(format!("ra_cfg/fsp_cfg/{name}"), json!(text));
    };
    // USB PCDC (feature 41): FSP has no r_usb_basic_cfg.h / r_usb_pcdc_cfg.h; these are the USB_CFG_* values the
    // driver sources read in this build (peripheral mode, class PCDC, bare metal, Full-Speed).
    if usb_of(mcu).is_some() {
        cfg(
            "r_usb_basic_cfg.h",
            module(
                "R_USB_BASIC_CFG_H_",
                "USB",
                &[
                    "#define USB_CFG_MODE (USB_CFG_PERI)",
                    "#define USB_CFG_PCDC_USE",
                    "#define USB_CFG_BC (USB_CFG_DISABLE)",
                    "#define USB_CFG_DCP (USB_CFG_DISABLE)",
                    "#define USB_CFG_REQUEST (USB_CFG_DISABLE)",
                    "#define USB_CFG_DBLB (USB_CFG_DBLBON)",
                    "#define USB_CFG_CNTMD (USB_CFG_CNTMDOFF)",
                    "#define USB_CFG_DMA (USB_CFG_DISABLE)",
                    "#define USB_CFG_DTC (USB_CFG_DISABLE)",
                    "#define USB_CFG_COMPLIANCE (USB_CFG_DISABLE)",
                    "#define USB_CFG_ELECTRICAL (USB_CFG_DISABLE)",
                ],
            ),
        );
        cfg("r_usb_pcdc_cfg.h", module_cfg("R_USB_PCDC_CFG_H_", &["/* r_usb_pcdc assigns its pipes from the configuration descriptor: no setting is read here. */".to_string()]));
    }
    // CAN (feature 40): normal mailbox mode, no FIFO.
    if can_of(mcu)?.is_some() {
        cfg(
            "r_can_cfg.h",
            module("R_CAN_CFG_H_", "CAN", &["#define CAN_CFG_FIFO_SUPPORT (0)"]),
        );
    }
    let mut gen = |name: &str, text: String| {
        files.insert(format!("ra_gen/{name}"), json!(text));
    };
    gen("bsp_clock_cfg.h", clock_cfg(&c, mcu));
    gen(
        "common_data.h",
        header("common header file") + T_GENERATE_RA_FILES_4,
    );
    gen(
        "common_data.c",
        header("common source file") + T_GENERATE_RA_FILES_5,
    );
    gen("hal_data.h", hal_data_h(mcu)?);
    gen("hal_data.c", hal_data_c(mcu)?);
    gen(
        "main.c",
        header("main source file")
            + "#include \"hal_data.h\"\nint main(void) {\n  hal_entry();\n  return 0;\n}\n",
    );
    gen("pin_data.c", pin_data(mcu)?);
    gen("vector_data.h", vector_h(&slots));
    gen("vector_data.c", vector_c(&slots));
    gen("bsp_linker_info.h", T_LINKER_INFO.to_string());
    // Linker regions of a flat project: .data copied from flash, .bss zeroed, the stack and heap in RAM.
    files.insert(
        "script/memory_regions.ld".into(),
        json!(fill(
            T_MEMORY_REGIONS,
            &[],
            &[
                hole("#0", hex(RAM_KB * KB, 8)),
                hole("#1", hex(FLASH_KB * KB, 8)),
                hole("#2", hex(DATA_FLASH_KB * KB, 8))
            ]
        )),
    );
    files.insert("script/fsp.ld".into(), json!(T_FSP_LD));
    Ok(Value::Object(files))
}
/// A new project's src/hal_entry.c, as e² studio's FSP template writes it (pins opened in R_BSP_WarmStart).
pub fn hal_entry(blink: bool) -> String {
    fill(
        T_RA_HAL_ENTRY,
        &[],
        &[hole("loop", if blink { T_RA_HAL_ENTRY_LOOP } else { "" })],
    )
}

/// One of this module's functions by name, with its arguments in order (`src/rust-core.js` `rustExact`).
pub fn call(name: &str, args: &[Value]) -> Option<Result<Value, String>> {
    let null = Value::Null;
    let a = |i: usize| there(args.get(i));
    let v = |i: usize| a(i).unwrap_or(&null);
    Some(match name {
        "ra_pin_cfg_word" => pin_cfg_word(a(0)).map(|t| json!(t)),
        "ra_usb_clock" => Ok(match usb_clock(to_num(a(0))) {
            Some((div, mul, pll, usb_div)) => json!({"pllDiv": div, "pllMul": mul, "pllMHz": out(pll), "usbDiv": out(usb_div), "uclkMHz": 48}),
            None => Value::Null,
        }),
        "ra_instances" => instances(v(0)),
        "ra_io_name" => io_name(a(0)).map(|t| json!(t)),
        "ra_pclka" => pclka(v(0)).map(out),
        "ra_sci_baud" => sci_baud(to_num(a(0)), to_num(a(1)), &show(a(1)))
            .map(|(abcs, bgdm, cks, brr, error, actual)| json!({"abcs": abcs, "bgdm": bgdm, "cks": cks, "brr": out(brr), "error": out(error), "actual": out(actual)})),
        "ra_vectors" => vectors(v(0)).map(Value::Array),
        "ra_generate_files" => generate_files(v(0), a(1).is_some_and(truthy)),
        "ra_hal_entry" => Ok(json!(hal_entry(a(0).is_some_and(truthy)))),
        _ => return None,
    })
}
