//! The calls of the JavaScript side.

use super::*;

/// One of this module's functions by name, with its arguments in order. `None` for a name it does not have.
pub fn call(name: &str, args: &[Value]) -> Option<Result<Value, String>> {
    let s = |i: usize| args.get(i).and_then(Value::as_str).unwrap_or("");
    let f = |i: usize| args.get(i).and_then(Value::as_f64).unwrap_or(f64::NAN);
    let null = Value::Null;
    let v = |i: usize| args.get(i).unwrap_or(&null);
    let opt = |value: Option<f64>| value.map_or(Value::Null, |x| json!(x));
    Some(Ok(match name {
        "family_tables" => family_tables(),
        "family_clock_valid" => json!(clock_valid(s(0), f(1))),
        "family_timer_max" => json!(family_timer_max(s(0), s(1))),
        "remap_for" => return Some(remap_for(s(0), s(1), v(2)).map(|index| json!(index))),
        "nvic_tables" => nvic_tables(),
        "priority_limits" => {
            let (preempt, sub) = priority_limits(f(0));
            json!({"preempt": preempt, "sub": sub})
        }
        "irq_label" => json!(irq_label(s(0))),
        "peripheral_irqs" => return Some(peripheral_irqs(s(0), s(1)).map(|list| json!(list))),
        "irq_available" => return Some(irq_available(v(0), s(1)).map(|yes| json!(yes))),
        "dma_forced" => json!(dma_forced(v(0), s(1))),
        "nvic_problems" => json!(nvic_problems(v(0))),
        "adc_tables" => adc_tables(),
        "adc_trigger_timer" => json!(adc_trigger_timer(s(0))),
        "adc_pin_channels" => {
            Value::Array(adc_pin_channels(v(0)).into_iter().map(number).collect())
        }
        "adc_ranks" => Value::Array(adc_ranks(v(0))),
        // → {"add": {…}, "error": text | null}: what to put into the settings, and the bad field if there is one
        "validate_adc_group" => {
            let mut add = Map::new();
            let error = adc_group_into(v(0), args.get(1), s(2), &mut add).err();
            json!({"add": add, "error": error})
        }
        "adc_group_problems" => json!(adc_group_problems(v(0))),
        "adc_group_from_ioc" => return Some(adc_group_from_ioc(v(0), s(1), args.get(2))),
        "dac_tables" => dac_tables(),
        "dac_amplitude_name" => json!(dac_amplitude_name(s(0), args.get(1))),
        "dac_channel_of" => json!(dac_channel_of(s(0))),
        "validate_dac" => {
            return Some(validate_dac(v(0)).map(|channels| channels.unwrap_or(Value::Null)))
        }
        "dac_problems" => json!(dac_problems(v(0))),
        "dac_init_lines" => json!(dac_init_lines(v(0))),
        "dac_from_ioc" => dac_from_ioc(v(0)).unwrap_or(Value::Null),
        "wdg_tables" => {
            json!({"iwdg": IWDG_PRESCALERS.map(number), "wwdg": WWDG_PRESCALERS.map(number)})
        }
        "lsi_hz" => number(lsi_hz(s(0))),
        "pclk1_hz" => opt(pclk1_hz(v(0))),
        "validate_iwdg" => return Some(validate_iwdg(v(0))),
        "validate_wwdg" => return Some(validate_wwdg(v(0))),
        "iwdg_timeout_ms" => json!(iwdg_timeout_ms(v(0), s(1))),
        "wwdg_timing" => wwdg_timing(v(0), v(1)),
        "iwdg_init_lines" => json!(iwdg_init_lines(v(0))),
        "wwdg_init_lines" => json!(wwdg_init_lines(v(0))),
        "iwdg_from_ioc" => iwdg_from_ioc(v(0)),
        "wwdg_from_ioc" => wwdg_from_ioc(v(0)),
        "rtc_tables" => rtc_tables(),
        "rtc_defaults" => rtc_defaults(),
        "rtc_prescalers" => rtc_prescalers(s(0), s(1)),
        "rtc_clock_hz" => number(rtc_clock_hz(s(0), s(1))),
        "validate_rtc" => return Some(validate_rtc(v(0), s(1))),
        "rtc_wakeup_seconds" => opt(rtc_wakeup_seconds(v(0), s(1))),
        "rtc_init_lines" => json!(rtc_init_lines(v(0))),
        "rtc_from_ioc" => rtc_from_ioc(v(0), s(1)),
        _ => return None,
    }))
}
