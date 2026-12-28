//! The CAN and I2S routes of the catalog's examples on Reserved pins (`src/catalog-peripherals.js` before the move,
//! feature 62 stage 7): I2S2 sends to an amplifier part, and the CAN of projects saved before the Pinout had CAN1 /
//! CAN2 (feature 65). CAN normal mode reports missing ACK; only explicit loopback returns a sent frame.
//!
//! The JavaScript side finds the part on the pins (`routes.part`) and shows what it got (`routes.audio`, `routes.can`).

use super::exec::{stop, Run};
use super::halbus::bytes;
use super::halcore::Core;
use super::halwdg::field;
use super::{abi, fail, Machine, Request, Value, R};
use crate::cparse::to_int32;
use crate::jsval::js_number;
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, VecDeque};
use std::rc::Rc;

const LOOPBACK: f64 = 1_073_741_824.0;
const ERROR_ACK: f64 = 32.0;
const I2S_PINS: [&str; 3] = ["PB12", "PB13", "PB15"];
const CAN_PINS: [&str; 2] = ["PB8", "PB9"];

struct Filter {
    enabled: bool,
    id: u32,
    mask: u32,
}
struct Can {
    handle: Value,
    loopback: bool,
    queue: VecDeque<(f64, Vec<f64>)>,
    /// A frame went out and nobody acknowledged it.
    unheard: bool,
    started: bool,
    filter: Option<Filter>,
    sent: f64,
}
#[derive(Default)]
pub struct Routes {
    /// The alternate function each pin was set to.
    pins: RefCell<HashMap<String, f64>>,
    can: RefCell<Option<Can>>,
    /// The handle and the rate HAL_I2S_Init was given.
    i2s: RefCell<Option<(Value, f64)>>,
    audio_clock: Cell<bool>,
}
fn num(n: f64) -> Value {
    Value::Num(n)
}
fn text(s: &str) -> Value {
    Value::Str(Rc::from(s))
}
fn list(values: &[f64]) -> Value {
    Value::Init(Rc::new(values.iter().map(|v| num(*v)).collect()))
}
fn raw(v: &Value) -> f64 {
    v.num().unwrap_or(f64::NAN)
}
fn whole(v: f64) -> bool {
    v.is_finite() && v.fract() == 0.0
}
fn at(m: &Machine, ptr: &Value) -> R<Value> {
    m.get(&m.pointer_cell(ptr.clone(), &num(0.0))?)
}
fn same(a: &Value, b: &Value) -> bool {
    matches!((a, b), (Value::Struct(a), Value::Struct(b)) if Rc::ptr_eq(a, b))
}
fn is(v: &Value, name: &str) -> bool {
    matches!(v, Value::Str(s) if &**s == name)
}
fn handle(m: &Machine, ptr: &Value, kind: &str) -> R<Value> {
    let h = at(m, ptr)?;
    let of_kind = |ty: &str| ty.strip_suffix("_HandleTypeDef") == Some(kind);
    if matches!(&h, Value::Struct(s) if of_kind(&s.ty)) {
        return Ok(h);
    }
    fail(format!("{kind} 핸들 포인터를 확인하세요."))
}
fn report(m: &Machine, protocol: &str, message: &str) -> R<()> {
    abi::host_fn(m, "bus.report", &[text(protocol), text(message)]).map(|_| ())
}
fn hex(v: f64) -> String {
    format!("0x{:x}", v as i64)
}

impl Routes {
    fn on(&self, pins: &[&str], af: f64) -> bool {
        let set = self.pins.borrow();
        pins.iter().all(|p| set.get(*p) == Some(&af))
    }
    /// Sets a Reserved pin for CAN1 or I2S2; false when this is none of theirs. `f1` answers whether
    /// __HAL_AFIO_REMAP_CAN1_2() was called on an F1.
    pub fn configure(&self, f1: Option<bool>, pin: &str, mode: f64, af: f64) -> bool {
        let af = match f1 {
            // F1: CAN1 on PB8/PB9 needs the remap; RX is an input, TX an alternate-function output.
            Some(remapped) => {
                let right = match pin {
                    "PB8" => mode == 0.0 || mode == 2.0,
                    "PB9" => mode == 2.0,
                    _ => false,
                };
                if !remapped || !right {
                    return false;
                }
                9.0
            }
            None => {
                let mine =
                    af == 9.0 && CAN_PINS.contains(&pin) || af == 5.0 && I2S_PINS.contains(&pin);
                if mode != 2.0 || !mine {
                    return false;
                }
                af
            }
        };
        self.pins.borrow_mut().insert(pin.into(), af);
        true
    }
    /// None: not a function of these. `modern`: CAN1 / CAN2 are on in the Pinout, whose HAL is halcan.rs.
    pub fn call(
        &self,
        m: &Machine,
        core: &Core,
        name: &str,
        args: &[Value],
        modern: bool,
    ) -> R<Option<Value>> {
        let arg = |i: usize| args.get(i).cloned().unwrap_or(Value::Undefined);
        let some = |n: f64| Ok(Some(num(n)));
        match name {
            "HAL_RCC_GetPCLK1Freq" => return some(core.pclk1()),
            "__HAL_RCC_CAN1_CLK_ENABLE"
            | "__HAL_RCC_CAN2_CLK_ENABLE"
            | "__HAL_RCC_SPI2_CLK_ENABLE" => return some(0.0),
            "HAL_RCCEx_PeriphCLKConfig" => {
                let config = at(m, &arg(0))?;
                let which = raw(&field(&config, "PeriphClockSelection")?);
                // RCC_PERIPHCLK_RTC alone (halrtc.rs): the RTC clock source, which the RTC model takes from the Pinout.
                if which == 32.0 {
                    return some(0.0);
                }
                let plls = |key: &str| R::Ok(raw(&field(&field(&config, "PLLI2S")?, key)?));
                let on = which == 1.0
                    && plls("PLLI2SN")? == 192.0
                    && plls("PLLI2SR")? == 2.0
                    && raw(&field(&config, "I2sApb1ClockSelection")?) == 0.0;
                self.audio_clock.set(on);
                return some(if on { 0.0 } else { 1.0 });
            }
            "HAL_RCC_MCOConfig" => {
                if (0..3).any(|i| raw(&arg(i)) != 0.0) {
                    return fail("MCO: PA8의 HSI 16 MHz 출력을 지원합니다.");
                }
                abi::host_fn(m, "routes.clock", &[text("PA8"), num(16e6)])?;
                return some(0.0);
            }
            "HAL_I2S_Init" => {
                let h = handle(m, &arg(0), "I2S")?;
                let init = field(&h, "Init")?;
                let of = |key: &str| R::Ok(raw(&field(&init, key)?));
                let rate = 16000.0;
                if !is(&field(&h, "Instance")?, "SPI2")
                    || !self.audio_clock.get()
                    || !self.on(&I2S_PINS, 5.0)
                    || of("Mode")? != 512.0
                    || of("Standard")? != 0.0
                    || of("DataFormat")? != 0.0
                    || of("AudioFreq")? != rate
                {
                    return fail("I2S2: PB12/13/15 AF5, PLLI2S, Philips 16-bit stereo 16 kHz 설정을 확인하세요.");
                }
                *self.i2s.borrow_mut() = Some((h, rate));
                return some(0.0);
            }
            _ => {}
        }
        if !name.starts_with("HAL_CAN_") || modern {
            return Ok(None);
        }
        let h = handle(m, &arg(0), "CAN")?;
        if name == "HAL_CAN_Init" {
            let init = field(&h, "Init")?;
            let of = |key: &str| R::Ok(raw(&field(&init, key)?));
            let (prescaler, mode) = (of("Prescaler")?, of("Mode")?);
            if !is(&field(&h, "Instance")?, "CAN1")
                || !whole(prescaler)
                || prescaler < 1.0
                || of("TimeSeg1")? != f64::from(0xc0000)
                || of("TimeSeg2")? != f64::from(0x10_0000)
                || mode != 0.0 && mode != LOOPBACK
            {
                return fail("CAN1 비트 타이밍/모드를 확인하세요.");
            }
            *self.can.borrow_mut() = Some(Can {
                handle: h,
                loopback: mode != 0.0,
                queue: VecDeque::new(),
                unheard: false,
                started: false,
                filter: None,
                sent: 0.0,
            });
            return some(0.0);
        }
        let mut can = self.can.borrow_mut();
        let Some(s) = can.as_mut().filter(|s| same(&s.handle, &h)) else {
            return fail("HAL_CAN_Init을 먼저 호출하세요.");
        };
        match name {
            "HAL_CAN_ConfigFilter" => {
                let filter = at(m, &arg(1))?;
                let of = |key: &str| R::Ok(raw(&field(&filter, key)?));
                if of("FilterFIFOAssignment")? != 0.0
                    || of("FilterScale")? != 1.0
                    || of("FilterMode")? != 0.0
                {
                    return fail("CAN: FIFO0의 32-bit ID/mask 필터를 지원합니다.");
                }
                let word = |high: &str, low: &str| {
                    R::Ok((to_int32(of(high)?) << 16 | to_int32(of(low)?)) as u32)
                };
                s.filter = Some(Filter {
                    enabled: field(&filter, "FilterActivation")?.truthy(),
                    id: word("FilterIdHigh", "FilterIdLow")?,
                    mask: word("FilterMaskIdHigh", "FilterMaskIdLow")?,
                });
                some(0.0)
            }
            "HAL_CAN_Start" => {
                if s.filter.is_none() || !self.on(&CAN_PINS, 9.0) {
                    return some(1.0);
                }
                s.started = true;
                some(0.0)
            }
            "HAL_CAN_GetTxMailboxesFreeLevel" => some(if s.started { 3.0 } else { 0.0 }),
            "HAL_CAN_GetRxFifoFillLevel" => {
                some(if s.started { s.queue.len() as f64 } else { 0.0 })
            }
            "HAL_CAN_GetError" => some(if s.unheard { ERROR_ACK } else { 0.0 }),
            "HAL_CAN_AddTxMessage" => Self::send(m, s, &arg(1), &arg(2), &arg(3)),
            "HAL_CAN_GetRxMessage" => Self::receive(m, s, &arg(2), &arg(3)),
            _ => fail(format!("지원하지 않는 CAN 호출: {name}")),
        }
    }
    fn send(
        m: &Machine,
        s: &mut Can,
        header: &Value,
        data: &Value,
        mailbox: &Value,
    ) -> R<Option<Value>> {
        if !s.started {
            return Ok(Some(num(1.0)));
        }
        let header = at(m, header)?;
        let of = |key: &str| field(&header, key);
        let (id, count) = (raw(&of("StdId")?), of("DLC")?);
        let n = raw(&count);
        if of("IDE")?.truthy()
            || of("RTR")?.truthy()
            || !(0.0..=2047.0).contains(&id)
            || !whole(n)
            || !(0.0..=8.0).contains(&n)
        {
            return fail("CAN: 표준 11-bit ID, 데이터 프레임 0~8바이트를 지원합니다.");
        }
        let sent = if n == 0.0 {
            Vec::new()
        } else {
            bytes(m, data, &count)?
        };
        m.set(&m.pointer_cell(mailbox.clone(), &num(0.0))?, num(1.0))?;
        s.sent += 1.0;
        if s.loopback {
            let passes = s.filter.as_ref().is_some_and(|f| {
                f.enabled && (to_int32(id) as u32) << 21 & f.mask == f.id & f.mask
            });
            if passes && s.queue.len() < 3 {
                s.queue.push_back((id, sent.clone()));
            }
        } else {
            s.unheard = true;
        }
        let errors = if s.unheard { ERROR_ACK } else { 0.0 };
        let shown = [
            num(s.sent),
            num(errors),
            num(id),
            list(&sent),
            Value::Bool(s.loopback),
        ];
        abi::host_fn(m, "routes.can", &shown)?;
        let how = if s.loopback {
            "loopback"
        } else {
            "no peer ACK"
        };
        report(
            m,
            "CAN",
            &format!("TX {} · {} B · {how}", hex(id), js_number(n)),
        )?;
        Ok(Some(num(0.0)))
    }
    fn receive(m: &Machine, s: &mut Can, header: &Value, data: &Value) -> R<Option<Value>> {
        let Some((id, got)) = s.queue.pop_front().filter(|_| s.started) else {
            return Ok(Some(num(1.0)));
        };
        let target = at(m, header)?;
        let now = (m.micro_time.get() / 1000.0).floor();
        for (key, value) in [
            ("StdId", id),
            ("ExtId", 0.0),
            ("IDE", 0.0),
            ("RTR", 0.0),
            ("DLC", got.len() as f64),
            ("Timestamp", now),
            ("FilterMatchIndex", 0.0),
        ] {
            let cell = match &target {
                Value::Struct(t) => t.field(key),
                _ => None,
            };
            let Some(cell) = cell else {
                return fail(format!("HAL 구조체 필드 오류: {key}"));
            };
            m.set(&cell, num(value))?;
        }
        for (i, v) in got.iter().enumerate() {
            m.set(&m.pointer_cell(data.clone(), &num(i as f64))?, num(*v))?;
        }
        Ok(Some(num(0.0)))
    }
    /// HAL_I2S_Transmit: a stereo buffer to the amplifier on the pins, for as long as it plays.
    pub fn transmit(self: &Rc<Self>, m: &Rc<Machine>, args: Vec<Value>) -> Run<Value> {
        let (routes, m) = (self.clone(), m.clone());
        Box::pin(async move {
            let arg = |i: usize| args.get(i).cloned().unwrap_or(Value::Undefined);
            let h = handle(&m, &arg(0), "I2S")?;
            let rate = match &*routes.i2s.borrow() {
                Some((own, rate)) if same(own, &h) => *rate,
                _ => return fail("HAL_I2S_Init을 먼저 호출하세요."),
            };
            let (count, timeout) = (raw(&arg(2)), raw(&arg(3)));
            if !whole(count)
                || !(2.0..=4096.0).contains(&count)
                || count % 2.0 != 0.0
                || !whole(timeout)
                || timeout < 0.0
            {
                return fail("I2S: 16비트 스테레오 버퍼와 유효한 제한 시간이 필요합니다.");
            }
            let frames = count / 2.0;
            let duration = frames / rate * 1000.0;
            if duration > timeout {
                stop(&m, Request::Wait(timeout)).await;
                return Ok(num(3.0));
            }
            // The voltage at the amplifier's SD pin; nothing without an amplifier on the lines.
            let sd = abi::host_fn(&m, "routes.part", &[text("catalog_i2s")])?.num();
            let level = sd.unwrap_or(0.0);
            let sample = |i: f64| {
                let v = m.get(&m.pointer_cell(arg(1), &num(i))?)?;
                R::Ok(f64::from(to_int32(raw(&v)) as i16))
            };
            let mut samples = Vec::with_capacity(frames as usize);
            for i in 0..frames as u32 {
                let i = f64::from(i) * 2.0;
                let (left, right) = (sample(i)?, sample(i + 1.0)?);
                samples.push(if level > 1.4 {
                    left
                } else if level > 0.77 {
                    right
                } else {
                    ((left + right) / 2.0 + 0.5).floor()
                });
            }
            if sd.is_some() && level > 0.16 {
                let facts = [rate, tone(&samples, rate), loudness(&samples), duration];
                abi::host_fn(&m, "routes.audio", &[list(&samples), list(&facts)])?;
            }
            let to = if sd.is_some() {
                " · amplifier"
            } else {
                " · no connected amplifier"
            };
            let message = format!(
                "{} Hz · {} stereo frames{to}",
                js_number(rate),
                js_number(frames)
            );
            report(&m, "I2S", &message)?;
            abi::host_fn(&m, "bus.changed", &[])?;
            stop(&m, Request::Wait(duration)).await;
            Ok(num(0.0))
        })
    }
}
/// The frequency of the samples: from the first two rising zero crossings, or how often the sign changes.
fn tone(samples: &[f64], rate: f64) -> f64 {
    let sign = |v: f64| if v == 0.0 { 0.0 } else { v.signum() };
    let pairs = || samples.windows(2).enumerate();
    let mut rising = pairs()
        .filter(|(_, w)| w[1] >= 0.0 && w[0] < 0.0)
        .map(|x| x.0);
    if let (Some(first), Some(second)) = (rising.next(), rising.next()) {
        return rate / (second - first) as f64;
    }
    let crossings = pairs().filter(|(_, w)| sign(w[1]) != sign(w[0])).count() as f64;
    if crossings == 0.0 {
        0.0
    } else {
        rate * (crossings / 2.0).ceil() / samples.len() as f64
    }
}
fn loudness(samples: &[f64]) -> f64 {
    let sum: f64 = samples.iter().map(|v| v * v).sum();
    (sum / samples.len() as f64).sqrt() / 32768.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_square_wave_has_its_frequency() {
        let wave: Vec<f64> = (0..64)
            .map(|i| if i / 8 % 2 == 0 { 100.0 } else { -100.0 })
            .collect();
        assert_eq!(tone(&wave, 16000.0), 1000.0);
        assert_eq!(tone(&[0.0; 8], 16000.0), 0.0);
        assert!((loudness(&wave) - 100.0 / 32768.0).abs() < 1e-12);
    }
    #[test]
    fn pins_need_their_function() {
        let r = Routes::default();
        assert!(r.configure(None, "PB8", 2.0, 9.0) && !r.configure(None, "PB8", 2.0, 5.0));
        assert!(
            !r.configure(Some(false), "PB8", 0.0, 0.0) && r.configure(Some(true), "PB9", 2.0, 0.0)
        );
        assert!(r.on(&CAN_PINS, 9.0) && !r.on(&I2S_PINS, 5.0));
    }
}
