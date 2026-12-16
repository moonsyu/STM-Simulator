//! HAL_TIM_PWM_Start_DMA on the built-in interpreter (`src/hal-dma.js`; feature 62 stage 6): the compare values of a PWM
//! channel come from memory, one a period. A fast sequence (over 2 kHz) is the bit stream of WS2812 LEDs: a duty over
//! 50 % is a 1, a zero ends a frame (`pwm.leds`); a slow one is the pin's PWM as it goes.

use super::haldma::{Source, Stream, Widths};
use super::halwdg::field;
use super::{abi, fail, Machine, Value, R};
use std::cell::RefCell;
use std::rc::Rc;

/// The channels that play, by `TIMx:channel`.
#[derive(Default)]
pub struct Playing {
    channels: RefCell<Vec<(String, Rc<Stream>)>>,
}
struct Play {
    owner: Rc<Playing>,
    key: String,
    timer: String,
    channel: Value,
    number: u32,
    pin: String,
    handle: Value,
    ptr: Value,
    buffer: Value,
    widths: Widths,
    stream: Rc<Stream>,
    period: f64,
    us: f64,
    fast: bool,
    bits: RefCell<Vec<Value>>,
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
fn pin_call(m: &Machine, name: &str, pin: &str, value: Value) -> R<()> {
    abi::host_call(m, name, &[text(pin), value], false).map(|_| ())
}
pub fn call(m: &Rc<Machine>, name: &str, args: &[Value]) -> R<f64> {
    let arg = |i: usize| args.get(i).cloned().unwrap_or(Value::Undefined);
    let (ptr, channel) = (arg(0), arg(1));
    let tim = m.tim.borrow().clone();
    let Some(tim) = tim else {
        return fail("TIM: HAL 초기화가 필요합니다.");
    };
    let owner = m.playing.borrow().clone();
    let timer = tim.get(m, &ptr)?.id().to_string();
    let kind = tim.channel_value(&timer, &channel, 0)?.text();
    let key = format!("{timer}:{}", channel.text());
    if name == "HAL_TIM_PWM_Stop_DMA" {
        owner.channels.borrow_mut().retain(|(k, st)| {
            if *k == key {
                st.stop();
            }
            *k != key
        });
        tim.state_do(m, &timer, 0, &channel)?;
        tim.channel_set(&timer, &channel, 1, &Value::Bool(false))?;
        tim.state_do(m, &timer, 1, &channel)?;
        tim.state_do(m, &timer, 2, &channel)?;
        return Ok(0.0);
    }
    if kind != "PWM" {
        return fail("HAL_TIM_PWM_Start_DMA: PWM 채널이 필요합니다.");
    }
    if owner.channels.borrow().iter().any(|(k, _)| *k == key) {
        return Ok(2.0);
    }
    let (buffer, count) = (arg(2), raw(&arg(3)));
    if count.fract() != 0.0 || !(1.0..=65535.0).contains(&count) {
        return fail("PWM DMA 길이: 1~65535 범위의 정수가 필요합니다.");
    }
    let number = raw(&channel) as u32 / 4 + 1;
    let handle = m.get(&m.pointer_cell(ptr.clone(), &num(0.0))?)?;
    let linked = match field(&handle, "hdma")? {
        Value::Array(list) => list.at(number as usize).map(|c| c.value.borrow().clone()),
        _ => None,
    };
    let Some(linked) = linked.filter(Value::is_pointer) else {
        return fail(format!(
            "{timer}: __HAL_LINKDMA(htim, hdma[TIM_DMA_ID_CC{number}], hdma_…)가 필요합니다."
        ));
    };
    let dma = m.dma.borrow().clone();
    let Some(dma) = dma else {
        return fail(format!("{timer}: DMA를 쓸 수 없습니다."));
    };
    let wrong = format!("{timer}: hdma[CC{number}]에 DMA 핸들이 필요합니다.");
    let (dh, stream) = dma.attached(m, &linked, &timer, &wrong)?;
    dma.check(m, &dh, &stream, &format!("{timer}_CH{number}"), 64.0)?;
    let widths = dma.widths(&dh)?;
    m.buffer_check_range(&buffer, count * widths.mem, "PWM DMA 버퍼")?;
    let period = raw(&tim.state_value(&timer, 4)?);
    let hz = raw(&tim.state_value(&timer, 5)?) / period;
    let (us, fast) = (1e6 / hz, hz > 2000.0);
    let pin = tim.channel_value(&timer, &channel, 4)?.text();
    abi::host_fn(
        m,
        "pwm.line",
        &[text(&timer), num(f64::from(number)), text(&pin)],
    )?;
    tim.state_do(m, &timer, 0, &channel)?;
    tim.channel_set(&timer, &channel, 1, &Value::Bool(true))?;
    tim.channel_set(&timer, &channel, 2, &Value::Bool(false))?;
    tim.state_do(m, &timer, 1, &channel)?;
    if fast {
        pin_call(m, "pinMode", &pin, text("OUTPUT"))?;
        pin_call(m, "digitalWrite", &pin, num(0.0))?;
    }
    owner
        .channels
        .borrow_mut()
        .push((key.clone(), stream.clone()));
    let play = Rc::new(Play {
        owner,
        key,
        timer,
        channel,
        number,
        pin,
        handle,
        ptr,
        buffer,
        widths,
        stream: stream.clone(),
        period,
        us,
        fast,
        bits: RefCell::default(),
    });
    dma.start_native(m, &dh, &stream, &linked, count, us, play)
        .map(|v| raw(&v))
}
impl Play {
    /// The bits that have gathered are a frame for the LEDs on the pin.
    fn leds(&self, m: &Machine) -> R<()> {
        let bits = self.bits.take();
        if bits.is_empty() {
            return Ok(());
        }
        abi::host_fn(
            m,
            "pwm.leds",
            &[text(&self.pin), Value::Init(Rc::new(bits))],
        )
        .map(|_| ())
    }
    fn show(&self, channel: f64) {
        if let Value::Struct(s) = &self.handle {
            if let Some(cell) = s.field("Channel") {
                *cell.value.borrow_mut() = num(channel);
            }
        }
    }
}
impl Source for Play {
    fn item(&self, m: &Rc<Machine>, i: f64) -> R<()> {
        let pulse = m.buffer_read_element(&self.buffer, i, self.widths.mem)?;
        let tim = m.tim.borrow().clone();
        let Some(tim) = tim else {
            return Ok(());
        };
        tim.channel_set(&self.timer, &self.channel, 3, &num(pulse))?;
        let at = self.stream.begun() + i * self.us;
        let high = (pulse / self.period).min(1.0);
        let line = text(&format!("{}.CH{}", self.timer, self.number));
        let edge =
            |t: f64, level: f64| abi::host_fn(m, "pwm.edge", &[line.clone(), num(t), num(level)]);
        edge(at, f64::from(u8::from(high > 0.0)))?;
        if high > 0.0 && high < 1.0 {
            edge(at + high * self.us, 0.0)?;
        }
        if !self.fast {
            return tim.state_do(m, &self.timer, 2, &self.channel);
        }
        if pulse > 0.0 {
            self.bits
                .borrow_mut()
                .push(num(f64::from(u8::from(high > 0.5))));
            return Ok(());
        }
        self.leds(m)
    }
    fn done(&self, m: &Rc<Machine>) -> R<()> {
        if self.fast {
            self.leds(m)?;
        }
        if !self.stream.circular() {
            self.owner
                .channels
                .borrow_mut()
                .retain(|(k, _)| *k != self.key);
        }
        if self.fast {
            pin_call(m, "digitalWrite", &self.pin, num(0.0))?;
        }
        Ok(())
    }
    fn callback(&self, half: bool) -> (String, Vec<Value>) {
        let half = if half { "HalfCplt" } else { "" };
        (
            format!("HAL_TIM_PWM_PulseFinished{half}Callback"),
            vec![self.ptr.clone()],
        )
    }
    /// The callback sees which channel it is for.
    fn served(&self, _: bool) {
        self.show(f64::from(1u32 << (self.number - 1)));
    }
    fn after(&self) {
        self.show(0.0);
    }
}
