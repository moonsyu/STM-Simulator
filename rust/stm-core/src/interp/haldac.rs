//! The DAC (NUCLEO-F446RE) on the built-in interpreter, HAL level (`src/hal-dac.js`; feature 62 stage 6).
//!
//! OUT1 (PA4) / OUT2 (PA5) drive their pin with DOR / 4095 × 3.3 V. Without a trigger HAL_DAC_SetValue appears at once;
//! with a timer TRGO trigger each update event moves the data (and the noise / triangle wave) to the output, and
//! HAL_DAC_Start_DMA feeds the data from memory through the linked DMA stream (DAC1 = DMA1 stream 5, DAC2 = stream 6,
//! channel 7). The software trigger converts once per HAL_DAC_Start.

use super::haldma::{Source, Stream};
use super::halwdg::field;
use super::{abi, fail, CellRef, Machine, Value, R};
use crate::cparse::to_int32;
use serde_json::{json, Map, Value as Json};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

const TRIGGERS: [(f64, &str); 9] = [
    (0.0, "NONE"),
    (4.0, "T6_TRGO"),
    (12.0, "T8_TRGO"),
    (20.0, "T7_TRGO"),
    (28.0, "T5_TRGO"),
    (36.0, "T2_TRGO"),
    (44.0, "T4_TRGO"),
    (52.0, "EXT_IT9"),
    (60.0, "SOFTWARE"),
];
/// Highest update rate the circuit simulator follows (each sample re-solves the circuit); the emulator has no such
/// limit.
const MAX_HZ: f64 = 5000.0;

/// The names a project's source may use.
pub fn constants() -> Json {
    let mut out = Map::new();
    let mut put = |name: String, value: Json| {
        out.insert(name, value);
    };
    put("DAC".into(), json!("DAC"));
    for (name, value) in [
        ("DAC_CHANNEL_1", 0),
        ("DAC_CHANNEL_2", 0x10),
        ("DAC_ALIGN_12B_R", 0),
        ("DAC_ALIGN_12B_L", 4),
        ("DAC_ALIGN_8B_R", 8),
        ("DAC_OUTPUTBUFFER_ENABLE", 0),
        ("DAC_OUTPUTBUFFER_DISABLE", 2),
        ("HAL_DAC_STATE_RESET", 0),
        ("HAL_DAC_STATE_READY", 1),
        ("HAL_DAC_STATE_BUSY", 2),
        ("HAL_DAC_STATE_TIMEOUT", 3),
        ("HAL_DAC_STATE_ERROR", 4),
        ("HAL_DAC_ERROR_NONE", 0),
        ("HAL_DAC_ERROR_DMAUNDERRUNCH1", 1),
        ("HAL_DAC_ERROR_DMAUNDERRUNCH2", 2),
    ] {
        put(name.into(), json!(value));
    }
    for (value, name) in TRIGGERS {
        put(format!("DAC_TRIGGER_{name}"), json!(value as u32));
    }
    for i in 0..12u32 {
        put(
            format!("DAC_TRIANGLEAMPLITUDE_{}", (2u32 << i) - 1),
            json!(i << 8),
        );
        let mask = if i == 0 {
            "BIT0".into()
        } else {
            format!("BITS{i}_0")
        };
        put(format!("DAC_LFSRUNMASK_{mask}"), json!(i << 8));
    }
    Json::Object(out)
}

#[derive(Clone, Copy, PartialEq)]
enum Wave {
    None,
    Noise,
    Triangle,
}
/// What HAL_DAC_Start_DMA plays.
struct Table {
    handle: Value,
    stream: Rc<Stream>,
    link: Value,
    data: Value,
    count: f64,
    width: f64,
    align: Value,
}
struct Channel {
    index: usize,
    pin: String,
    trigger: &'static str,
    wave: Cell<Wave>,
    amp: Cell<i32>,
    dhr: Cell<i32>,
    dor: Cell<i32>,
    lfsr: Cell<i32>,
    level: Cell<i32>,
    up: Cell<bool>,
    on: Cell<bool>,
    running: Cell<bool>,
    gen: Cell<u32>,
    handle: Value,
    table: RefCell<Option<Rc<Table>>>,
}
pub struct Dac {
    enabled: bool,
    inited: Cell<bool>,
    channels: RefCell<[Option<Rc<Channel>>; 2]>,
}
fn num(n: f64) -> Value {
    Value::Num(n)
}
fn text(s: &str) -> Value {
    Value::Str(Rc::from(s))
}
fn slot(h: &Value, key: &str) -> Option<CellRef> {
    match h {
        Value::Struct(s) => s.field(key),
        _ => None,
    }
}
fn index(v: &Value) -> R<usize> {
    match v {
        Value::Num(n) if *n == 0.0 => Ok(0),
        Value::Num(n) if *n == 16.0 => Ok(1),
        _ => fail("DAC 채널은 DAC_CHANNEL_1 또는 DAC_CHANNEL_2입니다."),
    }
}
/// A value as the 12 bits of the data holding register.
fn aligned(v: f64, align: &Value) -> R<i32> {
    let v = to_int32(v) as u32;
    Ok(match align {
        Value::Num(n) if *n == 4.0 => (v >> 4) & 0xfff,
        Value::Num(n) if *n == 8.0 => (v & 0xff) << 4,
        Value::Num(n) if *n == 0.0 => v & 0xfff,
        _ => return fail("DAC 정렬은 DAC_ALIGN_12B_R / 12B_L / 8B_R입니다."),
    } as i32)
}
impl Channel {
    fn name(&self) -> String {
        format!("OUT{}", self.index + 1)
    }
    fn on_timer(&self) -> bool {
        self.trigger.ends_with("_TRGO")
    }
    fn output(&self, m: &Machine) -> R<()> {
        let volts = f64::from(self.dor.get()) / 4095.0 * 3.3;
        abi::host_fn(m, "dac.output", &[text(&self.pin), num(volts)]).map(|_| ())
    }
    /// One triggered conversion: DOR = DHR (+ wave), as the emulator's DAC.
    fn convert(&self, m: &Machine) -> R<()> {
        let mask = (1 << (self.amp.get() + 1)) - 1;
        let mut v = self.dhr.get();
        match self.wave.get() {
            Wave::None => {}
            Wave::Noise => {
                let l = self.lfsr.get();
                let bit = ((l >> 11) ^ (l >> 5) ^ (l >> 3) ^ l) & 1;
                self.lfsr.set(((l << 1) | bit) & 0xfff);
                v = (v + (self.lfsr.get() & mask)).min(0xfff);
            }
            Wave::Triangle => {
                let level = self.level.get();
                v = (v + level).min(0xfff);
                if self.up.get() && level >= mask {
                    self.up.set(false);
                } else if !self.up.get() && level <= 0 {
                    self.up.set(true);
                }
                self.level.set(level + if self.up.get() { 1 } else { -1 });
            }
        }
        self.dor.set(v);
        self.output(m)
    }
    /// Update period (µs) of the TRGO timer of the channel's trigger, or None while that timer is not counting.
    fn timer_us(&self, m: &Machine) -> R<Option<f64>> {
        let Some(id) = self
            .trigger
            .strip_prefix('T')
            .and_then(|s| s.strip_suffix("_TRGO"))
        else {
            return Ok(None);
        };
        let tim = m.tim.borrow().clone();
        let Some(tim) = tim else {
            return Ok(None);
        };
        let timer = format!("TIM{id}");
        let get = |which| tim.state_value(&timer, which);
        if !get(1)?.truthy() {
            return Ok(None);
        }
        let name = self.name();
        if get(2)?.num() != Some(32.0) {
            return fail(format!("DAC {name}: {timer}의 TRGO를 Update Event로 설정하세요(HAL_TIMEx_MasterConfigSynchronization, Pinout {timer} Trigger Event Selection)."));
        }
        let hz = get(5)?.num().unwrap_or(f64::NAN) / get(4)?.num().unwrap_or(f64::NAN);
        if hz > MAX_HZ {
            return fail(format!("DAC {name}: 회로 시뮬레이터는 DAC 갱신을 {MAX_HZ} Hz까지 따라갑니다(현재 {timer} {} Hz). Prescaler/Period를 키우거나 펌웨어 에뮬레이터로 실행하세요.", (hz + 0.5).floor()));
        }
        Ok(Some(1e6 / hz))
    }
    /// A started channel with a timer trigger begins when its timer counts, one conversion per update event.
    fn arm(self: &Rc<Self>, m: &Rc<Machine>) -> R<()> {
        if self.running.get() || !self.on.get() || !self.on_timer() {
            return Ok(());
        }
        let Some(us) = self.timer_us(m)? else {
            return Ok(());
        };
        self.running.set(true);
        self.gen.set(self.gen.get() + 1);
        let table = self.table.borrow().clone();
        if let Some(t) = table {
            let dma = m.dma.borrow().clone();
            let Some(dma) = dma else {
                return Ok(());
            };
            let source = Rc::new(Playing {
                channel: self.clone(),
                table: t.clone(),
            });
            return dma
                .start_native(m, &t.handle, &t.stream, &t.link, t.count, us, source)
                .map(|_| ());
        }
        self.clone().tick(m, us, self.gen.get())
    }
    fn tick(self: Rc<Self>, m: &Rc<Machine>, us: f64, gen: u32) -> R<()> {
        let at = m.micro_time.get() / 1000.0 + us / 1000.0;
        m.native_event(
            at,
            Rc::new(move |m| {
                if gen != self.gen.get() || !self.on.get() {
                    return Ok(());
                }
                if self.timer_us(m)?.is_none() {
                    self.running.set(false);
                    return Ok(());
                }
                self.convert(m)?;
                self.clone().tick(m, us, gen)
            }),
        )
    }
}
/// The transfer of HAL_DAC_Start_DMA: each update event converts and takes the next value of the table.
struct Playing {
    channel: Rc<Channel>,
    table: Rc<Table>,
}
impl Source for Playing {
    fn item(&self, m: &Rc<Machine>, i: f64) -> R<()> {
        let (c, t) = (&self.channel, &self.table);
        c.convert(m)?;
        c.dhr.set(aligned(
            m.buffer_read_element(&t.data, i, t.width)?,
            &t.align,
        )?);
        Ok(())
    }
    fn done(&self, _: &Rc<Machine>) -> R<()> {
        if !self.table.stream.circular() {
            self.table.stream.stop();
            self.channel.table.borrow_mut().take();
            self.channel.running.set(false);
        }
        Ok(())
    }
    fn callback(&self, half: bool) -> (String, Vec<Value>) {
        let (family, i) = if self.channel.index == 0 {
            ("HAL_DAC_", 1)
        } else {
            ("HAL_DACEx_", 2)
        };
        let half = if half { "Half" } else { "" };
        (
            format!("{family}Conv{half}CpltCallbackCh{i}"),
            vec![self.channel.handle.clone()],
        )
    }
}
impl Dac {
    pub fn new(enabled: bool) -> Rc<Dac> {
        Rc::new(Dac {
            enabled,
            inited: Cell::new(false),
            channels: RefCell::new([None, None]),
        })
    }
    pub fn handle(&self, m: &Machine, ptr: &Value) -> R<Value> {
        let h = m.get(&m.pointer_cell(ptr.clone(), &num(0.0))?)?;
        if !matches!(&h, Value::Struct(s) if &*s.ty == "DAC_HandleTypeDef") {
            return fail("DAC_HandleTypeDef 포인터가 필요합니다.");
        }
        if !matches!(field(&h, "Instance")?, Value::Str(s) if &*s == "DAC") || !self.enabled {
            return fail("DAC: Pinout & Configuration에서 DAC를 활성화하세요.");
        }
        Ok(h)
    }
    fn channel(&self, v: &Value) -> R<Rc<Channel>> {
        let i = index(v)?;
        match &self.channels.borrow()[i] {
            Some(c) => Ok(c.clone()),
            None => fail(format!(
                "DAC: HAL_DAC_ConfigChannel(DAC_CHANNEL_{})이 필요합니다.",
                i + 1
            )),
        }
    }
    /// Called at every step of the session: a started channel whose timer has begun to count starts to convert.
    pub fn poll(&self, m: &Rc<Machine>) -> R<()> {
        let channels = self.channels.borrow().clone();
        for c in channels.iter().flatten() {
            c.arm(m)?;
        }
        Ok(())
    }
    pub fn call(&self, m: &Rc<Machine>, name: &str, args: &[Value]) -> R<Value> {
        let arg = |i: usize| args.get(i).cloned().unwrap_or(Value::Undefined);
        let (a, b, c, d) = (arg(0), arg(1), arg(2), arg(3));
        let h = self.handle(m, &a)?;
        let zero = Ok(num(0.0));
        if name == "HAL_DAC_Init" {
            abi::host_fn(m, "dac.callback", &[text("HAL_DAC_MspInit"), a])?;
            self.inited.set(true);
            if let Some(state) = slot(&h, "State") {
                *state.value.borrow_mut() = num(1.0);
            }
            return zero;
        }
        if !self.inited.get() {
            return fail("DAC: HAL_DAC_Init이 필요합니다.");
        }
        match name {
            "HAL_DAC_ConfigChannel" => {
                let i = index(&c)?;
                let cfg = m.get(&m.pointer_cell(b, &num(0.0))?)?;
                let given = field(&cfg, "DAC_Trigger")?.num();
                let Some((_, trigger)) = TRIGGERS.iter().find(|(v, _)| Some(*v) == given) else {
                    return fail("DAC_Trigger 값을 확인하세요.");
                };
                if self.channels.borrow()[i].as_ref().is_some_and(|c| c.on.get()) {
                    return fail(format!("DAC_CHANNEL_{}: 채널을 멈춘 뒤 설정하세요.", i + 1));
                }
                if ["T8_TRGO", "EXT_IT9"].contains(trigger) {
                    return fail(format!("DAC {trigger}: 내장 해석기는 TIM6/7/2/4/5 TRGO와 소프트웨어 트리거를 지원합니다. ARM GCC 시뮬레이터로 실행하세요."));
                }
                let pin = abi::host_fn(m, "dac.pinFor", &[text(&format!("DAC_OUT{}", i + 1))])?.text();
                self.channels.borrow_mut()[i] = Some(Rc::new(Channel {
                    index: i,
                    pin,
                    trigger,
                    wave: Cell::new(Wave::None),
                    amp: Cell::new(0),
                    dhr: Cell::new(0),
                    dor: Cell::new(0),
                    lfsr: Cell::new(0xaaa),
                    level: Cell::new(0),
                    up: Cell::new(true),
                    on: Cell::new(false),
                    running: Cell::new(false),
                    gen: Cell::new(0),
                    handle: a,
                    table: RefCell::new(None),
                }));
                zero
            }
            "HAL_DACEx_TriangleWaveGenerate" | "HAL_DACEx_NoiseWaveGenerate" => {
                let ch = self.channel(&b)?;
                let amp = match &c {
                    Value::Num(n) if n.fract() == 0.0 && *n >= 0.0 && *n <= 2816.0 && n % 256.0 == 0.0 => *n as i32 >> 8,
                    _ => return fail("DAC 진폭은 DAC_TRIANGLEAMPLITUDE_* / DAC_LFSRUNMASK_*입니다."),
                };
                if ch.trigger == "NONE" {
                    return fail(format!("DAC {}: 파형 생성은 트리거가 있어야 합니다(DAC_Trigger).", ch.name()));
                }
                ch.wave.set(if name.contains("Triangle") { Wave::Triangle } else { Wave::Noise });
                ch.amp.set(amp);
                zero
            }
            "HAL_DAC_SetValue" => {
                let ch = self.channel(&b)?;
                ch.dhr.set(aligned(d.num().unwrap_or(f64::NAN), &c)?);
                if ch.on.get() && ch.trigger == "NONE" {
                    ch.dor.set(ch.dhr.get());
                    ch.output(m)?;
                }
                zero
            }
            "HAL_DAC_GetValue" => Ok(num(f64::from(self.channel(&b)?.dor.get()))),
            "HAL_DAC_Start" | "HAL_DAC_Start_DMA" => {
                let ch = self.channel(&b)?;
                if ch.on.get() {
                    return Ok(num(2.0));
                }
                if name == "HAL_DAC_Start_DMA" {
                    self.load(m, &h, &ch, c, d, arg(4))?;
                }
                ch.on.set(true);
                if ch.trigger == "NONE" {
                    ch.dor.set(ch.dhr.get());
                }
                ch.output(m)?;
                if ch.trigger == "SOFTWARE" {
                    ch.convert(m)?;
                }
                ch.arm(m)?;
                zero
            }
            "HAL_DAC_Stop" | "HAL_DAC_Stop_DMA" => {
                let ch = self.channel(&b)?;
                ch.on.set(false);
                ch.running.set(false);
                ch.gen.set(ch.gen.get() + 1);
                if let Some(t) = ch.table.borrow_mut().take() {
                    t.stream.stop();
                }
                abi::host_fn(m, "dac.release", &[text(&ch.pin)])?;
                zero
            }
            "HAL_DAC_MspInit" | "HAL_DAC_MspDeInit" => zero,
            _ => fail(format!("{name}: 내장 해석기에서 지원하지 않는 DAC 함수입니다. ARM GCC 시뮬레이터로 실행하세요.")),
        }
    }
    /// The table of HAL_DAC_Start_DMA, checked against the linked DMA stream.
    fn load(
        &self,
        m: &Rc<Machine>,
        h: &Value,
        ch: &Channel,
        data: Value,
        count: Value,
        align: Value,
    ) -> R<()> {
        if !ch.on_timer() {
            return fail(format!(
                "DAC {}: DMA 출력은 타이머 TRGO 트리거로 씁니다(Pinout DAC Trigger).",
                ch.name()
            ));
        }
        abi::host_fn(m, "dac.dma", &[])?;
        let dma = m.dma.borrow().clone();
        let Some(dma) = dma else {
            return fail("DAC: DMA를 쓸 수 없습니다.");
        };
        let request = format!("DAC{}", ch.index + 1);
        let (handle, stream, link) =
            dma.linked(m, h, &format!("DMA_Handle{}", ch.index + 1), &request)?;
        dma.check(m, &handle, &stream, &request, 64.0)?;
        let width = dma.widths(&handle)?.mem;
        let count = match count {
            Value::Num(n) if n.fract() == 0.0 && (1.0..=65535.0).contains(&n) => n,
            _ => return fail("DAC DMA 길이는 1~65535입니다."),
        };
        m.buffer_check_range(&data, count * width, "DAC DMA 버퍼")?;
        *ch.table.borrow_mut() = Some(Rc::new(Table {
            handle,
            stream,
            link,
            data,
            count,
            width,
            align,
        }));
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_align_to_twelve_bits() {
        assert_eq!(aligned(0x8010 as f64, &num(4.0)).ok(), Some(0x801));
        assert_eq!(aligned(200.0, &num(8.0)).ok(), Some(3200));
        assert_eq!(aligned(5000.0, &num(0.0)).ok(), Some(904));
        assert!(aligned(1.0, &num(12.0)).is_err());
    }
    #[test]
    fn the_names_of_the_amplitudes() {
        let c = constants();
        assert_eq!(c["DAC_TRIANGLEAMPLITUDE_4095"], json!(0xb00));
        assert_eq!(c["DAC_LFSRUNMASK_BIT0"], json!(0));
        assert_eq!(c["DAC_LFSRUNMASK_BITS11_0"], json!(0xb00));
        assert_eq!(c["DAC_TRIGGER_SOFTWARE"], json!(0x3c));
    }
}
