//! DMA streams on the built-in interpreter, HAL level: the handles, the checks and the transfer engine of
//! `src/hal-dma.js` (feature 62 stage 6).
//!
//! Transfers take peripheral time and move data into / out of the program's arrays item by item. A memory-to-memory
//! transfer (HAL_DMA_Start) runs here by itself. A peripheral's transfer is still described by the JavaScript side
//! (UART, SPI, I2C, ADC, DAC … reach the buses and the part models there): the engine asks it for each item and tells
//! it of the half, the end and the interrupt through the number it gave the transfer.

use super::exec::{invoke, stop, Run};
use super::halwdg::field;
use super::{abi, fail, CellRef, Machine, Request, Value, R};
use crate::cparse::to_int32;
use crate::mcu::js_number;
use serde_json::{json, Map, Value as Json};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

const BATCH_US: f64 = 50.0;
const CHANNEL_STEP: f64 = 33_554_432.0;
const CALLBACKS: [&str; 6] = [
    "XferCpltCallback",
    "XferHalfCpltCallback",
    "XferM1CpltCallback",
    "XferM1HalfCpltCallback",
    "XferErrorCallback",
    "XferAbortCallback",
];
/// RM0390 tables 28/29: request → [stream, channel] options (DMA1 / DMA2, stream, channel).
type Options = &'static [(u8, u8, u8)];
const REQUESTS: [(&str, Options); 38] = [
    ("USART1_RX", &[(2, 2, 4), (2, 5, 4)]),
    ("USART1_TX", &[(2, 7, 4)]),
    ("USART2_RX", &[(1, 5, 4)]),
    ("USART2_TX", &[(1, 6, 4)]),
    ("USART3_RX", &[(1, 1, 4)]),
    ("USART3_TX", &[(1, 3, 4), (1, 4, 7)]),
    ("UART4_RX", &[(1, 2, 4)]),
    ("UART4_TX", &[(1, 4, 4)]),
    ("UART5_RX", &[(1, 0, 4)]),
    ("UART5_TX", &[(1, 7, 4)]),
    ("USART6_RX", &[(2, 1, 5), (2, 2, 5)]),
    ("USART6_TX", &[(2, 6, 5), (2, 7, 5)]),
    ("ADC1", &[(2, 0, 0), (2, 4, 0)]),
    ("SPI1_RX", &[(2, 0, 3), (2, 2, 3)]),
    ("SPI1_TX", &[(2, 3, 3), (2, 5, 3)]),
    ("I2C1_RX", &[(1, 0, 1), (1, 5, 1)]),
    ("I2C1_TX", &[(1, 6, 1), (1, 7, 1)]),
    ("TIM2_CH1", &[(1, 5, 3)]),
    ("TIM2_CH2", &[(1, 6, 3)]),
    ("TIM2_CH3", &[(1, 1, 3)]),
    ("TIM2_CH4", &[(1, 6, 3), (1, 7, 3)]),
    ("TIM3_CH1", &[(1, 4, 5)]),
    ("TIM3_CH2", &[(1, 5, 5)]),
    ("TIM3_CH3", &[(1, 7, 5)]),
    ("TIM3_CH4", &[(1, 2, 5)]),
    ("TIM4_CH1", &[(1, 0, 2)]),
    ("TIM4_CH2", &[(1, 3, 2)]),
    ("TIM4_CH3", &[(1, 7, 2)]),
    ("TIM5_CH1", &[(1, 2, 6)]),
    ("TIM5_CH2", &[(1, 4, 6)]),
    ("TIM5_CH3", &[(1, 0, 6)]),
    ("TIM5_CH4", &[(1, 1, 6), (1, 3, 6)]),
    ("DCMI", &[(2, 1, 1), (2, 7, 1)]),
    ("SDIO_RX", &[(2, 3, 4), (2, 6, 4)]),
    ("SDIO_TX", &[(2, 3, 4), (2, 6, 4)]),
    ("DAC1", &[(1, 5, 7)]),
    ("DAC2", &[(1, 6, 7)]),
    // Any stream of DMA2, whatever its channel.
    ("MEMTOMEM", &[]),
];
/// The request table of the F446 as `{request: [[stream, channel | null] …]}` (`DMA_REQUESTS` of hal-dma.js).
pub fn requests() -> Json {
    let mut out = Map::new();
    for (name, options) in &REQUESTS {
        let list: Vec<Json> = if *name == "MEMTOMEM" {
            (0..8)
                .map(|i| json!([format!("DMA2_Stream{i}"), null]))
                .collect()
        } else {
            options
                .iter()
                .map(|(unit, stream, channel)| {
                    json!([format!("DMA{unit}_Stream{stream}"), channel])
                })
                .collect()
        };
        out.insert(name.to_string(), Json::Array(list));
    }
    Json::Object(out)
}

/// A transfer another adapter on this side describes.
pub trait Source {
    fn item(&self, m: &Rc<Machine>, i: f64) -> R<()>;
    /// The last item has gone.
    fn done(&self, m: &Rc<Machine>) -> R<()>;
    /// The user's callback of the half or of the end, and what it is given.
    fn callback(&self, half: bool) -> (String, Vec<Value>);
    /// The interrupt of the half or of the end is served: called before the user's callback.
    fn served(&self, _half: bool) {}
    /// The same, for what sets an event of its own.
    fn ended(&self, _m: &Rc<Machine>, _half: bool) -> R<()> {
        Ok(())
    }
}
/// What a transfer moves, item by item.
enum Work {
    /// The JavaScript side's, under the number it gave.
    Outside(f64),
    Native(Rc<dyn Source>),
    /// HAL_DMA_Start: from a buffer to another, in the widths and increments of the handle.
    Memory {
        from: Value,
        to: Value,
        widths: Widths,
    },
}
#[derive(Clone, Copy)]
pub struct Widths {
    pub mem: f64,
    pub periph: f64,
    pub minc: bool,
    pub pinc: bool,
    pub circular: bool,
}
struct Spec {
    work: Work,
    item_us: f64,
    /// The first item goes at the start, not one item time later (a UART sends at once).
    phase_start: bool,
    /// The peripheral moves the items when they come (UART reception), not the clock.
    external: bool,
    /// With interrupts.
    it: bool,
}
pub struct Stream {
    id: Rc<str>,
    busy: Cell<bool>,
    paused: Cell<bool>,
    circular: Cell<bool>,
    inited: Cell<bool>,
    gen: Cell<f64>,
    flags: Cell<i32>,
    it_tc: Cell<bool>,
    it_ht: Cell<bool>,
    it_te: Cell<bool>,
    index: Cell<f64>,
    count: Cell<f64>,
    remaining: Cell<f64>,
    half: Cell<f64>,
    base: Cell<f64>,
    handle: RefCell<Value>,
    ptr: RefCell<Value>,
    spec: RefCell<Option<Rc<Spec>>>,
}
pub struct Dma {
    f1: bool,
    hclk: f64,
    units: Vec<String>,
    requests: Json,
    streams: RefCell<Vec<Rc<Stream>>>,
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
fn slot(h: &Value, key: &str) -> Option<CellRef> {
    match h {
        Value::Struct(s) => s.field(key),
        _ => None,
    }
}
fn put(h: &Value, key: &str, value: Value) {
    if let Some(cell) = slot(h, key) {
        *cell.value.borrow_mut() = value;
    }
}
fn pointed(m: &Machine, ptr: &Value) -> R<Value> {
    m.get(&m.pointer_cell(ptr.clone(), &num(0.0))?)
}
fn is_dma(h: &Value) -> bool {
    matches!(h, Value::Struct(s) if &*s.ty == "DMA_HandleTypeDef")
}
fn same_struct(a: &Value, b: &Value) -> bool {
    matches!((a, b), (Value::Struct(a), Value::Struct(b)) if Rc::ptr_eq(a, b))
}
fn is_user_function(m: &Machine, v: &Value) -> bool {
    matches!(v, Value::Func(name) if m.program.functions.contains_key(name))
}
/// The bytes of a data alignment (0: byte, then half-word and word), or NaN for another value.
fn width(v: &Value, half: f64, word: f64) -> f64 {
    match v {
        Value::Num(n) if *n == 0.0 => 1.0,
        Value::Num(n) if *n == half => 2.0,
        Value::Num(n) if *n == word => 4.0,
        _ => f64::NAN,
    }
}
impl Stream {
    pub fn is_busy(&self) -> bool {
        self.busy.get()
    }
    pub fn is_paused(&self) -> bool {
        self.paused.get()
    }
    /// The item a transfer is at, how many it has, and when it began (µs).
    pub fn place(&self) -> f64 {
        self.index.get()
    }
    pub fn length(&self) -> f64 {
        self.count.get()
    }
    pub fn begun(&self) -> f64 {
        self.base.get()
    }
    /// Not busy, as before a transfer.
    pub fn idle(&self) {
        self.busy.set(false);
    }
    /// The stream is another peripheral's for `count` items, which that peripheral moves by itself (the DCMI).
    pub fn hold(&self, count: f64) {
        self.busy.set(true);
        self.count.set(count);
        self.index.set(0.0);
        self.remaining.set(count);
        self.gen.set(self.gen.get() + 1.0);
    }
    /// The items such a transfer has left.
    pub fn left(&self, items: f64) {
        self.remaining.set(items);
    }
    /// Such a transfer is over.
    pub fn release(&self) {
        self.busy.set(false);
        put(&self.handle.borrow(), "State", num(1.0));
    }
    pub fn circular(&self) -> bool {
        self.circular.get()
    }
    pub fn name(&self) -> Value {
        Value::Str(self.id.clone())
    }
    pub fn irq(&self) -> String {
        format!("{}_IRQn", self.id)
    }
    pub fn stop(&self) {
        self.busy.set(false);
        self.gen.set(self.gen.get() + 1.0);
        put(&self.handle.borrow(), "State", num(1.0));
    }
}
impl Dma {
    pub fn new(family: &str, f1: bool, hclk: f64) -> R<Rc<Dma>> {
        let profile = crate::mcu::profile(family)?;
        let units = profile["dmaUnits"]
            .as_array()
            .map(|list| {
                list.iter()
                    .filter_map(Json::as_str)
                    .map(String::from)
                    .collect()
            })
            .unwrap_or_default();
        let given = profile
            .get("dmaRequests")
            .filter(|v| v.is_object())
            .cloned();
        Ok(Rc::new(Dma {
            f1,
            hclk,
            units,
            requests: given.unwrap_or_else(requests),
            streams: RefCell::new(Vec::new()),
        }))
    }
    pub fn handle(&self, m: &Machine, ptr: &Value) -> R<Value> {
        let h = pointed(m, ptr)?;
        if !is_dma(&h) {
            return fail("DMA_HandleTypeDef 포인터가 필요합니다.");
        }
        Ok(h)
    }
    pub fn stream(&self, id: &str) -> Option<Rc<Stream>> {
        self.streams.borrow().iter().find(|s| &*s.id == id).cloned()
    }
    /// The state of the stream a handle is for.
    pub fn state(&self, h: &Value) -> R<Rc<Stream>> {
        let instance = field(h, "Instance")?;
        let id = instance.text();
        if !matches!(instance, Value::Str(_)) || !self.units.contains(&id) {
            return fail(format!(
                "DMA {} 이름을 확인하세요: {id}",
                if self.f1 { "채널" } else { "스트림" }
            ));
        }
        if let Some(s) = self.stream(&id) {
            return Ok(s);
        }
        let made = Rc::new(Stream {
            id: Rc::from(id),
            busy: Cell::new(false),
            paused: Cell::new(false),
            circular: Cell::new(false),
            inited: Cell::new(false),
            gen: Cell::new(0.0),
            flags: Cell::new(0),
            it_tc: Cell::new(true),
            it_ht: Cell::new(true),
            it_te: Cell::new(true),
            index: Cell::new(0.0),
            count: Cell::new(0.0),
            remaining: Cell::new(0.0),
            half: Cell::new(0.0),
            base: Cell::new(0.0),
            handle: RefCell::new(Value::Undefined),
            ptr: RefCell::new(Value::Undefined),
            spec: RefCell::new(None),
        });
        self.streams.borrow_mut().push(made.clone());
        Ok(made)
    }
    fn init(&self, m: &Machine, ptr: &Value) -> R<Value> {
        let h = self.handle(m, ptr)?;
        let st = self.state(&h)?;
        let init = field(&h, "Init")?;
        let get = |key: &str| field(&init, key);
        let id = &st.id;
        // F1 DMA1 channels have no request selector (each request is wired to one channel) and all support
        // memory-to-memory.
        let channel = if self.f1 {
            Value::Null
        } else {
            get("Channel")?
        };
        let direction = raw(&get("Direction")?);
        if !self.f1 {
            let ch = raw(&channel);
            if ch.fract() != 0.0
                || !ch.is_finite()
                || ch % CHANNEL_STEP != 0.0
                || ch / CHANNEL_STEP > 7.0
            {
                return fail(format!("{id}: DMA_CHANNEL_0~7을 사용하세요."));
            }
        }
        if ![0.0, 64.0, 128.0].contains(&direction) {
            return fail(format!("{id}: DMA 방향을 확인하세요."));
        }
        if direction == 128.0 && !self.f1 && !id.starts_with("DMA2") {
            return fail("메모리→메모리 전송은 DMA2 스트림만 지원합니다.");
        }
        if width(&get("PeriphDataAlignment")?, 2048.0, 4096.0).is_nan()
            || width(&get("MemDataAlignment")?, 8192.0, 16384.0).is_nan()
        {
            return fail(format!("{id}: DMA 데이터 정렬을 확인하세요."));
        }
        let mode = raw(&get("Mode")?);
        if mode != 0.0 && mode != 256.0 {
            return fail(format!("{id}: DMA_NORMAL 또는 DMA_CIRCULAR를 사용하세요."));
        }
        if direction == 128.0 && mode != 0.0 {
            return fail("메모리→메모리 전송은 순환 모드를 지원하지 않습니다.");
        }
        if st.busy.get() {
            return Ok(num(2.0));
        }
        *st.handle.borrow_mut() = h.clone();
        *st.ptr.borrow_mut() = ptr.clone();
        st.inited.set(true);
        put(&h, "State", num(1.0));
        put(&h, "ErrorCode", num(0.0));
        Ok(num(0.0))
    }
    /// The handle linked with __HAL_LINKDMA(handle, field, hdma): the DMA handle, its stream and the pointer.
    pub fn linked(
        &self,
        m: &Machine,
        handle: &Value,
        key: &str,
        label: &str,
    ) -> R<(Value, Rc<Stream>, Value)> {
        let ptr = field(handle, key)?;
        if !ptr.is_pointer() {
            return fail(format!(
                "{label}: __HAL_LINKDMA(…, {key}, hdma_…)로 DMA 핸들을 연결하세요."
            ));
        }
        let h = pointed(m, &ptr)?;
        if !is_dma(&h) {
            return fail(format!("{label}: {key}에 DMA 핸들이 연결되지 않았습니다."));
        }
        let st = self.state(&h)?;
        if !st.inited.get() || !same_struct(&st.handle.borrow(), &h) {
            return fail(format!("{label}: HAL_DMA_Init({})이 필요합니다.", st.id));
        }
        *st.ptr.borrow_mut() = ptr.clone();
        Ok((h, st, ptr))
    }
    /// Whether the stream of a handle serves a request, in the direction it needs (NaN: any).
    pub fn check(
        &self,
        m: &Machine,
        h: &Value,
        st: &Stream,
        request: &str,
        direction: f64,
    ) -> R<()> {
        let init = field(h, "Init")?;
        let channel = if self.f1 {
            None
        } else {
            Some(raw(&field(&init, "Channel")?) / CHANNEL_STEP)
        };
        let empty = Vec::new();
        let options = self
            .requests
            .get(request)
            .and_then(Json::as_array)
            .unwrap_or(&empty);
        let parts = |o: &Json| (o[0].as_str().unwrap_or("").to_string(), o[1].as_f64());
        let served = options
            .iter()
            .map(parts)
            .any(|(s, c)| s == *st.id && (c.is_none() || c == channel));
        if !served {
            let list: Vec<String> = options
                .iter()
                .map(parts)
                .map(|(s, c)| c.map_or(s.clone(), |c| format!("{s} CH{}", js_number(c))))
                .collect();
            return fail(format!(
                "{request}: {}{}은(는) 이 요청을 처리하지 않습니다. 가능한 조합: {}",
                st.id,
                channel.map_or(String::new(), |c| format!(" 채널 {}", js_number(c))),
                list.join(", ")
            ));
        }
        let given = raw(&field(&init, "Direction")?);
        if !direction.is_nan() && given != direction {
            let name = if direction == 0.0 {
                "DMA_PERIPH_TO_MEMORY"
            } else if direction == 64.0 {
                "DMA_MEMORY_TO_PERIPH"
            } else {
                "DMA_MEMORY_TO_MEMORY"
            };
            return fail(format!("{request}: DMA Direction이 {name}이어야 합니다."));
        }
        abi::host_fn(m, "dma.notice", &[text(&st.irq())]).map(|_| ())
    }
    pub fn widths(&self, h: &Value) -> R<Widths> {
        let init = field(h, "Init")?;
        let get = |key: &str| field(&init, key);
        Ok(Widths {
            mem: width(&get("MemDataAlignment")?, 8192.0, 16384.0),
            periph: width(&get("PeriphDataAlignment")?, 2048.0, 4096.0),
            minc: to_int32(raw(&get("MemInc")?)) & 0x400 != 0,
            pinc: to_int32(raw(&get("PeriphInc")?)) & 0x200 != 0,
            circular: raw(&get("Mode")?) == 256.0,
        })
    }
    // ---- the transfer engine ----
    fn start(
        self: &Rc<Self>,
        m: &Rc<Machine>,
        h: &Value,
        st: &Rc<Stream>,
        ptr: &Value,
        spec: Spec,
        count: &Value,
    ) -> R<Value> {
        let circular = self.widths(h)?.circular;
        if st.busy.get() {
            return Ok(num(2.0));
        }
        let count = int(count, 1.0, 65535.0, "DMA 전송 길이")?;
        let (external, it) = (spec.external, spec.it);
        st.busy.set(true);
        st.paused.set(false);
        st.count.set(count);
        st.index.set(0.0);
        st.remaining.set(count);
        st.half.set((count / 2.0).floor());
        *st.spec.borrow_mut() = Some(Rc::new(spec));
        st.circular.set(circular);
        st.gen.set(st.gen.get() + 1.0);
        st.base.set(m.micro_time.get());
        st.flags.set(0);
        *st.handle.borrow_mut() = h.clone();
        *st.ptr.borrow_mut() = ptr.clone();
        st.it_tc.set(it);
        st.it_ht.set(it);
        st.it_te.set(it);
        put(h, "State", num(2.0));
        put(h, "ErrorCode", num(0.0));
        if !external {
            self.schedule(m, st)?;
        }
        Ok(num(0.0))
    }
    /// A transfer the JavaScript side describes: its number, the time of an item, and how its items come.
    pub fn start_outside(
        self: &Rc<Self>,
        m: &Rc<Machine>,
        h: &Value,
        ptr: &Value,
        count: &Value,
        [token, item_us, how]: [f64; 3],
    ) -> R<Value> {
        let how = how as u32;
        let spec = Spec {
            work: Work::Outside(token),
            item_us,
            phase_start: how & 1 != 0,
            external: how & 2 != 0,
            it: how & 4 != 0,
        };
        self.start(m, h, &self.state(h)?, ptr, spec, count)
    }
    /// A transfer of another adapter on this side, with interrupts.
    #[allow(clippy::too_many_arguments)]
    pub fn start_native(
        self: &Rc<Self>,
        m: &Rc<Machine>,
        h: &Value,
        st: &Rc<Stream>,
        ptr: &Value,
        count: f64,
        item_us: f64,
        source: Rc<dyn Source>,
    ) -> R<Value> {
        self.start_paced(m, (h, st, ptr), count, item_us, 0, source)
    }
    /// The same, with how its items come (`how`): 1, the first goes at the start; 2, the peripheral moves them.
    pub fn start_paced(
        self: &Rc<Self>,
        m: &Rc<Machine>,
        (h, st, ptr): (&Value, &Rc<Stream>, &Value),
        count: f64,
        item_us: f64,
        how: u32,
        source: Rc<dyn Source>,
    ) -> R<Value> {
        let spec = Spec {
            work: Work::Native(source),
            item_us,
            phase_start: how == 1,
            external: how == 2,
            it: true,
        };
        self.start(m, h, st, ptr, spec, &num(count))
    }
    fn item_us(st: &Stream) -> f64 {
        st.spec.borrow().as_ref().map_or(f64::NAN, |s| s.item_us)
    }
    fn schedule(self: &Rc<Self>, m: &Rc<Machine>, st: &Rc<Stream>) -> R<()> {
        if !st.busy.get() || st.paused.get() {
            return Ok(());
        }
        let Some(spec) = st.spec.borrow().clone() else {
            return Ok(());
        };
        let gen = st.gen.get();
        let k = if spec.phase_start {
            1.0
        } else {
            (st.count.get() - st.index.get())
                .min((BATCH_US / spec.item_us).floor())
                .max(1.0)
        };
        let ahead = if spec.phase_start { 0.0 } else { k };
        let at = st.base.get() + (st.index.get() + ahead) * spec.item_us;
        let (dma, st) = (self.clone(), st.clone());
        m.native_event(
            at / 1000.0,
            Rc::new(move |m| {
                if gen != st.gen.get() || !st.busy.get() || st.paused.get() {
                    return Ok(());
                }
                for _ in 0..k as u32 {
                    if !st.busy.get() || gen != st.gen.get() {
                        break;
                    }
                    Self::item(m, &st)?;
                    dma.advance(m, &st)?;
                }
                if gen == st.gen.get() {
                    dma.schedule(m, &st)?;
                }
                Ok(())
            }),
        )
    }
    fn item(m: &Rc<Machine>, st: &Stream) -> R<()> {
        let Some(spec) = st.spec.borrow().clone() else {
            return Ok(());
        };
        let i = st.index.get();
        match &spec.work {
            Work::Outside(token) => abi::host_fn(m, "dma.item", &[num(*token), num(i)]).map(|_| ()),
            Work::Native(source) => source.item(m, i),
            Work::Memory {
                from,
                to,
                widths: w,
            } => {
                let v = m.buffer_read_element(from, if w.pinc { i } else { 0.0 }, w.periph)?;
                let mask = if w.mem >= 4.0 {
                    -1
                } else {
                    (1 << (8 * w.mem as i32)) - 1
                };
                let v = num(f64::from(to_int32(v) & mask));
                m.buffer_write_element(to, if w.minc { i } else { 0.0 }, w.mem, &v)
            }
        }
    }
    /// The job of an interrupt of the stream: the callback the handle has registered at that moment.
    fn callback_job(m: &Rc<Machine>, st: &Rc<Stream>, key: &'static str, name: &str) -> R<()> {
        let stream = st.clone();
        m.native_job(
            "dma.queue",
            &st.irq(),
            &format!("{}:{name}", st.id),
            Rc::new(move |m| {
                let (m, st) = (m.clone(), stream.clone());
                Box::pin(async move {
                    let callback = slot(&st.handle.borrow(), key).map(|c| c.value.borrow().clone());
                    if let Some(Value::Func(function)) = callback {
                        if m.program.functions.contains_key(&function) {
                            let ptr = st.ptr.borrow().clone();
                            return invoke(&m, function, vec![ptr]).await;
                        }
                    }
                    Ok(Value::Undefined)
                })
            }),
        )
    }
    /// The half (`half`) or the end of a transfer interrupts.
    fn interrupt(m: &Rc<Machine>, st: &Rc<Stream>, half: bool) -> R<()> {
        let Some(spec) = st.spec.borrow().clone() else {
            return Ok(());
        };
        let (key, name) = if half {
            ("XferHalfCpltCallback", "ht")
        } else {
            ("XferCpltCallback", "tc")
        };
        match spec.work {
            Work::Outside(token) => {
                let args = [
                    num(token),
                    Value::Bool(half),
                    text(&st.irq()),
                    text(&format!("{}:{name}", st.id)),
                ];
                abi::host_fn(m, "dma.interrupt", &args).map(|_| ())
            }
            Work::Native(ref source) => {
                let (function, args) = source.callback(half);
                // Nothing is asked for at the half.
                if half && function.is_empty() {
                    return Ok(());
                }
                let function: Rc<str> = Rc::from(function);
                let source = source.clone();
                m.native_job(
                    "dma.queue",
                    &st.irq(),
                    &format!("{}:{name}", st.id),
                    Rc::new(move |m| {
                        let (m, function, args) = (m.clone(), function.clone(), args.clone());
                        let source = source.clone();
                        Box::pin(async move {
                            source.served(half);
                            source.ended(&m, half)?;
                            if m.program.functions.contains_key(&function) {
                                return invoke(&m, function, args).await;
                            }
                            Ok(Value::Undefined)
                        })
                    }),
                )
            }
            Work::Memory { .. } => Self::callback_job(m, st, key, name),
        }
    }
    pub fn advance(&self, m: &Rc<Machine>, st: &Rc<Stream>) -> R<()> {
        if !st.busy.get() {
            return Ok(());
        }
        st.index.set(st.index.get() + 1.0);
        st.remaining.set(st.count.get() - st.index.get());
        if st.half.get() != 0.0 && st.index.get() == st.half.get() {
            st.flags.set(st.flags.get() | 1);
            if st.it_ht.get() {
                Self::interrupt(m, st, true)?;
            }
        }
        if st.index.get() >= st.count.get() {
            st.flags.set(st.flags.get() | 2);
            let count = st.count.get();
            if st.circular.get() {
                st.index.set(0.0);
                st.remaining.set(count);
                st.base.set(st.base.get() + count * Self::item_us(st));
            } else {
                st.busy.set(false);
                put(&st.handle.borrow(), "State", num(1.0));
            }
            let spec = st.spec.borrow().clone();
            match spec.as_ref().map(|s| &s.work) {
                Some(Work::Outside(token)) => {
                    abi::host_fn(m, "dma.done", &[num(*token)])?;
                }
                Some(Work::Native(source)) => source.done(m)?,
                _ => {}
            }
            if st.it_tc.get() {
                Self::interrupt(m, st, false)?;
            }
        }
        Ok(())
    }
    /// stop (0), pause (1), resume (2) and advance (3) of a stream for the JavaScript side.
    pub fn act(self: &Rc<Self>, m: &Rc<Machine>, id: &str, which: u32) -> R<()> {
        let Some(st) = self.stream(id) else {
            return Ok(());
        };
        match which {
            0 => st.stop(),
            1 => {
                if st.busy.get() {
                    st.paused.set(true);
                }
            }
            2 => {
                if st.busy.get() && st.paused.get() {
                    st.paused.set(false);
                    st.base
                        .set(m.micro_time.get() - st.index.get() * Self::item_us(&st));
                    if !st.spec.borrow().as_ref().is_some_and(|s| s.external) {
                        self.schedule(m, &st)?;
                    }
                }
            }
            _ => self.advance(m, &st)?,
        }
        Ok(())
    }
    /// What the JavaScript side reads of a stream: 0 busy, 1 paused, 2 circular, 3 base, 4 index, 5 count,
    /// 6 remaining, 7 gen, 8 inited, 9 the handle.
    pub fn value(&self, id: &str, which: u32) -> Value {
        let Some(st) = self.stream(id) else {
            return Value::Undefined;
        };
        match which {
            0 => Value::Bool(st.busy.get()),
            1 => Value::Bool(st.paused.get()),
            2 => Value::Bool(st.circular.get()),
            3 => num(st.base.get()),
            4 => num(st.index.get()),
            5 => num(st.count.get()),
            6 => num(st.remaining.get()),
            7 => num(st.gen.get()),
            8 => Value::Bool(st.inited.get()),
            _ => st.handle.borrow().clone(),
        }
    }
    pub fn set_value(&self, id: &str, which: u32, v: &Value) {
        let Some(st) = self.stream(id) else {
            return;
        };
        match which {
            0 => st.busy.set(v.truthy()),
            4 => st.index.set(raw(v)),
            5 => st.count.set(raw(v)),
            6 => st.remaining.set(raw(v)),
            7 => st.gen.set(raw(v)),
            _ => {}
        }
    }
    /// HAL_DMA_PollForTransfer: waits in the program's time until the half or the end, or the timeout.
    pub fn poll(self: &Rc<Self>, m: &Rc<Machine>, args: Vec<Value>) -> Run<Value> {
        let (dma, m) = (self.clone(), m.clone());
        Box::pin(async move {
            let arg = |i: usize| args.get(i).cloned().unwrap_or(Value::Undefined);
            let h = dma.handle(&m, &arg(0))?;
            let st = dma.state(&h)?;
            let want = if raw(&arg(1)) == 1.0 { 1 } else { 2 };
            let (timeout, start) = (raw(&arg(2)), m.micro_time.get());
            let forever = timeout == 4_294_967_295.0;
            if !st.busy.get() && st.flags.get() & want == 0 {
                return Ok(num(1.0));
            }
            if st.circular.get() {
                return fail("순환 모드 DMA에는 HAL_DMA_PollForTransfer를 사용할 수 없습니다.");
            }
            while st.flags.get() & want == 0 {
                let left = timeout - (m.micro_time.get() - start) / 1000.0;
                if !forever && left <= 0.0 {
                    if let Some(cell) = slot(&h, "ErrorCode") {
                        let code = to_int32(raw(&cell.value.borrow())) | 0x20;
                        *cell.value.borrow_mut() = num(f64::from(code));
                    }
                    put(&h, "State", num(1.0));
                    st.stop();
                    return Ok(num(3.0));
                }
                let eta = if st.busy.get() {
                    let items = if want == 1 {
                        st.half.get()
                    } else {
                        st.count.get()
                    };
                    ((st.base.get() + items * Self::item_us(&st) - m.micro_time.get()) / 1000.0)
                        .max(0.001)
                } else {
                    left
                };
                stop(&m, Request::Wait(eta.min(if forever { eta } else { left }))).await;
            }
            st.flags
                .set(if want == 2 { 0 } else { st.flags.get() & !1 });
            Ok(num(0.0))
        })
    }
    /// The HAL_DMA_xxx functions and macros: None for a name that is not one (a peripheral's DMA function).
    pub fn call(self: &Rc<Self>, m: &Rc<Machine>, name: &str, args: &[Value]) -> R<Option<Value>> {
        let arg = |i: usize| args.get(i).cloned().unwrap_or(Value::Undefined);
        let (a, b, c, d) = (arg(0), arg(1), arg(2), arg(3));
        let zero = Ok(Some(num(0.0)));
        match name {
            "__HAL_RCC_DMA1_CLK_ENABLE" | "__HAL_RCC_DMA2_CLK_ENABLE" | "__HAL_DMA_ENABLE" => zero,
            "HAL_DMA_Init" => self.init(m, &a).map(Some),
            "HAL_DMA_DeInit" => {
                let h = self.handle(m, &a)?;
                let st = self.state(&h)?;
                st.stop();
                st.inited.set(false);
                put(&h, "State", num(0.0));
                zero
            }
            "HAL_DMA_GetState" => field(&self.handle(m, &a)?, "State").map(Some),
            "HAL_DMA_GetError" => field(&self.handle(m, &a)?, "ErrorCode").map(Some),
            "__HAL_DMA_GET_COUNTER" => {
                let st = self.state(&self.handle(m, &a)?)?;
                let over = !st.busy.get() && st.flags.get() & 2 != 0 && !st.circular.get();
                Ok(Some(num(if over { 0.0 } else { st.remaining.get() })))
            }
            "__HAL_DMA_ENABLE_IT" | "__HAL_DMA_DISABLE_IT" => {
                let st = self.state(&self.handle(m, &a)?)?;
                let (on, bits) = (name == "__HAL_DMA_ENABLE_IT", to_int32(raw(&b)));
                for (bit, cell) in [(0x10, &st.it_tc), (8, &st.it_ht), (4, &st.it_te)] {
                    if bits & bit != 0 {
                        cell.set(on);
                    }
                }
                zero
            }
            "__HAL_DMA_DISABLE" => {
                self.state(&self.handle(m, &a)?)?.stop();
                zero
            }
            "HAL_DMA_RegisterCallback" | "HAL_DMA_UnRegisterCallback" => {
                let h = self.handle(m, &a)?;
                let chosen =
                    |v: &Value| int(v, 0.0, 5.0, "DMA 콜백 ID").map(|i| CALLBACKS[i as usize]);
                if name == "HAL_DMA_UnRegisterCallback" {
                    if raw(&b) == 6.0 {
                        CALLBACKS.iter().for_each(|key| put(&h, key, num(0.0)));
                    } else {
                        put(&h, chosen(&b)?, num(0.0));
                    }
                    return zero;
                }
                if !is_user_function(m, &c) {
                    return fail("HAL_DMA_RegisterCallback: 사용자 함수를 지정하세요.");
                }
                put(&h, chosen(&b)?, c);
                zero
            }
            "HAL_DMA_Start" | "HAL_DMA_Start_IT" => {
                let h = self.handle(m, &a)?;
                let st = self.state(&h)?;
                if !st.inited.get() {
                    return fail(format!("{}: HAL_DMA_Init이 필요합니다.", st.id));
                }
                self.check(m, &h, &st, "MEMTOMEM", 128.0)?;
                let w = self.widths(&h)?;
                let count = int(&d, 1.0, 65535.0, "DMA 길이")?;
                m.buffer_check_range(
                    &b,
                    if w.pinc { count * w.periph } else { w.periph },
                    "DMA 원본",
                )?;
                m.buffer_check_range(&c, if w.minc { count * w.mem } else { w.mem }, "DMA 대상")?;
                let spec = Spec {
                    work: Work::Memory {
                        from: b,
                        to: c,
                        widths: w,
                    },
                    item_us: 4e6 / self.hclk,
                    phase_start: false,
                    external: false,
                    it: name.ends_with("_IT"),
                };
                self.start(m, &h, &st, &a, spec, &d).map(Some)
            }
            "HAL_DMA_Abort" | "HAL_DMA_Abort_IT" => {
                let st = self.state(&self.handle(m, &a)?)?;
                let it = name.ends_with("_IT");
                if !st.busy.get() {
                    return Ok(Some(num(f64::from(u8::from(it)))));
                }
                st.stop();
                if it {
                    Self::callback_job(m, &st, "XferAbortCallback", "abort")?;
                }
                zero
            }
            _ => Ok(None),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_request_table_names_streams_and_channels() {
        let table = requests();
        assert_eq!(table.as_object().map(Map::len), Some(38));
        assert_eq!(
            table["USART3_TX"],
            json!([["DMA1_Stream3", 4], ["DMA1_Stream4", 7]])
        );
        assert_eq!(table["MEMTOMEM"][7], json!(["DMA2_Stream7", null]));
    }
}
