//! The profiles of the STM32 families.

use super::*;

const ADC_PINS: [&str; 16] = [
    "PA0", "PA1", "PA2", "PA3", "PA4", "PA5", "PA6", "PA7", "PB0", "PB1", "PC0", "PC1", "PC2",
    "PC3", "PC4", "PC5",
];
const EXTI_IRQS: [&str; 7] = [
    "EXTI0_IRQn",
    "EXTI1_IRQn",
    "EXTI2_IRQn",
    "EXTI3_IRQn",
    "EXTI4_IRQn",
    "EXTI9_5_IRQn",
    "EXTI15_10_IRQn",
];
fn adc_routes() -> Value {
    Value::Object(
        ADC_PINS
            .iter()
            .enumerate()
            .map(|(i, pin)| (format!("IN{i}"), json!([pin])))
            .collect(),
    )
}
fn merged(parts: &[Value]) -> Value {
    let mut out = Map::new();
    for part in parts {
        for (key, value) in part.as_object().into_iter().flatten() {
            out.insert(key.clone(), value.clone());
        }
    }
    Value::Object(out)
}
pub(super) fn keys(value: &Value) -> Vec<String> {
    value
        .as_object()
        .map(|map| map.keys().cloned().collect())
        .unwrap_or_default()
}
/// F1: each peripheral uses its default pins or one AFIO remap that moves its signals together. A configuration is
/// valid only when every signal of a peripheral matches one remap option.
fn f1_remaps() -> Value {
    json!({
        "USART1": [{"pins": {"TX": "PA9", "RX": "PA10"}}, {"macro": "__HAL_AFIO_REMAP_USART1_ENABLE", "pins": {"TX": "PB6", "RX": "PB7"}}],
        "USART3": [{"pins": {"TX": "PB10", "RX": "PB11", "CK": "PB12"}}, {"macro": "__HAL_AFIO_REMAP_USART3_PARTIAL", "pins": {"TX": "PC10", "RX": "PC11", "CK": "PC12"}}],
        "I2C1": [{"pins": {"SCL": "PB6", "SDA": "PB7"}}, {"macro": "__HAL_AFIO_REMAP_I2C1_ENABLE", "pins": {"SCL": "PB8", "SDA": "PB9"}}],
        "SPI1": [{"pins": {"SCK": "PA5", "MISO": "PA6", "MOSI": "PA7"}}, {"macro": "__HAL_AFIO_REMAP_SPI1_ENABLE", "pins": {"SCK": "PB3", "MISO": "PB4", "MOSI": "PB5"}}],
        // TIM1 (RM0008 9.3.7): the partial remap moves only the complementary outputs.
        "TIM1": [{"pins": {"CH1": "PA8", "CH2": "PA9", "CH3": "PA10", "CH4": "PA11", "CH1N": "PB13", "CH2N": "PB14", "CH3N": "PB15"}}, {"macro": "__HAL_AFIO_REMAP_TIM1_PARTIAL", "pins": {"CH1": "PA8", "CH2": "PA9", "CH3": "PA10", "CH4": "PA11", "CH1N": "PA7", "CH2N": "PB0", "CH3N": "PB1"}}],
        "TIM2": [{"pins": {"CH1": "PA0", "CH2": "PA1", "CH3": "PA2", "CH4": "PA3"}}, {"macro": "__HAL_AFIO_REMAP_TIM2_PARTIAL_1", "pins": {"CH1": "PA15", "CH2": "PB3", "CH3": "PA2", "CH4": "PA3"}},
            {"macro": "__HAL_AFIO_REMAP_TIM2_PARTIAL_2", "pins": {"CH1": "PA0", "CH2": "PA1", "CH3": "PB10", "CH4": "PB11"}}, {"macro": "__HAL_AFIO_REMAP_TIM2_ENABLE", "pins": {"CH1": "PA15", "CH2": "PB3", "CH3": "PB10", "CH4": "PB11"}}],
        "TIM3": [{"pins": {"CH1": "PA6", "CH2": "PA7", "CH3": "PB0", "CH4": "PB1"}}, {"macro": "__HAL_AFIO_REMAP_TIM3_PARTIAL", "pins": {"CH1": "PB4", "CH2": "PB5", "CH3": "PB0", "CH4": "PB1"}},
            {"macro": "__HAL_AFIO_REMAP_TIM3_ENABLE", "pins": {"CH1": "PC6", "CH2": "PC7", "CH3": "PC8", "CH4": "PC9"}}],
        "TIM4": [{"pins": {"CH1": "PB6", "CH2": "PB7", "CH3": "PB8", "CH4": "PB9"}}],
        "USART2": [{"pins": {"TX": "PA2", "RX": "PA3", "CK": "PA4"}}],
        // CAN (RM0008 9.3.4): PA11/PA12 by default, PB8/PB9 with remap 2 (PD0/PD1 are not on the 64-pin package).
        "CAN1": [{"pins": {"RX": "PA11", "TX": "PA12"}}, {"macro": "__HAL_AFIO_REMAP_CAN1_2", "pins": {"RX": "PB8", "TX": "PB9"}}],
    })
}
/// The pins each signal of a peripheral can be on, over its remap options (CK is not a route of the Pinout).
fn routes_from_remaps(remaps: &Value, id: &str) -> Value {
    let mut out: Map<String, Value> = Map::new();
    for option in remaps[id].as_array().into_iter().flatten() {
        for (signal, pin) in option["pins"].as_object().into_iter().flatten() {
            if signal == "CK" {
                continue;
            }
            let list = out
                .entry(signal.clone())
                .or_insert_with(|| json!([]))
                .as_array_mut()
                .unwrap();
            if !list.contains(pin) {
                list.push(pin.clone());
            }
        }
    }
    Value::Object(out)
}
fn with_suffix(items: &[String], suffix: &str) -> Vec<String> {
    items.iter().map(|item| format!("{item}{suffix}")).collect()
}

/// The profile of the STM32F446RE (DS10693 / RM0390). `timerMax` and `clock.valid` are functions on the JavaScript
/// side: here they are null, in their places.
fn f4_profile() -> Value {
    let streams: Vec<String> = ["DMA1", "DMA2"]
        .iter()
        .flat_map(|unit| (0..8).map(move |i| format!("{unit}_Stream{i}")))
        .collect();
    let buses = f4_bus_routes();
    let mut irq_extra: Vec<String> = [
        "ADC_IRQn",
        "SPI1_IRQn",
        "I2C1_EV_IRQn",
        "I2C1_ER_IRQn",
        "DCMI_IRQn",
        "SDIO_IRQn",
        "RTC_Alarm_IRQn",
        "RTC_WKUP_IRQn",
        "WWDG_IRQn",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    irq_extra.extend(bus_irqs(&keys(&buses)));
    irq_extra.extend(can_irqs(F4, "CAN1"));
    irq_extra.extend(can_irqs(F4, "CAN2"));
    irq_extra.extend(with_suffix(&streams, "_IRQn"));
    json!({
        "id": F4, "series": "STM32F4", "core": "Cortex-M4", "fpu": true, "flashKB": 512, "ramKB": 128,
        "serial": serial_routes(),
        "usartCk": {"USART1": ["PA8"], "USART2": ["PA4"], "USART3": ["PB12", "PC12"], "USART6": ["PC8"]},
        "timers": timer_routes(),
        "extra": merged(&[json!({
            "I2C1": {"SCL": ["PB6", "PB8"], "SDA": ["PB7", "PB9"]},
            "SDIO": {"D0": ["PC8"], "D1": ["PC9"], "D2": ["PC10"], "D3": ["PC11"], "CK": ["PC12"], "CMD": ["PD2"]},
            "DCMI": {},
            "SPI1": {"SCK": ["PA5", "PB3"], "MISO": ["PA6", "PB4"], "MOSI": ["PA7", "PB5"]},
            "ADC1": adc_routes(), "RTC": {}, "DAC": {"OUT1": ["PA4"], "OUT2": ["PA5"]}, "IWDG": {}, "WWDG": {},
            // bxCAN (DS10693 table 11, AF9): the pins of the LQFP64 package.
            "CAN1": {"RX": ["PA11", "PB8"], "TX": ["PA12", "PB9"]},
            "CAN2": {"RX": ["PB12", "PB5"], "TX": ["PB13", "PB6"]},
        }), buses]),
        // Alternate functions are selected per pin with GPIO_InitStruct.Alternate.
        "pinMux": "af",
        "timerMax": null,
        "dmaUnits": streams,
        "irqExtra": irq_extra,
        // The chip's own pins (family.rs): not the array of the board on the screen (feature 53).
        "gpioPins": crate::family::gpio_pins(F4),
        "ports": ["A", "B", "C", "D", "H"],
        // HSI 16 MHz directly, or an HSI PLL value the generator can build: APB1 timer clock = HCLK <= 90 MHz (APB1 <=
        // 45 MHz), VCO = 16/16 MHz x N (100..432) divided by 2/4/6/8.
        "clock": {"defaultHz": 16000000, "exampleHz": 84000000, "minHz": 12500000, "maxHz": 90000000, "label": "16 MHz 또는 12.5~90 MHz(HSI PLL)", "valid": null},
        "hal": {"prefix": "stm32f4xx", "define": "STM32F446xx"},
    })
}
/// The profile of the STM32F103RB (DS5319 / RM0008).
fn f1_profile() -> Value {
    let remaps = f1_remaps();
    let channels: Vec<String> = (1..=7).map(|i| format!("DMA1_Channel{i}")).collect();
    // RM0008 table 78: each request is wired to one DMA1 channel; memory-to-memory may use any channel.
    let requests: [(&str, u32); 21] = [
        ("ADC1", 1),
        ("TIM2_CH3", 1),
        ("TIM4_CH1", 1),
        ("SPI1_RX", 2),
        ("USART3_TX", 2),
        ("TIM3_CH3", 2),
        ("SPI1_TX", 3),
        ("USART3_RX", 3),
        ("TIM3_CH4", 3),
        ("USART1_TX", 4),
        ("TIM4_CH2", 4),
        ("USART1_RX", 5),
        ("TIM2_CH1", 5),
        ("TIM4_CH3", 5),
        ("USART2_RX", 6),
        ("I2C1_TX", 6),
        ("TIM3_CH1", 6),
        ("USART2_TX", 7),
        ("I2C1_RX", 7),
        ("TIM2_CH2", 7),
        ("TIM2_CH4", 7),
    ];
    let mut dma_requests = Map::new();
    for (request, channel) in requests {
        dma_requests.insert(
            request.into(),
            json!([[format!("DMA1_Channel{channel}"), null]]),
        );
    }
    dma_requests.insert(
        "MEMTOMEM".into(),
        Value::Array(channels.iter().map(|c| json!([c, null])).collect()),
    );
    // F103 vector table (RM0008 table 63) for the peripherals the simulator models.
    let mut irq_numbers = Map::new();
    for (name, n) in [
        ("WWDG_IRQn", 0),
        ("PVD_IRQn", 1),
        ("TAMPER_IRQn", 2),
        ("RTC_IRQn", 3),
        ("FLASH_IRQn", 4),
        ("RCC_IRQn", 5),
        ("EXTI0_IRQn", 6),
        ("EXTI1_IRQn", 7),
        ("EXTI2_IRQn", 8),
        ("EXTI3_IRQn", 9),
        ("EXTI4_IRQn", 10),
    ] {
        irq_numbers.insert(name.into(), json!(n));
    }
    for (i, channel) in channels.iter().enumerate() {
        irq_numbers.insert(format!("{channel}_IRQn"), json!(11 + i));
    }
    for (name, n) in [
        ("ADC1_2_IRQn", 18),
        ("USB_HP_CAN1_TX_IRQn", 19),
        ("USB_LP_CAN1_RX0_IRQn", 20),
        ("CAN1_RX1_IRQn", 21),
        ("CAN1_SCE_IRQn", 22),
        ("EXTI9_5_IRQn", 23),
        ("TIM1_BRK_IRQn", 24),
        ("TIM1_UP_IRQn", 25),
        ("TIM1_TRG_COM_IRQn", 26),
        ("TIM1_CC_IRQn", 27),
        ("TIM2_IRQn", 28),
        ("TIM3_IRQn", 29),
        ("TIM4_IRQn", 30),
        ("I2C1_EV_IRQn", 31),
        ("I2C1_ER_IRQn", 32),
        ("I2C2_EV_IRQn", 33),
        ("I2C2_ER_IRQn", 34),
        ("SPI1_IRQn", 35),
        ("SPI2_IRQn", 36),
        ("USART1_IRQn", 37),
        ("USART2_IRQn", 38),
        ("USART3_IRQn", 39),
        ("EXTI15_10_IRQn", 40),
        ("RTC_Alarm_IRQn", 41),
        ("USBWakeUp_IRQn", 42),
    ] {
        irq_numbers.insert(name.into(), json!(n));
    }
    let buses = f1_bus_routes();
    let mut irq_extra: Vec<String> = [
        "ADC1_2_IRQn",
        "SPI1_IRQn",
        "I2C1_EV_IRQn",
        "I2C1_ER_IRQn",
        "RTC_IRQn",
        "RTC_Alarm_IRQn",
        "WWDG_IRQn",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    irq_extra.extend(bus_irqs(&keys(&buses)));
    irq_extra.extend(can_irqs(F1, "CAN1"));
    irq_extra.extend(with_suffix(&channels, "_IRQn"));
    let routes = |id: &str| routes_from_remaps(&remaps, id);
    json!({
        "id": F1, "series": "STM32F1", "core": "Cortex-M3", "fpu": false, "flashKB": 128, "ramKB": 20,
        "serial": {"USART1": routes("USART1"), "USART2": routes("USART2"), "USART3": routes("USART3")},
        "usartCk": {"USART1": ["PA8"], "USART2": ["PA4"], "USART3": ["PB12", "PC12"]},
        "timers": {"TIM1": routes("TIM1"), "TIM2": routes("TIM2"), "TIM3": routes("TIM3"), "TIM4": routes("TIM4")},
        "extra": merged(&[json!({"I2C1": routes("I2C1"), "SPI1": routes("SPI1"), "ADC1": adc_routes(), "RTC": {}, "IWDG": {}, "WWDG": {}, "CAN1": routes("CAN1")}), buses]),
        "pinMux": "remap",
        "remaps": remaps,
        // PA15/PB3/PB4 are JTAG pins after reset; using them needs __HAL_AFIO_REMAP_SWJ_NOJTAG() (SWD stays on).
        "jtagPins": ["PA15", "PB3", "PB4"],
        "timerMax": null,
        "dmaUnits": channels,
        "dmaRequests": dma_requests,
        "irqExtra": irq_extra,
        "irqNumbers": irq_numbers,
        // Same MB1136 board: CN7-29/31 carry PD0/PD1 (no port H) and CN10-18 is PB11.
        "gpioPins": crate::family::gpio_pins(F1),
        "ports": ["A", "B", "C", "D"],
        // HSI 8 MHz without PLL; with the PLL, SYSCLK = HSI/2 × PLLMUL (2..16) = 8..64 MHz in 4 MHz steps. APB1 is
        // limited to 36 MHz, so above that it runs at SYSCLK/2 and the timers get ×2: timer clock = SYSCLK.
        "clock": {"defaultHz": 8000000, "exampleHz": 64000000, "minHz": 8000000, "maxHz": 64000000, "label": "8~64 MHz (4 MHz 단위)", "valid": null},
        "hal": {"prefix": "stm32f1xx", "define": "STM32F103xB"},
    })
}
pub fn profile(family: &str) -> Result<&'static Value, String> {
    // Worked out once: every example, code generation and settings check asks for it.
    static F4_PROFILE: std::sync::LazyLock<Value> = std::sync::LazyLock::new(f4_profile);
    static F1_PROFILE: std::sync::LazyLock<Value> = std::sync::LazyLock::new(f1_profile);
    match family {
        F4 => Ok(&F4_PROFILE),
        F1 => Ok(&F1_PROFILE),
        _ => Err(format!("지원하지 않는 MCU입니다: {family}")),
    }
}
/// Whether `hz` is an APB1 timer clock the single clock setting can have.
pub fn clock_valid(family: &str, hz: f64) -> bool {
    if !(hz.is_finite() && hz.fract() == 0.0) {
        return false;
    }
    if family == F1 {
        return (8e6..=64e6).contains(&hz) && hz % 4e6 == 0.0;
    }
    hz == 16e6
        || (hz <= 90e6
            && [4.0, 2.0, 6.0, 8.0].iter().any(|d| {
                let n = hz * d / 1e6;
                n.fract() == 0.0 && (100.0..=432.0).contains(&n)
            }))
}
pub fn family_timer_max(family: &str, id: &str) -> u32 {
    if family == F1 {
        65_535
    } else {
        periph::timer_max(id)
    }
}
/// Pin routes of every peripheral of a family, as {PERIPHERAL: {SIGNAL: [pins]}}.
pub fn routes_of(profile: &Value) -> &'static Value {
    static ROUTES: std::sync::LazyLock<[Value; 2]> = std::sync::LazyLock::new(|| {
        [f4_profile(), f1_profile()]
            .map(|p| merged(&[p["serial"].clone(), p["extra"].clone(), p["timers"].clone()]))
    });
    &ROUTES[usize::from(profile["id"] == F1)]
}
pub fn irq_names_of(profile: &Value) -> Vec<String> {
    let f1 = profile["pinMux"] == "remap";
    let mut out: Vec<String> = EXTI_IRQS.iter().map(|s| s.to_string()).collect();
    out.extend(with_suffix(&keys(&profile["serial"]), "_IRQn"));
    let mut timers: Vec<String> = Vec::new();
    for id in keys(&profile["timers"]) {
        for irq in [timer_irq(&id, f1), timer_cc_irq(&id, false)] {
            if !timers.contains(&irq) {
                timers.push(irq);
            }
        }
    }
    out.extend(timers);
    out.extend(
        profile["irqExtra"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .map(String::from),
    );
    out
}
pub fn irq_names(family: &str) -> Result<Vec<String>, String> {
    profile(family).map(irq_names_of)
}
/// F1: the index of the remap option a peripheral's assigned signals select, or `None` when the pins mix options
/// (other families and peripherals without remaps: the first option when there is one).
pub fn remap_for(
    family: &str,
    peripheral: &str,
    assigned: &Value,
) -> Result<Option<usize>, String> {
    let profile = profile(family)?;
    let options = profile
        .get("remaps")
        .and_then(|remaps| remaps.get(peripheral))
        .and_then(Value::as_array);
    let Some(options) = options.filter(|_| profile["pinMux"] == "remap") else {
        return Ok(options.filter(|list| !list.is_empty()).map(|_| 0));
    };
    // A signal the option does not list (USART1_CK on PA8) is not moved by that remap.
    Ok(options.iter().position(|option| {
        assigned
            .as_object()
            .into_iter()
            .flatten()
            .all(|(signal, pin)| match option["pins"].get(signal) {
                None => true,
                Some(own) => own == pin,
            })
    }))
}
/// What mcu-family.js exports as data: `{default, profiles: {family: profile}, routes, irqNames, serialIds, timerIds}`.
pub fn family_tables() -> Value {
    let mut profiles = Map::new();
    let mut routes = Map::new();
    let mut irqs = Map::new();
    let mut serial = Map::new();
    let mut timers = Map::new();
    for family in [F4, F1] {
        let p = profile(family).unwrap();
        routes.insert(family.into(), routes_of(p).clone());
        irqs.insert(family.into(), json!(irq_names_of(p)));
        serial.insert(family.into(), json!(keys(&p["serial"])));
        timers.insert(family.into(), json!(keys(&p["timers"])));
        profiles.insert(family.into(), p.clone());
    }
    json!({"default": DEFAULT_FAMILY, "profiles": profiles, "routes": routes, "irqNames": irqs, "serialIds": serial, "timerIds": timers})
}
