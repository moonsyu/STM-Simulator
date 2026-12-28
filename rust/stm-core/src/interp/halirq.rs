//! The interrupts of the STM32 HAL on the built-in interpreter (`src/hal.js`; feature 62 stage 6): the jobs that wait for
//! their line, which line is served next and what it runs, the pending bits of EXTI, the NVIC calls, HAL_Delay (which
//! hangs where SysTick cannot run).
//!
//! The priorities and what is active are the model's (halnvic.rs). A handler runs as a context of the runtime
//! (`src/runtime.js`), which asks here which one (`next`) and runs what `serve` makes.

use super::exec::{invoke, stop, Run};
use super::{abi, fail, Fault, Machine, NativeJob, Request, Value, R};
use crate::cparse::to_int32;
use crate::halnvic::{self, Nvic, SYSTICK};
use crate::jsval::js_number;
use crate::{mcuconfig, periph};
use serde_json::Value as Json;
use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::rc::Rc;

enum Work {
    Native(NativeJob),
    /// HAL_NVIC_SetPendingIRQ: only the handler runs.
    Nothing,
    /// The lines of EXTI this one is for.
    Exti(i32),
}
struct Job {
    id: u32,
    irq: Rc<str>,
    line: f64,
    key: String,
    work: Work,
}
pub struct Irq {
    /// The NVIC model.
    nvic: u32,
    f1: bool,
    /// The interrupts the Pinout has on, and the pins of EXTI.
    configured: Vec<String>,
    exti_pins: Vec<String>,
    /// The lines that are on, and the priorities the program has given.
    on: RefCell<HashSet<Rc<str>>>,
    pending: RefCell<Vec<Job>>,
    next_id: Cell<u32>,
    /// The lines something waits for: told once when one of them is off.
    watched: RefCell<HashSet<String>>,
    told: RefCell<HashSet<String>>,
    exti: Cell<i32>,
}
fn num(n: f64) -> Value {
    Value::Num(n)
}
fn text(s: &str) -> Value {
    Value::Str(Rc::from(s))
}
fn raw(v: &Value) -> f64 {
    v.num().unwrap_or(f64::NAN)
}
fn int(v: &Value, min: f64, max: f64, label: &str) -> R<f64> {
    match v {
        Value::Num(n) if n.is_finite() && n.fract() == 0.0 && *n >= min && *n <= max => Ok(*n),
        _ => fail(format!(
            "{label}: {}~{} 범위의 정수가 필요합니다.",
            js_number(min),
            js_number(max)
        )),
    }
}
fn function(m: &Machine, name: &str) -> Option<Rc<str>> {
    let name: Rc<str> = Rc::from(name);
    m.program.functions.contains_key(&name).then_some(name)
}
fn callback(m: &Machine, name: &str) -> R<()> {
    abi::host_fn(m, "hal.callback", &[text(name)]).map(|_| ())
}
/// The interrupts that were there before the Pinout's NVIC table grew: they still need the Pinout's NVIC switch.
fn of_pinout(irq: &str) -> bool {
    let serial = irq.strip_suffix("_IRQn").is_some_and(periph::is_serial);
    irq.starts_with("EXTI") || serial || periph::timer_of_irq(irq).is_some()
}
impl Irq {
    pub fn new(nvic: u32, config: &Json) -> Rc<Irq> {
        let lines = config["nvic"].as_object().cloned().unwrap_or_default();
        let pins = config["pins"].as_object().cloned().unwrap_or_default();
        Rc::new(Irq {
            nvic,
            f1: config["family"] == "STM32F103RB",
            configured: lines
                .into_iter()
                .filter(|(_, l)| l["enabled"].as_bool() == Some(true))
                .map(|(irq, _)| irq)
                .collect(),
            exti_pins: pins
                .into_iter()
                .filter(|(_, p)| p["function"] == "GPIO_EXTI")
                .map(|(name, _)| name)
                .collect(),
            on: RefCell::default(),
            pending: RefCell::default(),
            next_id: Cell::new(0),
            watched: RefCell::default(),
            told: RefCell::default(),
            exti: Cell::new(0),
        })
    }
    fn ask<T: Default>(&self, f: impl FnOnce(&mut Nvic) -> T) -> T {
        halnvic::with(self.nvic, f).unwrap_or_default()
    }
    fn tick(&self, m: &Machine) {
        self.ask(|n| n.update_tick(m.interrupts_enabled.get(), m.micro_time.get()));
    }
    pub fn is_on(&self, irq: &str) -> bool {
        self.on.borrow().contains(irq)
    }
    pub fn is_active(&self, irq: &str) -> bool {
        self.ask(|n| {
            let line = n.line_id(irq);
            n.is_active(line)
        })
    }
    /// A line something will interrupt on.
    pub fn watch(&self, irq: &str) {
        self.watched.borrow_mut().insert(irq.into());
    }
    pub fn queue(&self, m: &Machine, irq: &str, key: &str, run: NativeJob) -> R<()> {
        self.put(m, irq, key, Work::Native(run))
    }
    fn put(&self, m: &Machine, irq: &str, key: &str, work: Work) -> R<()> {
        let mut pending = self.pending.borrow_mut();
        if pending.iter().any(|j| j.key == key) {
            return Ok(());
        }
        self.next_id.set(self.next_id.get().wrapping_add(1));
        pending.push(Job {
            id: self.next_id.get(),
            irq: Rc::from(irq),
            line: self.ask(|n| n.line_id(irq)),
            key: key.into(),
            work,
        });
        if pending.len() > 256 {
            return fail("HAL 인터럽트 대기열 한도를 넘었습니다.");
        }
        drop(pending);
        let off = !self.on.borrow().contains(irq);
        if off && self.watched.borrow().contains(irq) && self.told.borrow_mut().insert(irq.into()) {
            let message = format!("[NVIC] {irq}가 활성화되지 않아 {key} 완료 콜백이 대기 중입니다. NVIC에서 {irq}를 켜세요.");
            abi::host_fn(m, "warn", &[text(&message)])?;
        }
        Ok(())
    }
    fn take(&self, which: impl Fn(&Job) -> bool) -> Option<Job> {
        let mut pending = self.pending.borrow_mut();
        let at = pending.iter().position(which)?;
        Some(pending.remove(at))
    }
    async fn run(&self, m: &Rc<Machine>, job: Job) -> R<()> {
        match job.work {
            Work::Native(run) => run(m).await.map(|_| ()),
            Work::Nothing => Ok(()),
            Work::Exti(mask) => self.exti_handler(m, &num(f64::from(mask))).await,
        }
    }
    /// HAL_xxx_IRQHandler in a handler of the program: what waits for the line runs now.
    pub fn drain(self: &Rc<Self>, m: &Rc<Machine>, irq: &str) -> Run<Value> {
        let (me, m, irq) = (self.clone(), m.clone(), irq.to_string());
        Box::pin(async move {
            for _ in 0..64 {
                let Some(job) = me.take(|j| *j.irq == *irq) else {
                    break;
                };
                me.run(&m, job).await?;
            }
            Ok(num(0.0))
        })
    }
    // ---- which line is served
    fn ready(&self, n: &Nvic, j: &Job, exec: f64) -> bool {
        self.on.borrow().contains(&j.irq) && !n.is_active(j.line) && n.group(j.line) < exec
    }
    /// Whether a line that waits can interrupt what runs now.
    pub fn preempts(&self, m: &Machine) -> bool {
        let pending = self.pending.borrow();
        if pending.is_empty() || m.atomic.get() != 0.0 {
            return false;
        }
        self.ask(|n| {
            let exec = n.exec(m.interrupts_enabled.get());
            pending.iter().any(|j| self.ready(n, j, exec))
        })
    }
    /// The line to serve next, highest priority first (encoded priority, then the number), among the jobs up to number
    /// `last` (those that were there when the poll began: a job a callback queues waits for the next one).
    pub fn next(&self, m: &Machine, last: u32) -> Option<(Rc<str>, Vec<u32>)> {
        let pending = self.pending.borrow();
        if pending.is_empty() || m.atomic.get() != 0.0 {
            return None;
        }
        let there = |j: &&Job| j.id <= last;
        let next = self.ask(|n| {
            let exec = n.exec(m.interrupts_enabled.get());
            let mut best: Option<&Job> = None;
            for j in pending
                .iter()
                .filter(there)
                .filter(|j| self.ready(n, j, exec))
            {
                if best.is_none_or(|b| n.order(j.line, b.line) < 0.0) {
                    best = Some(j);
                }
            }
            best.map(|j| j.irq.clone())
        })?;
        let ids = pending
            .iter()
            .filter(there)
            .filter(|j| j.irq == next)
            .map(|j| j.id)
            .collect();
        Some((next, ids))
    }
    /// The number of the last job put in the queue.
    pub fn last(&self) -> u32 {
        self.next_id.get()
    }
    /// What a line runs: the program's own handler, else the jobs that waited for it.
    pub fn serve(self: &Rc<Self>, m: &Rc<Machine>, irq: &str, ids: Vec<u32>) -> Run<Value> {
        let (me, m) = (self.clone(), m.clone());
        let handler = format!("{}_IRQHandler", irq.strip_suffix("_IRQn").unwrap_or(irq));
        Box::pin(async move {
            if let Some(handler) = function(&m, &handler) {
                invoke(&m, handler, Vec::new()).await?;
                me.pending.borrow_mut().retain(|j| !ids.contains(&j.id));
                return Ok(Value::Undefined);
            }
            for id in ids {
                if let Some(job) = me.take(|j| j.id == id) {
                    me.run(&m, job).await?;
                }
            }
            Ok(Value::Undefined)
        })
    }
    // ---- EXTI
    /// An edge on a pin.
    pub fn edge(&self, m: &Machine, pin: &str) -> R<()> {
        let mask = 1 << pin[2..].parse::<u32>().unwrap_or(0);
        self.exti.set(self.exti.get() | mask);
        self.put(m, &mcuconfig::irq_for_pin(pin), pin, Work::Exti(mask))
    }
    async fn exti_handler(&self, m: &Rc<Machine>, mask: &Value) -> R<()> {
        let mask = int(mask, 1.0, 65535.0, "EXTI 마스크")? as i32;
        self.pending
            .borrow_mut()
            .retain(|j| !matches!(j.work, Work::Exti(lines) if lines & mask != 0));
        if self.exti.get() & mask != 0 {
            self.exti.set(self.exti.get() & !mask);
            if let Some(name) = function(m, "HAL_GPIO_EXTI_Callback") {
                invoke(m, name, vec![num(f64::from(mask))]).await?;
            }
        }
        Ok(())
    }
    // ---- waiting
    /// HAL_Delay polls HAL_GetTick(); when SysTick cannot preempt the current priority the tick never advances and the
    /// real MCU hangs here: the hang is played (higher priority interrupts still run) and told of.
    async fn delay(&self, m: &Rc<Machine>, args: &[Value]) -> R<()> {
        if m.atomic.get() != 0.0 {
            return fail("HAL_Delay: 인터럽트 콜백에서 대기할 수 없습니다.");
        }
        if args.len() != 1 {
            return fail("HAL_Delay(ms) 형식을 확인하세요.");
        }
        let ms = int(&args[0], 0.0, 3_600_000.0, "HAL_Delay")?;
        self.tick(m);
        let blocked = self.ask(|n| {
            let tick = n.line_id(SYSTICK);
            !n.can_preempt(tick, m.interrupts_enabled.get())
        });
        if !blocked {
            stop(m, Request::Wait(ms.max(0.001))).await;
            return Ok(());
        }
        let (irq, group, tick) = self.ask(|n| {
            let last = n.last_active();
            let group = last.as_ref().map_or(0.0, |name| {
                let line = n.line_id(name);
                n.group(line)
            });
            (last, group, n.group_of_value(n.tick_priority()))
        });
        let message = match &irq {
            Some(irq) => format!("[경고] {irq}(선점 우선순위 {}) 안에서 HAL_Delay()를 호출했습니다. SysTick(우선순위 {})이 이 인터럽트를 선점할 수 없어 HAL_GetTick()이 멈추고 실제 보드에서는 여기서 영원히 대기합니다. SysTick 우선순위를 더 높이거나(숫자를 작게) 콜백에서 지연을 제거하세요.", js_number(group), js_number(tick)),
            None => "[경고] 인터럽트가 차단된 상태(__disable_irq/BASEPRI)에서 HAL_Delay()를 호출해 SysTick이 멈췄습니다. 실제 보드에서는 여기서 영원히 대기합니다.".into(),
        };
        abi::host_fn(m, "warn", &[text(&message)])?;
        abi::host_fn(m, "hal.hung", &[irq.map_or(Value::Null, |i| text(&i))])?;
        loop {
            stop(m, Request::Wait(f64::INFINITY)).await;
        }
    }
    /// The functions that wait, read or print through the program, and the handlers of the HAL.
    pub fn start(self: &Rc<Self>, m: &Rc<Machine>, name: &str, args: Vec<Value>) -> Run<Value> {
        let (me, m, name) = (self.clone(), m.clone(), name.to_string());
        Box::pin(async move {
            let first = args.first().cloned().unwrap_or(Value::Undefined);
            let handle = |kind: &str| m.hal_core().and_then(|c| c.require(&m, &first, kind));
            match &*name {
                "HAL_Delay" => me.delay(&m, &args).await.map(|()| num(0.0)),
                // The core stops until an interrupt; SysTick wakes it within a millisecond.
                "__WFI" | "__WFE" | "HAL_PWR_EnterSLEEPMode" => {
                    me.delay(&m, &[num(1.0)]).await.map(|()| num(0.0))
                }
                "HAL_GPIO_EXTI_IRQHandler" => me.exti_handler(&m, &first).await.map(|()| num(0.0)),
                "HAL_UART_IRQHandler" => {
                    let id = handle("UART")?;
                    me.drain(&m, &format!("{id}_IRQn")).await
                }
                // An advanced timer serves its update and capture/compare vectors with the same call: the running
                // handler's own line.
                "HAL_TIM_IRQHandler" => {
                    let id = handle("TIM")?;
                    let now = me
                        .ask(|n| n.last_active())
                        .filter(|irq| periph::timer_of_irq(irq) == Some(&*id));
                    me.drain(&m, &now.unwrap_or_else(|| periph::timer_irq(&id, me.f1)))
                        .await
                }
                // Inside the hook itself the text goes to the console, as without one.
                "printf" | "puts" | "putchar" if m.newlib.borrow().in_hook() => {
                    let core = m.hal_core()?;
                    Ok(core.call(&m, &name, &args)?.unwrap_or(Value::Undefined))
                }
                _ => {
                    let newlib = m.newlib.borrow().clone();
                    newlib.start(&m, &name, args).await
                }
            }
        })
    }
    // ---- the NVIC calls
    fn known(&self, irq: &Value) -> R<String> {
        let name = irq.text();
        if !matches!(irq, Value::Str(_)) || !self.ask(|n| n.is_irq(&name)) {
            return fail(format!("미지원 IRQ: {name}"));
        }
        Ok(name)
    }
    fn set_priority(&self, irq: &str, pre: f64, sub: f64) -> R<()> {
        halnvic::give_priority(self.nvic, irq, pre, sub).map_err(Fault::Error)
    }
    /// A call of the program that answers at once: None for a name that is not one of these.
    pub fn call(&self, m: &Rc<Machine>, name: &str, args: &[Value]) -> R<Option<Value>> {
        let arg = |i: usize| args.get(i).cloned().unwrap_or(Value::Undefined);
        let (a, b, c) = (arg(0), arg(1), arg(2));
        let is_tick = matches!(&a, Value::Str(s) if &**s == SYSTICK);
        let bits_of = |group: &Value| {
            let bits = [(7.0, 0), (6.0, 1), (5.0, 2), (4.0, 3), (3.0, 4)];
            bits.iter()
                .find(|(v, _)| Some(*v) == group.num())
                .map(|(_, bits)| *bits)
        };
        // HAL_NVIC_… and the CMSIS NVIC_… of the same.
        let short = name
            .strip_prefix("HAL_")
            .filter(|n| n.starts_with("NVIC_"))
            .unwrap_or(name);
        Ok(Some(num(match (name, short) {
            ("HAL_Init", _) => {
                halnvic::group_bits(self.nvic, 3.0).map_err(Fault::Error)?;
                self.set_priority(SYSTICK, 15.0, 0.0)?;
                callback(m, "HAL_MspInit")?;
                0.0
            }
            ("HAL_GetTick", _) => {
                self.ask(|n| n.now(m.interrupts_enabled.get(), m.micro_time.get()))
            }
            (
                "HAL_IncTick" | "HAL_SYSTICK_IRQHandler" | "HAL_SuspendTick" | "HAL_ResumeTick",
                _,
            )
            | ("__NOP" | "__DSB" | "__ISB" | "__DMB", _) => 0.0,
            ("HAL_InitTick", _) => {
                let priority = int(&a, 0.0, 15.0, "TICK_INT_PRIORITY")?;
                self.set_priority(SYSTICK, priority, 0.0)?;
                self.tick(m);
                0.0
            }
            ("__disable_irq" | "__enable_irq" | "__set_PRIMASK", _) => {
                let on =
                    name == "__enable_irq" || name == "__set_PRIMASK" && to_int32(raw(&a)) & 1 == 0;
                m.interrupts_enabled.set(on);
                self.tick(m);
                0.0
            }
            ("__get_PRIMASK", _) => f64::from(u8::from(!m.interrupts_enabled.get())),
            ("__set_BASEPRI" | "__set_BASEPRI_MAX", _) => {
                let v = f64::from(int(&a, 0.0, 255.0, "BASEPRI")? as i32 & 0xf0);
                self.ask(|n| {
                    let now = n.basepri();
                    if name == "__set_BASEPRI" || v != 0.0 && (now == 0.0 || v < now) {
                        n.set_basepri(v);
                    }
                });
                self.tick(m);
                0.0
            }
            ("__get_BASEPRI", _) => self.ask(|n| n.basepri()),
            ("__get_IPSR", _) => self.ask(|n| n.ipsr()),
            (_, "NVIC_SetPriorityGrouping") => {
                halnvic::group_bits(self.nvic, raw(&a)).map_err(Fault::Error)?;
                0.0
            }
            (_, "NVIC_GetPriorityGrouping") => 7.0 - self.ask(|n| n.bits()),
            ("HAL_NVIC_GetPriority", _) => {
                let irq = a.text();
                let (v, bits) = self.ask(|n| {
                    let line = n.line_id(&irq);
                    (n.encoded_of(line), n.bits())
                });
                let (v, sub) = (to_int32(v), 4 - bits as i32);
                m.set(&m.pointer_cell(c, &num(0.0))?, num(f64::from(v >> sub)))?;
                m.set(
                    &m.pointer_cell(arg(3), &num(0.0))?,
                    num(f64::from(v & ((1 << sub) - 1))),
                )?;
                0.0
            }
            ("NVIC_EncodePriority", _) => {
                let Some(bits) = bits_of(&a) else {
                    return fail("NVIC 그룹 값을 확인하세요.");
                };
                let (pre, sub) = (to_int32(raw(&b)), to_int32(raw(&c)));
                f64::from((pre & ((1 << bits) - 1)) << (4 - bits) | sub & ((1 << (4 - bits)) - 1))
            }
            ("NVIC_SetPriority", _) => {
                let priority = int(&b, 0.0, 15.0, "NVIC priority")?;
                let irq = if is_tick {
                    SYSTICK.to_string()
                } else {
                    self.known(&a)?
                };
                self.ask(|n| {
                    let line = n.line_id(&irq);
                    n.set_encoded(line, priority);
                });
                self.tick(m);
                0.0
            }
            ("NVIC_GetPriority", _) => {
                let irq = a.text();
                self.ask(|n| {
                    let line = n.line_id(&irq);
                    n.encoded_of(line)
                })
            }
            ("HAL_NVIC_SetPriority", _) => {
                let irq = if is_tick {
                    SYSTICK.to_string()
                } else {
                    self.known(&a)?
                };
                int(&b, 0.0, 15.0, "IRQ priority")?;
                let sub = if matches!(c, Value::Undefined | Value::Null) {
                    0.0
                } else {
                    raw(&c)
                };
                self.set_priority(&irq, raw(&b), sub)?;
                if is_tick {
                    self.tick(m);
                }
                0.0
            }
            (_, "NVIC_SetPendingIRQ") => {
                let irq = self.known(&a)?;
                self.put(m, &irq, &format!("{irq}:sw"), Work::Nothing)?;
                0.0
            }
            (_, "NVIC_GetPendingIRQ") => {
                let irq = a.text();
                f64::from(u8::from(
                    self.pending.borrow().iter().any(|j| *j.irq == *irq),
                ))
            }
            (_, "NVIC_ClearPendingIRQ") => {
                let key = format!("{}:sw", a.text());
                self.pending.borrow_mut().retain(|j| j.key != key);
                0.0
            }
            (_, "NVIC_GetActive") => {
                let irq = a.text();
                f64::from(u8::from(self.is_active(&irq)))
            }
            (_, "NVIC_EnableIRQ") => {
                let irq = a.text();
                let known = matches!(a, Value::Str(_)) && self.ask(|n| n.is_irq(&irq));
                if !known || of_pinout(&irq) && !self.configured.contains(&irq) {
                    return fail(format!("{irq}: NVIC 설정에서 인터럽트를 활성화하세요."));
                }
                self.on.borrow_mut().insert(Rc::from(irq));
                0.0
            }
            (_, "NVIC_DisableIRQ") => {
                self.on.borrow_mut().remove(&*a.text());
                0.0
            }
            ("Error_Handler", _) => {
                return fail("Error_Handler(): HAL 초기화 또는 사용자 코드 오류")
            }
            // The pending bits a hand-written EXTI handler reads and clears itself.
            ("__HAL_GPIO_EXTI_GET_IT" | "__HAL_GPIO_EXTI_GET_FLAG", _) => {
                f64::from(self.exti.get() & int(&a, 1.0, 65535.0, "EXTI 마스크")? as i32)
            }
            ("__HAL_GPIO_EXTI_CLEAR_IT" | "__HAL_GPIO_EXTI_CLEAR_FLAG", _) => {
                let mask = int(&a, 1.0, 65535.0, "EXTI 마스크")? as i32;
                self.exti.set(self.exti.get() & !mask);
                0.0
            }
            ("HAL_GPIO_EXTI_GenerateSWIT", _) => {
                let mask = int(&a, 1.0, 65535.0, "EXTI 마스크")? as i32;
                for i in (0..16).filter(|i| mask & (1 << i) != 0) {
                    if let Some(pin) = self.exti_pins.iter().find(|p| p[2..] == i.to_string()) {
                        self.edge(m, pin)?;
                    }
                }
                0.0
            }
            _ => return Ok(None),
        })))
    }
}
