//! The STM32 HAL `main.c` a Pinout configuration generates, as CubeMX would write it into one file: handles, `main`,
//! `SystemClock_Config`, `MX_*_Init` of every enabled peripheral, interrupt handlers and callbacks.
//! Moved here from `src/hal-generator.js` (feature 62); that file now only calls these functions.
//!
//! The configuration is the JSON a project stores as `mcu`, checked by `validateMcu` before it comes here. Values are
//! written into the text as JavaScript's templates wrote them (`crate::jsval::js_display`): a setting that is missing prints
//! `undefined`, as it did.

use crate::canconfig::{self, is_can};
use crate::clock;
use crate::csedit::{dma_handle, handler_text, irq_handlers};
use crate::jsval::{js_display, js_number, js_truthy};
use crate::mcu;
use crate::periph::{
    bus_af, bus_handle, default_speed, gpio_mode, has_speed, is_advanced_timer, is_basic_timer,
    is_i2c, is_serial, is_spi, is_timer, serial_af, serial_function, serial_handle, timer_af,
    timer_cc_irq, timer_irq,
};
use serde_json::{json, Map, Value};

mod callbacks;
mod clock_config;
mod dma;
mod main_c;
mod peripherals;
pub use clock_config::*;
pub use dma::*;
pub use main_c::*;

const DEFAULT_TIMER_CLOCK_HZ: f64 = 16_000_000.0;

fn get<'a>(value: &'a Value, path: &[&str]) -> Option<&'a Value> {
    path.iter().try_fold(value, |at, key| at.get(key))
}
fn truthy(value: Option<&Value>) -> bool {
    value.is_some_and(js_truthy)
}
fn text(value: Option<&Value>) -> &str {
    value.and_then(Value::as_str).unwrap_or("")
}
fn num(value: Option<&Value>) -> f64 {
    value.and_then(Value::as_f64).unwrap_or(f64::NAN)
}
/// `value ?? default`, as the text a template prints.
fn or(value: Option<&Value>, default: &str) -> String {
    match value {
        Some(v) if !v.is_null() => js_display(Some(v)),
        _ => default.to_string(),
    }
}
fn entries(value: Option<&Value>) -> Vec<(&String, &Value)> {
    value
        .and_then(Value::as_object)
        .map(|map| map.iter().collect())
        .unwrap_or_default()
}
/// `ID_CH<1-4>` (`n`: `ID_CH<1-3>N`) → the channel digit.
fn channel_of(function: &str, id: &str, n: bool) -> Option<char> {
    let rest = function.strip_prefix(id)?.strip_prefix("_CH")?;
    let mut chars = rest.chars();
    let digit = chars.next()?;
    let ok = if n {
        ('1'..='3').contains(&digit) && chars.next() == Some('N') && chars.next().is_none()
    } else {
        ('1'..='4').contains(&digit) && chars.next().is_none()
    };
    ok.then_some(digit)
}

/// One of this module's functions by name, with its arguments in order (`src/rust-core.js` `rustFn`).
pub fn call(name: &str, args: &[Value]) -> Option<Result<Value, String>> {
    let null = Value::Null;
    let v = |i: usize| args.get(i).unwrap_or(&null);
    let f = |i: usize| args.get(i).and_then(Value::as_f64).unwrap_or(f64::NAN);
    Some(match name {
        "stdio_uart" => Ok(json!(stdio_uart(v(0)))),
        "clock_plan" => clock_plan(f(0)),
        "clock_plan_f1" => clock_plan_f1(f(0)),
        // [config, minimal, legacyGpio] → text
        "generate_main" => generate_main(
            v(0),
            crate::jsval::js_truthy(v(1)),
            crate::jsval::js_truthy(v(2)),
        )
        .map(|text| json!(text)),
        "adc_sampling_macro" => Ok(json!(adc_sampling_macro(args.first()))),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plans_and_names() {
        assert_eq!(
            clock_plan(84e6).unwrap(),
            json!({"source": "PLLCLK", "apb1": 2, "n": 336, "divider": 4, "latency": 2})
        );
        assert_eq!(
            clock_plan(16e6).unwrap(),
            json!({"source": "HSI", "apb1": 1, "latency": 0})
        );
        assert!(clock_plan(91e6).is_err());
        assert_eq!(
            clock_plan_f1(64e6).unwrap(),
            json!({"source": "PLLCLK", "apb1": 2, "mul": 16, "latency": 2})
        );
        assert_eq!(
            adc_sampling_macro(Some(&json!(480))),
            "ADC_SAMPLETIME_480CYCLES"
        );
        assert_eq!(
            adc_sampling_macro(Some(&json!(1.5))),
            "ADC_SAMPLETIME_1CYCLE_5"
        );
        assert_eq!(
            adc_sampling_macro(Some(&json!(239.5))),
            "ADC_SAMPLETIME_239CYCLES_5"
        );
        assert_eq!(dma_owner("USART2_RX").as_deref(), Some("USART2"));
        assert_eq!(dma_owner("TIM2_CH1").as_deref(), Some("TIM2"));
        assert_eq!(dma_owner("DAC1").as_deref(), Some("DAC"));
        assert_eq!(dma_owner("MEMTOMEM"), None);
        assert_eq!(dma_link("TIM3_CH4"), "hdma[TIM_DMA_ID_CC4]");
        assert_eq!(channel_of("TIM1_CH2N", "TIM1", true), Some('2'));
        assert_eq!(channel_of("TIM1_CH4N", "TIM1", true), None);
        assert_eq!(channel_of("TIM10_CH1", "TIM1", false), None);
    }

    #[test]
    fn a_blank_project_and_a_blinking_pin() {
        let blank = json!({"family": "STM32F446RE", "pins": {}, "peripherals": {}, "nvic": {}, "timerClockHz": 16000000});
        let text = generate_main(&blank, false, false).unwrap();
        assert!(text.starts_with(
            "#include \"main.h\"\n#include <stdio.h>\n/* USER CODE BEGIN Includes */"
        ));
        assert!(text.contains(" * Clock: HSI direct (PLL off), APB1 timer clock = 16000000 Hz.\n"));
        assert!(text.contains("static void MX_GPIO_Init(void) {\n}\n"));
        assert!(text.contains("    HAL_Delay(500);\n"));
        assert!(
            text.ends_with("void Error_Handler(void) {\n  __disable_irq();\n  while (1) { }\n}\n")
        );
        let minimal = generate_main(&blank, true, false).unwrap();
        assert!(
            !minimal.contains("MX_GPIO_Init")
                && !minimal.contains("stdio.h")
                && !minimal.contains("HAL_Delay")
        );
        let led = json!({"family": "STM32F103RB", "pins": {"PA5": {"function": "GPIO_Output", "pull": "NOPULL", "initial": 1}, "PC13": {"function": "GPIO_EXTI", "pull": "PULLUP", "edge": "FALLING"}}, "peripherals": {"USART2": {"enabled": true, "baud": 115200}}, "nvic": {"EXTI15_10_IRQn": {"enabled": true, "priority": 2}}, "timerClockHz": 64000000});
        let text = generate_main(&led, false, false).unwrap();
        for line in [
            "  __HAL_RCC_AFIO_CLK_ENABLE();",
            "  HAL_GPIO_WritePin(GPIOA, GPIO_PIN_5, GPIO_PIN_SET);",
            "  GPIO_InitStruct.Mode = GPIO_MODE_IT_FALLING;",
            "  GPIO_InitStruct.Speed = GPIO_SPEED_FREQ_LOW;",
            "  HAL_NVIC_SetPriority(EXTI15_10_IRQn, 2, 0);",
            "  osc.PLL.PLLMUL = RCC_PLL_MUL16;",
            "  huart2.Init.BaudRate = 115200;",
            "  HAL_UART_Init(&huart2);",
            "void EXTI15_10_IRQHandler(void) {",
            "  HAL_GPIO_EXTI_IRQHandler(GPIO_PIN_13);",
            "int _write(int file, char *ptr, int len) {",
        ] {
            assert!(text.contains(line), "{line}\n{text}");
        }
        assert!(generate_main(&json!({"family": "STM32X"}), false, false).is_err());
    }

    /// Feature 65: bxCAN as a Pinout peripheral.
    #[test]
    fn can_instances() {
        let pin = |function: &str| json!({"function": function, "pull": "NOPULL", "edge": "FALLING", "label": "", "initial": 0});
        // The F446: CAN1 on PB8/PB9 in loopback with its RX0 line, CAN2 on PB12/PB13.
        let config = json!({"family": "STM32F446RE", "timerClockHz": 16000000,
            "pins": {"PB8": pin("CAN1_RX"), "PB9": pin("CAN1_TX"), "PB12": pin("CAN2_RX"), "PB13": pin("CAN2_TX")},
            "peripherals": {"CAN1": {"enabled": true, "mode": "LOOPBACK", "prescaler": 2, "bs1": 13, "bs2": 2, "sjw": 1}, "CAN2": {"enabled": true, "prescaler": 2, "bs1": 13, "bs2": 2}},
            "nvic": {"CAN1_RX0_IRQn": {"enabled": true, "priority": 1}}});
        let text = generate_main(
            &crate::mcuconfig::validate_mcu(&config).unwrap(),
            false,
            false,
        )
        .unwrap();
        for wanted in [
            "CAN_HandleTypeDef hcan1;\nCAN_HandleTypeDef hcan2;",
            "static void MX_CAN1_Init(void);\nstatic void MX_CAN2_Init(void);",
            "  GPIO_InitStruct.Pin = GPIO_PIN_8;\n  GPIO_InitStruct.Mode = GPIO_MODE_AF_PP;\n  GPIO_InitStruct.Pull = GPIO_NOPULL;\n  GPIO_InitStruct.Speed = GPIO_SPEED_FREQ_VERY_HIGH;\n  GPIO_InitStruct.Alternate = GPIO_AF9_CAN1;",
            "  GPIO_InitStruct.Alternate = GPIO_AF9_CAN2;",
            "  HAL_NVIC_SetPriority(CAN1_RX0_IRQn, 1, 0);\n  HAL_NVIC_EnableIRQ(CAN1_RX0_IRQn);",
            "static void MX_CAN1_Init(void) {\n  __HAL_RCC_CAN1_CLK_ENABLE();\n  hcan1.Instance = CAN1;\n  hcan1.Init.Prescaler = 2;\n  hcan1.Init.Mode = CAN_MODE_LOOPBACK;\n  hcan1.Init.SyncJumpWidth = CAN_SJW_1TQ;\n  hcan1.Init.TimeSeg1 = CAN_BS1_13TQ;\n  hcan1.Init.TimeSeg2 = CAN_BS2_2TQ;",
            "  if (HAL_CAN_Init(&hcan1) != HAL_OK) Error_Handler();\n}",
            "static void MX_CAN2_Init(void) {\n  __HAL_RCC_CAN1_CLK_ENABLE();\n  __HAL_RCC_CAN2_CLK_ENABLE();\n  hcan2.Instance = CAN2;\n  hcan2.Init.Prescaler = 2;\n  hcan2.Init.Mode = CAN_MODE_NORMAL;",
            "void CAN1_RX0_IRQHandler(void) {\n  /* USER CODE BEGIN CAN1_RX0_IRQn 0 */\n  /* USER CODE END CAN1_RX0_IRQn 0 */\n  HAL_CAN_IRQHandler(&hcan1);",
            "void HAL_CAN_RxFifo0MsgPendingCallback(CAN_HandleTypeDef *hcan) {",
        ] {
            assert!(text.contains(wanted), "missing {wanted:?} in\n{text}");
        }
        // The F103: the same names, RX an input, PB8/PB9 through the remap.
        let config = json!({"family": "STM32F103RB", "timerClockHz": 8000000,
            "pins": {"PB8": pin("CAN1_RX"), "PB9": pin("CAN1_TX")},
            "peripherals": {"CAN1": {"enabled": true, "prescaler": 1, "bs1": 13, "bs2": 2}},
            "nvic": {"USB_LP_CAN1_RX0_IRQn": {"enabled": true, "priority": 0}}});
        let text = generate_main(
            &crate::mcuconfig::validate_mcu(&config).unwrap(),
            false,
            false,
        )
        .unwrap();
        for wanted in [
            "CAN_HandleTypeDef hcan1;",
            "  __HAL_RCC_AFIO_CLK_ENABLE();\n  __HAL_AFIO_REMAP_CAN1_2();",
            "  GPIO_InitStruct.Pin = GPIO_PIN_8;\n  GPIO_InitStruct.Mode = GPIO_MODE_INPUT;",
            "  GPIO_InitStruct.Pin = GPIO_PIN_9;\n  GPIO_InitStruct.Mode = GPIO_MODE_AF_PP;",
            "static void MX_CAN1_Init(void) {\n  __HAL_RCC_CAN1_CLK_ENABLE();\n  hcan1.Instance = CAN1;\n  hcan1.Init.Prescaler = 1;",
            "void USB_LP_CAN1_RX0_IRQHandler(void) {",
            "  HAL_CAN_IRQHandler(&hcan1);",
        ] {
            assert!(text.contains(wanted), "missing {wanted:?} in\n{text}");
        }
        assert!(
            !text.contains("Alternate"),
            "the F1 has no alternate function numbers"
        );
        // A CAN instance without its pins, and the pins without the instance.
        let config = json!({"family": "STM32F446RE", "timerClockHz": 16000000, "pins": {"PB8": pin("CAN1_RX"), "PB5": pin("CAN2_RX")}, "peripherals": {"CAN1": {"enabled": true}}, "nvic": {}});
        assert_eq!(
            crate::mcuconfig::config_problems(&crate::mcuconfig::validate_mcu(&config).unwrap())
                .unwrap(),
            [
                "PB5: CAN2 주변장치를 활성화하세요.",
                "CAN1: TX 핀을 활성화하세요."
            ]
        );
    }
}
