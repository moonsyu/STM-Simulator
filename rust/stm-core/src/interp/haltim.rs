//! Timers on the built-in interpreter, HAL level (`src/hal-timers.js` before the move; feature 62 stage 6).
//!
//! One counter per peripheral; capture / PWM / output compare channels share that counter. The counter is kept as a
//! phase u in one counting cycle: up CNT = u, down CNT = ARR - u, center-aligned CNT = u <= ARR ? u : 2*ARR - u.
//!
//! A timer's state is an object that HAL_TIM_xxx_Init replaces, and a channel one that HAL_TIM_xxx_ConfigChannel
//! replaces; the timed events keep the state and the channel they were set for (their generation numbers tell them
//! whether they still count), as the closures of the JavaScript adapter did.

use super::exec::invoke;
use super::halwdg::field;
use super::{abi, fail, Machine, NativeEvent, Value, R};
use crate::cparse::to_int32;
use crate::mcu::js_number;
use crate::periph::{is_advanced_timer, is_basic_timer, is_timer, timer_cc_irq, timer_irq};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

const QUADRATURE: [f64; 16] = [
    0.0, -1.0, 1.0, 0.0, 1.0, 0.0, 0.0, -1.0, -1.0, 0.0, 0.0, 1.0, 0.0, 1.0, -1.0, 0.0,
];
#[derive(Clone, Copy, PartialEq)]
enum Count {
    Up,
    Down,
    Center,
}
#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Pwm,
    Oc,
    Ic,
}
impl Kind {
    fn name(self) -> &'static str {
        match self {
            Kind::Pwm => "PWM",
            Kind::Oc => "OC",
            Kind::Ic => "IC",
        }
    }
}
pub struct Ch {
    kind: Kind,
    /// NaN: none (an input capture channel).
    pulse: Cell<f64>,
    active: Cell<bool>,
    it: Cell<bool>,
    pin: Option<Rc<str>>,
    n_pin: RefCell<Option<Rc<str>>>,
    n_active: Cell<bool>,
    n_runs: Cell<bool>,
    generation: Cell<f64>,
    mode: f64,
    polarity: Cell<f64>,
    reference: Cell<f64>,
    divider: f64,
    edges: Cell<f64>,
    /// NaN: nothing captured (a PWM / output compare channel).
    captured: Cell<f64>,
    /// NaN: the pin has not been read yet.
    previous: Cell<f64>,
}
impl Ch {
    fn new(kind: Kind, pulse: f64, pin: Option<Rc<str>>) -> Ch {
        Ch {
            kind,
            pulse: Cell::new(pulse),
            active: Cell::new(false),
            it: Cell::new(false),
            pin,
            n_pin: RefCell::new(None),
            n_active: Cell::new(false),
            n_runs: Cell::new(false),
            generation: Cell::new(0.0),
            mode: 0.0,
            polarity: Cell::new(0.0),
            reference: Cell::new(0.0),
            divider: 1.0,
            edges: Cell::new(0.0),
            captured: Cell::new(f64::NAN),
            previous: Cell::new(f64::NAN),
        }
    }
}
pub struct St {
    id: Rc<str>,
    ptr: Value,
    init: Value,
    encoder: bool,
    repetition: f64,
    count: Count,
    /// The timer clock before the prescaler.
    clock: f64,
    max: f64,
    value: Cell<f64>,
    at: Cell<f64>,
    active: Cell<bool>,
    base: Cell<bool>,
    base_it: Cell<bool>,
    generation: Cell<f64>,
    channels: RefCell<Vec<(f64, Rc<Ch>)>>,
    down: Cell<bool>,
    encoder_mode: f64,
    encoder_active: Cell<bool>,
    encoder_it: Cell<bool>,
    previous: Cell<f64>,
    updates: Cell<f64>,
    one_pulse: Cell<bool>,
    /// NaN: not set.
    trgo: Cell<f64>,
    dead_noted: Cell<bool>,
}
pub struct Timers {
    f1: bool,
    family: String,
    states: RefCell<Vec<(Rc<str>, Rc<St>)>>,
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
fn is(v: &Value, n: f64) -> bool {
    matches!(v, Value::Num(x) if *x == n)
}
fn truthy(v: &Value) -> bool {
    v.truthy()
}
fn integer(v: &Value, min: f64, max: f64, label: &str) -> R<f64> {
    match v {
        Value::Num(n) if n.fract() == 0.0 && n.is_finite() && *n >= min && *n <= max => Ok(*n),
        _ => fail(format!(
            "{label}: {}~{} 범위를 확인하세요.",
            js_number(min),
            js_number(max)
        )),
    }
}
fn wrap(n: f64, period: f64) -> f64 {
    ((n % period) + period) % period
}
fn call(m: &Machine, name: &str, args: &[Value]) -> R<()> {
    abi::host_call(m, name, args, false).map(|_| ())
}
fn digital(m: &Machine, pin: &str, level: f64) -> R<()> {
    call(m, "digitalWrite", &[text(pin), num(level)])
}
fn read_pin(m: &Machine, pin: &str) -> R<f64> {
    Ok(f64::from(u8::from(
        abi::host_fn(m, "read", &[text(pin)])?.truthy(),
    )))
}
fn pin_for(m: &Machine, function: &str) -> R<Rc<str>> {
    match abi::host_fn(m, "tim.pinFor", &[text(function)])? {
        Value::Str(pin) => Ok(pin),
        _ => fail(format!("{function}: 핀을 지정하세요.")),
    }
}
/// The frequency and duty of a square wave on a pin (`analogWriteFrequency` below 1 Hz is set directly).
fn wave(m: &Machine, pin: &str, hz: f64, duty: f64) -> R<()> {
    if hz < 1.0 {
        abi::host_fn(m, "pwmFrequency", &[text(pin), num(hz)])?;
    } else {
        call(m, "analogWriteFrequency", &[text(pin), num(hz)])?;
    }
    call(m, "analogWrite", &[text(pin), num(duty * 255.0)])
}
impl St {
    pub fn id(&self) -> Rc<str> {
        self.id.clone()
    }
    fn init_field(&self, key: &str) -> R<f64> {
        Ok(raw(&field(&self.init, key)?))
    }
    fn period(&self) -> R<f64> {
        Ok(self.init_field("Period")? + 1.0)
    }
    /// With a Clock Configuration, TIM1/8/9/10/11 count on the APB2 timer clock and the others on APB1's.
    fn hz(&self) -> R<f64> {
        Ok(self.clock / (self.init_field("Prescaler")? + 1.0))
    }
    fn arr(&self) -> R<f64> {
        Ok(self.period()? - 1.0)
    }
    fn cycle(&self) -> R<f64> {
        Ok(if self.count == Count::Center {
            2.0 * self.arr()?.max(1.0)
        } else {
            self.period()?
        })
    }
    fn phase(&self, us: f64) -> R<f64> {
        if self.period()? == 1.0 || self.encoder {
            return Ok(self.value.get());
        }
        let run = if self.active.get() {
            (us - self.at.get()) * self.hz()? / 1e6
        } else {
            0.0
        };
        Ok(wrap(self.value.get() + run, self.cycle()?))
    }
    fn cnt_of(&self, u: f64) -> R<f64> {
        let u = u.floor();
        if self.encoder || self.count == Count::Up || self.period()? == 1.0 {
            return Ok(u);
        }
        let arr = self.arr()?;
        Ok(if self.count == Count::Down {
            arr - u
        } else if u <= arr {
            u
        } else {
            2.0 * arr - u
        })
    }
    fn counter(&self, us: f64) -> R<f64> {
        self.cnt_of(self.phase(us)?)
    }
    fn counting_down(&self, us: f64) -> R<bool> {
        if self.encoder {
            return Ok(self.down.get());
        }
        Ok(self.count == Count::Down
            || (self.count == Count::Center && self.phase(us)? > self.arr()?))
    }
    /// Update events (the counter passing its end; both ends in center-aligned mode) since the update flag was
    /// last cleared — for code that polls the flag instead of using the interrupt.
    fn updates_at(&self, us: f64) -> R<f64> {
        let held = self.updates.get();
        if self.period()? == 1.0 || self.encoder || !self.active.get() {
            return Ok(held);
        }
        let span = self.cycle()?
            / if self.count == Count::Center {
                2.0
            } else {
                1.0
            };
        let now = self.value.get() + (us - self.at.get()) * self.hz()? / 1e6;
        Ok(held + (now / span).floor() - (self.value.get() / span).floor())
    }
    fn freeze(&self, us: f64) -> R<()> {
        self.updates.set(self.updates_at(us)?);
        self.value.set(self.phase(us)?);
        self.at.set(us);
        Ok(())
    }
    /// Phases in (0, cycle] where CNT = CCR: none when CCR > ARR, two in center-aligned mode.
    fn match_phases(&self, pulse: f64) -> R<Vec<f64>> {
        let (arr, cycle) = (self.arr()?, self.cycle()?);
        // A pulse that is not a number is above nothing and below nothing: no match, as `pulse > arr` is false there.
        if pulse > arr || self.period()? == 1.0 {
            return Ok(Vec::new());
        }
        let or_cycle = |v: f64| if v == 0.0 || v.is_nan() { cycle } else { v };
        Ok(match self.count {
            Count::Up => vec![or_cycle(pulse)],
            Count::Down => vec![or_cycle(arr - pulse)],
            Count::Center => {
                if pulse == 0.0 {
                    vec![cycle]
                } else if pulse == arr {
                    vec![arr]
                } else {
                    vec![pulse, cycle - pulse]
                }
            }
        })
    }
    fn sync_active(&self, us: f64) -> R<()> {
        self.freeze(us)?;
        let channels = self
            .channels
            .borrow()
            .iter()
            .any(|(_, c)| c.active.get() || c.n_active.get());
        self.active
            .set(self.base.get() || self.base_it.get() || self.encoder_active.get() || channels);
        Ok(())
    }
    fn channel(&self, key: &Value) -> R<Rc<Ch>> {
        integer(&num(raw(key) / 4.0), 0.0, 3.0, "TIM 채널")?;
        let found = self
            .channels
            .borrow()
            .iter()
            .find(|(k, _)| *k == raw(key))
            .map(|(_, c)| c.clone());
        match found {
            Some(c) => Ok(c),
            None => fail(format!("{}: 채널을 먼저 초기화하세요.", self.id)),
        }
    }
    fn set_channel(&self, key: f64, ch: Ch) {
        let mut channels = self.channels.borrow_mut();
        match channels.iter_mut().find(|(k, _)| *k == key) {
            Some(slot) => slot.1 = Rc::new(ch),
            None => channels.push((key, Rc::new(ch))),
        }
    }
}
/// The job of a capture / compare interrupt: the handle's Channel says which channel it is while the callback runs.
fn channel_job(
    m: &Rc<Machine>,
    irq: &str,
    key_text: String,
    callback: &'static str,
    s: Rc<St>,
    key: f64,
    live: Rc<dyn Fn() -> bool>,
) -> R<()> {
    m.native_job(
        "tim.queue",
        irq,
        &key_text,
        Rc::new(move |m| {
            let (m, s, live) = (m.clone(), s.clone(), live.clone());
            Box::pin(async move {
                if !live() {
                    return Ok(Value::Undefined);
                }
                abi::host_fn(&m, "tim.require", std::slice::from_ref(&s.ptr))?;
                let h = m.get(&m.pointer_cell(s.ptr.clone(), &num(0.0))?)?;
                let cell = match &h {
                    Value::Struct(hs) => hs.field("Channel"),
                    _ => None,
                };
                let set = |v: f64| {
                    if let Some(c) = &cell {
                        *c.value.borrow_mut() = num(v);
                    }
                };
                set(f64::from(
                    1i32.wrapping_shl(to_int32(key / 4.0) as u32 & 31),
                ));
                let name: Rc<str> = Rc::from(callback);
                let result = if m.program.functions.contains_key(&name) {
                    invoke(&m, name, vec![s.ptr.clone()]).await
                } else {
                    Ok(num(0.0))
                };
                set(0.0);
                result
            })
        }),
    )
}
impl Timers {
    pub fn new(family: &str, f1: bool) -> Rc<Timers> {
        Rc::new(Timers {
            f1,
            family: family.to_string(),
            states: RefCell::new(Vec::new()),
        })
    }
    pub fn state(&self, id: &str) -> Option<Rc<St>> {
        self.states
            .borrow()
            .iter()
            .find(|(k, _)| &**k == id)
            .map(|(_, s)| s.clone())
    }
    /// Counter width of the project's MCU (all F1 timers are 16-bit; F4 TIM2/TIM5 are 32-bit).
    fn max(&self, id: &str) -> f64 {
        f64::from(crate::mcu::family_timer_max(&self.family, id))
    }
    pub fn init(&self, m: &Rc<Machine>, ptr: &Value, kind: &str, encoder: &Value) -> R<()> {
        let id = match abi::host_fn(m, "tim.handle", std::slice::from_ref(ptr))? {
            Value::Str(id) => id,
            _ => Rc::from(""),
        };
        let h = m.get(&m.pointer_cell(ptr.clone(), &num(0.0))?)?;
        let init = field(&h, "Init")?;
        let get = |key: &str| field(&init, key);
        let mode = get("CounterMode")?;
        let count = match mode {
            Value::Num(0.0) => Some(Count::Up),
            Value::Num(16.0) => Some(Count::Down),
            Value::Num(v) if v == 32.0 || v == 64.0 || v == 96.0 => Some(Count::Center),
            _ => None,
        };
        let (Some(count), true, false) = (count, is_timer(&id), truthy(&get("ClockDivision")?))
        else {
            return fail(format!(
                "{id}: 내부 클록, Counter Mode Up/Down/Center Aligned, DIV1을 사용하세요."
            ));
        };
        if kind == "Encoder" && truthy(&mode) {
            return fail(format!(
                "{id}: 엔코더 모드는 Counter Mode Up으로 초기화하세요."
            ));
        }
        if is_basic_timer(&id) && (kind != "Base" || truthy(&mode)) {
            return fail(format!(
                "{id}: 기본 타이머는 채널이 없는 Up 카운터입니다. HAL_TIM_Base_Init과 TIM_COUNTERMODE_UP을 쓰세요."
            ));
        }
        let (prescaler, period) = (get("Prescaler")?, get("Period")?);
        integer(&prescaler, 0.0, 65535.0, &format!("{id} Prescaler"))?;
        integer(&period, 0.0, self.max(&id), &format!("{id} ARR"))?;
        let configured = match abi::host_fn(m, "tim.config", &[Value::Str(id.clone())])? {
            Value::Init(values) => values,
            _ => Rc::new(Vec::new()),
        };
        let same = |a: &Value, b: Option<&Value>| b.is_some_and(|b| a.same(b));
        if !same(&prescaler, configured.first()) || !same(&period, configured.get(1)) {
            return fail(format!(
                "{id}: 소스와 Pinout의 Prescaler/Period가 다릅니다."
            ));
        }
        if self.state(&id).is_some_and(|s| s.active.get()) {
            return fail(format!("{id}: 타이머를 정지한 뒤 초기화하세요."));
        }
        // Advanced timers: an update event (and its interrupt) comes every RepetitionCounter + 1 counter cycles.
        let repetition = if is_advanced_timer(&id) {
            let given = match get("RepetitionCounter") {
                Ok(Value::Undefined | Value::Null) => num(0.0),
                Ok(v) => v,
                Err(e) => return Err(e),
            };
            integer(&given, 0.0, 255.0, &format!("{id} RepetitionCounter"))?
        } else {
            0.0
        };
        let mut encoder_mode = f64::NAN;
        if kind == "Encoder" {
            let cfg = m.get(&m.pointer_cell(encoder.clone(), &num(0.0))?)?;
            let mode = field(&cfg, "EncoderMode")?;
            encoder_mode = raw(&mode);
            if !(is(&mode, 1.0) || is(&mode, 2.0) || is(&mode, 3.0)) || !is(&prescaler, 0.0) {
                return fail(format!(
                    "{id}: 엔코더 TI1/TI2/TI12, Prescaler 0을 사용하세요."
                ));
            }
            for n in [1, 2] {
                let part = |name: &str| field(&cfg, &format!("IC{n}{name}"));
                if !is(&part("Polarity")?, 0.0)
                    || !is(&part("Selection")?, 1.0)
                    || !is(&part("Prescaler")?, 0.0)
                    || !is(&part("Filter")?, 0.0)
                {
                    return fail(format!(
                        "{id}: 엔코더 direct TI, rising, DIV1, filter 0을 지원합니다."
                    ));
                }
                pin_for(m, &format!("{id}_CH{n}"))?;
            }
        }
        let clock = raw(&abi::host_fn(m, "tim.clock", &[Value::Str(id.clone())])?);
        let state = Rc::new(St {
            id: id.clone(),
            ptr: ptr.clone(),
            init,
            encoder: kind == "Encoder",
            repetition,
            count,
            clock,
            max: self.max(&id),
            value: Cell::new(0.0),
            at: Cell::new(m.micro_time.get()),
            active: Cell::new(false),
            base: Cell::new(false),
            base_it: Cell::new(false),
            generation: Cell::new(0.0),
            channels: RefCell::new(Vec::new()),
            down: Cell::new(false),
            encoder_mode,
            encoder_active: Cell::new(false),
            encoder_it: Cell::new(false),
            previous: Cell::new(f64::NAN),
            updates: Cell::new(0.0),
            one_pulse: Cell::new(false),
            trgo: Cell::new(f64::NAN),
            dead_noted: Cell::new(false),
        });
        let mut states = self.states.borrow_mut();
        match states.iter_mut().find(|(k, _)| *k == id) {
            Some(slot) => slot.1 = state,
            None => states.push((id, state)),
        }
        Ok(())
    }
    /// The state of the timer a handle is for (`get` of the JavaScript adapter).
    pub fn get(&self, m: &Machine, ptr: &Value) -> R<Rc<St>> {
        let id = match abi::host_fn(m, "tim.require", std::slice::from_ref(ptr))? {
            Value::Str(id) => id,
            _ => Rc::from(""),
        };
        match self.state(&id) {
            Some(s) => Ok(s),
            None => fail(format!("{id}: 타이머 초기화가 필요합니다.")),
        }
    }
    /// One Pulse Mode: at the next update event the counter stops at 0 (CEN cleared); a PWM1 output is then at its
    /// CNT < CCR level. The update interrupt of that event still comes.
    fn one_pulse(&self, m: &Rc<Machine>, s: &Rc<St>, generation: f64) -> R<()> {
        let (u, cycle) = (s.phase(m.micro_time.get())?, s.cycle()?);
        let (s, f1) = (s.clone(), self.f1);
        let at = m.micro_time.get() / 1000.0 + ((cycle - u) * 1000.0 / s.hz()?).max(0.000_001);
        m.native_event(
            at,
            Rc::new(move |m| {
                if generation != s.generation.get() || !s.active.get() {
                    return Ok(());
                }
                if s.base_it.get() {
                    update_job(m, &s, f1, false)?;
                }
                s.generation.set(s.generation.get() + 1.0);
                s.value.set(0.0);
                s.updates.set(0.0);
                s.at.set(m.micro_time.get());
                s.base.set(false);
                s.base_it.set(false);
                let channels: Vec<Rc<Ch>> =
                    s.channels.borrow().iter().map(|(_, c)| c.clone()).collect();
                for c in channels {
                    if !c.active.get() {
                        continue;
                    }
                    c.active.set(false);
                    c.generation.set(c.generation.get() + 1.0);
                    if let (Kind::Pwm, Some(pin)) = (c.kind, &c.pin) {
                        digital(m, pin, f64::from(u8::from(c.pulse.get() > 0.0)))?;
                    }
                }
                s.active.set(false);
                Ok(())
            }),
        )
    }
    fn schedule(&self, m: &Rc<Machine>, s: &Rc<St>) -> R<()> {
        s.generation.set(s.generation.get() + 1.0);
        let generation = s.generation.get();
        if s.one_pulse.get() && s.active.get() && s.period()? > 1.0 {
            return self.one_pulse(m, s, generation);
        }
        if !s.base_it.get() || s.period()? == 1.0 {
            return Ok(());
        }
        // Update events at overflow, and also at underflow in center-aligned mode (so every ARR ticks there).
        let (u, cycle, arr) = (s.phase(m.micro_time.get())?, s.cycle()?, s.arr()?);
        let center = s.count == Count::Center;
        let step = if center { arr } else { cycle };
        let next = if center && u < arr { arr } else { cycle };
        let rep = s.repetition + 1.0;
        let hz = s.hz()?;
        let ms = ((next - u) + (rep - 1.0) * step) * 1000.0 / hz;
        let full = rep * step * 1000.0 / hz;
        if full < 0.1 || full > 3_600_000.0 {
            return fail(format!("{}: 인터럽트 주기 범위 0.1~3600000 ms", s.id));
        }
        m.native_event(
            m.micro_time.get() / 1000.0 + ms.max(0.000_001),
            update_fire(s.clone(), self.f1, generation, full),
        )
    }
    /// The channel's own pin; None when only its complementary pin (CHxN) is assigned.
    fn main_pin(&self, m: &Machine, s: &St, n: f64) -> R<Option<Rc<str>>> {
        let function = format!("{}_CH{}", s.id, js_number(n));
        let has = |f: &str| abi::host_fn(m, "tim.hasPin", &[text(f)]).map(|v| v.truthy());
        if has(&function)? || !has(&format!("{function}N"))? {
            return pin_for(m, &function).map(Some);
        }
        Ok(None)
    }
    fn notify(
        &self,
        m: &Rc<Machine>,
        s: &Rc<St>,
        key: f64,
        it: bool,
        live: Rc<dyn Fn() -> bool>,
    ) -> R<()> {
        if !it {
            return Ok(());
        }
        channel_job(
            m,
            &timer_cc_irq(&s.id, self.f1),
            format!("{}:capture:{}", s.id, js_number(key)),
            "HAL_TIM_IC_CaptureCallback",
            s.clone(),
            key,
            live,
        )
    }
    /// The pins of the timers that watch them: the encoder's two inputs and the input capture channels.
    pub fn observe(&self, m: &Rc<Machine>, us: f64) -> R<()> {
        let states: Vec<Rc<St>> = self
            .states
            .borrow()
            .iter()
            .map(|(_, s)| s.clone())
            .collect();
        for s in states {
            if !s.active.get() {
                continue;
            }
            if s.encoder && s.encoder_active.get() {
                let a = read_pin(m, &pin_for(m, &format!("{}_CH1", s.id))?)?;
                let b = read_pin(m, &pin_for(m, &format!("{}_CH2", s.id))?)?;
                let (next, prev) = (a * 2.0 + b, s.previous.get());
                s.previous.set(next);
                if prev.is_nan() || prev == next || s.period()? == 1.0 {
                    continue;
                }
                let changed = to_int32(prev) ^ to_int32(next);
                let mode = s.encoder_mode;
                let allowed =
                    mode == 3.0 || (mode == 1.0 && changed == 2) || (mode == 2.0 && changed == 1);
                let delta = if allowed {
                    QUADRATURE[(prev * 4.0 + next) as usize & 15]
                } else {
                    0.0
                };
                if delta != 0.0 {
                    s.value.set(wrap(s.value.get() + delta, s.period()?));
                    s.at.set(us);
                    s.down.set(delta < 0.0);
                    let key = if changed == 2 { 0.0 } else { 4.0 };
                    // The channel of an encoder is what the encoder is at this moment.
                    let (was_active, state) = (s.encoder_active.get(), s.clone());
                    let live: Rc<dyn Fn() -> bool> =
                        Rc::new(move || was_active && state.encoder_active.get());
                    self.notify(m, &s, key, s.encoder_it.get(), live)?;
                }
            } else {
                let channels: Vec<(f64, Rc<Ch>)> = s.channels.borrow().clone();
                for (key, c) in channels {
                    if !c.active.get() || c.kind != Kind::Ic {
                        continue;
                    }
                    let Some(pin) = &c.pin else {
                        continue;
                    };
                    let (now, old) = (read_pin(m, pin)?, c.previous.get());
                    c.previous.set(now);
                    let polarity = c.polarity.get();
                    let edge = polarity == 10.0
                        || (polarity == 0.0 && now != 0.0)
                        || (polarity == 2.0 && now == 0.0);
                    if now == old || !edge {
                        continue;
                    }
                    c.edges.set(c.edges.get() + 1.0);
                    if c.edges.get() % c.divider != 0.0 {
                        continue;
                    }
                    c.captured.set(s.counter(us)?);
                    let (channel, state) = (c.clone(), s.clone());
                    let live: Rc<dyn Fn() -> bool> = Rc::new(move || {
                        channel.active.get() && !(state.encoder && !state.encoder_active.get())
                    });
                    self.notify(m, &s, key, c.it.get(), live)?;
                }
            }
        }
        Ok(())
    }
    fn outputs(&self, m: &Rc<Machine>, s: &Rc<St>) -> R<()> {
        let channels: Vec<(f64, Rc<Ch>)> = s.channels.borrow().clone();
        for (key, ch) in channels {
            match ch.kind {
                Kind::Pwm => self.pwm(m, s, &ch)?,
                Kind::Oc => self.oc(m, s, &ch, key)?,
                Kind::Ic => {}
            }
        }
        Ok(())
    }
    /// Output compare: the pin shows OCxREF xor CH Polarity. Toggle on match is a square wave (drawn like PWM);
    /// Active / Inactive on match change the level at the next match; the interrupt calls
    /// HAL_TIM_OC_DelayElapsedCallback per match.
    fn oc(&self, m: &Rc<Machine>, s: &Rc<St>, ch: &Rc<Ch>, key: f64) -> R<()> {
        ch.generation.set(ch.generation.get() + 1.0);
        let generation = ch.generation.get();
        let pin = ch.pin.clone();
        let pol = if ch.polarity.get() != 0.0 { 1.0 } else { 0.0 };
        // `main`: the channel's own output is driven (started, and it has a pin); the complementary one may run alone.
        let main = ch.active.get() && pin.is_some();
        if let Some(pin) = &pin {
            call(m, "pinMode", &[Value::Str(pin.clone()), text("OUTPUT")])?;
        }
        if ch.mode == 80.0 {
            ch.reference.set(1.0);
        } else if ch.mode == 64.0 {
            ch.reference.set(0.0);
        }
        if let (Some(pin), false) = (&pin, ch.active.get()) {
            digital(m, pin, 0.0)?;
        }
        let n_pin = ch.n_pin.borrow().clone();
        if !ch.active.get() && !ch.n_active.get() {
            if let Some(n) = &n_pin {
                digital(m, n, 0.0)?;
            }
            return Ok(());
        }
        let matches = s.match_phases(ch.pulse.get())?;
        let (cycle, hz) = (s.cycle()?, s.hz()?);
        let level = |reference: f64| {
            if (reference != 0.0) != (pol != 0.0) {
                1.0
            } else {
                0.0
            }
        };
        let square = ch.mode == 48.0 && !matches.is_empty();
        let f = hz / cycle * matches.len() as f64 / 2.0;
        let high = if matches.len() == 2 {
            (matches[1] - matches[0]) / cycle
        } else {
            0.5
        };
        if square {
            if f > 2000.0 {
                return fail(format!("{} {}: 회로 시뮬레이터의 토글 출력은 2000 Hz까지입니다 (현재 {} Hz). Prescaler/Period를 키우거나 펌웨어 에뮬레이터로 실행하세요.", s.id, pin.as_deref().unwrap_or("null"), js_number(f.round())));
            }
            if let (true, Some(pin)) = (main, &pin) {
                wave(m, pin, f, if pol != 0.0 { 1.0 - high } else { high })?;
            }
        } else if let (true, Some(pin)) = (main, &pin) {
            digital(m, pin, level(ch.reference.get()))?;
        }
        // Complementary output (HAL_TIMEx_OCN_Start): the inverse of the channel's output.
        if let Some(n) = &n_pin {
            call(m, "pinMode", &[Value::Str(n.clone()), text("OUTPUT")])?;
            if !ch.n_active.get() {
                digital(m, n, 0.0)?;
            } else if square {
                wave(m, n, f, if pol != 0.0 { high } else { 1.0 - high })?;
            } else {
                digital(m, n, 1.0 - level(ch.reference.get()))?;
            }
        }
        let settle = (ch.mode == 16.0 && ch.reference.get() == 0.0)
            || (ch.mode == 32.0 && ch.reference.get() != 0.0);
        if matches.is_empty() || (!settle && !ch.it.get()) {
            return Ok(());
        }
        let each = cycle / matches.len() as f64 * 1000.0 / hz;
        if ch.it.get() && (each < 0.1 || each > 3_600_000.0) {
            return fail(format!(
                "{}: 출력 비교 인터럽트 주기 범위 0.1~3600000 ms",
                s.id
            ));
        }
        let u = s.phase(m.micro_time.get())?;
        let found = matches.iter().position(|x| *x > u + 1e-9);
        let next = match found {
            Some(i) => matches[i],
            None => matches[0] + cycle,
        };
        let fire = OcFire {
            s: s.clone(),
            ch: ch.clone(),
            generation,
            pin,
            pol,
            main,
            matches,
            cycle,
            hz,
            key,
            f1: self.f1,
        };
        m.native_event(
            m.micro_time.get() / 1000.0 + ((next - u) * 1000.0 / hz).max(0.000_001),
            fire.event(found.unwrap_or(0)),
        )
    }
    fn pwm(&self, m: &Rc<Machine>, s: &Rc<St>, c: &Rc<Ch>) -> R<()> {
        // Center-aligned PWM runs at timer clock / 2*ARR with duty CCR / ARR.
        let period = s.period()?;
        let hz = s.hz()? / s.cycle()?;
        let span = if s.count == Count::Center {
            s.arr()?.max(1.0)
        } else {
            period
        };
        if let Some(pin) = &c.pin {
            call(m, "pinMode", &[Value::Str(pin.clone()), text("OUTPUT")])?;
        }
        // Complementary output (TIMx_CHnN, HAL_TIMEx_PWMN_Start): the inverse of the channel's PWM; dead time is not
        // drawn.
        let n_pin = c.n_pin.borrow().clone();
        if let Some(n) = &n_pin {
            call(m, "pinMode", &[Value::Str(n.clone()), text("OUTPUT")])?;
            if c.n_active.get() && period > 1.0 && hz <= 2000.0 {
                wave(m, n, hz, 1.0 - (c.pulse.get() / span).min(1.0))?;
            } else {
                digital(m, n, 0.0)?;
            }
        }
        let Some(pin) = &c.pin else {
            return Ok(());
        };
        if c.active.get() && period > 1.0 {
            // The circuit simulator models PWM up to 2 kHz; ARM builds on the emulator or board have no such limit.
            if hz > 2000.0 {
                return fail(format!("{} {pin}: 회로 시뮬레이터의 PWM은 2000 Hz까지입니다 (현재 {} Hz). Prescaler/Period를 키우거나 펌웨어 에뮬레이터로 실행하세요.", s.id, js_number(hz.round())));
            }
            wave(m, pin, hz, (c.pulse.get() / span).min(1.0))
        } else if c.active.get() {
            digital(
                m,
                pin,
                f64::from(u8::from(s.counter(m.micro_time.get())? < c.pulse.get())),
            )
        } else {
            digital(m, pin, 0.0)
        }
    }
    /// What `call` of the JavaScript adapter did: None for a name that is not a timer's.
    pub fn call(&self, m: &Rc<Machine>, name: &str, args: &[Value]) -> R<Option<Value>> {
        if !name.starts_with("HAL_TIM") && !name.starts_with("__HAL_TIM") {
            return Ok(None);
        }
        let arg = |i: usize| args.get(i).cloned().unwrap_or(Value::Undefined);
        let (a, b, c) = (arg(0), arg(1), arg(2));
        let s = self.get(m, &a)?;
        let us = m.micro_time.get();
        let zero = Ok(Some(num(0.0)));
        let pointed = |ptr: &Value| m.get(&m.pointer_cell(ptr.clone(), &num(0.0))?);
        let id = s.id.clone();
        match name {
            "HAL_TIM_ConfigClockSource" => {
                if !is(&field(&pointed(&b)?, "ClockSource")?, 0.0) {
                    return fail(format!("{id}: 내부 클록만 지원합니다."));
                }
                return zero;
            }
            "HAL_TIMEx_MasterConfigSynchronization" => {
                let cfg = pointed(&b)?;
                let trgo = field(&cfg, "MasterOutputTrigger")?;
                if !(is(&trgo, 0.0) || is(&trgo, 16.0) || is(&trgo, 32.0))
                    || truthy(&field(&cfg, "MasterSlaveMode")?)
                {
                    let names = abi::host_fn(m, "tim.trgoNames", &[])?.text();
                    return fail(format!(
                        "{id}: TRGO는 {names}, MasterSlaveMode는 DISABLE만 지원합니다."
                    ));
                }
                s.trgo.set(raw(&trgo));
                return zero;
            }
            "HAL_TIM_MspPostInit" | "HAL_TIM_IRQHandler" => return zero,
            "HAL_TIM_OnePulse_Init" => {
                if s.encoder {
                    return fail(format!(
                        "{id}: 엔코더 모드에서는 One Pulse Mode를 쓰지 않습니다."
                    ));
                }
                if !(is(&b, 0.0) || is(&b, 8.0)) {
                    return fail("HAL_TIM_OnePulse_Init: TIM_OPMODE_SINGLE 또는 TIM_OPMODE_REPETITIVE입니다.");
                }
                if s.active.get() {
                    return fail(format!(
                        "{id}: 타이머를 정지한 뒤 One Pulse Mode를 설정하세요."
                    ));
                }
                s.one_pulse.set(is(&b, 8.0));
                return zero;
            }
            "HAL_TIMEx_ConfigBreakDeadTime" => {
                if !is_advanced_timer(&id) {
                    return fail(format!(
                        "{id}: Break / Dead Time은 고급 타이머 TIM1/TIM8에만 있습니다."
                    ));
                }
                let cfg = pointed(&b)?;
                let dead = integer(
                    &field(&cfg, "DeadTime")?,
                    0.0,
                    255.0,
                    &format!("{id} DeadTime"),
                )?;
                if truthy(&field(&cfg, "BreakState")?) {
                    return fail(format!("{id}: 내장 해석기는 Break 입력을 지원하지 않습니다(TIM_BREAK_DISABLE). ARM GCC 시뮬레이터로 실행하세요."));
                }
                if dead != 0.0 && !s.dead_noted.get() {
                    s.dead_noted.set(true);
                    abi::host_fn(m, "warn", &[text(&format!("[{id}] Dead Time {}: 내장 해석기는 상보 출력의 데드타임 구간을 그리지 않습니다(ARM GCC 시뮬레이터에서 확인).", js_number(dead)))])?;
                }
                return zero;
            }
            "HAL_TIMEx_PWMN_Start"
            | "HAL_TIMEx_PWMN_Stop"
            | "HAL_TIMEx_OCN_Start"
            | "HAL_TIMEx_OCN_Stop" => {
                if !is_advanced_timer(&id) {
                    return fail(format!(
                        "{id}: 상보 출력(CHxN)은 고급 타이머 TIM1/TIM8에만 있습니다."
                    ));
                }
                integer(&num(raw(&b) / 4.0), 0.0, 2.0, "TIM 상보 채널(CH1N~CH3N)")?;
                let ch = s.channel(&b)?;
                let pwm = name.contains("PWMN");
                if ch.kind == Kind::Ic || ch.kind != if pwm { Kind::Pwm } else { Kind::Oc } {
                    return fail(format!(
                        "{id}: {name}은 {} 채널에 씁니다.",
                        if pwm { "PWM" } else { "출력 비교" }
                    ));
                }
                let n = pin_for(m, &format!("{id}_CH{}N", js_number(raw(&b) / 4.0 + 1.0)))?;
                *ch.n_pin.borrow_mut() = Some(n);
                ch.n_active.set(name.ends_with("_Start"));
                s.freeze(us)?;
                // The complementary output runs with the counter even when the main output (CHx) is not started.
                if ch.n_active.get() && !ch.active.get() {
                    ch.n_runs.set(true);
                } else if !ch.n_active.get() && ch.n_runs.get() {
                    ch.n_runs.set(false);
                }
                s.sync_active(us)?;
                if ch.kind == Kind::Pwm {
                    self.pwm(m, &s, &ch)?;
                } else {
                    self.oc(m, &s, &ch, raw(&b))?;
                }
                return zero;
            }
            "__HAL_TIM_GET_COUNTER" => return Ok(Some(num(s.counter(us)?))),
            "__HAL_TIM_GET_FLAG" | "__HAL_TIM_CLEAR_FLAG" | "__HAL_TIM_CLEAR_IT" => {
                if !is(&b, 1.0) {
                    return fail(format!("{name}: 내장 해석기는 Update 플래그(TIM_FLAG_UPDATE / TIM_IT_UPDATE)만 지원합니다. 다른 플래그는 ARM GCC 빌드로 실행하세요."));
                }
                if name == "__HAL_TIM_GET_FLAG" {
                    return Ok(Some(num(f64::from(u8::from(s.updates_at(us)? > 0.0)))));
                }
                s.freeze(us)?;
                s.updates.set(0.0);
                return zero;
            }
            "__HAL_TIM_IS_TIM_COUNTING_DOWN" => {
                return Ok(Some(num(f64::from(u8::from(s.counting_down(us)?)))))
            }
            "__HAL_TIM_SET_COUNTER" => {
                let v = integer(&b, 0.0, s.max, "TIM counter")?;
                let (arr, cycle, down) = (s.arr()?, s.cycle()?, s.counting_down(us)?);
                s.updates.set(s.updates_at(us)?);
                s.value
                    .set(if s.encoder || s.count == Count::Up || s.period()? == 1.0 {
                        v
                    } else if s.count == Count::Down {
                        wrap(arr - v, cycle)
                    } else if down && v > 0.0 {
                        wrap(2.0 * arr - v, cycle)
                    } else {
                        wrap(v, cycle)
                    });
                s.at.set(us);
                self.schedule(m, &s)?;
                self.outputs(m, &s)?;
                return zero;
            }
            "__HAL_TIM_GET_AUTORELOAD" => return Ok(Some(num(s.period()? - 1.0))),
            "__HAL_TIM_SET_AUTORELOAD" | "__HAL_TIM_SET_PRESCALER" => {
                s.freeze(us)?;
                let key = if name.ends_with("AUTORELOAD") {
                    "Period"
                } else {
                    "Prescaler"
                };
                let value = integer(&b, 0.0, if key == "Period" { s.max } else { 65535.0 }, key)?;
                if let Value::Struct(init) = &s.init {
                    if let Some(cell) = init.field(key) {
                        *cell.value.borrow_mut() = num(value);
                    }
                }
                if s.period()? > 1.0 {
                    let by = if s.encoder { s.period()? } else { s.cycle()? };
                    s.value.set(s.value.get() % by);
                }
                self.schedule(m, &s)?;
                self.outputs(m, &s)?;
                return zero;
            }
            "HAL_TIM_Base_Start"
            | "HAL_TIM_Base_Stop"
            | "HAL_TIM_Base_Start_IT"
            | "HAL_TIM_Base_Stop_IT" => {
                if s.encoder {
                    return fail(format!("{id}: 엔코더 Start/Stop을 사용하세요."));
                }
                let (start, it) = (name.contains("_Start"), name.ends_with("_IT"));
                let flag = if it { &s.base_it } else { &s.base };
                if start && flag.get() {
                    return Ok(Some(num(2.0)));
                }
                s.freeze(us)?;
                flag.set(start);
                s.sync_active(us)?;
                self.schedule(m, &s)?;
                return zero;
            }
            _ => {}
        }
        let channel_name = name.starts_with("HAL_TIM_PWM_")
            || name.starts_with("HAL_TIM_OC_")
            || name.starts_with("HAL_TIM_IC_")
            || name.starts_with("__HAL_TIM_SET_COMPARE")
            || name.starts_with("__HAL_TIM_GET_COMPARE")
            || name.starts_with("HAL_TIM_ReadCapturedValue")
            || name.starts_with("HAL_TIM_Encoder_")
            || name.starts_with("__HAL_TIM_SET_CAPTUREPOLARITY");
        if is_basic_timer(&id) && channel_name {
            return fail(format!("{id}: 기본 타이머에는 채널이 없습니다({name})."));
        }
        match name {
            "HAL_TIM_PWM_ConfigChannel" => {
                if s.encoder {
                    return fail("엔코더와 PWM은 같은 타이머를 공유할 수 없습니다.");
                }
                integer(&num(raw(&c) / 4.0), 0.0, 3.0, "TIM 채널")?;
                let cfg = pointed(&b)?;
                if !is(&field(&cfg, "OCMode")?, 96.0) || truthy(&field(&cfg, "OCPolarity")?) {
                    return fail("PWM: 내장 해석기는 PWM1 active high만 지원합니다. PWM2·Low 극성은 ARM GCC 시뮬레이터로 실행하세요.");
                }
                let pulse = integer(&field(&cfg, "Pulse")?, 0.0, s.max, "PWM compare")?;
                let pin = self.main_pin(m, &s, raw(&c) / 4.0 + 1.0)?;
                s.set_channel(raw(&c), Ch::new(Kind::Pwm, pulse, pin));
                zero
            }
            "HAL_TIM_OC_ConfigChannel" => {
                if s.encoder {
                    return fail("엔코더와 출력 비교는 같은 타이머를 공유할 수 없습니다.");
                }
                integer(&num(raw(&c) / 4.0), 0.0, 3.0, "TIM 채널")?;
                let cfg = pointed(&b)?;
                let (mode, polarity) = (field(&cfg, "OCMode")?, field(&cfg, "OCPolarity")?);
                let known = [0.0, 16.0, 32.0, 48.0, 64.0, 80.0]
                    .iter()
                    .any(|v| is(&mode, *v));
                if !known || !(is(&polarity, 0.0) || is(&polarity, 2.0)) {
                    return fail("출력 비교: OCMode는 TIMING·ACTIVE·INACTIVE·TOGGLE·FORCED_ACTIVE·FORCED_INACTIVE, CH Polarity는 HIGH·LOW를 지원합니다. PWM 모드는 HAL_TIM_PWM_ConfigChannel을 쓰세요.");
                }
                let old = s
                    .channels
                    .borrow()
                    .iter()
                    .find(|(k, _)| *k == raw(&c))
                    .map(|(_, ch)| ch.clone());
                if old.as_ref().is_some_and(|o| o.active.get()) {
                    return fail(format!("{id}: 채널을 정지한 뒤 설정하세요."));
                }
                let pulse = integer(&field(&cfg, "Pulse")?, 0.0, s.max, "Output compare Pulse")?;
                let mut ch = Ch::new(Kind::Oc, pulse, self.main_pin(m, &s, raw(&c) / 4.0 + 1.0)?);
                ch.mode = raw(&mode);
                ch.polarity.set(raw(&polarity));
                ch.reference.set(old.map_or(0.0, |o| o.reference.get()));
                s.set_channel(raw(&c), ch);
                zero
            }
            "HAL_TIM_IC_ConfigChannel" => {
                if s.encoder {
                    return fail("엔코더와 입력 캡처는 같은 타이머를 공유할 수 없습니다.");
                }
                integer(&num(raw(&c) / 4.0), 0.0, 3.0, "TIM 채널")?;
                let cfg = pointed(&b)?;
                let get = |key: &str| field(&cfg, key);
                let (polarity, prescaler) = (get("ICPolarity")?, get("ICPrescaler")?);
                let ok = [0.0, 2.0, 10.0].iter().any(|v| is(&polarity, *v))
                    && is(&get("ICSelection")?, 1.0)
                    && [0.0, 4.0, 8.0, 12.0].iter().any(|v| is(&prescaler, *v))
                    && is(&get("ICFilter")?, 0.0);
                if !ok {
                    return fail("입력 캡처: direct TI, DIV1/2/4/8, filter 0을 지원합니다.");
                }
                let pin = pin_for(m, &format!("{id}_CH{}", js_number(raw(&c) / 4.0 + 1.0)))?;
                let mut ch = Ch::new(Kind::Ic, f64::NAN, Some(pin));
                ch.polarity.set(raw(&polarity));
                ch.divider = 2f64.powf(raw(&prescaler) / 4.0);
                ch.captured.set(0.0);
                s.set_channel(raw(&c), ch);
                zero
            }
            "HAL_TIM_PWM_Start"
            | "HAL_TIM_PWM_Stop"
            | "HAL_TIM_PWM_Start_IT"
            | "HAL_TIM_PWM_Stop_IT"
            | "HAL_TIM_OC_Start"
            | "HAL_TIM_OC_Stop"
            | "HAL_TIM_OC_Start_IT"
            | "HAL_TIM_OC_Stop_IT"
            | "HAL_TIM_IC_Start"
            | "HAL_TIM_IC_Stop"
            | "HAL_TIM_IC_Start_IT"
            | "HAL_TIM_IC_Stop_IT"
            | "__HAL_TIM_SET_COMPARE"
            | "__HAL_TIM_GET_COMPARE"
            | "HAL_TIM_ReadCapturedValue"
            | "__HAL_TIM_SET_CAPTUREPOLARITY" => {
                let ch = s.channel(&b)?;
                let or = |first: f64, second: f64| if first.is_nan() { second } else { first };
                match name {
                    "HAL_TIM_ReadCapturedValue" => {
                        return Ok(Some(num(or(ch.captured.get(), ch.pulse.get()))));
                    }
                    "__HAL_TIM_GET_COMPARE" => {
                        return Ok(Some(num(or(ch.pulse.get(), ch.captured.get()))))
                    }
                    "__HAL_TIM_SET_CAPTUREPOLARITY" => {
                        if !(is(&c, 0.0) || is(&c, 2.0) || is(&c, 10.0)) || ch.kind != Kind::Ic {
                            return fail("입력 캡처 polarity를 확인하세요.");
                        }
                        ch.polarity.set(raw(&c));
                        return zero;
                    }
                    "__HAL_TIM_SET_COMPARE" => {
                        if ch.kind == Kind::Ic {
                            return fail("PWM 또는 출력 비교 채널이 필요합니다.");
                        }
                        ch.pulse.set(integer(&c, 0.0, s.max, "Compare")?);
                    }
                    _ => {
                        if !name.contains(&format!("_{}_", ch.kind.name())) {
                            return fail("타이머 채널 모드가 다릅니다.");
                        }
                        if ch.kind == Kind::Pwm && name.ends_with("_IT") {
                            return fail("PWM 완료 인터럽트는 지원하지 않습니다.");
                        }
                        let start = name.contains("_Start");
                        if start && ch.active.get() {
                            return Ok(Some(num(2.0)));
                        }
                        s.freeze(us)?;
                        ch.active.set(start);
                        ch.it.set(name.ends_with("_IT"));
                        if let (Kind::Ic, Some(pin)) = (ch.kind, &ch.pin) {
                            ch.previous.set(read_pin(m, pin)?);
                            ch.edges.set(0.0);
                        }
                    }
                }
                s.sync_active(us)?;
                if s.one_pulse.get() {
                    self.schedule(m, &s)?;
                }
                match ch.kind {
                    Kind::Pwm => self.pwm(m, &s, &ch)?,
                    Kind::Oc => self.oc(m, &s, &ch, raw(&b))?,
                    Kind::Ic => {}
                }
                zero
            }
            "HAL_TIM_Encoder_Start"
            | "HAL_TIM_Encoder_Stop"
            | "HAL_TIM_Encoder_Start_IT"
            | "HAL_TIM_Encoder_Stop_IT" => {
                if !s.encoder || !is(&b, 60.0) {
                    return fail("엔코더 초기화 후 TIM_CHANNEL_ALL을 사용하세요.");
                }
                let start = name.contains("_Start");
                if start && s.encoder_active.get() {
                    return Ok(Some(num(2.0)));
                }
                s.encoder_active.set(start);
                s.encoder_it.set(name.ends_with("_IT"));
                let a_level = read_pin(m, &pin_for(m, &format!("{id}_CH1"))?)?;
                let b_level = read_pin(m, &pin_for(m, &format!("{id}_CH2"))?)?;
                s.previous.set(a_level * 2.0 + b_level);
                s.sync_active(us)?;
                zero
            }
            _ => Ok(None),
        }
    }
    /// What the JavaScript adapters that work with a timer ask of its state (hal.js for the ADC trigger, hal-dac.js,
    /// hal-dma.js): 1 active, 2 TRGO, 3 the repetition counter, 4 the period, 5 the counting frequency.
    pub fn state_value(&self, id: &str, which: u32) -> R<Value> {
        let Some(s) = self.state(id) else {
            return Ok(Value::Undefined);
        };
        Ok(match which {
            0 => Value::Bool(true),
            1 => Value::Bool(s.active.get()),
            2 => {
                if s.trgo.get().is_nan() {
                    Value::Undefined
                } else {
                    num(s.trgo.get())
                }
            }
            3 => num(s.repetition),
            4 => num(s.period()?),
            _ => num(s.hz()?),
        })
    }
    /// A channel's value for those adapters: 0 kind, 1 active, 2 interrupt, 3 pulse, 4 pin.
    pub fn channel_value(&self, id: &str, key: &Value, which: u32) -> R<Value> {
        let Some(s) = self.state(id) else {
            return fail(format!("{id}: 타이머 초기화가 필요합니다."));
        };
        let ch = s.channel(key)?;
        Ok(match which {
            0 => text(ch.kind.name()),
            1 => Value::Bool(ch.active.get()),
            2 => Value::Bool(ch.it.get()),
            3 => {
                if ch.pulse.get().is_nan() {
                    Value::Undefined
                } else {
                    num(ch.pulse.get())
                }
            }
            _ => ch.pin.clone().map_or(Value::Null, Value::Str),
        })
    }
    pub fn channel_set(&self, id: &str, key: &Value, which: u32, value: &Value) -> R<()> {
        let Some(s) = self.state(id) else {
            return Ok(());
        };
        let ch = s.channel(key)?;
        match which {
            1 => ch.active.set(value.truthy()),
            2 => ch.it.set(value.truthy()),
            3 => ch.pulse.set(raw(value)),
            _ => {}
        }
        Ok(())
    }
    /// freeze (0), syncActive (1) and pwm (2: of the channel `key`) for those adapters.
    pub fn state_do(&self, m: &Rc<Machine>, id: &str, which: u32, key: &Value) -> R<()> {
        let Some(s) = self.state(id) else {
            return Ok(());
        };
        match which {
            0 => s.freeze(m.micro_time.get()),
            1 => s.sync_active(m.micro_time.get()),
            _ => {
                let ch = s.channel(key)?;
                self.pwm(m, &s, &ch)
            }
        }
    }
}
/// The update interrupt's job: HAL_TIM_PeriodElapsedCallback (`check`: only while the update interrupt is still on).
fn update_job(m: &Rc<Machine>, s: &Rc<St>, f1: bool, check: bool) -> R<()> {
    let state = s.clone();
    m.native_job(
        "tim.queue",
        &timer_irq(&s.id, f1),
        &format!("{}:update", s.id),
        Rc::new(move |m| {
            let (m, s) = (m.clone(), state.clone());
            Box::pin(async move {
                if check && !s.base_it.get() {
                    return Ok(Value::Undefined);
                }
                let name: Rc<str> = Rc::from("HAL_TIM_PeriodElapsedCallback");
                if m.program.functions.contains_key(&name) {
                    return invoke(&m, name, vec![s.ptr.clone()]).await;
                }
                Ok(num(0.0))
            })
        }),
    )
}
fn update_fire(s: Rc<St>, f1: bool, generation: f64, full: f64) -> NativeEvent {
    Rc::new(move |m| {
        if generation != s.generation.get() || !s.base_it.get() {
            return Ok(());
        }
        update_job(m, &s, f1, true)?;
        m.native_event(
            m.micro_time.get() / 1000.0 + full,
            update_fire(s.clone(), f1, generation, full),
        )
    })
}
/// The matches of an output compare channel, one event each.
#[derive(Clone)]
struct OcFire {
    s: Rc<St>,
    ch: Rc<Ch>,
    generation: f64,
    pin: Option<Rc<str>>,
    pol: f64,
    main: bool,
    matches: Vec<f64>,
    cycle: f64,
    hz: f64,
    key: f64,
    f1: bool,
}
impl OcFire {
    fn event(&self, i: usize) -> NativeEvent {
        let fire = self.clone();
        Rc::new(move |m| {
            let (s, ch) = (&fire.s, &fire.ch);
            if fire.generation != ch.generation.get() || (!ch.active.get() && !ch.n_active.get()) {
                return Ok(());
            }
            if ch.mode == 16.0 || ch.mode == 32.0 {
                let level = if ch.mode == 16.0 { 1.0 } else { 0.0 };
                if ch.reference.get() != level {
                    ch.reference.set(level);
                    let out = if (level != 0.0) != (fire.pol != 0.0) {
                        1.0
                    } else {
                        0.0
                    };
                    if let (true, Some(pin)) = (fire.main, &fire.pin) {
                        digital(m, pin, out)?;
                    }
                    let n_pin = ch.n_pin.borrow().clone();
                    if let (Some(n), true) = (&n_pin, ch.n_active.get()) {
                        digital(m, n, 1.0 - out)?;
                    }
                }
            }
            if !ch.it.get() {
                return Ok(());
            }
            let channel = ch.clone();
            channel_job(
                m,
                &timer_cc_irq(&s.id, fire.f1),
                format!("{}:oc:{}", s.id, js_number(fire.key)),
                "HAL_TIM_OC_DelayElapsedCallback",
                s.clone(),
                fire.key,
                Rc::new(move || channel.active.get()),
            )?;
            let j = (i + 1) % fire.matches.len();
            let gap = ((fire.matches[j] - fire.matches[i]) % fire.cycle + fire.cycle) % fire.cycle;
            let step = if gap == 0.0 { fire.cycle } else { gap };
            m.native_event(
                m.micro_time.get() / 1000.0 + step * 1000.0 / fire.hz,
                fire.event(j),
            )
        })
    }
}
