//! The MCU families (STM32F446RE, STM32F103RB) and the Pinout settings that depend on them: the family profiles,
//! NVIC, the ADC regular group, DAC, watchdogs and RTC. Moved here from `src/mcu-family.js`, `nvic-config.js`,
//! `adc-config.js`, `dac-config.js`, `wdg-config.js` and `rtc-config.js` (feature 62); those files now only call
//! these functions.
//!
//! Settings are the JSON a project stores (`mcu.peripherals.RTC` …). A key a project leaves out is JavaScript's
//! `undefined`; a key that is there with `null` is not.

use crate::canconfig::{can_irqs, is_can};
use crate::clock;
use crate::jsval::{js_display, js_number, js_to_number, js_truthy, number, to_num};
use crate::periph::{
    self, bus_irqs, f1_bus_routes, f4_bus_routes, serial_routes, timer_cc_irq, timer_irq,
    timer_routes,
};
use serde_json::{json, Map, Value};

mod adc;
mod calls;
mod dac;
mod families;
mod nvic;
mod reading;
mod rtc;
mod watchdogs;
pub use adc::*;
pub use calls::*;
pub use dac::*;
pub use families::*;
pub use nvic::*;
pub use reading::*;
pub use rtc::*;
pub use watchdogs::*;

pub const F4: &str = "STM32F446RE";
pub const F1: &str = "STM32F103RB";
pub const DEFAULT_FAMILY: &str = F4;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn profiles() {
        let f4 = profile(F4).unwrap();
        assert_eq!(f4["dmaUnits"].as_array().unwrap().len(), 16);
        assert_eq!(f4["extra"]["ADC1"]["IN15"], json!(["PC5"]));
        assert_eq!(keys(&f4["extra"]).last().unwrap(), "SPI3");
        let f1 = profile(F1).unwrap();
        assert_eq!(
            f1["serial"]["USART1"],
            json!({"TX": ["PA9", "PB6"], "RX": ["PA10", "PB7"]})
        );
        assert_eq!(f1["timers"]["TIM2"]["CH1"], json!(["PA0", "PA15"]));
        assert_eq!(f1["irqNumbers"]["DMA1_Channel7_IRQn"], json!(17));
        assert_eq!(f1["dmaRequests"]["MEMTOMEM"].as_array().unwrap().len(), 7);
        assert!(profile("STM32").is_err());
        let names = irq_names(F1).unwrap();
        assert!(
            names.contains(&"TIM1_UP_IRQn".to_string())
                && names.contains(&"TIM1_CC_IRQn".to_string())
        );
        assert_eq!(names.iter().filter(|n| *n == "TIM2_IRQn").count(), 1);
        assert!(
            clock_valid(F4, 84e6)
                && clock_valid(F4, 16e6)
                && !clock_valid(F4, 91e6)
                && !clock_valid(F4, 84_000_001.0)
        );
        assert!(clock_valid(F1, 64e6) && !clock_valid(F1, 66e6));
        assert_eq!(
            remap_for(F1, "USART1", &json!({"TX": "PB6", "RX": "PB7"})).unwrap(),
            Some(1)
        );
        assert_eq!(
            remap_for(F1, "USART1", &json!({"TX": "PB6", "RX": "PA10"})).unwrap(),
            None
        );
        assert_eq!(remap_for(F4, "USART1", &json!({})).unwrap(), None);
    }

    #[test]
    fn nvic() {
        assert_eq!(priority_limits(4.0), (15, 0));
        assert_eq!(priority_limits(2.0), (3, 3));
        assert_eq!(irq_label("EXTI9_5_IRQn"), "EXTI line[9:5] interrupts");
        assert_eq!(
            irq_label("DMA2_Stream3_IRQn"),
            "DMA2 stream3 global interrupt"
        );
        assert_eq!(irq_label("I2C2_ER_IRQn"), "I2C2 error interrupt");
        assert_eq!(irq_label("USART2_IRQn"), "USART2 global interrupt");
        assert_eq!(peripheral_irqs(F4, "ADC1").unwrap(), ["ADC_IRQn"]);
        assert_eq!(peripheral_irqs(F4, "DAC").unwrap(), ["TIM6_DAC_IRQn"]);
        let config = json!({"family": F4, "pins": {"PC13": {"function": "GPIO_EXTI"}}, "peripherals": {"USART2": {"enabled": true}}, "nvic": {"USART2_IRQn": {"enabled": true, "priority": 5}}, "dma": {"a": {"stream": "DMA1_Stream5"}}, "nvicGroup": 2});
        assert!(irq_available(&config, "EXTI15_10_IRQn").unwrap());
        assert!(!irq_available(&config, "EXTI0_IRQn").unwrap());
        assert!(
            dma_forced(&config, "DMA1_Stream5_IRQn") && !dma_forced(&config, "DMA1_Stream6_IRQn")
        );
        assert_eq!(
            nvic_problems(&config),
            [
                "USART2_IRQn: NVIC_PRIORITYGROUP_2에서 선점 우선순위(Preemption)는 0~3입니다.",
                "SysTick_IRQn(Time base): NVIC_PRIORITYGROUP_2에서 선점 우선순위는 0~3입니다."
            ]
        );
    }

    #[test]
    fn analog_and_watchdogs() {
        let config = json!({"pins": {"PA1": {"function": "ADC1_IN1"}, "PA0": {"function": "ADC1_IN0"}}, "peripherals": {"ADC1": {"enabled": true, "conversions": 3, "ranks": [null, 5]}}});
        assert_eq!(adc_ranks(&config), [json!(0), json!(5), json!(1)]);
        assert_eq!(
            adc_group_problems(&config),
            ["ADC1 Rank 2: IN5 핀을 ADC1_IN5로 활성화하세요."]
        );
        assert_eq!(
            validate_adc_group(
                &json!({"conversions": 2, "ranks": [3, 4, 5], "trigger": "T3_TRGO"}),
                None,
                F1
            )
            .unwrap(),
            json!({"conversions": 2, "ranks": [3, 4], "trigger": "T3_TRGO"})
        );
        assert!(validate_adc_group(&json!({"trigger": "T2_TRGO"}), None, F1).is_err());
        assert_eq!(
            dac_amplitude_name("TRIANGLE", Some(&json!(11))),
            "DAC_TRIANGLEAMPLITUDE_4095"
        );
        assert_eq!(
            dac_amplitude_name("NOISE", Some(&json!(0))),
            "DAC_LFSRUNMASK_BIT0"
        );
        assert_eq!(
            dac_amplitude_name("NOISE", Some(&json!(3))),
            "DAC_LFSRUNMASK_BITS3_0"
        );
        assert_eq!(
            validate_dac(&json!({"channels": {"OUT1": {"trigger": "T6_TRGO", "wave": "TRIANGLE", "amplitude": 5, "buffer": true}}})).unwrap(),
            Some(json!({"OUT1": {"trigger": "T6_TRGO", "wave": "TRIANGLE", "amplitude": 5}}))
        );
        assert_eq!(
            dac_from_ioc(
                &json!({"DAC.DAC_Trigger": "DAC_TRIGGER_T6_TRGO", "DAC.DAC_TriangleAmplitude": "DAC_TRIANGLEAMPLITUDE_63", "DAC.DAC_OutputBuffer2": "DAC_OUTPUTBUFFER_DISABLE"})
            ),
            Some(
                json!({"OUT1": {"trigger": "T6_TRGO", "wave": "TRIANGLE", "amplitude": 5}, "OUT2": {"buffer": false}})
            )
        );
        assert_eq!(
            validate_iwdg(&json!({})).unwrap(),
            json!({"prescaler": 4, "reload": 4095})
        );
        assert_eq!(
            validate_wwdg(&json!({"window": 63})).unwrap_err(),
            "WWDG Window value: 64~127 범위의 정수를 입력하세요."
        );
        assert_eq!(
            iwdg_timeout_ms(&json!({"reload": 4095, "prescaler": 4}), F4),
            512.0
        );
        assert_eq!(
            pclk1_hz(&json!({"family": F4, "timerClockHz": 84e6})),
            Some(42e6)
        );
    }

    #[test]
    fn rtc() {
        let q = validate_rtc(
            &json!({"enabled": true, "hourFormat": 12, "time": {"hours": 12, "minutes": 5, "pm": true}}),
            F4,
        )
        .unwrap();
        assert_eq!(
            q["time"],
            json!({"hours": 12, "minutes": 5, "seconds": 0, "pm": true})
        );
        assert_eq!(
            validate_rtc(&json!({"date": {"month": 2, "date": 29, "year": 23}}), F4).unwrap_err(),
            "RTC Date: 2023년 2월에는 29일이 없습니다."
        );
        assert_eq!(bcd(Some(&json!(59))), "0x59");
        assert_eq!(bcd(Some(&json!(7))), "0x7");
        let lines = rtc_init_lines(
            &json!({"family": F1, "peripherals": {"RTC": rtc_defaults()}, "nvic": {}}),
        );
        assert!(lines.contains(&"  DateToUpdate.Month = RTC_MONTH_JANUARY;".to_string()));
        assert_eq!(
            rtc_wakeup_seconds(
                &json!({"clockSource": "LSE", "wakeUp": {"clock": "RTCCLK_DIV16", "counter": 2047}}),
                F4
            ),
            Some(1.0)
        );
        let from = rtc_from_ioc(
            &json!({"RTC.WeekDay": "RTC_WEEKDAY_FRIDAY", "RTC.Hours": "7"}),
            F4,
        );
        assert_eq!(from["date"]["weekDay"], json!(5));
        assert_eq!(from["time"]["hours"], json!({NUMBER: ["7", 0]}));
    }
}
