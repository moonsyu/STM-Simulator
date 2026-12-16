//! DCMI (camera capture) on the built-in interpreter, HAL level: the handle, the capture and its timing of
//! `src/hal-dcmi.js` (feature 62 stage 6).
//!
//! A capture starts at the sensor's next frame and takes it line by line into the user's buffer. What the sensor sees
//! and its bytes are the JavaScript side's (the camera part and its image): `dcmi.frame` makes the frame of a moment
//! and `dcmi.copy` puts a piece of it into the buffer.

use super::exec::invoke;
use super::haldma::Stream;
use super::halwdg::field;
use super::{abi, fail, CellRef, Machine, Value, R};
use crate::cparse::to_int32;
use crate::mcu::js_number;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

const FRAME: i32 = 1;
const OVERRUN: i32 = 2;
const ERROR: i32 = 4;
const VSYNC: i32 = 8;
const LINE: i32 = 16;

struct Capture {
    active: Cell<bool>,
    suspended: Cell<bool>,
    snapshot: bool,
    buffer: Value,
    /// The bytes that fit: what was asked for, or the buffer when it is smaller.
    capacity: f64,
    count: f64,
    stream: Rc<Stream>,
    ptr: Value,
}
/// The frame a capture is taking.
struct Shot {
    at: f64,
    bytes: f64,
    lines: f64,
    line_bytes: f64,
    line_us: f64,
    /// The lines taken at once: one with the line interrupt, else about 500 µs of them.
    chunk: f64,
    line: Cell<f64>,
    overrun: Cell<bool>,
}
pub struct Dcmi {
    enabled: bool,
    period: f64,
    inited: RefCell<Value>,
    jpeg: Cell<bool>,
    it: Cell<i32>,
    capture: RefCell<Option<Rc<Capture>>>,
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
fn slot(h: &Value, key: &str) -> R<CellRef> {
    match h {
        Value::Struct(s) => s.field(key),
        _ => None,
    }
    .map_or_else(|| fail(format!("HAL 구조체 필드 오류: {key}")), Ok)
}
fn put(h: &Value, key: &str, value: f64) -> R<()> {
    *slot(h, key)?.value.borrow_mut() = num(value);
    Ok(())
}
fn same(a: &Value, b: &Value) -> bool {
    matches!((a, b), (Value::Struct(a), Value::Struct(b)) if Rc::ptr_eq(a, b))
}
impl Dcmi {
    pub fn new(enabled: bool, period: f64) -> Rc<Dcmi> {
        Rc::new(Dcmi {
            enabled,
            period,
            inited: RefCell::new(Value::Undefined),
            jpeg: Cell::new(false),
            it: Cell::new(0),
            capture: RefCell::new(None),
        })
    }
    pub fn capturing(&self) -> bool {
        self.capture.borrow().is_some()
    }
    pub fn handle(&self, m: &Machine, ptr: &Value) -> R<Value> {
        let h = m.get(&m.pointer_cell(ptr.clone(), &num(0.0))?)?;
        if !matches!(&h, Value::Struct(s) if &*s.ty == "DCMI_HandleTypeDef") {
            return fail("DCMI_HandleTypeDef 포인터가 필요합니다.");
        }
        Ok(h)
    }
    fn has(&self, bit: i32) -> bool {
        self.it.get() & bit != 0
    }
    fn is_on(&self, cap: &Rc<Capture>) -> bool {
        cap.active.get()
            && self
                .capture
                .borrow()
                .as_ref()
                .is_some_and(|c| Rc::ptr_eq(c, cap))
    }
    fn job(m: &Rc<Machine>, cap: &Capture, name: &str, key: &str) -> R<()> {
        let (name, ptr): (Rc<str>, Value) = (
            Rc::from(format!("HAL_DCMI_{name}Callback")),
            cap.ptr.clone(),
        );
        m.native_job(
            "dcmi.queue",
            "DCMI_IRQn",
            &format!("DCMI:{key}"),
            Rc::new(move |m| {
                let (m, name, ptr) = (m.clone(), name.clone(), ptr.clone());
                Box::pin(async move {
                    if m.program.functions.contains_key(&name) {
                        return invoke(&m, name, vec![ptr]).await;
                    }
                    Ok(Value::Undefined)
                })
            }),
        )
    }
    pub fn call(self: &Rc<Self>, m: &Rc<Machine>, name: &str, args: &[Value]) -> R<Value> {
        let arg = |i: usize| args.get(i).cloned().unwrap_or(Value::Undefined);
        let (a, b) = (arg(0), arg(1));
        let zero = Ok(num(0.0));
        if name == "__HAL_RCC_DCMI_CLK_ENABLE" {
            return zero;
        }
        let h = self.handle(m, &a)?;
        if name == "HAL_DCMI_Init" {
            if !matches!(field(&h, "Instance")?, Value::Str(s) if &*s == "DCMI") || !self.enabled {
                return fail("DCMI: Pinout & Configuration에서 DCMI를 활성화하세요.");
            }
            let init = field(&h, "Init")?;
            for key in ["SynchroMode", "ExtendedDataMode", "CaptureRate"] {
                if field(&init, key)?.truthy() {
                    return fail("DCMI: 하드웨어 동기, 8비트, 모든 프레임 캡처를 지원합니다.");
                }
            }
            self.jpeg.set(field(&init, "JPEGMode")?.truthy());
            abi::host_fn(m, "dcmi.callback", &[text("HAL_DCMI_MspInit"), a])?;
            put(&h, "State", 1.0)?;
            put(&h, "ErrorCode", 0.0)?;
            *self.inited.borrow_mut() = h;
            return zero;
        }
        if !same(&self.inited.borrow(), &h) {
            return fail("DCMI: HAL_DCMI_Init이 필요합니다.");
        }
        let suspend = |on: bool| {
            if let Some(cap) = self.capture.borrow().as_ref() {
                cap.suspended.set(on);
            }
        };
        match name {
            "__HAL_DCMI_ENABLE_IT" => self.it.set(self.it.get() | to_int32(raw(&b))),
            "__HAL_DCMI_DISABLE_IT" => self.it.set(self.it.get() & !to_int32(raw(&b))),
            "HAL_DCMI_GetState" => return field(&h, "State"),
            "HAL_DCMI_GetError" => return field(&h, "ErrorCode"),
            "HAL_DCMI_Stop" | "HAL_DCMI_DeInit" => {
                if let Some(cap) = self.capture.borrow_mut().take() {
                    cap.active.set(false);
                    cap.stream.stop();
                }
                put(
                    &h,
                    "State",
                    if name == "HAL_DCMI_DeInit" { 0.0 } else { 1.0 },
                )?;
            }
            "HAL_DCMI_Suspend" => {
                suspend(true);
                put(&h, "State", 4.0)?;
            }
            "HAL_DCMI_Resume" => {
                suspend(false);
                put(&h, "State", 2.0)?;
            }
            "HAL_DCMI_Start_DMA" => return self.start(m, &h, a, &b, arg(2), &arg(3)),
            "HAL_DCMI_ConfigCrop" | "HAL_DCMI_EnableCrop" | "HAL_DCMI_DisableCrop" => {}
            _ => return fail(format!("지원하지 않는 HAL API: {name}")),
        }
        zero
    }
    fn start(
        self: &Rc<Self>,
        m: &Rc<Machine>,
        h: &Value,
        ptr: Value,
        mode: &Value,
        buffer: Value,
        words: &Value,
    ) -> R<Value> {
        if self.capturing() {
            return Ok(num(2.0));
        }
        let mode = raw(mode);
        if mode != 0.0 && mode != 2.0 {
            return fail("DCMI_MODE_CONTINUOUS 또는 DCMI_MODE_SNAPSHOT을 사용하세요.");
        }
        let count = raw(words);
        if count.fract() != 0.0 || !(1.0..=262_140.0).contains(&count) {
            return fail("DCMI DMA 길이(32비트 워드 수)를 확인하세요.");
        }
        abi::host_fn(m, "dcmi.dma", &[])?;
        let dma = m.dma.borrow().clone();
        let Some(dma) = dma else {
            return fail("DCMI: DMA를 쓸 수 없습니다.");
        };
        let (handle, stream, _) = dma.linked(m, h, "DMA_Handle", "DCMI")?;
        dma.check(m, &handle, &stream, "DCMI", 0.0)?;
        let capacity = (count * 4.0).min(m.buffer_byte_length(&buffer)?);
        abi::host_fn(m, "dcmi.notice", &[text("DCMI_IRQn")])?;
        self.it.set(self.it.get() | FRAME | OVERRUN | ERROR);
        let cap = Rc::new(Capture {
            active: Cell::new(true),
            suspended: Cell::new(false),
            snapshot: mode == 2.0,
            buffer,
            capacity,
            count,
            stream,
            ptr,
        });
        *self.capture.borrow_mut() = Some(cap.clone());
        put(h, "State", 2.0)?;
        cap.stream.hold(count);
        put(&handle, "State", 2.0)?;
        let at = ((m.micro_time.get() + 1.0) / self.period).ceil() * self.period;
        self.later(m, cap, at)?;
        Ok(num(0.0))
    }
    /// The sensor's frame at `at` µs.
    fn later(self: &Rc<Self>, m: &Rc<Machine>, cap: Rc<Capture>, at: f64) -> R<()> {
        let dcmi = self.clone();
        m.native_event(at / 1000.0, Rc::new(move |m| dcmi.frame(m, &cap, at)))
    }
    fn frame(self: &Rc<Self>, m: &Rc<Machine>, cap: &Rc<Capture>, at: f64) -> R<()> {
        if !self.is_on(cap) {
            return Ok(());
        }
        // The lines of the frame, its bytes, whether it is a JPEG, and its format's name; nothing without a camera.
        let seen = if cap.suspended.get() {
            Value::Undefined
        } else {
            abi::host_fn(m, "dcmi.frame", &[num(at)])?
        };
        let Value::Init(seen) = seen else {
            // No VSYNC: DCMI keeps waiting.
            return self.later(m, cap.clone(), at + self.period);
        };
        let of = |i: usize| seen.get(i).map_or(f64::NAN, raw);
        let (height, bytes, jpeg) = (of(0), of(1), of(2) != 0.0);
        if self.jpeg.get() != jpeg {
            let format = seen.get(3).map_or_else(String::new, Value::text);
            let mode = if self.jpeg.get() { "ENABLE" } else { "DISABLE" };
            let message =
                format!("[DCMI] JPEGMode({mode})와 카메라 출력 형식({format})이 다릅니다.");
            abi::host_fn(m, "warn", &[text(&message)])?;
        }
        if self.has(VSYNC) {
            Self::job(m, cap, "VsyncEvent", "vsync")?;
        }
        let lines = if jpeg { 1.0 } else { height };
        let line_us = self.period * 0.9 / lines;
        let shot = Rc::new(Shot {
            at,
            bytes,
            lines,
            line_bytes: (bytes / lines).ceil(),
            line_us,
            chunk: if self.has(LINE) {
                1.0
            } else {
                (500.0 / line_us).floor().max(1.0)
            },
            line: Cell::new(0.0),
            overrun: Cell::new(false),
        });
        self.lines(m, cap.clone(), shot)
    }
    /// The event of the next lines of a frame.
    fn lines(self: &Rc<Self>, m: &Rc<Machine>, cap: Rc<Capture>, shot: Rc<Shot>) -> R<()> {
        let until = (shot.line.get() + shot.chunk).min(shot.lines);
        let at = (shot.at + until * shot.line_us) / 1000.0;
        let dcmi = self.clone();
        m.native_event(at, Rc::new(move |m| dcmi.step(m, &cap, &shot)))
    }
    fn step(self: &Rc<Self>, m: &Rc<Machine>, cap: &Rc<Capture>, shot: &Rc<Shot>) -> R<()> {
        if !self.is_on(cap) {
            return Ok(());
        }
        let end = (shot.line.get() + shot.chunk).min(shot.lines);
        while shot.line.get() < end {
            let from = shot.line.get() * shot.line_bytes;
            let there = (shot.bytes.min(from + shot.line_bytes) - from).max(0.0);
            let fits = there.min((cap.capacity - from).max(0.0));
            if fits > 0.0 {
                abi::host_fn(m, "dcmi.copy", &[cap.buffer.clone(), num(from), num(fits)])?;
            }
            if fits < there {
                shot.overrun.set(true);
            }
            let words = (cap.capacity.min(from + there) / 4.0).ceil();
            cap.stream.left((cap.count - words).max(0.0));
            if self.has(LINE) {
                Self::job(m, cap, "LineEvent", "line")?;
            }
            shot.line.set(shot.line.get() + 1.0);
        }
        if shot.line.get() < shot.lines {
            return self.lines(m, cap.clone(), shot.clone());
        }
        let (bytes, overrun) = (shot.bytes.min(cap.capacity), shot.overrun.get());
        abi::host_fn(
            m,
            "dcmi.captured",
            &[text(&js_number(bytes)), num(bytes), Value::Bool(overrun)],
        )?;
        let handle = || m.get(&m.pointer_cell(cap.ptr.clone(), &num(0.0))?);
        if overrun {
            let h = handle()?;
            let code = to_int32(raw(&field(&h, "ErrorCode")?)) | 1;
            put(&h, "ErrorCode", f64::from(code))?;
            Self::job(m, cap, "Error", "error")?;
        }
        if self.has(FRAME) {
            Self::job(m, cap, "FrameEvent", "frame")?;
        }
        if cap.snapshot {
            cap.active.set(false);
            self.capture.borrow_mut().take();
            cap.stream.release();
            return put(&handle()?, "State", 1.0);
        }
        cap.stream.left(cap.count);
        self.later(m, cap.clone(), shot.at + self.period)
    }
}
