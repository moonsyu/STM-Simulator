//! The synchronous USART (HAL_USART) on the built-in interpreter: the handles and the transfers of `src/hal-usart.js`
//! (feature 62 stage 6).
//!
//! A port clocks its frames on CK by itself: a blocking transfer waits a frame for each byte, an interrupt transfer sets
//! a timed event for each, and a DMA transfer goes through the streams (haldma.rs). What a frame does on the wires — the
//! edges of CK and TX, the shift devices that latch them, the RX line — is the JavaScript side's (`usart.exchange`)
//! while the buses are there.

use super::exec::{invoke, stop, Run};
use super::haldma::{Source, Stream};
use super::halwdg::field;
use super::{abi, fail, CellRef, Machine, Request, Value, R};
use crate::mcu::js_number;
use std::cell::RefCell;
use std::rc::Rc;

struct Busy {
    stream: RefCell<Option<Rc<Stream>>>,
}
struct Port {
    id: String,
    /// The number the JavaScript side keeps the wires of this port under.
    wires: f64,
    handle: Value,
    baud: f64,
    busy: RefCell<Option<Rc<Busy>>>,
}
#[derive(Default)]
pub struct Usart {
    ports: RefCell<Vec<Rc<Port>>>,
}
/// A transfer: what goes out, where what comes in is put, and how many.
struct Transfer {
    port: Rc<Port>,
    busy: Rc<Busy>,
    ptr: Value,
    tx: Option<Value>,
    rx: Option<Value>,
    count: f64,
    kind: &'static str,
}
fn num(n: f64) -> Value {
    Value::Num(n)
}
fn text(s: &str) -> Value {
    Value::Str(Rc::from(s))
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
fn put(h: &Value, key: &str, value: f64) {
    if let Some(cell) = slot(h, key) {
        *cell.value.borrow_mut() = num(value);
    }
}
fn same_handle(a: &Value, b: &Value) -> bool {
    matches!((a, b), (Value::Struct(a), Value::Struct(b)) if Rc::ptr_eq(a, b))
}
impl Port {
    fn frame_us(&self) -> f64 {
        10e6 / self.baud
    }
    /// One frame at `at` µs: what the RX line holds at its end.
    fn exchange(&self, m: &Machine, value: f64, at: f64) -> R<Value> {
        abi::host_fn(m, "usart.exchange", &[num(self.wires), num(value), num(at)])
    }
    fn is_busy_with(&self, job: &Rc<Busy>) -> bool {
        self.busy
            .borrow()
            .as_ref()
            .is_some_and(|b| Rc::ptr_eq(b, job))
    }
}
impl Transfer {
    fn item(&self, m: &Machine, i: f64) -> R<()> {
        let value = match &self.tx {
            Some(tx) => m
                .buffer_read(tx, i, 1)?
                .first()
                .copied()
                .unwrap_or(f64::NAN),
            None => 255.0,
        };
        let at = m.micro_time.get() - self.port.frame_us();
        let answer = self.port.exchange(m, value, at)?;
        match &self.rx {
            Some(rx) => m.buffer_write_element(rx, i, 1.0, &answer),
            None => Ok(()),
        }
    }
    /// The interrupt of the end has come: the port is free before the callback runs.
    fn free(&self) {
        if self.port.is_busy_with(&self.busy) {
            self.port.busy.borrow_mut().take();
            put(&self.port.handle, "State", 1.0);
        }
    }
    /// An interrupt transfer: a timed event for each frame, then the interrupt.
    fn step(self: &Rc<Self>, m: &Rc<Machine>, i: f64) -> R<()> {
        let t = self.clone();
        let at = (m.micro_time.get() + self.port.frame_us()) / 1000.0;
        m.native_event(
            at,
            Rc::new(move |m| {
                if !t.port.is_busy_with(&t.busy) {
                    return Ok(());
                }
                t.item(m, i)?;
                if i + 1.0 < t.count {
                    return t.step(m, i + 1.0);
                }
                let (irq, key) = (
                    format!("{}_IRQn", t.port.id),
                    format!("{}:usart", t.port.id),
                );
                let t = t.clone();
                m.native_job(
                    "usart.queue",
                    &irq,
                    &key,
                    Rc::new(move |m| {
                        let (m, t) = (m.clone(), t.clone());
                        Box::pin(async move {
                            t.free();
                            let (name, args) = t.callback(false);
                            let name: Rc<str> = Rc::from(name);
                            if m.program.functions.contains_key(&name) {
                                return invoke(&m, name, args).await;
                            }
                            Ok(Value::Undefined)
                        })
                    }),
                )
            }),
        )
    }
}
impl Source for Transfer {
    fn item(&self, m: &Rc<Machine>, i: f64) -> R<()> {
        Transfer::item(self, m, i)
    }
    fn done(&self, _: &Rc<Machine>) -> R<()> {
        Ok(())
    }
    fn callback(&self, half: bool) -> (String, Vec<Value>) {
        let name = if half {
            let kind = if self.kind == "TxRx" { "Rx" } else { self.kind };
            format!("HAL_USART_{kind}HalfCpltCallback")
        } else {
            format!("HAL_USART_{}CpltCallback", self.kind)
        };
        (name, vec![self.ptr.clone()])
    }
    fn served(&self, half: bool) {
        if !half {
            self.free();
        }
    }
}
/// The buffers and the count of a transfer function: what goes out, where what comes in is put, how many, the timeout.
/// A NULL buffer is none.
fn buffers(which: &str, args: &[Value]) -> (Option<Value>, Option<Value>, Value, Value) {
    let arg = |i: usize| args.get(i).cloned().unwrap_or(Value::Undefined);
    let given = |v: Value| Some(v).filter(Value::truthy);
    match which {
        "TransmitReceive" => (given(arg(1)), given(arg(2)), arg(3), arg(4)),
        "Receive" => (None, given(arg(1)), arg(2), arg(3)),
        _ => (given(arg(1)), None, arg(2), arg(3)),
    }
}
fn check(m: &Machine, tx: Option<&Value>, rx: Option<&Value>, count: f64) -> R<()> {
    if let Some(tx) = tx {
        m.buffer_check_range(tx, count, "USART 송신")?;
    }
    if let Some(rx) = rx {
        m.buffer_check_range(rx, count, "USART 수신")?;
    }
    Ok(())
}
fn busy_state(both: bool, sends: bool) -> f64 {
    if both {
        50.0
    } else if sends {
        18.0
    } else {
        34.0
    }
}
impl Usart {
    /// The handle a pointer points to, and the name of its peripheral.
    pub fn handle(&self, m: &Machine, ptr: &Value) -> R<(Value, String)> {
        let h = m.get(&m.pointer_cell(ptr.clone(), &num(0.0))?)?;
        if !matches!(&h, Value::Struct(s) if &*s.ty == "USART_HandleTypeDef") {
            return fail("USART_HandleTypeDef 포인터가 필요합니다.");
        }
        let id = field(&h, "Instance")?.text();
        Ok((h, id))
    }
    fn port(&self, m: &Machine, ptr: &Value) -> R<Rc<Port>> {
        let (h, id) = self.handle(m, ptr)?;
        match self.ports.borrow().iter().find(|p| p.id == id) {
            Some(p) if same_handle(&p.handle, &h) => Ok(p.clone()),
            _ => fail(format!("{id}: HAL_USART_Init이 필요합니다.")),
        }
    }
    fn init(&self, m: &Machine, ptr: &Value) -> R<()> {
        let (h, id) = self.handle(m, ptr)?;
        let init = field(&h, "Init")?;
        let get = |key: &str| field(&init, key);
        // Enabled in the Pinout, synchronous, then its baud rate, CPOL, CPHA and LastBit.
        let given = match abi::host_fn(m, "usart.config", &[text(&id)])? {
            Value::Init(values) => values,
            _ => Rc::new(Vec::new()),
        };
        let config = |i: usize| given.get(i).cloned().unwrap_or(Value::Undefined);
        if !config(0).truthy() {
            return fail(format!(
                "{id}: Pinout & Configuration에서 주변장치를 활성화하세요."
            ));
        }
        if !config(1).truthy() {
            return fail(format!(
                "{id}: Pinout에서 동기(Synchronous) 모드를 선택하세요."
            ));
        }
        if get("WordLength")?.truthy() || get("StopBits")?.truthy() || get("Parity")?.truthy() {
            return fail(format!(
                "{id}: 8비트, 정지 1비트, 패리티 없음만 지원합니다."
            ));
        }
        if ![Some(4.0), Some(8.0), Some(12.0)].contains(&get("Mode")?.num()) {
            return fail(format!("{id}: USART_MODE_TX/RX/TX_RX를 사용하세요."));
        }
        let baud = get("BaudRate")?;
        if !baud.same(&config(2)) {
            return fail(format!("{id}: 소스와 Pinout의 baud rate가 다릅니다."));
        }
        abi::host_fn(
            m,
            "usart.callback",
            &[text("HAL_USART_MspInit"), ptr.clone()],
        )?;
        let bit = |key: &str| get(key).map(|v| num(f64::from(u8::from(v.truthy()))));
        let clock = [bit("CLKPolarity")?, bit("CLKPhase")?, bit("CLKLastBit")?];
        let [cpol, cpha, last] = clock.clone();
        let wires = abi::host_fn(
            m,
            "usart.open",
            &[text(&id), baud.clone(), cpol, cpha, last],
        )?;
        if clock
            .iter()
            .enumerate()
            .any(|(i, v)| !v.same(&config(3 + i)))
        {
            let message =
                format!("[USART] {id}: 소스의 CPOL/CPHA/LastBit가 Pinout 설정과 다릅니다.");
            abi::host_fn(m, "warn", &[text(&message)])?;
        }
        put(&h, "State", 1.0);
        put(&h, "ErrorCode", 0.0);
        let mut ports = self.ports.borrow_mut();
        ports.retain(|p| p.id != id);
        ports.push(Rc::new(Port {
            id,
            wires: wires.num().unwrap_or(0.0),
            handle: h,
            baud: baud.num().unwrap_or(f64::NAN),
            busy: RefCell::new(None),
        }));
        Ok(())
    }
    /// HAL_USART_Transmit, _Receive and _TransmitReceive: the program waits for each frame.
    pub fn blocking(self: &Rc<Self>, m: &Rc<Machine>, name: &str, args: Vec<Value>) -> Run<Value> {
        let (usart, m) = (self.clone(), m.clone());
        let which = name.trim_start_matches("HAL_USART_").to_string();
        Box::pin(async move {
            let ptr = args.first().cloned().unwrap_or(Value::Undefined);
            let p = usart.port(&m, &ptr)?;
            let (tx, rx, count, timeout) = buffers(&which, &args);
            let count = int(&count, 1.0, 65535.0, "USART 길이")?;
            let timeout = int(&timeout, 0.0, 4_294_967_295.0, "USART timeout")?;
            if p.busy.borrow().is_some() {
                return Ok(num(2.0));
            }
            check(&m, tx.as_ref(), rx.as_ref(), count)?;
            let frame = p.frame_us();
            if count * frame / 1000.0 > timeout {
                if timeout != 0.0 {
                    stop(&m, Request::Wait(timeout)).await;
                }
                return Ok(num(3.0));
            }
            let bytes = match &tx {
                Some(tx) => m.buffer_read(tx, 0.0, count as usize)?,
                None => vec![255.0; count as usize],
            };
            put(
                &p.handle,
                "State",
                busy_state(which == "TransmitReceive", tx.is_some()),
            );
            for (i, byte) in bytes.into_iter().enumerate() {
                let answer = p.exchange(&m, byte, m.micro_time.get())?;
                if let Some(rx) = &rx {
                    m.buffer_write_element(rx, i as f64, 1.0, &answer)?;
                }
                stop(&m, Request::Wait(frame / 1000.0)).await;
            }
            let message = format!(
                "{} 동기 {} {} B · {} Hz CK",
                p.id,
                if tx.is_some() { "TX" } else { "RX" },
                js_number(count),
                js_number(p.baud)
            );
            put(&p.handle, "State", 1.0);
            abi::host_fn(&m, "usart.report", &[text(&message)])?;
            Ok(num(0.0))
        })
    }
    pub fn call(&self, m: &Rc<Machine>, name: &str, args: &[Value]) -> R<Value> {
        let a = args.first().cloned().unwrap_or(Value::Undefined);
        let zero = Ok(num(0.0));
        match name {
            "HAL_USART_Init" => return self.init(m, &a).map(|()| num(0.0)),
            "HAL_USART_DeInit" => {
                let (_, id) = self.handle(m, &a)?;
                self.ports.borrow_mut().retain(|p| p.id != id);
                return zero;
            }
            "HAL_USART_GetState" => return field(&self.handle(m, &a)?.0, "State"),
            "HAL_USART_GetError" => return field(&self.handle(m, &a)?.0, "ErrorCode"),
            _ => {}
        }
        let p = self.port(m, &a)?;
        if name == "HAL_USART_Abort" {
            if let Some(job) = p.busy.borrow_mut().take() {
                if let Some(st) = job.stream.borrow().as_ref() {
                    st.stop();
                }
            }
            put(&p.handle, "State", 1.0);
            return zero;
        }
        let parts = name
            .strip_prefix("HAL_USART_")
            .and_then(|s| s.rsplit_once('_'));
        let Some((which @ ("Transmit" | "Receive" | "TransmitReceive"), how @ ("IT" | "DMA"))) =
            parts
        else {
            return fail(format!("지원하지 않는 HAL API: {name}"));
        };
        if p.busy.borrow().is_some() {
            return Ok(num(2.0));
        }
        let (tx, rx, count, _) = buffers(which, args);
        let count = int(&count, 1.0, 65535.0, "USART 길이")?;
        check(m, tx.as_ref(), rx.as_ref(), count)?;
        let both = which == "TransmitReceive";
        let kind = if both {
            "TxRx"
        } else if tx.is_some() {
            "Tx"
        } else {
            "Rx"
        };
        let busy = Rc::new(Busy {
            stream: RefCell::new(None),
        });
        *p.busy.borrow_mut() = Some(busy.clone());
        put(&p.handle, "State", busy_state(both, tx.is_some()));
        abi::host_fn(m, "usart.notice", &[text(&format!("{}_IRQn", p.id))])?;
        let receives = rx.is_some();
        let transfer = Rc::new(Transfer {
            port: p.clone(),
            busy: busy.clone(),
            ptr: a,
            tx,
            rx,
            count,
            kind,
        });
        if how == "IT" {
            return transfer.step(m, 0.0).map(|()| num(0.0));
        }
        abi::host_fn(m, "usart.dma", &[])?;
        let dma = m.dma.borrow().clone();
        let Some(dma) = dma else {
            return fail(format!("{}: DMA를 쓸 수 없습니다.", p.id));
        };
        let (key, end, direction) = if receives {
            ("hdmarx", "_RX", 0.0)
        } else {
            ("hdmatx", "_TX", 64.0)
        };
        let (handle, stream, link) = dma.linked(m, &p.handle, key, &p.id)?;
        dma.check(m, &handle, &stream, &format!("{}{end}", p.id), direction)?;
        *busy.stream.borrow_mut() = Some(stream.clone());
        dma.start_native(m, &handle, &stream, &link, count, p.frame_us(), transfer)
    }
}
