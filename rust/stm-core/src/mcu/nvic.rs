//! NVIC settings: which interrupts there are, their groups and priorities.

use super::*;

pub const NVIC_GROUP_DEFAULT: i64 = 4;
pub const TICK_PRIORITY_DEFAULT: i64 = 15;
pub fn nvic_tables() -> Value {
    json!({
        "group": NVIC_GROUP_DEFAULT,
        "tick": TICK_PRIORITY_DEFAULT,
        // Cortex-M3/M4 system exceptions in CubeMX order; only the time base is edited here (TICK_INT_PRIORITY).
        "system": [
            ["NonMaskableInt_IRQn", "Non maskable interrupt"], ["HardFault_IRQn", "Hard fault interrupt"],
            ["MemoryManagement_IRQn", "Memory management fault"], ["BusFault_IRQn", "Pre-fetch fault, memory access fault"],
            ["UsageFault_IRQn", "Undefined instruction or illegal state"], ["SVCall_IRQn", "System service call via SWI instruction"],
            ["DebugMonitor_IRQn", "Debug monitor"], ["PendSV_IRQn", "Pendable request for system service"],
            ["SysTick_IRQn", "Time base: System tick timer"],
        ],
    })
}
/// NVIC_PRIORITYGROUP_n: n preemption bits and 4-n sub priority bits (STM32: 4 priority bits).
pub fn priority_limits(group: f64) -> (i64, i64) {
    // JavaScript's `1 << n`: the shift count is the low five bits of the 32-bit value.
    let shift = |n: f64| {
        let count = if n.is_finite() {
            (n.trunc() as i64 as i32 as u32) & 31
        } else {
            0
        };
        (1i32.wrapping_shl(count) as i64) - 1
    };
    (shift(group), shift(4.0 - group))
}
/// Splits `PREFIX<digit>REST` when `text` starts with the prefix and one digit.
pub(super) fn after_digit<'a>(text: &'a str, prefix: &str) -> Option<(char, &'a str)> {
    let rest = text.strip_prefix(prefix)?;
    let digit = rest.chars().next().filter(char::is_ascii_digit)?;
    Some((digit, &rest[1..]))
}
/// `DMA<d>_(Stream|Channel)<d>_IRQn` → (unit digit, "Stream" | "Channel", index digit).
fn dma_irq(irq: &str) -> Option<(char, &'static str, char)> {
    let (unit, rest) = after_digit(irq, "DMA")?;
    let rest = rest.strip_prefix('_')?;
    for kind in ["Stream", "Channel"] {
        if let Some((index, tail)) = after_digit(rest, kind) {
            if tail == "_IRQn" {
                return Some((unit, kind, index));
            }
        }
    }
    None
}
/// Whether `irq` is the line of a DMA stream or channel.
pub fn is_dma_irq(irq: &str) -> bool {
    dma_irq(irq).is_some()
}
pub fn irq_label(irq: &str) -> String {
    if let Some((line, "_IRQn")) = after_digit(irq, "EXTI") {
        return format!("EXTI line{line} interrupt");
    }
    match irq {
        "EXTI9_5_IRQn" => return "EXTI line[9:5] interrupts".into(),
        "EXTI15_10_IRQn" => return "EXTI line[15:10] interrupts".into(),
        _ => {}
    }
    if let Some((unit, rest)) = after_digit(irq, "I2C") {
        if rest == "_EV_IRQn" {
            return format!("I2C{unit} event interrupt");
        }
        if rest == "_ER_IRQn" {
            return format!("I2C{unit} error interrupt");
        }
    }
    match irq {
        "RTC_Alarm_IRQn" => return "RTC alarms A and B interrupt through EXTI line 17".into(),
        "RTC_WKUP_IRQn" => return "RTC wake-up interrupt through the EXTI line 22".into(),
        "RTC_IRQn" => return "RTC global interrupt".into(),
        "TIM6_DAC_IRQn" => {
            return "TIM6 global interrupt, DAC1 and DAC2 underrun error interrupts".into()
        }
        "ADC_IRQn" => return "ADC1, ADC2 and ADC3 global interrupts".into(),
        "ADC1_2_IRQn" => return "ADC1 and ADC2 global interrupts".into(),
        "USB_HP_CAN1_TX_IRQn" => return "USB high priority or CAN TX interrupts".into(),
        "USB_LP_CAN1_RX0_IRQn" => return "USB low priority or CAN RX0 interrupts".into(),
        _ => {}
    }
    // CAN1_RX0_IRQn → "CAN1 RX0 interrupts" (CubeMX's names).
    if let Some((unit, rest)) = after_digit(irq, "CAN") {
        let what = match rest {
            "_TX_IRQn" => "TX interrupts",
            "_RX0_IRQn" => "RX0 interrupts",
            "_RX1_IRQn" => "RX1 interrupt",
            "_SCE_IRQn" => "SCE interrupt",
            _ => "",
        };
        if !what.is_empty() {
            return format!("CAN{unit} {what}");
        }
    }
    if let Some((unit, kind, index)) = dma_irq(irq) {
        return format!("DMA{unit} {}{index} global interrupt", kind.to_lowercase());
    }
    format!(
        "{} global interrupt",
        irq.strip_suffix("_IRQn").unwrap_or(irq)
    )
}
/// The interrupts a Pinout peripheral owns (its NVIC Settings tab).
pub fn peripheral_irqs(family: &str, id: &str) -> Result<Vec<String>, String> {
    Ok(irq_names(family)?
        .into_iter()
        .filter(|irq| {
            *irq == format!("{id}_IRQn")
                || (id == "DAC" && irq == "TIM6_DAC_IRQn")
                || (is_can(id) && can_irqs(family, id).contains(irq))
                || (irq.starts_with(&format!("{id}_")) && !irq.starts_with("DMA"))
                || (id == "ADC1" && (irq == "ADC_IRQn" || irq == "ADC1_2_IRQn"))
        })
        .collect())
}
fn exti_lines(irq: &str) -> Option<Vec<f64>> {
    match irq {
        "EXTI9_5_IRQn" => Some(vec![5.0, 6.0, 7.0, 8.0, 9.0]),
        "EXTI15_10_IRQn" => Some(vec![10.0, 11.0, 12.0, 13.0, 14.0, 15.0]),
        _ => match after_digit(irq, "EXTI") {
            Some((line, "_IRQn")) => Some(vec![line.to_digit(10).unwrap() as f64]),
            _ => None,
        },
    }
}
fn dma_uses(config: &Value, irq: &str) -> bool {
    config
        .get("dma")
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
        .any(|(_, d)| format!("{}_IRQn", js_display(d.get("stream"))) == irq)
}
/// CubeMX "available interrupts": enabled ones, and those of configured EXTI pins, enabled peripherals and used DMA
/// streams.
pub fn irq_available(config: &Value, irq: &str) -> Result<bool, String> {
    if object(config.get("nvic"), irq)
        .and_then(|line| line.get("enabled"))
        .is_some_and(js_truthy)
    {
        return Ok(true);
    }
    if let Some(lines) = exti_lines(irq) {
        return Ok(pins_of(config).any(|(pin, p)| {
            function_of(p) == "GPIO_EXTI"
                && lines.contains(&js_to_number(pin.get(2..).unwrap_or("")))
        }));
    }
    if dma_irq(irq).is_some() {
        return Ok(dma_uses(config, irq));
    }
    let family = text(config, "family");
    for (id, p) in config
        .get("peripherals")
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
    {
        if p.get("enabled").is_some_and(js_truthy)
            && peripheral_irqs(&family, id)?.iter().any(|own| own == irq)
        {
            return Ok(true);
        }
    }
    Ok(false)
}
/// DMA stream interrupts are always enabled for the streams in use (CubeMX "Force DMA channels Interrupts").
pub fn dma_forced(config: &Value, irq: &str) -> bool {
    dma_irq(irq).is_some() && dma_uses(config, irq)
}
pub(super) fn setting(config: &Value, key: &str, default: i64) -> f64 {
    present(config.get(key))
        .map(|v| v.as_f64().unwrap_or(f64::NAN))
        .unwrap_or(default as f64)
}
pub fn nvic_problems(config: &Value) -> Vec<String> {
    let group = setting(config, "nvicGroup", NVIC_GROUP_DEFAULT);
    let (preempt, sub) = priority_limits(group);
    let group_text = js_display(Some(or(
        config.get("nvicGroup"),
        &json!(NVIC_GROUP_DEFAULT),
    )));
    let mut errors = Vec::new();
    let over = |value: Option<&Value>, limit: i64| {
        present(value)
            .and_then(Value::as_f64)
            .is_some_and(|v| v > limit as f64)
    };
    for (irq, line) in config
        .get("nvic")
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
    {
        if !(line.get("enabled").is_some_and(js_truthy) || dma_forced(config, irq)) {
            continue;
        }
        if over(line.get("priority"), preempt) {
            errors.push(format!(
                "{irq}: NVIC_PRIORITYGROUP_{group_text}에서 선점 우선순위(Preemption)는 0~{preempt}입니다."
            ));
        }
        if over(line.get("sub"), sub) {
            errors.push(format!(
                "{irq}: NVIC_PRIORITYGROUP_{group_text}에서 서브 우선순위(Sub)는 0~{sub}입니다."
            ));
        }
    }
    if setting(config, "tickPriority", TICK_PRIORITY_DEFAULT) > preempt as f64 {
        errors.push(format!(
            "SysTick_IRQn(Time base): NVIC_PRIORITYGROUP_{group_text}에서 선점 우선순위는 0~{preempt}입니다."
        ));
    }
    errors
}
