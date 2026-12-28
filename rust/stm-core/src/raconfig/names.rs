//! Pin, IRQ and symbol names, and what is wrong with a name.

use super::*;

pub(crate) fn irq_of(pin: &str) -> Option<u32> {
    IRQ_PINS.iter().find(|(p, _)| *p == pin).map(|(_, n)| *n)
}
/// The RASC name of a pin's interrupt function: "IRQ1-DS", "IRQ6", or "" for a pin without one.
pub fn irq_name(pin: &str) -> String {
    match irq_of(pin) {
        None => String::new(),
        Some(n) => format!("IRQ{n}{}", if IRQ_DS.contains(&pin) { "-DS" } else { "" }),
    }
}
pub(crate) fn family_check(family: Option<&Value>) -> Result<(), String> {
    if family.and_then(Value::as_str) == Some(FAMILY_ID) {
        Ok(())
    } else {
        Err(format!("{}: 지원하지 않는 RA MCU입니다.", show(family)))
    }
}
/// "P408", "p408" or "BSP_IO_PORT_04_PIN_08" → "P408".
pub fn pin_name(pin: Option<&Value>) -> String {
    let shown = match there(pin) {
        Some(v) if marker(v).map_or_else(|| truthy(v), |m| m != "NaN") => show(Some(v)),
        _ => String::new(),
    };
    let text = trim(&shown);
    let two = |s: &str| s.len() == 2 && s.bytes().all(|b| b.is_ascii_digit());
    if let Some((port, bit)) = text
        .strip_prefix("BSP_IO_PORT_")
        .and_then(|rest| rest.split_once("_PIN_"))
    {
        if two(port) && two(bit) {
            return format!("P{}{bit}", port.parse::<u32>().unwrap_or(0));
        }
    }
    if let Some(digits) = text.strip_prefix(['P', 'p']) {
        if (digits.len() == 3 || digits.len() == 4) && digits.bytes().all(|b| b.is_ascii_digit()) {
            return format!("P{digits}");
        }
    }
    text.to_string()
}
/// Port and bit of a pin: P408 → (4, 8).
pub fn port_bit(pin: Option<&Value>) -> Result<(u32, u32), String> {
    let name = pin_name(pin);
    let digits = name
        .strip_prefix('P')
        .filter(|d| (d.len() == 3 || d.len() == 4) && d.bytes().all(|b| b.is_ascii_digit()));
    match digits {
        Some(d) => Ok((
            d[..d.len() - 2].parse().unwrap_or(0),
            d[d.len() - 2..].parse().unwrap_or(0),
        )),
        None => Err(format!("RA 핀 이름이 올바르지 않습니다: {}", show(pin))),
    }
}

// A pin's symbolic name becomes "#define NAME (BSP_IO_PORT_…)" in bsp_pin_cfg.h and a callback name becomes a
// function the generated code declares, so a name the compiler or the generated code already uses breaks the build
// far from where it was typed (LED "int": every int in the project turns into a pin). Those are refused with the
// reason.
const C_WORDS: &str = "auto break case char const continue default do double else enum extern float for goto if inline int long register restrict return short signed sizeof static struct switch typedef union unsigned void volatile while bool true false NULL size_t int8_t int16_t int32_t int64_t uint8_t uint16_t uint32_t uint64_t main hal_entry errno printf sprintf snprintf puts putchar malloc free memcpy memset strlen abs";
// The API objects the FSP 6.6 headers declare (extern const <api>_api_t g_<api>_on_<module>); other names of that
// shape (g_button_on_press) are the user's.
const FSP_API_OBJECTS: [&str; 20] = [
    "g_adc_on_adc",
    "g_can_on_can",
    "g_elc_on_elc",
    "g_external_irq_on_icu",
    "g_flash_on_flash_hp",
    "g_i2c_master_on_iic",
    "g_i2c_slave_on_iic",
    "g_ioport_on_ioport",
    "g_lpm_on_lpm",
    "g_rtc_on_rtc",
    "g_spi_on_sci",
    "g_spi_on_spi",
    "g_timer_on_agt",
    "g_timer_on_gpt",
    "g_transfer_on_dmac",
    "g_transfer_on_dtc",
    "g_uart_on_sci",
    "g_usb_on_usb",
    "g_wdt_on_iwdt",
    "g_wdt_on_wdt",
];
js_re!(FSP_PREFIX, r"^(R_|BSP_|FSP_|IOPORT_|ELC_|ICU_|__)");
js_re!(
    INSTANCE,
    r"^g_(ioport|external_irq\d+|uart\d+|timer\d+|agt\d+|adc\d+|i2c_master\d+|i2c_slave\d+|spi\d+|sci_spi\d+|wdt\d+|iwdt\d+|rtc\d+|lpm\d+|flash\d+|transfer\d+|basic\d+|elc|bsp_pin_cfg)(_ctrl|_cfg|_extend|_cfg_extend|_ext_cfg|_channel_cfg|_err_cfg|_info)?$"
);
js_re!(
    CAN_INSTANCE,
    r"^g_can\d+(_ctrl|_cfg|_extended_cfg|_bit_timing_cfg|_mailbox|_mailbox_mask)?$"
);
js_re!(
    ISR,
    r"^((sci_uart|sci_spi|spi|iic_master|iic_slave)_(rxi|txi|tei|eri)|r_icu|adc_scan_end|agt_int|gpt_counter_overflow|rtc_alarm_periodic|rtc_carry|fcu_frdyi|fcu_fiferr|dmac_int)_isr$"
);
js_re!(USB_ISR, r"^usbfs_(interrupt|resume|d0fifo|d1fifo)_handler$");
js_re!(CAN_ISR, r"^can_(error|rx|tx)_isr$");
/// Why a name cannot be a pin symbol or a callback of an FSP project, or "" when it can.
pub fn name_problem(value: Option<&Value>) -> String {
    let name = show(value);
    let name = name.as_str();
    let text = there(value).and_then(Value::as_str);
    if text.is_some_and(|t| C_WORDS.split(' ').any(|w| w == t)) {
        return format!("{name}은(는) C나 생성 코드가 쓰는 이름입니다");
    }
    let b = name.as_bytes();
    if FSP_PREFIX.is_match(name) || (b.len() >= 2 && b[0] == b'_' && b[1].is_ascii_uppercase()) {
        return format!("{name}: R_ · BSP_ · FSP_ · IOPORT_ 로 시작하는 이름과 __ 로 시작하는 이름은 FSP와 컴파일러가 씁니다");
    }
    if INSTANCE.is_match(name) || CAN_INSTANCE.is_match(name) {
        return format!("{name}은(는) 생성 코드의 인스턴스 이름입니다");
    }
    // The interrupt service routines vector_data.h names (FSP drivers define them) and the drivers' API objects.
    if ISR.is_match(name) || USB_ISR.is_match(name) || CAN_ISR.is_match(name) {
        return format!("{name}은(는) FSP 드라이버의 인터럽트 처리 함수(ISR) 이름입니다");
    }
    if text.is_some_and(|t| FSP_API_OBJECTS.contains(&t)) {
        return format!("{name}은(는) FSP 드라이버의 API 객체 이름(g_…_on_…)입니다");
    }
    String::new()
}
pub(super) fn check_name(place: &str, name: &Value) -> Result<(), String> {
    let problem = name_problem(Some(name));
    if problem.is_empty() {
        Ok(())
    } else {
        Err(format!("{place}: {problem}. 다른 이름을 쓰세요."))
    }
}
/// The argument type of a callback by where it is set: an IRQ pin, or a peripheral (an SCI channel is a UART or, in
/// simple SPI mode, an SPI master; GPT and AGT are both timers).
pub(super) fn callback_arg_type(place: &str, p: Option<&Value>) -> String {
    let mode = |m: &str| p.and_then(|p| p.get("mode")).and_then(Value::as_str) == Some(m);
    let b = place.as_bytes();
    let name = if place.starts_with("TRANSFER") {
        "dmac_callback_args_t"
    } else if b.len() >= 2 && b[0] == b'P' && b[1].is_ascii_digit() {
        "external_irq_callback_args_t"
    } else if place.starts_with("SCI") {
        if mode("SPI") {
            "spi_callback_args_t"
        } else {
            "uart_callback_args_t"
        }
    } else if place.starts_with("SPI") {
        "spi_callback_args_t"
    } else if place.starts_with("GPT") || place.starts_with("AGT") {
        "timer_callback_args_t"
    } else if place.starts_with("ADC") {
        "adc_callback_args_t"
    } else if place.starts_with("IIC") {
        if mode("SLAVE") {
            "i2c_slave_callback_args_t"
        } else {
            "i2c_master_callback_args_t"
        }
    } else {
        match place {
            "WDT" | "IWDT" => "wdt_callback_args_t",
            "RTC" => "rtc_callback_args_t",
            "FLASH" => "flash_callback_args_t",
            "USB" => "usb_callback_args_t",
            "CAN0" => "can_callback_args_t",
            other => other,
        }
    };
    name.to_string()
}
/// The SCI channels running as UARTs (r_sci_uart), which the serial monitor can reach: not one in simple SPI mode.
pub fn uart_channels(mcu: &Value) -> Vec<String> {
    let Some(per) = mcu.get("peripherals").and_then(Value::as_object) else {
        return Vec::new();
    };
    per.iter()
        .filter(|(id, p)| {
            channel_of(id, "SCI").is_some()
                && p.get("enabled").is_some_and(truthy)
                && p.get("mode") != Some(&json!("SPI"))
        })
        .map(|(id, _)| id.clone())
        .collect()
}
