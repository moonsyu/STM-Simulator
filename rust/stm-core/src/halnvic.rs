//! The Cortex-M NVIC as the HAL interpreter sees it (`src/hal-nvic.js` before the move; feature 62 stage 6): four
//! priority bits, PRIGROUP splitting them into preemption (group) and sub priority, PRIMASK / BASEPRI masking, the
//! handlers that are active, and SysTick (which cannot run while it is masked: HAL_GetTick() stands still and one
//! pending tick survives).
//!
//! An interrupt line is a number here: its place in the list of names the JavaScript side made the model with (the
//! model is asked at every statement of a program, so the calls take and answer numbers).

use serde_json::{json, Value};
use std::cell::RefCell;
use std::collections::HashMap;

pub const SYSTICK: &str = "SysTick_IRQn";
/// The interrupt numbers of the STM32F446 (the family's own table is given when a model is made).
pub fn irq_numbers() -> Vec<(String, u32)> {
    let mut out: Vec<(String, u32)> = [
        ("WWDG_IRQn", 0),
        ("PVD_IRQn", 1),
        ("TAMP_STAMP_IRQn", 2),
        ("RTC_WKUP_IRQn", 3),
        ("FLASH_IRQn", 4),
        ("RCC_IRQn", 5),
        ("EXTI0_IRQn", 6),
        ("EXTI1_IRQn", 7),
        ("EXTI2_IRQn", 8),
        ("EXTI3_IRQn", 9),
        ("EXTI4_IRQn", 10),
    ]
    .iter()
    .map(|(n, v)| (n.to_string(), *v))
    .collect();
    out.extend((0..7).map(|i| (format!("DMA1_Stream{i}_IRQn"), 11 + i)));
    for (name, number) in [
        ("ADC_IRQn", 18),
        ("CAN1_TX_IRQn", 19),
        ("CAN1_RX0_IRQn", 20),
        ("CAN1_RX1_IRQn", 21),
        ("CAN1_SCE_IRQn", 22),
        ("EXTI9_5_IRQn", 23),
        ("TIM1_BRK_TIM9_IRQn", 24),
        ("TIM1_UP_TIM10_IRQn", 25),
        ("TIM1_TRG_COM_TIM11_IRQn", 26),
        ("TIM1_CC_IRQn", 27),
        ("TIM8_BRK_TIM12_IRQn", 43),
        ("TIM8_UP_TIM13_IRQn", 44),
        ("TIM8_TRG_COM_TIM14_IRQn", 45),
        ("TIM8_CC_IRQn", 46),
        ("I2C3_EV_IRQn", 72),
        ("I2C3_ER_IRQn", 73),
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
        ("DMA1_Stream7_IRQn", 47),
        ("SDIO_IRQn", 49),
        ("TIM5_IRQn", 50),
        ("SPI3_IRQn", 51),
        ("UART4_IRQn", 52),
        ("UART5_IRQn", 53),
        ("TIM6_DAC_IRQn", 54),
        ("RTC_Alarm_IRQn", 41),
        ("TIM7_IRQn", 55),
    ] {
        out.push((name.to_string(), number));
    }
    out.extend((0..5).map(|i| (format!("DMA2_Stream{i}_IRQn"), 56 + i)));
    for (name, number) in [
        ("CAN2_TX_IRQn", 63),
        ("CAN2_RX0_IRQn", 64),
        ("CAN2_RX1_IRQn", 65),
        ("CAN2_SCE_IRQn", 66),
        ("DMA2_Stream5_IRQn", 68),
        ("DMA2_Stream6_IRQn", 69),
        ("DMA2_Stream7_IRQn", 70),
        ("USART6_IRQn", 71),
        ("DCMI_IRQn", 78),
    ] {
        out.push((name.to_string(), number));
    }
    out
}
/// HAL NVIC_PRIORITYGROUP_x register values → number of preemption bits.
const PRIORITY_GROUPS: [(u32, u32); 5] = [(7, 0), (6, 1), (5, 2), (4, 3), (3, 4)];
/// The tables `hal-nvic.js` exports: `{numbers, systick, groups, constants}`.
pub fn tables() -> Value {
    let numbers = irq_numbers();
    let object = |pairs: Vec<(String, Value)>| Value::Object(pairs.into_iter().collect());
    let mut constants: Vec<(String, Value)> = vec![
        ("NVIC_PRIORITYGROUP_0".into(), json!(7)),
        ("NVIC_PRIORITYGROUP_1".into(), json!(6)),
        ("NVIC_PRIORITYGROUP_2".into(), json!(5)),
        ("NVIC_PRIORITYGROUP_3".into(), json!(4)),
        ("NVIC_PRIORITYGROUP_4".into(), json!(3)),
        ("TICK_INT_PRIORITY".into(), json!(15)),
        ("__NVIC_PRIO_BITS".into(), json!(4)),
        (SYSTICK.into(), json!(SYSTICK)),
    ];
    constants.extend(numbers.iter().map(|(n, _)| (n.clone(), json!(n))));
    json!({
        "numbers": object(numbers.iter().map(|(n, v)| (n.clone(), json!(v))).collect()),
        "systick": SYSTICK,
        "groups": object(PRIORITY_GROUPS.iter().map(|(k, v)| (k.to_string(), json!(v))).collect()),
        "constants": object(constants),
    })
}

struct Line {
    name: String,
    /// The number in the table the model was made with.
    number: Option<f64>,
    /// The number in the STM32F446 table (what IPSR is computed from).
    f4_number: Option<f64>,
    /// The priority of the project's settings.
    configured: f64,
}
pub struct Nvic {
    lines: Vec<Line>,
    systick: usize,
    preempt_bits: f64,
    encoded: HashMap<usize, f64>,
    active: Vec<usize>,
    basepri: f64,
    tick_encoded: f64,
    lost: f64,
    /// NaN: SysTick is not blocked.
    blocked_at: f64,
    frozen: f64,
}
fn int32(v: f64) -> i32 {
    crate::cparse::to_int32(v)
}
impl Nvic {
    fn line(&self, id: f64) -> Option<&Line> {
        if id < 0.0 {
            return None;
        }
        self.lines.get(id as usize)
    }
    /// The number of a line by its name (one that was not among the names gets a number of its own).
    pub fn line_id(&mut self, name: &str) -> f64 {
        let at = self.lines.iter().position(|l| l.name == name);
        at.unwrap_or_else(|| {
            self.lines.push(line_of(name, None, None));
            self.lines.len() - 1
        }) as f64
    }
    /// Whether the family has the line.
    pub fn is_irq(&self, name: &str) -> bool {
        self.lines
            .iter()
            .any(|l| l.name == name && l.number.is_some())
    }
    pub fn is_active(&self, id: f64) -> bool {
        self.active.iter().any(|a| *a as f64 == id)
    }
    /// The handler that runs.
    pub fn last_active(&self) -> Option<String> {
        self.active
            .last()
            .and_then(|id| self.lines.get(*id))
            .map(|l| l.name.clone())
    }
    pub fn bits(&self) -> f64 {
        self.preempt_bits
    }
    pub fn basepri(&self) -> f64 {
        self.basepri
    }
    pub fn set_basepri(&mut self, v: f64) {
        self.basepri = v;
    }
    pub fn tick_priority(&self) -> f64 {
        self.tick_encoded
    }
    pub fn set_encoded(&mut self, id: f64, value: f64) {
        if id as usize == self.systick {
            self.tick_encoded = value;
        } else {
            self.encoded.insert(id as usize, value);
        }
    }
    /// IPSR: the exception that runs (NaN: a line without a number).
    pub fn ipsr(&self) -> f64 {
        match self.active.last() {
            None => 0.0,
            Some(id) => self
                .lines
                .get(*id)
                .and_then(|l| l.f4_number)
                .map_or(f64::NAN, |v| v + 16.0),
        }
    }
    /// `((pre & mask) << sub bits) | (sub & mask)`.
    fn encode(&self, pre: f64, sub: f64) -> f64 {
        let pb = int32(self.preempt_bits) as u32 & 31;
        let sb = int32(4.0 - self.preempt_bits) as u32 & 31;
        let high = (int32(pre) & (1i32.wrapping_shl(pb).wrapping_sub(1))).wrapping_shl(sb);
        f64::from(high | (int32(sub) & (1i32.wrapping_shl(sb).wrapping_sub(1))))
    }
    pub fn group_of_value(&self, p: f64) -> f64 {
        f64::from(int32(p) >> (int32(4.0 - self.preempt_bits) as u32 & 31))
    }
    pub fn encoded_of(&self, id: f64) -> f64 {
        if id >= 0.0 && id as usize == self.systick {
            return self.tick_encoded;
        }
        if id >= 0.0 {
            if let Some(value) = self.encoded.get(&(id as usize)) {
                return *value;
            }
        }
        self.encode(self.line(id).map_or(0.0, |l| l.configured), 0.0)
    }
    pub fn group(&self, id: f64) -> f64 {
        self.group_of_value(self.encoded_of(id))
    }
    /// The current execution priority as a group value; infinite: thread mode without masking.
    pub fn exec(&self, interrupts_enabled: bool) -> f64 {
        let mut g = f64::INFINITY;
        for irq in &self.active {
            g = g.min(self.group(*irq as f64));
        }
        if self.basepri != 0.0 && !self.basepri.is_nan() {
            g = g.min(self.group_of_value(f64::from(int32(self.basepri) >> 4)));
        }
        if !interrupts_enabled {
            g = -1.0;
        }
        g
    }
    pub fn can_preempt(&self, id: f64, interrupts_enabled: bool) -> bool {
        self.group(id) < self.exec(interrupts_enabled)
    }
    pub fn order(&self, a: f64, b: f64) -> f64 {
        let by_priority = self.encoded_of(a) - self.encoded_of(b);
        if by_priority != 0.0 {
            return by_priority;
        }
        let number = |id: f64| self.line(id).and_then(|l| l.number).unwrap_or(99.0);
        number(a) - number(b)
    }
    pub fn update_tick(&mut self, interrupts_enabled: bool, micro_time: f64) {
        let blocked = !self.can_preempt(self.systick as f64, interrupts_enabled);
        let ms = (micro_time / 1000.0).floor();
        if blocked && self.blocked_at.is_nan() {
            self.blocked_at = ms;
            self.frozen = ms - self.lost;
        } else if !blocked && !self.blocked_at.is_nan() {
            let missed = ms - self.lost - self.frozen;
            if missed > 1.0 {
                self.lost += missed - 1.0;
            }
            self.blocked_at = f64::NAN;
        }
    }
    pub fn now(&mut self, interrupts_enabled: bool, micro_time: f64) -> f64 {
        self.update_tick(interrupts_enabled, micro_time);
        let ms = if self.blocked_at.is_nan() {
            (micro_time / 1000.0).floor() - self.lost
        } else {
            self.frozen
        };
        f64::from(int32(ms) as u32)
    }
}
thread_local! {
    static MODELS: RefCell<Vec<Option<Nvic>>> = const { RefCell::new(Vec::new()) };
}
pub fn with<T>(handle: u32, f: impl FnOnce(&mut Nvic) -> T) -> Option<T> {
    MODELS.with(|m| {
        m.borrow_mut()
            .get_mut(handle as usize)
            .and_then(Option::as_mut)
            .map(f)
    })
}
fn line_of(name: &str, numbers: Option<&Value>, priorities: Option<&Value>) -> Line {
    let f4 = irq_numbers()
        .into_iter()
        .find(|(n, _)| n == name)
        .map(|(_, v)| f64::from(v));
    Line {
        name: name.to_string(),
        number: numbers.and_then(|n| n.get(name)).and_then(Value::as_f64),
        f4_number: f4,
        configured: priorities
            .and_then(|p| p.get(name))
            .and_then(Value::as_f64)
            .unwrap_or(0.0),
    }
}
/// `[names, numbers, priorities]`: a model whose lines are the names in order (SysTick_IRQn among them); its handle.
pub fn create(args: &Value) -> Value {
    let names: Vec<&str> = args
        .get(0)
        .and_then(Value::as_array)
        .map(|list| list.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default();
    let lines: Vec<Line> = names
        .iter()
        .map(|name| line_of(name, args.get(1), args.get(2)))
        .collect();
    let model = Nvic {
        systick: names
            .iter()
            .position(|n| *n == SYSTICK)
            .unwrap_or(usize::MAX),
        lines,
        preempt_bits: 4.0,
        encoded: HashMap::new(),
        active: Vec::new(),
        basepri: 0.0,
        tick_encoded: 15.0,
        lost: 0.0,
        blocked_at: f64::NAN,
        frozen: 0.0,
    };
    json!(MODELS.with(|m| {
        let mut models = m.borrow_mut();
        if models.is_empty() {
            models.push(None);
        }
        match models.iter().skip(1).position(Option::is_none) {
            Some(i) => {
                models[i + 1] = Some(model);
                i + 1
            }
            None => {
                models.push(Some(model));
                models.len() - 1
            }
        }
    }))
}
pub fn free(args: &Value) -> Value {
    let handle = args.get(0).and_then(Value::as_u64).unwrap_or(0) as usize;
    MODELS.with(|m| {
        if let Some(slot) = m.borrow_mut().get_mut(handle) {
            *slot = None;
        }
    });
    Value::Null
}
/// `[handle, name]`: the number of a line that was not among the names (a name a program makes up).
pub fn name(args: &Value) -> Value {
    let handle = args.get(0).and_then(Value::as_u64).unwrap_or(0) as u32;
    let name = args.get(1).and_then(Value::as_str).unwrap_or("");
    json!(with(handle, |n| {
        match n.lines.iter().position(|l| l.name == name) {
            Some(i) => i,
            None => {
                n.lines.push(line_of(name, None, None));
                n.lines.len() - 1
            }
        }
    }))
}
/// NVIC_SetPriorityGrouping with a HAL value.
pub fn group_bits(handle: u32, value: f64) -> Result<(), String> {
    set_grouping(&json!([handle, value])).map(|_| ())
}
/// HAL_NVIC_SetPriority of a line by its name.
pub fn give_priority(handle: u32, irq: &str, pre: f64, sub: f64) -> Result<(), String> {
    let line = with(handle, |n| n.line_id(irq)).unwrap_or(-1.0);
    set_priority(&json!([handle, line, irq, pre, sub])).map(|_| ())
}
/// `[handle, value]`: NVIC_SetPriorityGrouping.
pub fn set_grouping(args: &Value) -> Result<Value, String> {
    let handle = args.get(0).and_then(Value::as_u64).unwrap_or(0) as u32;
    let bits = args
        .get(1)
        .and_then(Value::as_f64)
        .and_then(|v| PRIORITY_GROUPS.iter().find(|(k, _)| f64::from(*k) == v))
        .map(|(_, bits)| f64::from(*bits));
    let Some(bits) = bits else {
        return Err("NVIC_PRIORITYGROUP_0~4를 사용하세요.".into());
    };
    with(handle, |n| n.preempt_bits = bits);
    Ok(Value::Null)
}
/// `[handle, line, name, pre, sub]`: HAL_NVIC_SetPriority.
pub fn set_priority(args: &Value) -> Result<Value, String> {
    let handle = args.get(0).and_then(Value::as_u64).unwrap_or(0) as u32;
    let id = args.get(1).and_then(Value::as_f64).unwrap_or(-1.0);
    let shown = crate::jsval::js_display(args.get(2));
    let whole = |v: Option<&Value>, label: &str| -> Result<f64, String> {
        match v.and_then(Value::as_f64) {
            Some(n) if n.fract() == 0.0 && (0.0..=15.0).contains(&n) => Ok(n),
            _ => Err(format!("{label}: 0~15 범위의 정수가 필요합니다.")),
        }
    };
    let known = with(handle, |n| {
        id >= 0.0 && (id as usize == n.systick || n.line(id).is_some_and(|l| l.number.is_some()))
    })
    .unwrap_or(false);
    if !known {
        return Err(format!("미지원 IRQ: {shown}"));
    }
    let pre = whole(args.get(3), "IRQ preemption priority")?;
    let sub = whole(args.get(4), "IRQ sub priority")?;
    with(handle, |n| {
        let value = n.encode(pre, sub);
        if id as usize == n.systick {
            n.tick_encoded = value;
        } else {
            n.encoded.insert(id as usize, value);
        }
    });
    Ok(Value::Null)
}
/// A number of the model: 0 preemption bits, 1 BASEPRI, 2 the encoded priority of SysTick, 3 the ticks lost,
/// 4 when SysTick was blocked (NaN: it is not), 5 the tick it stands at, 6 how many handlers are active.
#[no_mangle]
pub extern "C" fn stm_nvic_get(handle: u32, which: u32) -> f64 {
    with(handle, |n| match which {
        0 => n.preempt_bits,
        1 => n.basepri,
        2 => n.tick_encoded,
        3 => n.lost,
        4 => n.blocked_at,
        5 => n.frozen,
        _ => n.active.len() as f64,
    })
    .unwrap_or(0.0)
}
#[no_mangle]
pub extern "C" fn stm_nvic_set(handle: u32, which: u32, value: f64) {
    with(handle, |n| match which {
        0 => n.preempt_bits = value,
        1 => n.basepri = value,
        2 => n.tick_encoded = value,
        3 => n.lost = value,
        4 => n.blocked_at = value,
        5 => n.frozen = value,
        _ => {}
    });
}
/// The active handlers, innermost last: 0 the line at an index (negative: from the end; -1 answer: none), 1 add a
/// line, 2 take `b` lines out at index `a`, 3 whether a line is among them, 4 its last index, 5 its first index.
#[no_mangle]
pub extern "C" fn stm_nvic_active(handle: u32, op: u32, a: f64, b: f64) -> f64 {
    with(handle, |n| {
        let len = n.active.len() as f64;
        match op {
            0 => {
                let at = if a < 0.0 { len + a } else { a };
                if at >= 0.0 && at < len {
                    n.active[at as usize] as f64
                } else {
                    -1.0
                }
            }
            1 => {
                if a >= 0.0 {
                    n.active.push(a as usize);
                }
                n.active.len() as f64
            }
            2 => {
                let from = (if a < 0.0 {
                    (len + a).max(0.0)
                } else {
                    a.min(len)
                }) as usize;
                let count = (b.max(0.0) as usize).min(n.active.len() - from);
                n.active.drain(from..from + count);
                count as f64
            }
            3 => f64::from(u8::from(a >= 0.0 && n.active.contains(&(a as usize)))),
            4 => n
                .active
                .iter()
                .rposition(|x| a >= 0.0 && *x == a as usize)
                .map_or(-1.0, |i| i as f64),
            _ => n
                .active
                .iter()
                .position(|x| a >= 0.0 && *x == a as usize)
                .map_or(-1.0, |i| i as f64),
        }
    })
    .unwrap_or(-1.0)
}
/// The priorities a program has set: 0 whether a line has one, 1 it (NaN: none), 2 set it, 3 forget it.
#[no_mangle]
pub extern "C" fn stm_nvic_encoded(handle: u32, op: u32, line: f64, value: f64) -> f64 {
    with(handle, |n| {
        if line < 0.0 {
            return if op == 1 { f64::NAN } else { 0.0 };
        }
        let key = line as usize;
        match op {
            0 => f64::from(u8::from(n.encoded.contains_key(&key))),
            1 => n.encoded.get(&key).copied().unwrap_or(f64::NAN),
            2 => {
                n.encoded.insert(key, value);
                1.0
            }
            _ => f64::from(u8::from(n.encoded.remove(&key).is_some())),
        }
    })
    .unwrap_or(0.0)
}
/// What the model works out: 0 encode(a, b), 1 the group of a priority value, 2 the encoded priority of a line,
/// 3 its group, 4 the execution priority, 5 whether line `a` can preempt, 6 the order of lines `a` and `b`,
/// 7 whether SysTick is blocked, 8 bring the tick up to date, 9 HAL_GetTick, 10 IPSR (NaN: a line without a number).
#[no_mangle]
pub extern "C" fn stm_nvic_calc(
    handle: u32,
    op: u32,
    a: f64,
    b: f64,
    interrupts_enabled: u32,
    micro_time: f64,
) -> f64 {
    let enabled = interrupts_enabled != 0;
    with(handle, |n| match op {
        0 => n.encode(a, b),
        1 => n.group_of_value(a),
        2 => n.encoded_of(a),
        3 => n.group(a),
        4 => n.exec(enabled),
        5 => f64::from(u8::from(n.can_preempt(a, enabled))),
        6 => n.order(a, b),
        7 => f64::from(u8::from(!n.can_preempt(n.systick as f64, enabled))),
        8 => {
            n.update_tick(enabled, micro_time);
            0.0
        }
        9 => n.now(enabled, micro_time),
        _ => n.ipsr(),
    })
    .unwrap_or(0.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn priorities_groups_and_the_tick() {
        let names = json!([SYSTICK, "TIM2_IRQn", "USART2_IRQn"]);
        let handle = create(&json!([names, {"TIM2_IRQn": 28, "USART2_IRQn": 38}, {"TIM2_IRQn": 5}]))
            .as_u64()
            .unwrap_or(0) as u32;
        assert_eq!(stm_nvic_calc(handle, 2, 1.0, 0.0, 1, 0.0), 5.0);
        assert_eq!(stm_nvic_calc(handle, 4, 0.0, 0.0, 1, 0.0), f64::INFINITY);
        assert_eq!(stm_nvic_calc(handle, 4, 0.0, 0.0, 0, 0.0), -1.0);
        assert!(set_priority(&json!([handle, 2, "USART2_IRQn", 3, 1])).is_ok());
        assert_eq!(stm_nvic_calc(handle, 2, 2.0, 0.0, 1, 0.0), 3.0);
        assert_eq!(
            set_priority(&json!([handle, 2, "USART2_IRQn", 16, 0])),
            Err("IRQ preemption priority: 0~15 범위의 정수가 필요합니다.".to_string())
        );
        assert_eq!(
            set_priority(&json!([handle, -1, "NOPE", 1, 0])),
            Err("미지원 IRQ: NOPE".to_string())
        );
        assert!(set_grouping(&json!([handle, 5])).is_ok());
        assert_eq!(stm_nvic_get(handle, 0), 2.0);
        assert_eq!(
            set_grouping(&json!([handle, 9])),
            Err("NVIC_PRIORITYGROUP_0~4를 사용하세요.".to_string())
        );
        // TIM2 active: the tick (priority 15) is blocked, HAL_GetTick stands still, one tick survives.
        assert_eq!(stm_nvic_active(handle, 1, 1.0, 0.0), 1.0);
        assert_eq!(stm_nvic_calc(handle, 9, 0.0, 0.0, 1, 5000.0), 5.0);
        assert_eq!(stm_nvic_calc(handle, 9, 0.0, 0.0, 1, 9000.0), 5.0);
        assert_eq!(stm_nvic_calc(handle, 10, 0.0, 0.0, 1, 0.0), 44.0);
        assert_eq!(stm_nvic_active(handle, 2, 0.0, 1.0), 1.0);
        assert_eq!(stm_nvic_calc(handle, 9, 0.0, 0.0, 1, 9000.0), 6.0);
        free(&json!([handle]));
    }
}
