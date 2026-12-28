//! The functions of the board a program calls — the pins, the time, `Timer`, `DMA`, `Serial`, `<math.h>` and the
//! conversions of a sketch — and what they leave to happen later: the timed events, the pin interrupts, the periodic
//! timers, the DMA transfers and the edges of a PWM waveform. The state of the pins themselves (`gpio`) is an object the
//! circuit reads on the JavaScript side (`src/runtime.js`), reached through the `board.*` functions there.

use super::{abi, checked, exec, fail, integer, Machine, Value, R};
use crate::jsmath as math;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::task::{Context, Poll};

/// What runs when an event's time has come.
#[derive(Clone)]
pub enum Work {
    /// Nothing: the program is looked at again then (a byte that ends on the wire).
    Wake,
    /// An event of an adapter on this side (`Machine::native_event`).
    Native(u32),
    /// A function the JavaScript side keeps under this number.
    Outside(f64),
    Timer(u32),
    Dma(u32),
    Edge(Rc<Wave>),
}
struct Event {
    at: f64,
    order: f64,
    work: Work,
}
#[derive(Clone)]
struct Timer {
    period: f64,
    callback: Rc<str>,
    once: bool,
}
#[derive(Clone)]
struct Dma {
    /// `DMA.start` samples the pin into the buffer; `DMA.write` puts the buffer on the pin.
    reads: bool,
    pin: Rc<str>,
    buffer: Value,
    length: f64,
    period: f64,
    done: Option<Rc<str>>,
    index: Rc<Cell<f64>>,
}
/// A PWM pin that toggles edge by edge.
pub struct Wave {
    pin: Rc<str>,
    high: Cell<bool>,
    duty: f64,
    period: f64,
}
#[derive(Clone)]
pub enum Watcher {
    User(Rc<str>),
    /// The EXTI line of the HAL adapter, the IRQ pin of the FSP adapter.
    Exti,
    Irq,
}
struct Watch {
    id: f64,
    pin: Rc<str>,
    mode: Rc<str>,
    previous: Cell<f64>,
    pending: Cell<bool>,
    watcher: Watcher,
}
#[derive(Default)]
pub struct Board {
    events: RefCell<Vec<Event>>,
    order: Cell<f64>,
    next: Cell<u32>,
    timers: RefCell<HashMap<u32, Timer>>,
    dmas: RefCell<HashMap<u32, Dma>>,
    watches: RefCell<Vec<Rc<Watch>>>,
    watch: Cell<f64>,
    waves: RefCell<HashMap<Rc<str>, Rc<Wave>>>,
    frequencies: RefCell<HashMap<Rc<str>, f64>>,
}
impl Board {
    /// A reset of the program: nothing that waited happens any more. The numbers given out go on.
    pub fn clear(&self) {
        self.events.borrow_mut().clear();
        self.timers.borrow_mut().clear();
        self.dmas.borrow_mut().clear();
        self.watches.borrow_mut().clear();
        self.waves.borrow_mut().clear();
        self.frequencies.borrow_mut().clear();
    }
    pub fn frequency(&self, pin: &str) -> Option<f64> {
        self.frequencies.borrow().get(pin).copied()
    }
    pub fn waiting(&self) -> usize {
        self.events.borrow().len()
    }
    pub fn watching(&self) -> usize {
        self.watches.borrow().len()
    }
    pub fn watched(&self, pin: &str) -> bool {
        self.watches.borrow().iter().any(|w| &*w.pin == pin)
    }
    pub fn unwatch(&self, pin: &str) {
        self.watches.borrow_mut().retain(|w| &*w.pin != pin);
    }
    pub fn wave_off(&self, pin: &str) {
        self.waves.borrow_mut().remove(pin);
    }
    pub fn set_frequency(&self, pin: &str, hz: f64) {
        self.frequencies.borrow_mut().insert(Rc::from(pin), hz);
    }
    pub fn event(&self, at: f64, work: Work) -> R<()> {
        if self.waiting() >= 4096 {
            return fail("예약 이벤트 한도를 넘었습니다.");
        }
        let order = self.order.get() + 1.0;
        self.order.set(order);
        self.events.borrow_mut().push(Event { at, order, work });
        Ok(())
    }
    fn number(&self) -> u32 {
        let id = self.next.get() + 1;
        self.next.set(id);
        id
    }
    /// The next event: when it is due and its number (the one set first of those due at one time).
    pub fn next(&self) -> Option<(f64, f64)> {
        let events = self.events.borrow();
        let mut found: Option<&Event> = None;
        for e in events.iter() {
            if found.is_none_or(|f| e.at < f.at || e.at == f.at && e.order < f.order) {
                found = Some(e);
            }
        }
        found.map(|e| (e.at, e.order))
    }
    fn take(&self, order: f64) -> Option<Work> {
        let mut events = self.events.borrow_mut();
        let at = events.iter().position(|e| e.order == order)?;
        Some(events.swap_remove(at).work)
    }
}
fn text(s: &str) -> Value {
    Value::Str(Rc::from(s))
}
fn num(v: f64) -> Value {
    Value::Num(v)
}
fn flag(v: bool) -> f64 {
    f64::from(u8::from(v))
}
/// `Number(value)` of an argument the program gave.
fn loose(v: &Value) -> f64 {
    match v {
        Value::Num(n) => *n,
        Value::Bool(b) => flag(*b),
        Value::Null => 0.0,
        Value::Str(s) => crate::jsval::js_to_number(s),
        _ => f64::NAN,
    }
}
/// `Math.min` / `Math.max`: not a number when one of them is not, and −0 below 0.
fn least(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else if a == 0.0 && b == 0.0 {
        if a.is_sign_negative() {
            a
        } else {
            b
        }
    } else {
        a.min(b)
    }
}
fn most(a: f64, b: f64) -> f64 {
    -least(-a, -b)
}
/// `value | 0` and its unsigned form.
fn to_u32(v: f64) -> u32 {
    if !v.is_finite() {
        return 0;
    }
    v.trunc().rem_euclid(4_294_967_296.0) as u32
}
fn js_round(v: f64) -> f64 {
    let low = v.floor();
    if v - low >= 0.5 {
        low + 1.0
    } else {
        low
    }
}
/// `Math.trunc(value).toString(base).toUpperCase()`.
fn in_base(value: f64, base: u32) -> String {
    if base == 10 {
        return crate::jsval::js_number(value).to_uppercase();
    }
    let mut left = value.abs();
    let mut digits = Vec::new();
    let base = f64::from(base);
    loop {
        let digit = (left % base) as u32;
        digits.push(char::from_digit(digit, 16).unwrap_or('0'));
        left = (left / base).floor();
        if left < 1.0 {
            break;
        }
    }
    if value < 0.0 {
        digits.push('-');
    }
    digits.iter().rev().collect::<String>().to_ascii_uppercase()
}
const PIN_CALLS: [&str; 10] = [
    "pinMode",
    "digitalWrite",
    "digitalRead",
    "analogRead",
    "analogWrite",
    "analogWriteFrequency",
    "pulseIn",
    "attachInterrupt",
    "detachInterrupt",
    "digitalPinToInterrupt",
];
/// The name of a `<math.h>` function without the `f` of its float form.
fn math_name(name: &str) -> Option<&str> {
    const NAMES: [&str; 26] = [
        "sin", "cos", "tan", "asin", "acos", "atan", "atan2", "sinh", "cosh", "tanh", "sqrt",
        "cbrt", "floor", "ceil", "round", "trunc", "pow", "log", "log10", "log2", "exp", "hypot",
        "fabs", "fmin", "fmax", "fmod",
    ];
    if NAMES.contains(&name) {
        return Some(name);
    }
    name.strip_suffix('f').filter(|n| NAMES.contains(n))
}
fn math_call(name: &str, args: &[Value]) -> R<f64> {
    let numbers = args.iter().map(checked).collect::<R<Vec<f64>>>()?;
    let x = numbers.first().copied().unwrap_or(f64::NAN);
    let y = numbers.get(1).copied().unwrap_or(f64::NAN);
    if name == "fmod" {
        if y == 0.0 {
            return fail("fmod: 0으로 나눌 수 없습니다.");
        }
        return Ok(x % y);
    }
    let value = match name {
        "sin" => math::sin(x),
        "cos" => math::cos(x),
        "tan" => math::tan(x),
        "asin" => math::asin(x),
        "acos" => math::acos(x),
        "atan" => math::atan(x),
        "atan2" => math::atan2(x, y),
        "sinh" => math::sinh(x),
        "cosh" => math::cosh(x),
        "tanh" => math::tanh(x),
        "sqrt" => x.sqrt(),
        "cbrt" => math::cbrt(x),
        "floor" => x.floor(),
        "ceil" => x.ceil(),
        "round" => js_round(x),
        "trunc" => x.trunc(),
        "pow" => math::pow(x, y),
        "log" => math::log(x),
        "log10" => math::log10(x),
        "log2" => math::log2(x),
        "exp" => math::exp(x),
        "hypot" => math::hypot_all(&numbers),
        "fabs" => x.abs(),
        "fmin" => numbers.iter().copied().fold(f64::INFINITY, least),
        _ => numbers.iter().copied().fold(f64::NEG_INFINITY, most),
    };
    if !value.is_finite() {
        return fail("수학 함수 결과가 유효하지 않습니다.");
    }
    Ok(value)
}
impl Machine {
    fn now_ms(&self) -> f64 {
        self.micro_time.get() / 1000.0
    }
    /// The GPIO pin a name stands for (`D13` is `PA5`).
    pub fn pin(&self, name: &Value) -> R<Rc<str>> {
        let tables = crate::pins::shared();
        let asked = name.text();
        let pin = tables["ALIASES"][asked.as_str()].as_str().unwrap_or(&asked);
        let known = matches!(name, Value::Str(_))
            && tables["ALL_GPIO_PINS"]
                .as_array()
                .is_some_and(|all| all.iter().any(|p| p == pin));
        if !known {
            return fail(format!("GPIO 핀 이름을 확인하세요: {asked}"));
        }
        Ok(Rc::from(pin))
    }
    pub fn set_pin_mode(&self, pin: &str, mode: &str) -> R<()> {
        self.board.wave_off(pin);
        abi::host_fn(self, "board.pinMode", &[text(pin), text(mode)]).map(|_| ())
    }
    fn mode_of(&self, pin: &str) -> R<String> {
        Ok(abi::host_fn(self, "board.mode", &[text(pin)])?.text())
    }
    pub fn input_level(&self, pin: &str) -> R<f64> {
        abi::host_fn(self, "board.input", &[text(pin)]).map(|v| loose(&v))
    }
    /// Puts a level on a pin; with `average` (duty, Hz) it is a PWM output drawn by its average voltage.
    fn output(&self, pin: &str, value: f64, average: Option<(f64, f64)>) -> R<()> {
        let mut args = vec![text(pin), num(value)];
        if let Some((duty, hz)) = average {
            args.extend([num(duty), num(hz)]);
        }
        abi::host_fn(self, "board.output", &args).map(|_| ())
    }
    /// A PWM output: high for `duty` of each cycle. With the waveform option on the pin toggles edge by edge; else (and
    /// at a constant level) it has its average voltage.
    pub fn pwm(&self, pin: &str, duty: f64, hz: f64, waveform: bool) -> R<()> {
        self.board.wave_off(pin);
        if !waveform || duty <= 0.0 || duty >= 1.0 {
            let average = (duty > 0.0 && duty < 1.0).then_some((duty, hz));
            return self.output(pin, 3.3 * duty, average);
        }
        let wave = Rc::new(Wave {
            pin: Rc::from(pin),
            high: Cell::new(true),
            duty,
            period: 1000.0 / hz,
        });
        self.board
            .waves
            .borrow_mut()
            .insert(wave.pin.clone(), wave.clone());
        self.output(pin, 3.3, None)?;
        let at = self.now_ms() + wave.period * duty;
        self.board.event(at, Work::Edge(wave))
    }
    /// An edge of a pin will be told to `watcher`.
    pub fn watch_pin(&self, pin: &str, mode: &str, previous: f64, watcher: Watcher) {
        let board = &self.board;
        let mut watches = board.watches.borrow_mut();
        let at = watches.iter().position(|w| &*w.pin == pin);
        let id = at.map_or_else(|| board.watch.get() + 1.0, |i| watches[i].id);
        board.watch.set(board.watch.get().max(id));
        let watch = Rc::new(Watch {
            id,
            pin: Rc::from(pin),
            mode: Rc::from(mode),
            previous: Cell::new(previous),
            pending: Cell::new(false),
            watcher,
        });
        match at {
            Some(i) => watches[i] = watch,
            None => watches.push(watch),
        }
    }
    /// The levels of the watched pins now: an edge that is asked for waits to be told.
    pub fn poll_pins(&self) -> R<()> {
        let watches = self.board.watches.borrow().clone();
        for w in watches {
            let level = self.input_level(&w.pin)?;
            let fired = level != w.previous.get()
                && match &*w.mode {
                    "CHANGE" => true,
                    "RISING" => level != 0.0,
                    "FALLING" => level == 0.0,
                    _ => false,
                };
            w.previous.set(level);
            if fired && !w.pending.get() {
                w.pending.set(true);
                self.pin_pending.set(true);
            }
        }
        Ok(())
    }
    /// A function of the program by its name, as a callback.
    fn callback(&self, value: &Value) -> R<Rc<str>> {
        match value {
            Value::Func(name) if self.program.functions.contains_key(name) => Ok(name.clone()),
            _ => fail("사용자 함수 이름을 콜백으로 지정하세요."),
        }
    }
    /// The text `Serial.print` puts out: a number in a base or with decimals, a string, or the values as they are.
    pub fn format(&self, args: &[Value]) -> R<String> {
        let value = args.first().unwrap_or(&Value::Undefined);
        if let (Value::Num(value), Some(Value::Num(base))) = (value, args.get(1)) {
            if value.fract() == 0.0 && [2.0, 8.0, 10.0, 16.0].contains(base) {
                return Ok(in_base(*value, *base as u32));
            }
            if base.fract() == 0.0 && (0.0..=8.0).contains(base) {
                return Ok(crate::record::to_fixed(*value, *base as usize));
            }
        }
        if matches!(value, Value::Pointer(_) | Value::Array(_)) {
            let mut units = Vec::new();
            for i in 0..4096 {
                let n = self.get(&self.pointer_cell(value.clone(), &num(f64::from(i)))?)?;
                if matches!(n, Value::Num(v) if v == 0.0) {
                    return Ok(String::from_utf16_lossy(&units));
                }
                units.push(to_u32(integer(&n)?) as u16);
            }
            return fail("문자열 종료 문자가 없습니다.");
        }
        Ok(args.iter().map(Value::text).collect::<Vec<_>>().join(" "))
    }
    fn pin_call(&self, name: &str, args: &[Value]) -> R<Value> {
        let a = |i: usize| args.get(i).cloned().unwrap_or(Value::Undefined);
        let pin = self.pin(&a(0))?;
        match name {
            "pinMode" => {
                let mode = a(1).text();
                if !matches!(a(1), Value::Str(_))
                    || !["OUTPUT", "INPUT", "INPUT_PULLUP", "INPUT_PULLDOWN"]
                        .contains(&mode.as_str())
                {
                    return fail("pinMode 모드가 올바르지 않습니다.");
                }
                self.set_pin_mode(&pin, &mode)?;
            }
            "digitalWrite" => {
                self.board.wave_off(&pin);
                self.output(&pin, if a(1).truthy() { 3.3 } else { 0.0 }, None)?;
            }
            "analogWriteFrequency" => {
                let hz = checked(&a(1))?;
                if !(1.0..=2000.0).contains(&hz) {
                    return fail("PWM 주파수 범위: 1~2000 Hz");
                }
                self.board.set_frequency(&pin, hz);
            }
            "analogWrite" => {
                let duty = most(0.0, least(255.0, checked(&a(1))?)) / 255.0;
                let set = self.board.frequency(&pin);
                let hz = set.filter(|hz| *hz != 0.0).unwrap_or(500.0);
                self.pwm(&pin, duty, hz, self.waveform.get())?;
            }
            "digitalRead" => return self.input_level(&pin).map(num),
            "analogRead" => {
                let volts = loose(&abi::host_fn(self, "board.voltage", &[text(&pin)])?);
                return Ok(num(js_round(most(0.0, least(3.3, volts)) / 3.3 * 4095.0)));
            }
            "digitalPinToInterrupt" => return Ok(Value::Str(pin)),
            "attachInterrupt" => {
                let callback = self.callback(&a(1))?;
                let mode = a(2).text();
                if !matches!(a(2), Value::Str(_))
                    || !["CHANGE", "RISING", "FALLING"].contains(&mode.as_str())
                {
                    return fail("인터럽트 모드는 CHANGE/RISING/FALLING입니다.");
                }
                let level = self.input_level(&pin)?;
                self.watch_pin(&pin, &mode, level, Watcher::User(callback));
            }
            "detachInterrupt" => self.board.unwatch(&pin),
            _ => {
                let state = a(1).num().filter(|v| *v == 0.0 || *v == 1.0);
                let timeout = match args.get(2) {
                    None | Some(Value::Undefined | Value::Null) => Some(1e6),
                    Some(v) => v.num().filter(|t| (0.0..=1e7).contains(t)),
                };
                let (Some(state), Some(timeout)) = (state, timeout) else {
                    return fail("pulseIn 인수를 확인하세요.");
                };
                let mode = self.mode_of(&pin)?;
                if mode == "OUTPUT" {
                    return fail("pulseIn은 입력 핀에 사용하세요.");
                }
                if mode != "ANALOG" {
                    let args = [text(&pin), num(state), num(timeout)];
                    return abi::host_fn(self, "board.pulse", &args);
                }
            }
        }
        Ok(num(0.0))
    }
    fn start_timer(&self, args: &[Value], once: bool) -> R<Value> {
        let a = |i: usize| args.get(i).cloned().unwrap_or(Value::Undefined);
        if self.board.timers.borrow().len() >= 32 {
            return fail("타이머는 32개까지 사용할 수 있습니다.");
        }
        let period = exec::interval(&a(0), 1.0)?;
        let callback = self.callback(&a(1))?;
        let id = self.board.number();
        let timer = Timer {
            period,
            callback,
            once,
        };
        self.board.timers.borrow_mut().insert(id, timer);
        self.board.event(self.now_ms() + period, Work::Timer(id))?;
        Ok(num(f64::from(id)))
    }
    fn start_dma(&self, args: &[Value], reads: bool) -> R<Value> {
        let a = |i: usize| args.get(i).cloned().unwrap_or(Value::Undefined);
        let pin = self.pin(&a(0))?;
        let buffer = self.pointer(a(1));
        let length = integer(&a(2))?;
        let period = exec::interval(&a(3), 1.0)?;
        if !(1.0..=4096.0).contains(&length) {
            return fail("DMA 길이 범위: 1~4096");
        }
        self.pointer_cell(buffer.clone(), &num(length - 1.0))?;
        let done = match a(4) {
            Value::Undefined => None,
            callback => Some(self.callback(&callback)?),
        };
        if self.board.dmas.borrow().len() >= 8 {
            return fail("DMA 채널은 8개까지 사용할 수 있습니다.");
        }
        let id = self.board.number();
        let dma = Dma {
            reads,
            pin,
            buffer,
            length,
            period,
            done,
            index: Rc::default(),
        };
        self.board.dmas.borrow_mut().insert(id, dma);
        self.board.event(self.now_ms() + period, Work::Dma(id))?;
        Ok(num(f64::from(id)))
    }
    /// A function of the board by its name; none when it is not one of them (the adapter's then).
    pub fn board_call(&self, name: &str, args: &[Value]) -> R<Option<Value>> {
        let a = |i: usize| args.get(i).cloned().unwrap_or(Value::Undefined);
        // The number a timer or a DMA channel was started under.
        let id = || a(0).num().filter(|v| v.fract() == 0.0).map(|v| v as u32);
        if PIN_CALLS.contains(&name) {
            return self.pin_call(name, args).map(Some);
        }
        let value = match name {
            "millis" => (self.micro_time.get() / 1000.0).floor(),
            "micros" => self.micro_time.get().floor(),
            "delayMicroseconds" => {
                if self.in_callback() {
                    return fail("콜백에서 대기할 수 없습니다.");
                }
                let us = checked(&a(0))?;
                if !(0.0..=1e6).contains(&us) {
                    return fail("delayMicroseconds 범위: 0~1000000 µs");
                }
                self.micro_time.set(self.micro_time.get() + us);
                0.0
            }
            "noInterrupts" | "interrupts" => {
                self.interrupts_enabled.set(name == "interrupts");
                0.0
            }
            "Timer.every" | "Timer.after" => {
                return self.start_timer(args, name == "Timer.after").map(Some)
            }
            "Timer.cancel" => {
                if let Some(id) = id() {
                    self.board.timers.borrow_mut().remove(&id);
                }
                0.0
            }
            "DMA.start" | "DMA.write" => {
                return self.start_dma(args, name == "DMA.start").map(Some)
            }
            "DMA.busy" => flag(id().is_some_and(|id| self.board.dmas.borrow().contains_key(&id))),
            "DMA.cancel" => {
                if let Some(id) = id() {
                    self.board.dmas.borrow_mut().remove(&id);
                }
                0.0
            }
            "strcmp" | "strncmp" => {
                let units = |v: Value| -> R<Vec<u16>> {
                    Ok(self
                        .format(std::slice::from_ref(&v))?
                        .encode_utf16()
                        .collect())
                };
                let (mut x, mut y) = (units(a(0))?, units(a(1))?);
                if name == "strncmp" && !matches!(a(2), Value::Undefined) {
                    let n = loose(&a(2));
                    let n = if n.is_nan() { 0.0 } else { n };
                    for s in [&mut x, &mut y] {
                        let all = s.len() as f64;
                        let end = if n < 0.0 {
                            (all + n.trunc()).max(0.0)
                        } else {
                            n
                        };
                        s.truncate(end.min(all) as usize);
                    }
                }
                match x.cmp(&y) {
                    std::cmp::Ordering::Equal => 0.0,
                    std::cmp::Ordering::Less => -1.0,
                    std::cmp::Ordering::Greater => 1.0,
                }
            }
            "Serial.begin" => 0.0,
            "Serial.println" | "Serial.print" => {
                abi::host_fn(self, "board.print", &[text(&self.format(args)?)])?;
                0.0
            }
            "Serial.available" => return abi::host_fn(self, "board.available", &[]).map(Some),
            "Serial.read" => return abi::host_fn(self, "board.read", &[]).map(Some),
            "Serial.write" => {
                let out = match a(0) {
                    Value::Num(v) => char::from((to_u32(v) & 255) as u8).to_string(),
                    other => other.text(),
                };
                abi::host_fn(self, "board.print", &[text(&out)])?;
                1.0
            }
            "constrain" => most(loose(&a(1)), least(loose(&a(2)), loose(&a(0)))),
            "map" => {
                let v = [0, 1, 2, 3, 4].map(|i| loose(&a(i)));
                let same = match (a(1), a(2)) {
                    (Value::Num(x), Value::Num(y)) => x == y,
                    (Value::Undefined, Value::Undefined) | (Value::Null, Value::Null) => true,
                    (Value::Bool(x), Value::Bool(y)) => x == y,
                    (Value::Str(x), Value::Str(y)) => x == y,
                    _ => false,
                };
                if same {
                    return fail("map 입력 범위가 0입니다.");
                }
                (v[0] - v[1]) * (v[4] - v[3]) / (v[2] - v[1]) + v[3]
            }
            "bitRead" => {
                let (value, bit) = (integer(&a(0))?, integer(&a(1))?);
                f64::from(to_u32(value) >> (to_u32(bit) & 31) & 1)
            }
            "abs" => checked(&a(0))?.abs(),
            "min" | "max" => {
                let all = args.iter().map(checked).collect::<R<Vec<f64>>>()?;
                if name == "min" {
                    all.into_iter().fold(f64::INFINITY, least)
                } else {
                    all.into_iter().fold(f64::NEG_INFINITY, most)
                }
            }
            "float" | "double" => checked(&a(0))?,
            "byte" | "char" | "uint8_t" => f64::from(to_u32(integer(&a(0))?) & 255),
            "uint16_t" => f64::from(to_u32(integer(&a(0))?) & 65535),
            "int" | "long" | "uint32_t" => integer(&a(0))?,
            "String" => return Ok(Some(text(&self.format(args)?))),
            _ => match math_name(name) {
                Some(name) => math_call(name, args)?,
                None => return Ok(None),
            },
        };
        Ok(Some(num(value)))
    }
    /// Runs a function of the program that cannot wait (a callback) to its end.
    pub fn run_callback(self: &Rc<Self>, name: &str, args: Vec<Value>) -> R<()> {
        self.atomic.set(self.atomic.get() + 1.0);
        let mut future = exec::invoke(self, Rc::from(name), args);
        let waker = abi::waker();
        let end = future.as_mut().poll(&mut Context::from_waker(&waker));
        drop(future);
        let done = match end {
            Poll::Ready(result) => result.map(|_| ()),
            Poll::Pending => {
                let asked = self.request.borrow_mut().take();
                let left = if matches!(asked, Some(super::Request::HostPending) | None) {
                    abi::host_fn(self, "board.leave", &[]).map(|_| ())
                } else {
                    Ok(())
                };
                left.and_then(|()| fail("콜백에서 대기할 수 없습니다."))
            }
        };
        self.atomic.set(self.atomic.get() - 1.0);
        done
    }
    /// The edges that wait are told, in the order the pins were given (`native`: only the adapters').
    pub fn tell_pins(self: &Rc<Self>, native: bool) -> R<()> {
        let mut last = -1.0;
        loop {
            // A callback may add, change or take away one: the list is looked at again after each.
            let next = self
                .board
                .watches
                .borrow()
                .iter()
                .find(|w| w.id > last)
                .cloned();
            let Some(w) = next else {
                return Ok(());
            };
            last = w.id;
            if !w.pending.get() || native && matches!(w.watcher, Watcher::User(_)) {
                continue;
            }
            w.pending.set(false);
            if let Watcher::User(name) = &w.watcher {
                self.run_callback(name, Vec::new())?;
                continue;
            }
            // The adapter's own work: a callback of the board like the program's (it cannot wait), except when the
            // edges are only handed over (`native`).
            let depth = self.atomic.get();
            if !native {
                self.atomic.set(depth + 1.0);
            }
            let told = self.tell_adapter(&w);
            if !native {
                self.atomic.set(self.atomic.get() - 1.0);
            }
            told?;
        }
    }
    fn tell_adapter(self: &Rc<Self>, w: &Watch) -> R<()> {
        if matches!(w.watcher, Watcher::Exti) {
            let irq = self.irq.borrow().clone();
            return irq.map_or(Ok(()), |irq| irq.edge(self, &w.pin));
        }
        let fsp = self.fsp.borrow().clone();
        fsp.map_or(Ok(()), |fsp| fsp.pin_edge(self, &w.pin))
    }
    /// The event `order` of `Board::next` happens.
    pub fn happen(self: &Rc<Self>, order: f64) -> R<()> {
        let Some(work) = self.board.take(order) else {
            return Ok(());
        };
        let board = &self.board;
        match work {
            Work::Wake => Ok(()),
            Work::Native(token) => {
                // It is taken out first: it may set others, or reset the machine.
                let run = self.natives.borrow_mut().events.remove(&token);
                run.map_or(Ok(()), |run| run(self))
            }
            Work::Outside(id) => abi::host_fn(self, "board.event", &[num(id)]).map(|_| ()),
            Work::Timer(id) => {
                let timer = board.timers.borrow().get(&id).cloned();
                let Some(timer) = timer else {
                    return Ok(());
                };
                if timer.once {
                    board.timers.borrow_mut().remove(&id);
                } else {
                    board.event(self.now_ms() + timer.period, Work::Timer(id))?;
                }
                self.run_callback(&timer.callback, Vec::new())
            }
            Work::Dma(id) => {
                let dma = board.dmas.borrow().get(&id).cloned();
                let Some(dma) = dma else {
                    return Ok(());
                };
                let cell = self.pointer_cell(dma.buffer.clone(), &num(dma.index.get()))?;
                let pin = Value::Str(dma.pin.clone());
                if dma.reads {
                    let read = self.pin_call("analogRead", &[pin])?;
                    self.set(&cell, read)?;
                } else {
                    self.pin_call("analogWrite", &[pin, self.get(&cell)?])?;
                }
                dma.index.set(dma.index.get() + 1.0);
                if dma.index.get() >= dma.length {
                    board.dmas.borrow_mut().remove(&id);
                    return match &dma.done {
                        Some(done) => self.run_callback(done, Vec::new()),
                        None => Ok(()),
                    };
                }
                board.event(self.now_ms() + dma.period, Work::Dma(id))
            }
            Work::Edge(wave) => {
                let now = board.waves.borrow().get(&wave.pin).cloned();
                if !now.is_some_and(|now| Rc::ptr_eq(&now, &wave)) {
                    return Ok(());
                }
                let high = !wave.high.get();
                wave.high.set(high);
                self.output(&wave.pin, if high { 3.3 } else { 0.0 }, None)?;
                let part = if high { wave.duty } else { 1.0 - wave.duty };
                let at = self.now_ms() + wave.period * part;
                board.event(at, Work::Edge(wave))
            }
        }
    }
}
