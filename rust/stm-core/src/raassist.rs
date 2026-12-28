//! Feature 21 — Developer Assistance for an FSP project, as e² studio lists it under the project: HAL/Common → one
//! entry per module of the Stacks (g_ioport, g_external_irq1, g_uart9 …), each with its "Call R_…()" items and, where
//! the stack has a callback, the callback's definition. An item's code is what e² studio drops into the editor: the
//! call with this project's instance names (g_…_ctrl / g_…_cfg) and a pin or value to change.
//!
//! Moved here from `src/ra-assistance.js` (feature 62 stage 8). In the texts below `@` stands for the instance name.

use crate::jsval::{show, truthy, without_undefined};
use crate::raconfig::irq_of;
use serde_json::{json, Map, Value};
use std::collections::HashMap;

/// `Call name()` and the code it drops.
fn call_item(name: &str, code: &str) -> Value {
    json!({"label": format!("Call {name}()"), "code": code})
}
/// The definition of a callback: a function of the given argument type.
fn callback(name: Option<&Value>, kind: &str, body: &str) -> Value {
    let name = show(name);
    json!({"label": "Callback function definition", "code": format!("void {name}({kind} *p_args)\n{{\n{body}\n}}\n")})
}
const NO_BODY: &str = "    (void) p_args;";

/// One module of the Stacks while its items are listed.
struct Module {
    name: String,
    title: String,
    items: Vec<Value>,
}
impl Module {
    fn new(name: impl Into<String>, title: impl Into<String>) -> Self {
        Module {
            name: name.into(),
            title: title.into(),
            items: Vec::new(),
        }
    }
    /// Calls as (function, code).
    fn calls(mut self, list: &[(&str, &str)]) -> Self {
        for (name, code) in list {
            let code = code.replace('@', &self.name);
            self.items.push(call_item(name, &code));
        }
        self
    }
    /// Calls of one driver's API: `R_<api>_<function>`; `#` in the code is that `R_<api>`.
    fn api(mut self, api: &str, list: &[(&str, &str)]) -> Self {
        for (function, code) in list {
            let code = code
                .replace('#', &format!("R_{api}"))
                .replace('@', &self.name);
            self.items
                .push(call_item(&format!("R_{api}_{function}"), &code));
        }
        self
    }
    /// The callback's definition when the stack names one.
    fn callback(mut self, q: &Value, kind: &str, body: &str) -> Self {
        if q.get("callback").is_some_and(truthy) {
            self.items.push(callback(q.get("callback"), kind, body));
        }
        self
    }
    fn item(mut self, item: Value) -> Self {
        self.items.push(item);
        self
    }
    fn done(self) -> Value {
        json!({"name": self.name, "title": self.title, "items": self.items})
    }
}

fn is(q: &Value, key: &str, value: &str) -> bool {
    q.get(key).and_then(Value::as_str) == Some(value)
}
fn enabled(q: &Value) -> bool {
    q.get("enabled").is_some_and(truthy)
}

const I2C_SLAVE_BODY: &str = "    static uint8_t rx_buffer[4];
    static uint8_t tx_buffer[2];
    switch (p_args->event)
    {
        case I2C_SLAVE_EVENT_RX_REQUEST:
        case I2C_SLAVE_EVENT_RX_MORE_REQUEST:
        {
            /* The master writes: give a buffer for its bytes. */
            R_IIC_SLAVE_Read(&@_ctrl, rx_buffer, sizeof(rx_buffer));
            break;
        }
        case I2C_SLAVE_EVENT_TX_REQUEST:
        case I2C_SLAVE_EVENT_TX_MORE_REQUEST:
        {
            /* The master reads: give the bytes to send. */
            R_IIC_SLAVE_Write(&@_ctrl, tx_buffer, sizeof(tx_buffer));
            break;
        }
        case I2C_SLAVE_EVENT_RX_COMPLETE:
        {
            /* p_args->bytes bytes are in rx_buffer. */
            break;
        }
        case I2C_SLAVE_EVENT_TX_COMPLETE:
        {
            /* The master took p_args->bytes bytes. */
            break;
        }
        default:
        {
            /* I2C_SLAVE_EVENT_ABORTED: the transfer did not finish. */
            break;
        }
    }";
const FLASH_BODY: &str = "    if (FLASH_EVENT_ERASE_COMPLETE == p_args->event)
    {
        /* TODO: the erase is done */
    }
    else if (FLASH_EVENT_WRITE_COMPLETE == p_args->event)
    {
        /* TODO: the write is done */
    }
    else if ((FLASH_EVENT_BLANK == p_args->event) || (FLASH_EVENT_NOT_BLANK == p_args->event))
    {
        /* TODO: the blank check result */
    }
    else
    {
        /* TODO: FLASH_EVENT_ERR_FAILURE and the other errors */
    }";
const RTC_BODY: &str = "    if (RTC_EVENT_PERIODIC_IRQ == p_args->event)
    {
        /* TODO: every period */
    }
    else if (RTC_EVENT_ALARM_IRQ == p_args->event)
    {
        /* TODO: the alarm */
    }";
const CAN_BODY: &str = "    if (CAN_EVENT_RX_COMPLETE == p_args->event)
    {
        /* p_args->mailbox received p_args->frame. */
    }
    else if (CAN_EVENT_TX_COMPLETE == p_args->event)
    {
        /* p_args->mailbox has been sent. */
    }";

/// [{name, title, items: [{label, code}]}] for a validated RA MCU configuration.
pub fn assistance(mcu: &Value) -> Vec<Value> {
    let none = Map::new();
    let pins = mcu.get("pins").and_then(Value::as_object).unwrap_or(&none);
    let per = mcu
        .get("peripherals")
        .and_then(Value::as_object)
        .unwrap_or(&none);
    let mut out: Vec<Value> = Vec::new();
    // The name the code uses for the first pin of a function: its symbol, or the port and pin.
    let symbol = |function: &str, fallback: &str| {
        let label = |p: &Value| p.get("label").filter(|l| truthy(l)).map(|l| show(Some(l)));
        let mut own = pins.iter().filter(|(_, p)| is(p, "function", function));
        let first = own.clone().next();
        match own.find_map(|(_, p)| label(p)) {
            Some(name) => name,
            None => first.map_or(fallback.to_string(), |(pin, _)| {
                format!(
                    "BSP_IO_PORT_{}_PIN_{}",
                    pin.get(1..3).unwrap_or(""),
                    pin.get(3..).unwrap_or("")
                )
            }),
        }
    };
    let output = symbol("GPIO_Output", "BSP_IO_PORT_04_PIN_08");
    let input = symbol("GPIO_Input", "BSP_IO_PORT_02_PIN_05");
    out.push(Module::new("g_ioport", "I/O Port (r_ioport)").calls(&[
        ("R_IOPORT_PinWrite", &format!("R_IOPORT_PinWrite(&g_ioport_ctrl, {output}, BSP_IO_LEVEL_HIGH);")),
        ("R_IOPORT_PinRead", &format!("bsp_io_level_t level;\nR_IOPORT_PinRead(&g_ioport_ctrl, {input}, &level);")),
        ("R_IOPORT_PinCfg", &format!("R_IOPORT_PinCfg(&g_ioport_ctrl, {output}, IOPORT_CFG_PORT_DIRECTION_OUTPUT);")),
        ("R_IOPORT_Open", "R_IOPORT_Open(&IOPORT_CFG_CTRL, &IOPORT_CFG_NAME);"),
    ]).done());
    out.push(
        Module::new("BSP", "Board Support Package")
            .calls(&[(
                "R_BSP_SoftwareDelay",
                "R_BSP_SoftwareDelay(500, BSP_DELAY_UNITS_MILLISECONDS);",
            )])
            .done(),
    );
    for (pin, p) in pins.iter().filter(|(_, p)| is(p, "function", "IRQ")) {
        let channel = irq_of(pin).map_or("undefined".into(), |n| n.to_string());
        let own = json!(format!("external_irq{channel}_callback"));
        let name = p.get("callback").filter(|c| truthy(c)).unwrap_or(&own);
        out.push(
            Module::new(format!("g_external_irq{channel}"), format!("External IRQ {channel} (r_icu) · {pin}"))
                .api("ICU", &[
                    ("ExternalIrqOpen", "#_ExternalIrqOpen(&@_ctrl, &@_cfg);"),
                    ("ExternalIrqEnable", "#_ExternalIrqEnable(&@_ctrl);"),
                    ("ExternalIrqDisable", "#_ExternalIrqDisable(&@_ctrl);"),
                    ("ExternalIrqClose", "#_ExternalIrqClose(&@_ctrl);"),
                ])
                .item(callback(Some(name), "external_irq_callback_args_t", &format!(
                    "    if ({channel} == p_args->channel)\n    {{\n        /* TODO: add your own code here */\n    }}")))
                .done(),
        );
    }
    // The enabled channels of a peripheral: its number and settings.
    let on = |prefix: &str| -> Vec<(String, &Value)> {
        per.iter()
            .filter(|(id, q)| {
                id.strip_prefix(prefix)
                    .is_some_and(|n| n.starts_with(|c: char| c.is_ascii_digit()))
                    && enabled(q)
            })
            .map(|(id, q)| (id.chars().filter(char::is_ascii_digit).collect(), q))
            .collect()
    };
    let one = |id: &str| per.get(id).filter(|q| enabled(q));
    for (n, q) in on("SCI").into_iter().filter(|(_, q)| !is(q, "mode", "SPI")) {
        out.push(
            Module::new(format!("g_uart{n}"), format!("UART (r_sci_uart) · SCI{n}"))
                .api("SCI_UART", &[
                    ("Open", "#_Open(&@_ctrl, &@_cfg);"),
                    ("Write", "#_Write(&@_ctrl, (uint8_t *) \"hello\\r\\n\", 7);"),
                    ("Read", "uint8_t buffer[16];\n#_Read(&@_ctrl, buffer, sizeof(buffer));"),
                    ("Close", "#_Close(&@_ctrl);"),
                ])
                .callback(q, "uart_callback_args_t", "    if (UART_EVENT_RX_CHAR == p_args->event)\n    {\n        /* p_args->data is the received character. */\n    }")
                .done(),
        );
    }
    for (n, q) in on("GPT") {
        let mut m = Module::new(format!("g_timer{n}"), format!("Timer (r_gpt) · GPT{n}")).api(
            "GPT",
            &[
                ("Open", "#_Open(&@_ctrl, &@_cfg);"),
                ("Start", "#_Start(&@_ctrl);"),
                ("Stop", "#_Stop(&@_ctrl);"),
            ],
        );
        if is(q, "mode", "PWM") {
            m = m.api("GPT", &[("DutyCycleSet", "timer_info_t info;\n#_InfoGet(&@_ctrl, &info);\n#_DutyCycleSet(&@_ctrl, info.period_counts / 2, GPT_IO_PIN_GTIOCB);")]);
        }
        out.push(
            m.api("GPT", &[("Close", "#_Close(&@_ctrl);")])
                .callback(q, "timer_callback_args_t", NO_BODY)
                .done(),
        );
    }
    for (n, q) in on("AGT") {
        out.push(
            Module::new(format!("g_agt{n}"), format!("Timer (r_agt) · AGT{n}"))
                .api(
                    "AGT",
                    &[
                        ("Open", "#_Open(&@_ctrl, &@_cfg);"),
                        ("Start", "#_Start(&@_ctrl);"),
                        ("Stop", "#_Stop(&@_ctrl);"),
                        ("Close", "#_Close(&@_ctrl);"),
                    ],
                )
                .callback(q, "timer_callback_args_t", NO_BODY)
                .done(),
        );
    }
    if let Some(q) = one("ADC0") {
        out.push(
            Module::new("g_adc0", "ADC (r_adc)")
                .api(
                    "ADC",
                    &[
                        ("Open", "#_Open(&@_ctrl, &@_cfg);"),
                        ("ScanCfg", "#_ScanCfg(&@_ctrl, &@_channel_cfg);"),
                        ("ScanStart", "#_ScanStart(&@_ctrl);"),
                        (
                            "Read",
                            "uint16_t adc_data;\n#_Read(&@_ctrl, ADC_CHANNEL_0, &adc_data);",
                        ),
                        ("Close", "#_Close(&@_ctrl);"),
                    ],
                )
                .callback(q, "adc_callback_args_t", NO_BODY)
                .done(),
        );
    }
    // An IIC channel in slave mode (r_iic_slave): the transfers are served from the callback, a buffer per request.
    for (n, q) in on("IIC")
        .into_iter()
        .filter(|(_, q)| is(q, "mode", "SLAVE"))
    {
        let m = Module::new(format!("g_i2c_slave{n}"), format!("I2C Slave (r_iic_slave) · IIC{n}"))
            .api("IIC_SLAVE", &[
                ("Open", "#_Open(&@_ctrl, &@_cfg);"),
                ("Read", "static uint8_t rx_buffer[4];\n#_Read(&@_ctrl, rx_buffer, sizeof(rx_buffer));"),
                ("Write", "static uint8_t tx_buffer[2] = { 0x00, 0x00 };\n#_Write(&@_ctrl, tx_buffer, sizeof(tx_buffer));"),
                ("Close", "#_Close(&@_ctrl);"),
            ]);
        let body = I2C_SLAVE_BODY.replace('@', &m.name);
        out.push(
            m.item(callback(
                q.get("callback"),
                "i2c_slave_callback_args_t",
                &body,
            ))
            .done(),
        );
    }
    for (n, q) in on("IIC")
        .into_iter()
        .filter(|(_, q)| !is(q, "mode", "SLAVE"))
    {
        out.push(
            Module::new(format!("g_i2c_master{n}"), format!("I2C Master (r_iic_master) · IIC{n}"))
                .api("IIC_MASTER", &[
                    ("Open", "#_Open(&@_ctrl, &@_cfg);"),
                    ("Write", "uint8_t data[2] = { 0x00, 0x00 };\n#_Write(&@_ctrl, data, sizeof(data), false);"),
                    ("Read", "uint8_t value;\n#_Read(&@_ctrl, &value, 1, false);"),
                    ("Close", "#_Close(&@_ctrl);"),
                ])
                .callback(q, "i2c_master_callback_args_t", NO_BODY)
                .done(),
        );
    }
    // SPI masters: r_spi (g_spiN) and r_sci_spi (g_sci_spiN) share spi_api_t; a transfer ends in the callback.
    let spi = |name: String, title: String, api: &str, q: &Value| {
        Module::new(name, title)
            .api(api, &[
                ("Open", "#_Open(&@_ctrl, &@_cfg);"),
                ("Write", "uint8_t tx[2] = { 0x00, 0x00 };\n#_Write(&@_ctrl, tx, sizeof(tx), SPI_BIT_WIDTH_8_BITS);"),
                ("Read", "uint8_t rx[2];\n#_Read(&@_ctrl, rx, sizeof(rx), SPI_BIT_WIDTH_8_BITS);"),
                ("WriteRead", "uint8_t tx[2] = { 0x00, 0x00 };\nuint8_t rx[2];\n#_WriteRead(&@_ctrl, tx, rx, sizeof(tx), SPI_BIT_WIDTH_8_BITS);"),
                ("Close", "#_Close(&@_ctrl);"),
            ])
            .item(callback(q.get("callback"), "spi_callback_args_t", "    if (SPI_EVENT_TRANSFER_COMPLETE == p_args->event)\n    {\n        /* The transfer has finished. */\n    }"))
            .done()
    };
    for (n, q) in on("SPI") {
        out.push(spi(
            format!("g_spi{n}"),
            format!("SPI (r_spi) · SPI{n}"),
            "SPI",
            q,
        ));
    }
    for (n, q) in on("SCI").into_iter().filter(|(_, q)| is(q, "mode", "SPI")) {
        out.push(spi(
            format!("g_sci_spi{n}"),
            format!("SPI (r_sci_spi) · SCI{n}"),
            "SCI_SPI",
            q,
        ));
    }
    for (id, title) in [
        ("WDT", "Watchdog (r_wdt)"),
        ("IWDT", "Independent Watchdog (r_iwdt)"),
    ] {
        let Some(q) = one(id) else { continue };
        let mut m = Module::new(format!("g_{}0", id.to_lowercase()), title).api(
            id,
            &[
                ("Open", "#_Open(&@_ctrl, &@_cfg);"),
                ("Refresh", "#_Refresh(&@_ctrl);"),
                (
                    "CounterGet",
                    "uint32_t count;\n#_CounterGet(&@_ctrl, &count);",
                ),
                (
                    "TimeoutGet",
                    "wdt_timeout_values_t timeout;\n#_TimeoutGet(&@_ctrl, &timeout);",
                ),
            ],
        );
        if is(q, "reset", "NMI") {
            m = m.api(
                id,
                &[
                    (
                        "StatusGet",
                        "wdt_status_t status;\n#_StatusGet(&@_ctrl, &status);",
                    ),
                    (
                        "StatusClear",
                        "#_StatusClear(&@_ctrl, WDT_STATUS_UNDERFLOW);",
                    ),
                ],
            );
        }
        // FSP has no API for the reset cause: the reset status register says it (the flag stays until 0 is written).
        out.push(
            m.item(json!({"label": "Read reset cause (RSTSR1)", "code": format!("if (1U == R_SYSTEM->RSTSR1_b.{id}RF)\n{{\n    /* The {id} reset the MCU. */\n}}\n")}))
                .callback(q, "wdt_callback_args_t", NO_BODY)
                .done(),
        );
    }
    if let Some(q) = one("RTC") {
        out.push(
            Module::new("g_rtc0", "Realtime Clock (r_rtc)")
                .api("RTC", &[
                    ("Open", "#_Open(&@_ctrl, &@_cfg);"),
                    ("CalendarTimeSet", "/* 2026-01-01 09:00:00 (tm_year: years since 1900, tm_mon: 0-11; FSP sets tm_wday) */\nrtc_time_t set_time = { .tm_sec = 0, .tm_min = 0, .tm_hour = 9, .tm_mday = 1, .tm_mon = 0, .tm_year = 126 };\n#_CalendarTimeSet(&@_ctrl, &set_time);"),
                    ("CalendarTimeGet", "rtc_time_t now;\n#_CalendarTimeGet(&@_ctrl, &now);"),
                    ("CalendarAlarmSet", "rtc_alarm_time_t alarm = { .time = { .tm_sec = 30 }, .sec_match = true };\n#_CalendarAlarmSet(&@_ctrl, &alarm);"),
                    ("PeriodicIrqRateSet", "#_PeriodicIrqRateSet(&@_ctrl, RTC_PERIODIC_IRQ_SELECT_1_SECOND);"),
                    ("InfoGet", "rtc_info_t info;\n#_InfoGet(&@_ctrl, &info);"),
                    ("Close", "#_Close(&@_ctrl);"),
                ])
                .callback(q, "rtc_callback_args_t", RTC_BODY)
                .done(),
        );
    }
    // Data flash (r_flash_hp): 0x08000000, 64-byte erase blocks, 4-byte writes; read through a pointer.
    if let Some(q) = one("FLASH") {
        let m = Module::new("g_flash0", "Flash (r_flash_hp)").api("FLASH_HP", &[
            ("Open", "#_Open(&@_ctrl, &@_cfg);"),
            ("Erase", "/* Erase one 64-byte data flash block (flash is written only after an erase). */\n#_Erase(&@_ctrl, 0x08000000U, 1);"),
            ("Write", "/* 4 bytes (a multiple of 4) to an erased 4-byte boundary of the data flash. */\nuint32_t value = 0x12345678U;\n#_Write(&@_ctrl, (uint32_t) &value, 0x08000000U, sizeof(value));"),
            ("BlankCheck", "/* An erased cell has no defined value: ask whether it was written. */\nflash_result_t blank;\n#_BlankCheck(&@_ctrl, 0x08000000U, 4, &blank);\nif (FLASH_RESULT_NOT_BLANK == blank)\n{\n    uint32_t stored = *(uint32_t *) 0x08000000U;\n    (void) stored;\n}"),
            ("StatusGet", "flash_status_t status;\n#_StatusGet(&@_ctrl, &status);"),
            ("InfoGet", "flash_info_t info;\n#_InfoGet(&@_ctrl, &info);"),
            ("Close", "#_Close(&@_ctrl);"),
        ]);
        out.push(if q.get("bgo").is_some_and(truthy) {
            m.callback(q, "flash_callback_args_t", FLASH_BODY).done()
        } else {
            m.done()
        });
    }
    // Low power modes: enter the configured mode, change it from the code, and what a start after Deep Software
    // Standby does. After Deep Software Standby the program starts from the reset vector: RSTSR0.DPSRSTF tells, and
    // with IOKEEP the pins stay as they were until IoKeepClear.
    if let Some(q) = one("LPM") {
        let kept = if is(q, "mode", "DEEP") && q.get("ioKeep").is_some_and(truthy) {
            ": release the I/O ports (IOKEEP)"
        } else {
            ""
        };
        out.push(
            Module::new("g_lpm0", "Low Power Modes (r_lpm)")
                .api("LPM", &[
                    ("Open", "#_Open(&@_ctrl, &@_cfg);"),
                    ("LowPowerModeEnter", "#_LowPowerModeEnter(&@_ctrl);"),
                    ("LowPowerReconfigure", "/* Another mode from the code: a copy of the Stacks configuration with the mode changed. */\nlpm_cfg_t sleep_cfg = @_cfg;\nsleep_cfg.low_power_mode = LPM_MODE_SLEEP;\n#_LowPowerReconfigure(&@_ctrl, &sleep_cfg);"),
                    ("IoKeepClear", "#_IoKeepClear(NULL);"),
                    ("Close", "#_Close(&@_ctrl);"),
                ])
                .item(json!({"label": "Start after Deep Software Standby (RSTSR0.DPSRSTF)", "code": format!("if (1U == R_SYSTEM->RSTSR0_b.DPSRSTF)\n{{\n    /* The MCU restarted from Deep Software Standby{kept}. */\n    R_LPM_IoKeepClear(NULL);\n}}\n")}))
                .done(),
        );
    }
    // Event Link Controller (feature 36): the links of g_elc_cfg work once it is opened and enabled.
    if one("ELC").is_some() {
        out.push(
            Module::new("g_elc", "Event Link Controller (r_elc)")
                .api("ELC", &[
                    ("Open", "#_Open(&@_ctrl, &@_cfg);"),
                    ("Enable", "#_Enable(&@_ctrl);"),
                    ("LinkSet", "/* ADC0 starts a scan on each GPT1 overflow. */\n#_LinkSet(&@_ctrl, ELC_PERIPHERAL_ADC0, ELC_EVENT_GPT1_COUNTER_OVERFLOW);"),
                    ("LinkBreak", "#_LinkBreak(&@_ctrl, ELC_PERIPHERAL_ADC0);"),
                    ("SoftwareEventGenerate", "#_SoftwareEventGenerate(&@_ctrl, ELC_SOFTWARE_EVENT_0);"),
                    ("Disable", "#_Disable(&@_ctrl);"),
                    ("Close", "#_Close(&@_ctrl);"),
                ])
                .done(),
        );
    }
    transfers(per, &mut out);
    // USB PCDC (r_usb_basic · r_usb_pcdc, feature 41): the events come from R_USB_EventGet (and the callback, when named).
    if let Some(q) = one("USB") {
        out.push(
            Module::new("g_basic0", "USB PCDC (r_usb_basic · r_usb_pcdc)")
                .api("USB", &[
                    ("Open", "#_Open(&@_ctrl, &@_cfg);"),
                    ("EventGet", "usb_event_info_t event_info;\nusb_status_t event;\n#_EventGet(&event_info, &event);"),
                    ("Read", "static uint8_t rx[64];\n#_Read(&@_ctrl, rx, sizeof(rx), USB_CLASS_PCDC);"),
                    ("Write", "#_Write(&@_ctrl, (uint8_t *) \"hello\\r\\n\", 7, USB_CLASS_PCDC);"),
                    ("PeriControlDataGet", "static usb_pcdc_linecoding_t line_coding;\n#_PeriControlDataGet(&@_ctrl, (uint8_t *) &line_coding, 7);"),
                    ("PeriControlDataSet", "static usb_pcdc_linecoding_t line_coding;\n#_PeriControlDataSet(&@_ctrl, (uint8_t *) &line_coding, 7);"),
                    ("PeriControlStatusSet", "#_PeriControlStatusSet(&@_ctrl, USB_SETUP_STATUS_ACK);"),
                    ("Close", "#_Close(&@_ctrl);"),
                ])
                .callback(q, "usb_callback_args_t", "    if (USB_STATUS_READ_COMPLETE == p_args->event)\n    {\n        /* p_args->data_size bytes were read. */\n    }")
                .done(),
        );
    }
    // CAN (r_can, feature 40): frames come and go through the callback.
    if let Some(q) = one("CAN0") {
        out.push(
            Module::new("g_can0", "CAN (r_can)")
                .api("CAN", &[
                    ("Open", "#_Open(&@_ctrl, &@_cfg);"),
                    ("ModeTransition", "#_ModeTransition(&@_ctrl, CAN_OPERATION_MODE_NORMAL, CAN_TEST_MODE_LOOPBACK_INTERNAL);"),
                    ("Write", "can_frame_t frame = { .id = 0x100, .id_mode = CAN_ID_MODE_STANDARD, .type = CAN_FRAME_TYPE_DATA, .data_length_code = 1, .options = 0 };\nframe.data[0] = 0x01;\n#_Write(&@_ctrl, CAN_MAILBOX_ID_0, &frame);"),
                    ("InfoGet", "can_info_t info;\n#_InfoGet(&@_ctrl, &info);"),
                    ("Close", "#_Close(&@_ctrl);"),
                ])
                .item(callback(q.get("callback"), "can_callback_args_t", CAN_BODY))
                .done(),
        );
    }
    out
}

/// Transfers (r_dtc / r_dmac): a UART's own transfer is opened by R_SCI_UART_Open, so it lists no calls.
fn transfers(per: &Map<String, Value>, out: &mut Vec<Value>) {
    let mut owners: HashMap<&str, String> = HashMap::new();
    for (id, q) in per {
        let number = id.strip_prefix("SCI").unwrap_or("");
        if number.len() == 1
            && number.as_bytes()[0].is_ascii_digit()
            && enabled(q)
            && !is(q, "mode", "SPI")
        {
            for (key, way) in [("transferTx", "TX"), ("transferRx", "RX")] {
                if let Some(t) = q.get(key).and_then(Value::as_str).filter(|t| !t.is_empty()) {
                    owners.insert(t, format!("{id} {way}"));
                }
            }
        }
    }
    let mut list: Vec<(f64, &str, &str, &Value)> = per
        .iter()
        .filter(|(_, q)| enabled(q))
        .filter_map(|(id, q)| {
            let n = id.strip_prefix("TRANSFER")?;
            (!n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
                .then(|| (n.parse().unwrap_or(0.0), n, id.as_str(), q))
        })
        .collect();
    list.sort_by(|a, b| a.0.total_cmp(&b.0));
    for (_, n, id, q) in list {
        let api = if is(q, "driver", "DMAC") {
            "DMAC"
        } else {
            "DTC"
        };
        let (name, driver) = (format!("g_transfer{n}"), api.to_lowercase());
        let info = (
            "InfoGet",
            "transfer_properties_t props;\n#_InfoGet(&@_ctrl, &props);",
        );
        if let Some(owner) = owners.get(id) {
            out.push(
                Module::new(
                    name,
                    format!("Transfer (r_{driver}) · {owner} — R_SCI_UART_Open이 엽니다"),
                )
                .api(api, &[info])
                .done(),
            );
            continue;
        }
        let software = is(q, "activation", "SOFTWARE");
        let start = if software {
            "Software start".to_string()
        } else {
            show(q.get("activation"))
        };
        let mut m = Module::new(name, format!("Transfer (r_{driver}) · {start}")).api(api, &[
            ("Open", "#_Open(&@_ctrl, &@_cfg);"),
            ("Reset", "/* Source, destination and the number of transfers (blocks in block mode); enables the transfer. */\n#_Reset(&@_ctrl, source, destination, count);"),
        ]);
        if api == "DMAC" && software {
            m = m.api(
                api,
                &[(
                    "SoftwareStart",
                    "#_SoftwareStart(&@_ctrl, TRANSFER_START_MODE_REPEAT);",
                )],
            );
        }
        m = m.api(
            api,
            &[
                ("Enable", "#_Enable(&@_ctrl);"),
                ("Disable", "#_Disable(&@_ctrl);"),
                info,
                ("Close", "#_Close(&@_ctrl);"),
            ],
        );
        if api == "DTC" && is(q, "activation", "ADC0_SCAN_END") {
            let code = "adc_info_t adc_info;\nR_ADC_InfoGet(&g_adc0_ctrl, &adc_info);\nR_DTC_Reset(&@_ctrl, (const void *) adc_info.p_address, samples, SAMPLES);\n".replace('@', &m.name);
            m = m.item(json!({"label": "ADC result address (R_ADC_InfoGet)", "code": code}));
        }
        out.push(
            m.callback(
                q,
                "dmac_callback_args_t",
                "    /* The DMAC transfer has ended. */\n    (void) p_args;",
            )
            .done(),
        );
    }
}

pub fn call(name: &str, args: &[Value]) -> Option<Result<Value, String>> {
    (name == "ra_assistance").then(|| {
        let mcu = args.first().map_or(Value::Null, without_undefined);
        Ok(Value::Array(assistance(&mcu)))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_module_names_its_own_instance() {
        let list = assistance(&json!({
            "pins": {"P205": {"function": "IRQ"}, "P408": {"function": "GPIO_Output", "label": "LED1"}},
            "peripherals": {"SCI9": {"enabled": true, "transferTx": "TRANSFER0"}, "TRANSFER0": {"enabled": true, "driver": "DTC"}}
        }));
        let names: Vec<&str> = list.iter().map(|g| g["name"].as_str().unwrap()).collect();
        assert_eq!(
            names,
            [
                "g_ioport",
                "BSP",
                "g_external_irq1",
                "g_uart9",
                "g_transfer0"
            ]
        );
        assert_eq!(
            list[0]["items"][0]["code"],
            "R_IOPORT_PinWrite(&g_ioport_ctrl, LED1, BSP_IO_LEVEL_HIGH);"
        );
        assert!(list[4]["title"].as_str().unwrap().contains("SCI9 TX"));
        assert!(!serde_json::to_string(&list).unwrap().contains(['@', '#']));
    }
}
