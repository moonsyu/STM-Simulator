//! Compiling a Renesas FSP project (FPB-RA6E1) for the built-in interpreter, without ARM GCC or FSP installed
//! (`src/fsp-interp.js` compileFsp; features 42 and 62): `src/hal_entry.c` is read with a stand-in for the generated
//! headers (hal_data.h, common_data.h, bsp_pin_cfg.h, vector_data.h) — the FSP types, enums and the instances RASC
//! writes for the project's Pins and Stacks.
//!
//! The types do not depend on the project: they are the files of `data/fsp`. Enum values and structure members follow
//! FSP 5.x / 6.x (r_*_api.h).

use crate::chal::{compile_prepared, failed, Refused};
use crate::cparse::Options;
use crate::csedit::base_name;
use crate::mcu::js_display;
use crate::{cprep, raconfig, ragen};
use serde_json::{json, Map, Value};
use std::collections::HashSet;

const TYPES: &str = include_str!("data/fsp/types.h");
const TRANSFER_TYPES: &str = include_str!("data/fsp/transfer.h");
const RSPI_TYPES: &str = include_str!("data/fsp/rspi.h");
const SCI_SPI_TYPES: &str = include_str!("data/fsp/sci_spi.h");
const LPM_TYPES: &str = include_str!("data/fsp/lpm.h");
const FLASH_TYPES: &str = include_str!("data/fsp/flash.h");
const USB_TYPES: &str = include_str!("data/fsp/usb.h");
const CAN_TYPES: &str = include_str!("data/fsp/can.h");

/// Object-like macros of the FSP headers that stand for a name or for nothing; the interpreter's preprocessor keeps
/// object-like macros as constants, so these are replaced in the project's text before it (lines stay where they are).
const ALIASES: [(&str, &str); 10] = [
    ("FSP_CPP_HEADER", ""),
    ("FSP_CPP_FOOTER", ""),
    ("FSP_HEADER", ""),
    ("FSP_FOOTER", ""),
    ("BSP_CMSE_NONSECURE_ENTRY", ""),
    ("BSP_DONT_REMOVE", ""),
    ("DTC_TRANSFER_INFO_ALIGNMENT", ""),
    ("IOPORT_CFG_CTRL", "g_ioport_ctrl"),
    ("IOPORT_CFG_NAME", "g_bsp_pin_cfg"),
    ("IOPORT_CFG_OPEN", "R_IOPORT_Open"),
];
/// FSP and generated headers that resolve to the prelude (it has a guard, so including several is fine); the C library
/// headers read as empty.
const FSP_HEADERS: &str = "hal_data.h common_data.h bsp_pin_cfg.h vector_data.h bsp_api.h bsp_cfg.h bsp_clock_cfg.h board.h board_cfg.h fsp_common_api.h r_ioport.h r_ioport_api.h r_icu.h r_external_irq_api.h r_sci_uart.h r_uart_api.h r_gpt.h r_timer_api.h r_agt.h r_adc.h r_adc_api.h r_iic_master.h r_i2c_master_api.h r_spi.h r_sci_spi.h r_spi_api.h r_wdt.h r_iwdt.h r_wdt_api.h r_rtc.h r_rtc_api.h r_iic_slave.h r_i2c_slave_api.h r_lpm.h r_lpm_api.h r_flash_hp.h r_flash_api.h r_elc.h r_elc_api.h r_dtc.h r_dmac.h r_transfer_api.h bsp_io.h bsp_delay.h bsp_common.h r_usb_basic.h r_usb_basic_api.h r_usb_pcdc_api.h r_can.h r_can_api.h";
const C_HEADERS: [&str; 10] = [
    "stdint.h",
    "stddef.h",
    "stdbool.h",
    "string.h",
    "stdlib.h",
    "stdio.h",
    "ctype.h",
    "math.h",
    "limits.h",
    "time.h",
];
/// Generated and FSP source folders of the project tree: built by ARM GCC only (the prelude stands in for them here).
const FSP_FOLDERS: [&str; 4] = ["ra/", "ra_gen/", "ra_cfg/", "script/"];

type T<V> = Result<V, String>;
fn truthy(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().is_some_and(|n| n != 0.0),
        Value::String(s) => !s.is_empty(),
        _ => true,
    }
}
fn list(v: &Value) -> &[Value] {
    v.as_array().map_or(&[], Vec::as_slice)
}
/// A setting as the text has it.
fn s(v: &Value, key: &str) -> String {
    js_display(v.get(key))
}
fn hex(v: &Value, width: usize) -> String {
    let n = crate::cparse::to_int32(v.as_f64().unwrap_or(0.0)) as u32;
    format!("0x{n:0width$X}")
}
fn choose<'a>(yes: bool, a: &'a str, b: &'a str) -> &'a str {
    if yes {
        a
    } else {
        b
    }
}
/// The interrupt vectors of the configuration.
struct Vectors(Vec<Value>);
impl Vectors {
    fn get(&self, name: &str) -> String {
        if self.0.iter().any(|v| v["vector"] == name) {
            format!("VECTOR_NUMBER_{name}")
        } else {
            "FSP_INVALID_VECTOR".into()
        }
    }
    /// A vector that is only there with a callback (or another condition).
    fn when(&self, on: bool, name: &str) -> String {
        if on {
            self.get(name)
        } else {
            "FSP_INVALID_VECTOR".into()
        }
    }
}
const DISABLED: &str = "(BSP_IRQ_DISABLED)";
/// The prelude's text for a checked RA configuration: types, the pin symbols and the Stacks instances of hal_data.c.
pub fn prelude(mcu: &Value) -> T<String> {
    let inst = ragen::instances(mcu)?;
    let vec = Vectors(ragen::vectors(mcu)?);
    let mut out: Vec<String> = Vec::new();
    let mut put = |line: String| out.push(line);
    put("#ifndef FSP_INTERP_PRELUDE_H".into());
    put("#define FSP_INTERP_PRELUDE_H".into());
    put(TYPES.into());
    put(TRANSFER_TYPES.into());
    put(format!("#define VECTOR_DATA_IRQ_COUNT ({})", vec.0.len()));
    put(format!(
        "#define BSP_ICU_VECTOR_NUM_ENTRIES ({})",
        vec.0.len().max(1)
    ));
    for v in &vec.0 {
        let (name, index) = (s(v, "vector"), s(v, "index"));
        put(format!(
            "#define VECTOR_NUMBER_{name} ((IRQn_Type) {index})"
        ));
        put(format!("#define {name}_IRQn ((IRQn_Type) {index})"));
    }
    // The pins by their names in the generated files.
    let mut pins: Vec<(&String, &Value)> = mcu["pins"].as_object().into_iter().flatten().collect();
    pins.sort_by_key(|(pin, _)| raconfig::pin_name(Some(&json!(pin))));
    let io_name = |pin: &str| ragen::io_name(Some(&json!(pin)));
    for (pin, p) in pins.iter().filter(|(_, p)| truthy(&p["label"])) {
        put(format!("#define {} ({})", s(p, "label"), io_name(pin)?));
    }
    put("ioport_instance_ctrl_t g_ioport_ctrl;".into());
    if pins.is_empty() {
        put("const ioport_cfg_t g_bsp_pin_cfg = { .number_of_pins = 0, .p_pin_cfg_data = NULL, .p_extend = NULL };".into());
    } else {
        let mut rows = Vec::new();
        for (pin, p) in &pins {
            let mut named = (*p).clone();
            named["name"] = json!(pin);
            let word = ragen::pin_cfg_word(Some(&named))?;
            rows.push(format!(
                "    {{ .pin = {}, .pin_cfg = {word} }},",
                io_name(pin)?
            ));
        }
        let n = pins.len();
        put(format!(
            "const ioport_pin_cfg_t g_bsp_pin_cfg_data[{n}] = {{\n{}\n}};",
            rows.join("\n")
        ));
        put(format!("const ioport_cfg_t g_bsp_pin_cfg = {{ .number_of_pins = {n}, .p_pin_cfg_data = &g_bsp_pin_cfg_data[0], .p_extend = NULL }};"));
    }
    put("const ioport_instance_t g_ioport = { .p_ctrl = &g_ioport_ctrl, .p_cfg = &g_bsp_pin_cfg, .p_api = NULL };".into());
    // Transfers (r_dtc / r_dmac) and the ELC (feature 36): before the UARTs that point at their transfers.
    transfers(&inst, &vec, &mut put);
    for i in list(&inst["irqs"]) {
        let name = s(i, "name");
        let trigger = match i["trigger"].as_str() {
            Some("RISING") => "RISING",
            Some("BOTH") => "BOTH_EDGE",
            Some("LOW") => "LEVEL_LOW",
            _ => "FALLING",
        };
        put(format!("icu_instance_ctrl_t {name}_ctrl;"));
        put(format!(
            "const external_irq_cfg_t {name}_cfg = {{ .channel = {channel}, .trigger = EXTERNAL_IRQ_TRIGGER_{trigger}, .filter_enable = {}, .clock_source_div = EXTERNAL_IRQ_CLOCK_SOURCE_DIV_64, .p_context = NULL, .p_extend = NULL, .ipl = ({}), .irq = {} }};",
            choose(truthy(&i["filter"]), "true", "false"),
            s(i, "priority"),
            vec.get(&format!("ICU_IRQ{}", s(i, "channel"))),
            channel = s(i, "channel"),
        ));
        put(format!("const external_irq_instance_t {name} = {{ .p_ctrl = &{name}_ctrl, .p_cfg = &{name}_cfg, .p_api = NULL }};"));
        put(format!(
            "void {}(external_irq_callback_args_t * p_args);",
            s(i, "callback")
        ));
    }
    for u in list(&inst["uarts"]) {
        let (name, channel, p) = (s(u, "name"), s(u, "channel"), s(u, "priority"));
        let v = |k: &str| vec.get(&format!("SCI{channel}_{k}"));
        put(format!("sci_uart_instance_ctrl_t {name}_ctrl;"));
        put(format!("const sci_uart_extended_cfg_t {name}_cfg_extend = {{ .clock = 0, .rx_edge_start = 1, .noise_cancel = 0, .rx_fifo_trigger = 0xF, .flow_control = 0 }};"));
        put(format!(
            "const uart_cfg_t {name}_cfg = {{ .channel = {channel}, .data_bits = UART_DATA_BITS_8, .parity = UART_PARITY_OFF, .stop_bits = UART_STOP_BITS_1, .p_context = NULL, .p_extend = &{name}_cfg_extend, .rxi_ipl = ({p}), .txi_ipl = ({p}), .tei_ipl = ({p}), .eri_ipl = ({p}), .rxi_irq = {}, .txi_irq = {}, .tei_irq = {}, .eri_irq = {} }};",
            v("RXI"), v("TXI"), v("TEI"), v("ERI"),
        ));
        put(format!("const uart_instance_t {name} = {{ .p_ctrl = &{name}_ctrl, .p_cfg = &{name}_cfg, .p_api = NULL }};"));
        put(format!(
            "void {}(uart_callback_args_t * p_args);",
            s(u, "callback")
        ));
    }
    for t in list(&inst["gpts"]) {
        let mode = choose(t["mode"] == "PWM", "TIMER_MODE_PWM", "TIMER_MODE_PERIODIC");
        let irq = format!("GPT{}_COUNTER_OVERFLOW", s(t, "channel"));
        timer(
            t,
            "gpt_instance_ctrl_t",
            mode,
            &t["counts"]["duty"],
            &irq,
            &vec,
            &mut put,
        );
    }
    for t in list(&inst["agts"]) {
        let half = json!((t["counts"]["counts"].as_f64().unwrap_or(0.0) / 2.0).floor());
        let irq = format!("AGT{}_INT", s(t, "channel"));
        timer(
            t,
            "agt_instance_ctrl_t",
            "TIMER_MODE_PERIODIC",
            &half,
            &irq,
            &vec,
            &mut put,
        );
    }
    if truthy(&inst["adc"]) {
        let adc = &inst["adc"];
        let on = truthy(&adc["callback"]);
        let masks: Vec<String> = list(&adc["channels"])
            .iter()
            .map(|c| format!("ADC_MASK_CHANNEL_{}", js_display(Some(c))))
            .collect();
        put("adc_instance_ctrl_t g_adc0_ctrl;".into());
        put(format!(
            "const adc_cfg_t g_adc0_cfg = {{ .unit = 0, .mode = {}, .resolution = ADC_RESOLUTION_{}_BIT, .alignment = ADC_ALIGNMENT_RIGHT, .trigger = 0xF, .p_context = NULL, .p_extend = NULL, .scan_end_irq = {}, .scan_end_ipl = {} }};",
            choose(adc["mode"] == "CONTINUOUS", "ADC_MODE_CONTINUOUS_SCAN", "ADC_MODE_SINGLE_SCAN"),
            s(adc, "resolution"),
            vec.when(on, "ADC0_SCAN_END"),
            level(on, &adc["priority"]),
        ));
        put(format!("const adc_channel_cfg_t g_adc0_channel_cfg = {{ .scan_mask = {} | 0, .scan_mask_group_b = 0, .add_mask = 0, .sample_hold_mask = 0, .sample_hold_states = 24 }};", masks.join(" | ")));
        put("const adc_instance_t g_adc0 = { .p_ctrl = &g_adc0_ctrl, .p_cfg = &g_adc0_cfg, .p_channel_cfg = &g_adc0_channel_cfg, .p_api = NULL };".into());
        if on {
            put(format!(
                "void {}(adc_callback_args_t * p_args);",
                s(adc, "callback")
            ));
        }
    }
    for t in list(&inst["iics"]) {
        let (name, channel) = (s(t, "name"), s(t, "channel"));
        put(format!("iic_master_instance_ctrl_t {name}_ctrl;"));
        put(format!(
            "const i2c_master_cfg_t {name}_cfg = {{ .channel = {channel}, .rate = I2C_MASTER_RATE_{}, .slave = {}, .addr_mode = I2C_MASTER_ADDR_MODE_7BIT, .p_context = NULL, .p_extend = NULL, .ipl = ({}), {} }};",
            s(t, "rate"),
            hex(&t["slave"], 2),
            s(t, "priority"),
            four(&vec, &format!("IIC{channel}")),
        ));
        put(format!("const i2c_master_instance_t {name} = {{ .p_ctrl = &{name}_ctrl, .p_cfg = &{name}_cfg, .p_api = NULL }};"));
        put(format!(
            "void {}(i2c_master_callback_args_t * p_args);",
            s(t, "callback")
        ));
    }
    // SPI masters (r_spi on RSPI, r_sci_spi on an SCI channel): the driver's own types only when its header is in
    // hal_data.h.
    let (spis, sci_spis) = (list(&inst["spis"]), list(&inst["sciSpis"]));
    if !spis.is_empty() {
        put(RSPI_TYPES.into());
    }
    for t in spis {
        let name = s(t, "name");
        put(format!("spi_instance_ctrl_t {name}_ctrl;"));
        put(format!(
            "const spi_extended_cfg_t {name}_ext_cfg = {{ .spi_clksyn = {}, .spi_comm = SPI_COMMUNICATION_FULL_DUPLEX, .ssl_polarity = SPI_SSLP_LOW, .ssl_select = SPI_SSL_SELECT_SSL0, .mosi_idle = SPI_MOSI_IDLE_VALUE_FIXING_DISABLE, .parity = SPI_PARITY_MODE_DISABLE, .byte_swap = SPI_BYTE_SWAP_DISABLE, .spck_div = {{ .spbr = {}, .brdv = {} }}, .spck_delay = SPI_DELAY_COUNT_1, .ssl_negation_delay = SPI_DELAY_COUNT_1, .next_access_delay = SPI_DELAY_COUNT_1, .burst_interframe_delay = SPI_BURST_TRANSFER_WITH_DELAY }};",
            choose(t["ssl"] == "SSL0", "SPI_SSL_MODE_SPI", "SPI_SSL_MODE_CLK_SYN"),
            s(&t["div"], "spbr"),
            s(&t["div"], "brdv"),
        ));
        spi_config(t, "SPI", &format!("{name}_ext_cfg"), &vec, &mut put);
    }
    if !sci_spis.is_empty() {
        put(SCI_SPI_TYPES.into());
    }
    for t in sci_spis {
        let name = s(t, "name");
        put(format!("sci_spi_instance_ctrl_t {name}_ctrl;"));
        put(format!("const sci_spi_extended_cfg_t {name}_cfg_extend = {{ .clk_div = {{ .cks = {}, .brr = {}, .mddr = 0 }} }};", s(&t["div"], "cks"), s(&t["div"], "brr")));
        spi_config(t, "SCI", &format!("{name}_cfg_extend"), &vec, &mut put);
    }
    for w in list(&inst["wdts"]) {
        let name = s(w, "name");
        put(format!("{} {name}_ctrl;", s(w, "ctrl")));
        put(format!(
            "const wdt_cfg_t {name}_cfg = {{ .timeout = WDT_TIMEOUT_{}, .clock_division = WDT_CLOCK_DIVISION_{}, .window_start = WDT_WINDOW_START_{}, .window_end = WDT_WINDOW_END_{}, .reset_control = WDT_RESET_CONTROL_{}, .stop_control = WDT_STOP_CONTROL_{}, .p_context = NULL, .p_extend = NULL }};",
            s(w, "timeout"),
            s(w, "clockDiv"),
            s(w, "windowStart"),
            s(w, "windowEnd"),
            s(w, "reset"),
            choose(truthy(&w["stopInSleep"]), "ENABLE", "DISABLE"),
        ));
        put(format!("const wdt_instance_t {name} = {{ .p_ctrl = &{name}_ctrl, .p_cfg = &{name}_cfg, .p_api = NULL }};"));
        if truthy(&w["callback"]) {
            put(format!(
                "void {}(wdt_callback_args_t * p_args);",
                s(w, "callback")
            ));
        }
    }
    if truthy(&inst["rtc"]) {
        let rtc = &inst["rtc"];
        let part = |key: &str, what: &str| {
            let p = &rtc[key];
            (
                level(!p.is_null(), p),
                vec.when(!p.is_null(), &format!("RTC_{what}")),
            )
        };
        let ((alarm, alarm_irq), (period, period_irq), (carry, carry_irq)) = (
            part("alarmPriority", "ALARM"),
            part("periodicPriority", "PERIOD"),
            part("carryPriority", "CARRY"),
        );
        put("rtc_instance_ctrl_t g_rtc0_ctrl;".into());
        put(format!(
            "const rtc_cfg_t g_rtc0_cfg = {{ .clock_source = {}, .freq_compare_value = {}, .alarm_ipl = {alarm}, .alarm_irq = {alarm_irq}, .periodic_ipl = {period}, .periodic_irq = {period_irq}, .carry_ipl = {carry}, .carry_irq = {carry_irq}, .p_context = NULL, .p_extend = NULL }};",
            choose(rtc["clockSource"] == "SUBCLOCK", "RTC_CLOCK_SOURCE_SUBCLK", "RTC_CLOCK_SOURCE_LOCO"),
            s(rtc, "freqCompare"),
        ));
        put("const rtc_instance_t g_rtc0 = { .p_ctrl = &g_rtc0_ctrl, .p_cfg = &g_rtc0_cfg, .p_api = NULL };".into());
        if truthy(&rtc["callback"]) {
            put(format!(
                "void {}(rtc_callback_args_t * p_args);",
                s(rtc, "callback")
            ));
        }
    }
    if truthy(&inst["lpm"]) {
        let lpm = &inst["lpm"];
        let bits = raconfig::tables();
        let mask = |key: &str, table: &str| raconfig::lpm_mask(lpm.get(key), &bits[table]);
        let wake = mask("wake", "RA_LPM_WAKE_BITS");
        let (cancel, edge) = (
            mask("cancel", "RA_LPM_CANCEL_BITS"),
            mask("cancelRising", "RA_LPM_CANCEL_BITS"),
        );
        put(LPM_TYPES.into());
        put("lpm_instance_ctrl_t g_lpm0_ctrl;".into());
        put(format!(
            "const lpm_cfg_t g_lpm0_cfg = {{ .low_power_mode = LPM_MODE_{}, .standby_wake_sources = {}, .fsp_interp_wake_sources_high = {}, .snooze_request_source = LPM_SNOOZE_REQUEST_RXD0_FALLING, .snooze_end_sources = 0, .snooze_cancel_sources = LPM_SNOOZE_CANCEL_SOURCE_NONE, .dtc_state_in_snooze = LPM_SNOOZE_DTC_DISABLE, .io_port_state = {}, .power_supply_state = LPM_POWER_SUPPLY_{}, .deep_standby_cancel_source = {}, .deep_standby_cancel_edge = {}, .p_extend = NULL }};",
            s(lpm, "mode"),
            hex(&wake[0], 8),
            js_display(wake.get(1)),
            choose(truthy(&lpm["ioKeep"]), "LPM_IO_PORT_NO_CHANGE", "LPM_IO_PORT_RESET"),
            s(lpm, "power"),
            hex(&cancel[0], 8),
            hex(&edge[0], 8),
        ));
        put("const lpm_instance_t g_lpm0 = { .p_ctrl = &g_lpm0_ctrl, .p_cfg = &g_lpm0_cfg, .p_api = NULL };".into());
    }
    for t in list(&inst["iicSlaves"]) {
        let (name, channel, p) = (s(t, "name"), s(t, "channel"), s(t, "priority"));
        put(format!("iic_slave_instance_ctrl_t {name}_ctrl;"));
        put(format!(
            "const i2c_slave_cfg_t {name}_cfg = {{ .channel = {channel}, .rate = I2C_SLAVE_RATE_{}, .slave = {}, .general_call_enable = false, .addr_mode = I2C_SLAVE_ADDR_MODE_7BIT, .p_context = NULL, {}, .ipl = ({p}), .eri_ipl = ({p}), .clock_stretching_enable = true, .p_extend = NULL }};",
            s(t, "rate"),
            hex(&t["slave"], 2),
            four(&vec, &format!("IIC{channel}")),
        ));
        put(format!("const i2c_slave_instance_t {name} = {{ .p_ctrl = &{name}_ctrl, .p_cfg = &{name}_cfg, .p_api = NULL }};"));
        put(format!(
            "void {}(i2c_slave_callback_args_t * p_args);",
            s(t, "callback")
        ));
    }
    // The types of the data flash, the USB and the CAN are there only with the stack, as hal_data.h includes them then.
    if truthy(&inst["flash"]) {
        put(FLASH_TYPES.into());
        flash(&inst["flash"], &vec, &mut put);
    }
    if truthy(&inst["usb"]) {
        put(USB_TYPES.into());
        usb(&inst["usb"], &vec, &mut put);
    }
    if truthy(&inst["can"]) {
        put(CAN_TYPES.into());
        can(&inst["can"], &vec, &mut put);
    }
    for line in [
        "void hal_entry(void);",
        "void g_hal_init(void);",
        "void g_common_init(void);",
        "void BSP_PinConfigSecurityInit(void);",
        "#endif",
    ] {
        put(line.into());
    }
    Ok(out.join("\n") + "\n")
}
/// `(priority)`, or the value of an interrupt that is off.
fn level(on: bool, priority: &Value) -> String {
    if on {
        format!("({})", js_display(Some(priority)))
    } else {
        DISABLED.into()
    }
}
fn four(vec: &Vectors, event: &str) -> String {
    let v = |k: &str| vec.get(&format!("{event}_{k}"));
    format!(
        ".rxi_irq = {}, .txi_irq = {}, .tei_irq = {}, .eri_irq = {}",
        v("RXI"),
        v("TXI"),
        v("TEI"),
        v("ERI")
    )
}
fn timer(
    t: &Value,
    ctrl: &str,
    mode: &str,
    duty: &Value,
    irq: &str,
    vec: &Vectors,
    put: &mut impl FnMut(String),
) {
    let (name, on) = (s(t, "name"), truthy(&t["callback"]));
    put(format!("{ctrl} {name}_ctrl;"));
    put(format!(
        "const timer_cfg_t {name}_cfg = {{ .mode = {mode}, .period_counts = (uint32_t) {}, .duty_cycle_counts = {}, .source_div = (timer_source_div_t) {}, .channel = {}, .p_context = NULL, .p_extend = NULL, .cycle_end_ipl = {}, .cycle_end_irq = {} }};",
        hex(&t["counts"]["counts"], 1),
        hex(duty, 1),
        s(&t["counts"], "div"),
        s(t, "channel"),
        level(on, &t["priority"]),
        vec.when(on, irq),
    ));
    put(format!("const timer_instance_t {name} = {{ .p_ctrl = &{name}_ctrl, .p_cfg = &{name}_cfg, .p_api = NULL }};"));
    if on {
        put(format!(
            "void {}(timer_callback_args_t * p_args);",
            s(t, "callback")
        ));
    }
}
fn spi_config(t: &Value, event: &str, extend: &str, vec: &Vectors, put: &mut impl FnMut(String)) {
    let (name, channel, p) = (s(t, "name"), s(t, "channel"), s(t, "priority"));
    put(format!(
        "const spi_cfg_t {name}_cfg = {{ .channel = {channel}, {}, .rxi_ipl = ({p}), .txi_ipl = ({p}), .tei_ipl = ({p}), .eri_ipl = ({p}), .operating_mode = SPI_MODE_MASTER, .clk_phase = {}, .clk_polarity = {}, .mode_fault = SPI_MODE_FAULT_ERROR_DISABLE, .bit_order = {}, .p_transfer_tx = NULL, .p_transfer_rx = NULL, .p_context = NULL, .p_extend = &{extend} }};",
        four(vec, &format!("{event}{channel}")),
        choose(truthy(&t["cpha"]), "SPI_CLK_PHASE_EDGE_EVEN", "SPI_CLK_PHASE_EDGE_ODD"),
        choose(truthy(&t["cpol"]), "SPI_CLK_POLARITY_HIGH", "SPI_CLK_POLARITY_LOW"),
        choose(t["bitOrder"] == "LSB", "SPI_BIT_ORDER_LSB_FIRST", "SPI_BIT_ORDER_MSB_FIRST"),
    ));
    put(format!("const spi_instance_t {name} = {{ .p_ctrl = &{name}_ctrl, .p_cfg = &{name}_cfg, .p_api = NULL }};"));
    put(format!(
        "void {}(spi_callback_args_t * p_args);",
        s(t, "callback")
    ));
}
fn transfers(inst: &Value, vec: &Vectors, put: &mut impl FnMut(String)) {
    for t in list(&inst["transfers"]) {
        let (name, dtc) = (s(t, "name"), t["driver"] == "DTC");
        // A UART's own transfer (r_sci_uart fills it in).
        let own = truthy(&t["own"]);
        let tx = truthy(&t["own"]["tx"]);
        let mode = |key: &str, of_uart: &str| if own { of_uart.to_string() } else { s(t, key) };
        let size = match if own { Some(1.0) } else { t["size"].as_f64() } {
            Some(1.0) => "TRANSFER_SIZE_1_BYTE",
            Some(2.0) => "TRANSFER_SIZE_2_BYTE",
            Some(4.0) => "TRANSFER_SIZE_4_BYTE",
            _ => "undefined",
        };
        put(format!(
            "{}_instance_ctrl_t {name}_ctrl;",
            choose(dtc, "dtc", "dmac")
        ));
        put(format!(
            "transfer_info_t {name}_info = {{ .transfer_settings_word_b = {{ .dest_addr_mode = TRANSFER_ADDR_MODE_{}, .repeat_area = TRANSFER_REPEAT_AREA_{}, .irq = TRANSFER_IRQ_{}, .chain_mode = TRANSFER_CHAIN_MODE_DISABLED, .src_addr_mode = TRANSFER_ADDR_MODE_{}, .size = {size}, .mode = TRANSFER_MODE_{} }}, .p_dest = NULL, .p_src = NULL, .num_blocks = {}, .length = {} }};",
            mode("destMode", choose(tx, "FIXED", "INCREMENTED")),
            mode("repeatArea", "SOURCE"),
            mode("irq", "END"),
            mode("srcMode", choose(tx, "INCREMENTED", "FIXED")),
            mode("mode", "NORMAL"),
            mode("blocks", "0"),
            mode("length", "0"),
        ));
        let on = truthy(&t["callback"]);
        if dtc {
            put(format!(
                "const dtc_extended_cfg_t {name}_cfg_extend = {{ .activation_source = {} }};",
                vec.get(&s(t, "activation"))
            ));
        } else {
            let (channel, activation) = (s(t, "channel"), s(t, "activation"));
            put(format!(
                "const dmac_extended_cfg_t {name}_extend = {{ .offset = 1, .src_buffer_size = 1, .irq = {}, .ipl = {}, .channel = {channel}, .p_context = NULL, .activation_source = {} }};",
                vec.when(on, &format!("DMAC{channel}_INT")),
                level(on, &t["priority"]),
                if activation == "SOFTWARE" { "ELC_EVENT_NONE".into() } else { format!("ELC_EVENT_{activation}") },
            ));
        }
        put(format!("const transfer_cfg_t {name}_cfg = {{ .p_info = &{name}_info, .p_extend = &{name}_{} }};", choose(dtc, "cfg_extend", "extend")));
        put(format!("const transfer_instance_t {name} = {{ .p_ctrl = &{name}_ctrl, .p_cfg = &{name}_cfg, .p_api = NULL }};"));
        if on {
            put(format!(
                "void {}(dmac_callback_args_t * p_args);",
                s(t, "callback")
            ));
        }
    }
    if truthy(&inst["elc"]) {
        let number = |name: &str| {
            raconfig::ELC_PERIPHERALS
                .iter()
                .find(|(k, _)| *k == name)
                .map_or("undefined".into(), |(_, n)| n.to_string())
        };
        let links: Vec<String> = inst["elcLinks"]
            .as_object()
            .into_iter()
            .flatten()
            .map(|(k, event)| format!("[{}] = ELC_EVENT_{}", number(k), js_display(Some(event))))
            .collect();
        let links = if links.is_empty() {
            "[0] = ELC_EVENT_NONE".into()
        } else {
            links.join(", ")
        };
        put("elc_instance_ctrl_t g_elc_ctrl;".into());
        put(format!(
            "const elc_cfg_t g_elc_cfg = {{ .link = {{ {links} }}, .p_extend = NULL }};"
        ));
        put("const elc_instance_t g_elc = { .p_ctrl = &g_elc_ctrl, .p_cfg = &g_elc_cfg, .p_api = NULL };".into());
    }
}
fn flash(t: &Value, vec: &Vectors, put: &mut impl FnMut(String)) {
    let on = truthy(&t["bgo"]);
    put("flash_hp_instance_ctrl_t g_flash0_ctrl;".into());
    put(format!(
        "const flash_cfg_t g_flash0_cfg = {{ .data_flash_bgo = {}, .p_context = NULL, .p_extend = NULL, .irq = {}, .err_irq = {}, .err_ipl = {}, .ipl = {} }};",
        choose(on, "true", "false"),
        vec.when(on, "FCU_FRDYI"),
        vec.when(on, "FCU_FIFERR"),
        level(on, &t["errorPriority"]),
        level(on, &t["readyPriority"]),
    ));
    put("const flash_instance_t g_flash0 = { .p_ctrl = &g_flash0_ctrl, .p_cfg = &g_flash0_cfg, .p_api = NULL };".into());
    if truthy(&t["callback"]) {
        put(format!(
            "void {}(flash_callback_args_t * p_args);",
            s(t, "callback")
        ));
    }
}
fn usb(t: &Value, vec: &Vectors, put: &mut impl FnMut(String)) {
    let on = truthy(&t["callback"]);
    if on {
        put(format!(
            "void {}(usb_callback_args_t * p_args);",
            s(t, "callback")
        ));
    }
    put("const usb_descriptor_t g_usb_descriptor = { NULL, NULL, NULL, NULL, NULL, 7 };".into());
    put("usb_instance_ctrl_t g_basic0_ctrl;".into());
    put(format!(
        "const usb_cfg_t g_basic0_cfg = {{ .usb_mode = USB_MODE_PERI, .usb_speed = USB_SPEED_FS, .module_number = 0, .type = USB_CLASS_PCDC, .p_usb_reg = (usb_descriptor_t *) &g_usb_descriptor, .usb_complience_cb = NULL, .irq = {}, .irq_r = {}, .irq_d0 = FSP_INVALID_VECTOR, .irq_d1 = FSP_INVALID_VECTOR, .hsirq = FSP_INVALID_VECTOR, .hsirq_d0 = FSP_INVALID_VECTOR, .hsirq_d1 = FSP_INVALID_VECTOR, .ipl = ({}), .ipl_r = ({}), .ipl_d0 = (BSP_IRQ_DISABLED), .ipl_d1 = (BSP_IRQ_DISABLED), .hsipl = (BSP_IRQ_DISABLED), .hsipl_d0 = (BSP_IRQ_DISABLED), .hsipl_d1 = (BSP_IRQ_DISABLED), .p_usb_apl_callback = {}, .p_context = NULL, .p_transfer_tx = NULL, .p_transfer_rx = NULL, .p_extend = NULL }};",
        vec.get("USBFS_INT"),
        vec.get("USBFS_RESUME"),
        s(t, "priority"),
        s(t, "resumePriority"),
        if on { s(t, "callback") } else { "NULL".into() },
    ));
    put("const usb_instance_t g_basic0 = { .p_ctrl = &g_basic0_ctrl, .p_cfg = &g_basic0_cfg, .p_api = NULL };".into());
}
fn can(t: &Value, vec: &Vectors, put: &mut impl FnMut(String)) {
    let extended = t["idMode"] == "EXTENDED";
    let callback = s(t, "callback");
    let mailbox = |m: &Value| {
        format!(
            "{{ .mailbox_id = {}, .id_mode = {}, .frame_type = CAN_FRAME_TYPE_DATA, .mailbox_type = {} }}",
            hex(&m["id"], 3),
            choose(extended, "CAN_ID_MODE_EXTENDED", "CAN_ID_MODE_STANDARD"),
            choose(m["type"] == "RECEIVE", "CAN_MAILBOX_RECEIVE", "CAN_MAILBOX_TRANSMIT"),
        )
    };
    let free = json!({"id": 0, "type": "TRANSMIT"});
    let boxes: Vec<String> = list(&t["mailboxes"])
        .iter()
        .chain(std::iter::repeat_n(&free, 28))
        .map(mailbox)
        .collect();
    let timing = &t["timing"];
    put(format!("void {callback}(can_callback_args_t * p_args);"));
    put("can_instance_ctrl_t g_can0_ctrl;".into());
    put(format!(
        "can_bit_timing_cfg_t g_can0_bit_timing_cfg = {{ .baud_rate_prescaler = {}, .time_segment_1 = {}, .time_segment_2 = {}, .synchronization_jump_width = {} }};",
        s(timing, "brp"), s(timing, "tseg1"), s(timing, "tseg2"), s(timing, "sjw"),
    ));
    put(format!("uint32_t g_can0_mailbox_mask[8] = {{ {}, 0x1FFFFFFF, 0x1FFFFFFF, 0x1FFFFFFF, 0x1FFFFFFF, 0x1FFFFFFF, 0x1FFFFFFF, 0x1FFFFFFF }};", hex(&t["mask"], 8)));
    put(format!(
        "can_mailbox_t g_can0_mailbox[32] = {{ {} }};",
        boxes.join(", ")
    ));
    put(format!(
        "const can_extended_cfg_t g_can0_extended_cfg = {{ .clock_source = CAN_CLOCK_SOURCE_PCLKB, .p_mailbox_mask = &g_can0_mailbox_mask[0], .p_mailbox = &g_can0_mailbox[0], .global_id_mode = {}, .mailbox_count = 4, .message_mode = CAN_MESSAGE_MODE_OVERWRITE, .p_fifo_int_cfg = NULL, .p_rx_fifo_cfg = NULL }};",
        choose(extended, "CAN_GLOBAL_ID_MODE_EXTENDED", "CAN_GLOBAL_ID_MODE_STANDARD"),
    ));
    put(format!(
        "const can_cfg_t g_can0_cfg = {{ .channel = 0, .p_bit_timing = &g_can0_bit_timing_cfg, .p_callback = {callback}, .p_context = NULL, .p_extend = &g_can0_extended_cfg, .ipl = ({}), .error_irq = {}, .rx_irq = {}, .tx_irq = {} }};",
        s(t, "priority"),
        vec.get("CAN0_ERROR"),
        vec.get("CAN0_MAILBOX_RX"),
        vec.get("CAN0_MAILBOX_TX"),
    ));
    put("const can_instance_t g_can0 = { .p_ctrl = &g_can0_ctrl, .p_cfg = &g_can0_cfg, .p_api = NULL };".into());
}

// ---- the project's text
/// Replaces ALIASES in C text, leaving string and character literals and comments as they are.
fn substitute(text: &str) -> String {
    let bytes = text.as_bytes();
    let (mut out, mut i) = (String::with_capacity(text.len()), 0);
    let name_start = |b: u8| b.is_ascii_alphabetic() || b == b'_';
    while i < bytes.len() {
        let c = bytes[i];
        let end = if c == b'"' || c == b'\'' {
            let mut j = i + 1;
            while j < bytes.len() && bytes[j] != c && bytes[j] != b'\n' {
                j += if bytes[j] == b'\\' { 2 } else { 1 };
            }
            j + 1
        } else if bytes[i..].starts_with(b"//") {
            text[i..].find('\n').map_or(bytes.len(), |n| i + n)
        } else if bytes[i..].starts_with(b"/*") {
            text[i + 2..]
                .find("*/")
                .map_or(bytes.len(), |n| i + 2 + n + 2)
        } else if name_start(c) {
            let n = bytes[i..]
                .iter()
                .take(80)
                .take_while(|b| name_start(**b) || b.is_ascii_digit())
                .count();
            let name = &text[i..i + n];
            out.push_str(
                ALIASES
                    .iter()
                    .find(|(k, _)| *k == name)
                    .map_or(name, |(_, v)| v),
            );
            i += n;
            continue;
        } else {
            i + 1
        };
        // Not inside a character of several bytes.
        let mut end = end.min(bytes.len());
        while !text.is_char_boundary(end) {
            end += 1;
        }
        out.push_str(&text[i..end]);
        i = end;
    }
    out
}
/// What a project hands to the preprocessor: the source, its own files, and the headers the prelude stands for.
struct Sources {
    source: String,
    files: Vec<Value>,
    stand_ins: Vec<&'static str>,
    prelude: String,
}
fn sources(source: &str, files: &[Value], mcu: &Value) -> T<Sources> {
    let config = raconfig::validate_ra_mcu(mcu)?;
    let prelude = prelude(&config)?;
    let name_of = |f: &Value| f["name"].as_str().unwrap_or("").to_string();
    // The USB descriptors (src/r_usb_pcdc_descriptor.c, feature 41) are not read: the interpreter's driver answers with
    // FSP's template.
    let own: Vec<Value> = files
        .iter()
        .filter(|f| {
            let name = name_of(f);
            !FSP_FOLDERS.iter().any(|p| name.starts_with(p))
                && base_name(&name) != "r_usb_pcdc_descriptor.c"
        })
        .map(|f| {
            let mut file = f.clone();
            if let Some(text) = f["text"].as_str() {
                file["text"] = json!(substitute(text));
            }
            file
        })
        .collect();
    // A project header of the same name (src/board.h) is the one GCC finds next to hal_entry.c: no stand-in for it.
    let shadowed: HashSet<String> = own
        .iter()
        .map(|f| base_name(&name_of(f)).to_string())
        .collect();
    Ok(Sources {
        source: substitute(source),
        files: own,
        stand_ins: FSP_HEADERS
            .split(' ')
            .filter(|n| !shadowed.contains(*n))
            .collect(),
        prelude,
    })
}
/// The names of peripheral register blocks a text reaches (`R_PORT4->PODR`).
fn register_blocks(text: &str) -> Vec<String> {
    let bytes = text.as_bytes();
    let word = |b: u8| b.is_ascii_alphanumeric() || b == b'_';
    let mut out: Vec<String> = Vec::new();
    for (i, _) in text.match_indices("R_") {
        if i > 0 && word(bytes[i - 1]) {
            continue;
        }
        let rest = &bytes[i + 2..];
        let n = rest
            .iter()
            .take_while(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || **b == b'_')
            .count();
        if n == 0 || !rest[0].is_ascii_uppercase() {
            continue;
        }
        let end = i + 2 + n;
        let name = &text[i..end];
        if text[end..].trim_start().starts_with("->") && !out.iter().any(|x| x == name) {
            out.push(name.into());
        }
    }
    out
}
/// An FSP project (src/hal_entry.c as `source`, its other sources as `files`) as an interpreter program.
fn compile(source: &str, files: &[Value], mcu: &Value) -> Result<Value, Refused> {
    let plain = |message: String| Refused::plain(message);
    let project = sources(source, files, mcu).map_err(plain)?;
    let headers: HashSet<String> = C_HEADERS.iter().map(|s| s.to_string()).collect();
    let stand: Map<String, Value> = project
        .stand_ins
        .iter()
        .map(|n| (n.to_string(), json!(project.prelude)))
        .collect();
    if project.source.encode_utf16().count() > 300_000
        || project.files.len() > crate::csedit::MAX_SOURCE_FILES
    {
        return Err(plain(cprep::LIMITS.into()));
    }
    let (text, lines) = cprep::prepare(&project.source, &project.files, &headers, &[], &stand)
        .map_err(Refused::from)?;
    let options = Options {
        hal: true,
        entry: Some("hal_entry".into()),
        source_map: Some(
            lines
                .iter()
                .map(|(file, line)| json!({"file": file, "line": line}))
                .collect(),
        ),
        ..Options::default()
    };
    let program = compile_prepared(&text, &lines, &options)?;
    if let Some(main) = program["functions"].get("main") {
        let loc = main["loc"].clone();
        let shown = |key: &str, other: &str| {
            loc.get(key)
                .filter(|v| !v.is_null())
                .map_or(other.into(), |v| js_display(Some(v)))
        };
        return Err(Refused {
            message: format!("{}:{}: FSP 프로젝트의 main()은 ra_gen/main.c가 만듭니다. 프로그램은 hal_entry()에 쓰세요.", shown("file", "main.c"), shown("line", "1")),
            location: Some(loc),
        });
    }
    // Only what the stand-in itself declares is hidden from the debugger's variables, not a project header's globals.
    let (mut declared, mut hidden) = (HashSet::new(), Vec::new());
    for g in list(&program["globals"]) {
        let of_prelude = g["loc"]["file"]
            .as_str()
            .is_some_and(|f| project.stand_ins.contains(&f));
        for d in list(&g["declarations"]) {
            let name = d["name"].as_str().unwrap_or("").to_string();
            if of_prelude {
                hidden.push(name.clone());
            }
            declared.insert(name);
        }
    }
    let registers: Vec<String> = register_blocks(&text)
        .into_iter()
        .filter(|n| !declared.contains(n) && program["functions"].get(n).is_none())
        .collect();
    Ok(json!({"program": program, "preludeNames": hidden, "registers": registers}))
}
pub fn call(name: &str, args: &[Value]) -> Option<Result<Value, String>> {
    let none = Value::Null;
    let arg = |i: usize| args.get(i).unwrap_or(&none);
    Some(match name {
        "fsp_tables" => Ok(json!({"aliases": ALIASES.iter().map(|(k, v)| (k.to_string(), json!(v))).collect::<Map<_, _>>()})),
        // A checked configuration → the prelude's text.
        "fsp_prelude" => prelude(arg(0)).map(Value::from),
        // [source, files, settings] → {program, preludeNames, registers} or {failed}.
        "fsp_compile" => Ok(match compile(arg(0).as_str().unwrap_or(""), list(arg(1)), arg(2)) {
            Ok(made) => made,
            Err(refused) => failed(refused),
        }),
        // The same → what the preprocessor is given: [source, files, options] (the tests compare them).
        "fsp_sources" => sources(arg(0).as_str().unwrap_or(""), list(arg(1)), arg(2)).map(|p| {
            let stand: Map<String, Value> = p.stand_ins.iter().map(|n| (n.to_string(), json!(p.prelude))).collect();
            json!([p.source, p.files, {"withMap": true, "headers": C_HEADERS, "defines": [], "virtual": stand}])
        }),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aliases_are_replaced_outside_of_texts_and_comments() {
        let text = "FSP_CPP_HEADER int a; // FSP_HEADER\n\"IOPORT_CFG_CTRL\" &IOPORT_CFG_CTRL; /* 한글 FSP_FOOTER */ 'x' my_FSP_HEADER";
        assert_eq!(substitute(text), " int a; // FSP_HEADER\n\"IOPORT_CFG_CTRL\" &g_ioport_ctrl; /* 한글 FSP_FOOTER */ 'x' my_FSP_HEADER");
    }
    #[test]
    fn register_blocks_are_found_once() {
        assert_eq!(
            register_blocks(
                "R_PORT4->PODR = 1; x = R_PORT4 ->PIDR + MR_X->a + R_b->c + R_ADC0\n->ADDR[0];"
            ),
            ["R_PORT4", "R_ADC0"]
        );
    }
}
