//! The serial buses of the STM32 HAL on the built-in interpreter (`src/hal.js` and `src/hal-dma.js`; feature 62
//! stage 6): the UART, I2C and SPI functions — waiting, with interrupts and with DMA — and this board as the I2C or SPI
//! slave of another board.
//!
//! The wires and the devices on them are the JavaScript side's while the buses are there (`bus.*`).

use super::exec::{invoke, stop, Run};
use super::haldma::{Dma, Source, Stream, Widths};
use super::{abi, fail, CellRef, Machine, Request, Value, R};
use crate::bus::Bus;
use crate::cparse::to_int32;
use crate::jsval::js_number;
use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::rc::Rc;

/// A reception in the background: into a buffer, byte by byte as they come.
struct Receive {
    handle: Value,
    buffer: Value,
    count: f64,
    index: Cell<f64>,
}
/// A reception through DMA, with the line's idle state for HAL_UARTEx_ReceiveToIdle_DMA.
struct ReceiveDma {
    handle: Value,
    buffer: Value,
    width: f64,
    to_idle: bool,
    stream: Rc<Stream>,
    /// The bytes since the last event, and when the last one came.
    since: Cell<u32>,
    last: Cell<Option<f64>>,
}
#[derive(Default)]
struct Uart {
    id: String,
    baud: Cell<f64>,
    rx: RefCell<Option<Rc<Receive>>>,
    rx_dma: RefCell<Option<Rc<ReceiveDma>>>,
    /// The handle of a transmission in the background, and when it ends.
    tx: RefCell<Option<(Value, f64)>>,
    tx_dma: RefCell<Option<Rc<Stream>>>,
    /// Bytes were lost (with the wire error model).
    overrun: Cell<bool>,
    /// Its line to the circuit.
    line: std::cell::OnceCell<Rc<Bus>>,
}
#[derive(Clone, Copy, PartialEq)]
enum Slot {
    I2cRx,
    I2cTx,
    Spi,
}
/// A transfer as a slave: the master moves it.
struct SlaveJob {
    slot: Slot,
    handle: Value,
    count: usize,
    index: Cell<usize>,
    rx: Option<Value>,
    tx: Option<Vec<f64>>,
    interrupt: bool,
    done: Cell<bool>,
    irq: String,
    callback: &'static str,
}
#[derive(Default)]
struct Slave {
    /// The own address of I2C1 (7 bits; 0 for none), and whether the program has listened on it.
    address: Cell<f64>,
    listening: Cell<bool>,
    /// The SPI is a slave.
    spi: Cell<bool>,
    jobs: RefCell<Vec<Rc<SlaveJob>>>,
    /// What arrived while the program was not waiting.
    i2c_held: RefCell<VecDeque<f64>>,
    spi_held: RefCell<VecDeque<f64>>,
}
#[derive(Default)]
pub struct Buses {
    uarts: RefCell<Vec<Rc<Uart>>>,
    /// The SPI and I2C instances a transfer in the background uses, with its stream when it goes through DMA.
    spi: RefCell<Vec<(String, Rc<Stream>)>>,
    i2c: RefCell<Vec<(String, u32)>>,
    next: Cell<u32>,
    slave: Slave,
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
fn at(m: &Machine, ptr: &Value) -> R<Value> {
    m.get(&m.pointer_cell(ptr.clone(), &num(0.0))?)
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
fn host(m: &Machine, name: &str, args: &[Value]) -> R<Value> {
    abi::host_fn(m, name, args)
}
/// A job of the interrupt queue that calls a function of the program, when it has it.
fn job(
    m: &Rc<Machine>,
    irq: &str,
    key: &str,
    name: &str,
    args: Vec<Value>,
    before: Rc<dyn Fn()>,
) -> R<()> {
    let name: Rc<str> = Rc::from(name);
    m.native_job(
        irq,
        key,
        Rc::new(move |m| {
            let (m, name, args, before) = (m.clone(), name.clone(), args.clone(), before.clone());
            Box::pin(async move {
                before();
                if m.program.functions.contains_key(&name) {
                    return invoke(&m, name, args).await;
                }
                Ok(Value::Undefined)
            })
        }),
    )
}
fn nothing() -> Rc<dyn Fn()> {
    Rc::new(|| {})
}
/// The bytes of a buffer a transfer sends, each checked.
pub(super) fn bytes(m: &Machine, buffer: &Value, count: &Value) -> R<Vec<f64>> {
    let count = int(count, 1.0, 256.0, "전송 길이")? as usize;
    if let Value::Str(s) = buffer {
        let units: Vec<u16> = s.encode_utf16().collect();
        if count > units.len() + 1 {
            return fail("문자열 범위를 벗어난 전송");
        }
        return Ok((0..count)
            .map(|i| units.get(i).map_or(0.0, |u| f64::from(*u)))
            .collect());
    }
    (0..count)
        .map(|i| {
            let cell = m.pointer_cell(buffer.clone(), &num(i as f64))?;
            int(&m.get(&cell)?, 0.0, 255.0, "전송 바이트")
        })
        .collect()
}
fn list(values: &[f64]) -> Value {
    Value::Init(Rc::new(values.iter().map(|v| num(*v)).collect()))
}
fn numbers(v: &Value) -> Vec<f64> {
    match v {
        Value::Init(values) => values.iter().map(raw).collect(),
        _ => Vec::new(),
    }
}
/// A 7-bit I2C address as the HAL takes it: shifted by one.
fn address(v: &Value) -> R<f64> {
    let given = int(v, 16.0, 238.0, "HAL I2C 주소(7비트 주소 << 1)")?;
    if given % 2.0 != 0.0 {
        return fail("HAL I2C 주소는 7비트 주소를 왼쪽으로 1비트 이동하세요.");
    }
    Ok(given / 2.0)
}
fn dma_of(m: &Rc<Machine>) -> R<Rc<Dma>> {
    let dma = m.dma.borrow().clone();
    dma.map_or_else(|| fail("DMA를 쓸 수 없습니다."), Ok)
}

// ---- the transfers the DMA engine moves
/// What an item of a transfer does, and what the half and the end call.
struct Moving<F: Fn(&Rc<Machine>, f64) -> R<()>, D: Fn()> {
    item: F,
    done: D,
    half: Option<(String, Vec<Value>)>,
    full: (String, Vec<Value>),
    before: Option<Rc<dyn Fn()>>,
}
impl<F: Fn(&Rc<Machine>, f64) -> R<()>, D: Fn()> Source for Moving<F, D> {
    fn item(&self, m: &Rc<Machine>, i: f64) -> R<()> {
        (self.item)(m, i)
    }
    fn done(&self, _: &Rc<Machine>) -> R<()> {
        (self.done)();
        Ok(())
    }
    fn callback(&self, half: bool) -> (String, Vec<Value>) {
        if half {
            self.half.clone().unwrap_or_default()
        } else {
            self.full.clone()
        }
    }
    fn served(&self, half: bool) {
        if let Some(before) = self.before.as_ref().filter(|_| !half) {
            before();
        }
    }
}
impl Uart {
    fn byte_us(&self) -> f64 {
        1e7 / self.baud.get()
    }
    fn line(&self, m: &Machine) -> R<Option<&Rc<Bus>>> {
        if self.line.get().is_none() {
            let at = raw(&host(m, "bus.line", &[text(&self.id)])?);
            if let Some(bus) = crate::bus::shared(at as usize) {
                let _ = self.line.set(bus);
            }
        }
        Ok(self.line.get())
    }
    fn available(&self, m: &Machine) -> R<bool> {
        let line = self.line(m)?;
        match line.and_then(|l| l.waits(m.micro_time.get())) {
            Some(waits) => Ok(waits),
            None => fail("Serial1.begin(baud)를 먼저 호출하세요."),
        }
    }
    /// The next received byte, its error bits and when it came.
    fn read(&self, m: &Machine) -> R<[f64; 3]> {
        let got = numbers(&host(m, "bus.uartRead", &[text(&self.id)])?);
        Ok([
            got.first().copied().unwrap_or(-1.0),
            got.get(1).copied().unwrap_or(0.0),
            got.get(2).copied().unwrap_or(0.0),
        ])
    }
    fn write(&self, m: &Machine, data: &[f64]) -> R<()> {
        host(m, "bus.uartWrite", &[text(&self.id), list(data)]).map(|_| ())
    }
    fn irq(&self) -> String {
        format!("{}_IRQn", self.id)
    }
    /// The error interrupt: ErrorCode is accumulated and HAL_UART_ErrorCallback runs from the USART IRQ.
    fn error(&self, m: &Rc<Machine>, handle: &Value, code: f64) -> R<()> {
        let h = at(m, handle)?;
        if let Some(cell) = slot(&h, "ErrorCode") {
            let all = to_int32(raw(&cell.value.borrow())) | to_int32(code);
            *cell.value.borrow_mut() = num(f64::from(all));
        }
        let name: Rc<str> = Rc::from("HAL_UART_ErrorCallback");
        let handle = handle.clone();
        m.native_job(
            &self.irq(),
            &format!("{}:error", self.id),
            Rc::new(move |m| {
                let (m, name, handle, h) = (m.clone(), name.clone(), handle.clone(), h.clone());
                Box::pin(async move {
                    if m.program.functions.contains_key(&name) {
                        invoke(&m, name, vec![handle]).await?;
                    }
                    put(&h, "ErrorCode", 0.0);
                    Ok(Value::Undefined)
                })
            }),
        )
    }
}
impl Buses {
    fn uart(&self, id: &str) -> Rc<Uart> {
        let mut uarts = self.uarts.borrow_mut();
        if let Some(u) = uarts.iter().find(|u| u.id == id) {
            return u.clone();
        }
        let made = Rc::new(Uart {
            id: id.into(),
            baud: Cell::new(9600.0),
            ..Uart::default()
        });
        uarts.push(made.clone());
        made
    }
    /// HAL_UART_Init has set the speed of an instance.
    pub fn uart_ready(&self, id: &str, baud: f64) {
        self.uart(id).baud.set(baud);
    }
    fn uart_of(&self, m: &Machine, ptr: &Value) -> R<Rc<Uart>> {
        let id = m.hal_core()?.require(m, ptr, "UART")?;
        Ok(self.uart(&id))
    }
    /// The reception and the transmission of an instance an adapter asks about: 1 receives, 2 sends in the background.
    pub fn uart_busy(&self, id: &str) -> f64 {
        let u = self.uart(id);
        let rx = u.rx.borrow().is_some() || u.rx_dma.borrow().is_some();
        let tx = u.tx.borrow().is_some() || u.tx_dma.borrow().is_some();
        f64::from(u8::from(rx) + 2 * u8::from(tx))
    }
    fn uart_call(&self, m: &Rc<Machine>, name: &str, args: &[Value]) -> R<f64> {
        let arg = |i: usize| args.get(i).cloned().unwrap_or(Value::Undefined);
        let (ptr, buffer, count) = (arg(0), arg(1), arg(2));
        let u = self.uart_of(m, &ptr)?;
        match name {
            "HAL_UART_GetState" => Ok(32.0),
            "HAL_UART_Receive_IT" => {
                if u.rx.borrow().is_some() || u.rx_dma.borrow().is_some() {
                    return Ok(2.0);
                }
                let count = int(&count, 1.0, 256.0, "UART 수신 길이")?;
                m.pointer_cell(buffer.clone(), &num(count - 1.0))?;
                *u.rx.borrow_mut() = Some(Rc::new(Receive {
                    handle: ptr,
                    buffer,
                    count,
                    index: Cell::new(0.0),
                }));
                Ok(0.0)
            }
            "HAL_UART_Transmit_IT" => {
                if u.tx.borrow().is_some() || u.tx_dma.borrow().is_some() {
                    return Ok(2.0);
                }
                let data = bytes(m, &buffer, &count)?;
                let ms = raw(&count) * 10000.0 / u.baud.get();
                u.write(m, &data)?;
                *u.tx.borrow_mut() = Some((ptr, m.micro_time.get() + ms * 1000.0));
                m.native_event(m.micro_time.get() / 1000.0 + ms, Rc::new(|_| Ok(())))?;
                Ok(0.0)
            }
            _ => self.uart_dma(m, name, &u, ptr, buffer, &count),
        }
    }
    fn uart_dma(
        &self,
        m: &Rc<Machine>,
        name: &str,
        u: &Rc<Uart>,
        ptr: Value,
        buffer: Value,
        count: &Value,
    ) -> R<f64> {
        let h = at(m, &ptr)?;
        let stop_tx = || {
            if let Some(st) = u.tx_dma.borrow_mut().take() {
                st.stop();
            }
            u.tx.borrow_mut().take();
            put(&h, "gState", 32.0);
        };
        let stop_rx = || {
            if let Some(job) = u.rx_dma.borrow_mut().take() {
                job.stream.stop();
            }
            u.rx.borrow_mut().take();
            put(&h, "RxState", 32.0);
        };
        match name {
            "HAL_UART_DMAStop" | "HAL_UART_Abort" => {
                stop_tx();
                stop_rx();
            }
            "HAL_UART_AbortReceive" => stop_rx(),
            "HAL_UART_AbortTransmit" => stop_tx(),
            "HAL_UART_DMAPause" | "HAL_UART_DMAResume" => {
                let dma = dma_of(m)?;
                let which = if name == "HAL_UART_DMAPause" { 1 } else { 2 };
                let tx = u.tx_dma.borrow().clone();
                let rx = u.rx_dma.borrow().as_ref().map(|j| j.stream.clone());
                for st in tx.into_iter().chain(rx) {
                    dma.act(m, &st.name().text(), which)?;
                }
            }
            "HAL_UART_Transmit_DMA" => return self.uart_send(m, u, &h, ptr, buffer, count),
            _ => return self.uart_take(m, name, u, &h, ptr, buffer, count),
        }
        Ok(0.0)
    }
    fn uart_send(
        &self,
        m: &Rc<Machine>,
        u: &Rc<Uart>,
        h: &Value,
        ptr: Value,
        buffer: Value,
        count: &Value,
    ) -> R<f64> {
        if u.tx.borrow().is_some() || u.tx_dma.borrow().is_some() {
            return Ok(2.0);
        }
        let count = int(count, 1.0, 65535.0, "UART DMA 길이")?;
        let dma = dma_of(m)?;
        let (dh, st, link) = dma.linked(m, h, "hdmatx", &u.id)?;
        dma.check(m, &dh, &st, &format!("{}_TX", u.id), 64.0)?;
        let w = dma.widths(&dh)?;
        m.buffer_check_range(&buffer, count * w.mem, "UART DMA 송신")?;
        m.watch(&u.irq())?;
        put(h, "gState", 33.0);
        *u.tx_dma.borrow_mut() = Some(st.clone());
        let half = ("HAL_UART_TxHalfCpltCallback".to_string(), vec![ptr.clone()]);
        let full = ("HAL_UART_TxCpltCallback".to_string(), vec![ptr.clone()]);
        let (port, stream, handle, us) = (u.clone(), st.clone(), h.clone(), u.byte_us());
        let source = SendDma {
            port,
            stream,
            handle,
            ptr,
            buffer,
            widths: w,
            count,
            us,
            half,
            full,
        };
        dma.start_paced(m, (&dh, &st, &link), count, us, 1, Rc::new(source))
            .map(|v| raw(&v))
    }
    #[allow(clippy::too_many_arguments)]
    fn uart_take(
        &self,
        m: &Rc<Machine>,
        name: &str,
        u: &Rc<Uart>,
        h: &Value,
        ptr: Value,
        buffer: Value,
        count: &Value,
    ) -> R<f64> {
        if u.rx.borrow().is_some() || u.rx_dma.borrow().is_some() {
            return Ok(2.0);
        }
        let count = int(count, 1.0, 65535.0, "UART DMA 길이")?;
        let dma = dma_of(m)?;
        let (dh, st, link) = dma.linked(m, h, "hdmarx", &u.id)?;
        dma.check(m, &dh, &st, &format!("{}_RX", u.id), 0.0)?;
        let (w, to_idle) = (dma.widths(&dh)?, name.contains("ToIdle"));
        m.buffer_check_range(&buffer, count * w.mem, "UART DMA 수신")?;
        m.watch(&u.irq())?;
        put(h, "RxState", 34.0);
        put(h, "ReceptionType", f64::from(u8::from(to_idle)));
        let job = Rc::new(ReceiveDma {
            handle: ptr.clone(),
            buffer,
            width: w.mem,
            to_idle,
            stream: st.clone(),
            since: Cell::new(0),
            last: Cell::new(None),
        });
        *u.rx_dma.borrow_mut() = Some(job.clone());
        let source = TakeDma {
            port: u.clone(),
            job,
            handle: h.clone(),
            ptr,
            count,
        };
        dma.start_paced(m, (&dh, &st, &link), count, u.byte_us(), 2, Rc::new(source))
            .map(|v| raw(&v))
    }
    /// Called at every step of the session: what has arrived goes to who waits for it, and what was sent has ended.
    pub fn poll(&self, m: &Rc<Machine>, noisy: bool) -> R<()> {
        let uarts = self.uarts.borrow().clone();
        let now = m.micro_time.get();
        for u in &uarts {
            // Overrun (with the wire error model): bytes arriving while nobody reads RDR are lost; the next reception
            // in the background reports HAL_UART_ERROR_ORE and is aborted like the real HAL.
            if noisy {
                let waits = u.rx.borrow().is_some() || u.rx_dma.borrow().is_some();
                if !waits && u.line(m)?.is_some_and(|l| l.overrun(now)) {
                    u.overrun.set(true);
                }
                if waits && u.overrun.replace(false) {
                    let dma = u.rx_dma.borrow_mut().take();
                    let plain = u.rx.borrow_mut().take();
                    if let Some(job) = &dma {
                        job.stream.stop();
                    }
                    if let Some(handle) = plain
                        .map(|j| j.handle.clone())
                        .or(dma.map(|j| j.handle.clone()))
                    {
                        put(&at(m, &handle)?, "RxState", 32.0);
                        u.error(m, &handle, 8.0)?;
                    }
                    continue;
                }
            }
            let sent =
                u.tx.borrow()
                    .as_ref()
                    .filter(|(_, end)| *end <= now + 1e-6)
                    .map(|(h, _)| h.clone());
            if let Some(handle) = sent {
                u.tx.borrow_mut().take();
                job(
                    m,
                    &u.irq(),
                    &format!("{}:tx", u.id),
                    "HAL_UART_TxCpltCallback",
                    vec![handle],
                    nothing(),
                )?;
            }
            let waiting = u.rx.borrow().clone();
            if let Some(r) = waiting {
                while r.index.get() < r.count && u.available(m)? {
                    let [value, error, _] = u.read(m)?;
                    let cell = m.pointer_cell(r.buffer.clone(), &num(r.index.get()))?;
                    r.index.set(r.index.get() + 1.0);
                    m.set(&cell, num(value))?;
                    if error != 0.0 {
                        u.error(m, &r.handle, error)?;
                    }
                }
                if r.index.get() == r.count {
                    u.rx.borrow_mut().take();
                    job(
                        m,
                        &u.irq(),
                        &format!("{}:rx", u.id),
                        "HAL_UART_RxCpltCallback",
                        vec![r.handle.clone()],
                        nothing(),
                    )?;
                }
            }
        }
        Ok(())
    }
    /// UART reception through DMA is fed by arriving bytes (not by a timer), including the detection of the idle line.
    pub fn poll_dma(&self, m: &Rc<Machine>) -> R<()> {
        let uarts = self.uarts.borrow().clone();
        for u in &uarts {
            let Some(r) = u.rx_dma.borrow().clone() else {
                continue;
            };
            let (st, frame) = (&r.stream, u.byte_us());
            if !st.is_busy() || st.is_paused() {
                continue;
            }
            let mine = || {
                u.rx_dma
                    .borrow()
                    .as_ref()
                    .is_some_and(|x| Rc::ptr_eq(x, &r))
            };
            let dma = dma_of(m)?;
            while mine() && st.is_busy() && u.available(m)? {
                let [value, error, came] = u.read(m)?;
                m.buffer_write_element(&r.buffer, st.place(), r.width, &num(value))?;
                r.last.set(Some(came));
                r.since.set(r.since.get() + 1);
                m.native_event((came + frame) / 1000.0, Rc::new(|_| Ok(())))?;
                if error != 0.0 {
                    // DMA reception with a line error: HAL aborts the transfer and reports through ErrorCallback.
                    st.stop();
                    u.rx_dma.borrow_mut().take();
                    put(&at(m, &r.handle)?, "RxState", 32.0);
                    u.error(m, &r.handle, error)?;
                    break;
                }
                dma.advance(m, st)?;
            }
            let quiet = r
                .last
                .get()
                .is_some_and(|last| m.micro_time.get() >= last + frame - 1e-6);
            if !mine() || !r.to_idle || r.since.get() == 0 || !quiet || u.available(m)? {
                continue;
            }
            let size = st.place();
            if size <= 0.0 || size >= st.length() {
                continue;
            }
            r.since.set(0);
            let h = at(m, &r.handle)?;
            if !st.circular() {
                st.stop();
                u.rx_dma.borrow_mut().take();
                put(&h, "RxState", 32.0);
            }
            let (handle, args) = (h.clone(), vec![r.handle.clone(), num(size)]);
            let idle: Rc<dyn Fn()> = Rc::new(move || put(&handle, "RxEventType", 2.0));
            job(
                m,
                &u.irq(),
                &format!("{}:idle", u.id),
                "HAL_UARTEx_RxEventCallback",
                args,
                idle,
            )?;
        }
        Ok(())
    }
    // ---- waiting
    /// HAL_UART_Transmit, HAL_UART_Receive and the waiting functions of a slave.
    pub fn blocking(self: &Rc<Self>, m: &Rc<Machine>, name: &str, args: Vec<Value>) -> Run<Value> {
        let (bus, m, name) = (self.clone(), m.clone(), name.to_string());
        Box::pin(async move {
            let atomic = m.atomic.get() != 0.0;
            // In an interrupt callback only a transmit is possible (HAL polls the data register; no time passes here).
            if atomic && name != "HAL_UART_Transmit" {
                return fail(format!("{name}: 인터럽트 콜백에서 대기할 수 없습니다."));
            }
            let arg = |i: usize| args.get(i).cloned().unwrap_or(Value::Undefined);
            let start = m.micro_time.get() / 1000.0;
            if name.contains("I2C_Slave") || name.starts_with("HAL_SPI_") {
                let last = if name == "HAL_SPI_TransmitReceive" {
                    4
                } else {
                    3
                };
                let timeout = int(&arg(last), 0.0, 4_294_967_295.0, "대기 시간")?;
                let Some(job) = bus.arm(&m, &name, &args, false)? else {
                    return Ok(num(2.0));
                };
                while !job.done.get() {
                    let left = timeout - (m.micro_time.get() / 1000.0 - start);
                    if left <= 1e-9 {
                        bus.drop_job(&job);
                        return Ok(num(3.0));
                    }
                    stop(&m, Request::Wait(left.min(1.0))).await;
                }
                return Ok(num(0.0));
            }
            let (ptr, buffer, count) = (arg(0), arg(1), arg(2));
            let u = bus.uart_of(&m, &ptr)?;
            let length = int(&count, 1.0, 256.0, "UART 길이")?;
            let timeout = int(&arg(3), 0.0, 4_294_967_295.0, "UART timeout")?;
            if name == "HAL_UART_Transmit" {
                if u.tx.borrow().is_some() {
                    return Ok(num(2.0));
                }
                let data = bytes(&m, &buffer, &count)?;
                let ms = length * 10000.0 / u.baud.get();
                if ms > timeout {
                    if timeout != 0.0 && !atomic {
                        stop(&m, Request::Wait(timeout)).await;
                    }
                    return Ok(num(3.0));
                }
                u.write(&m, &data)?;
                if !atomic {
                    stop(&m, Request::Wait(ms)).await;
                }
                return Ok(num(0.0));
            }
            if u.rx.borrow().is_some() {
                return Ok(num(2.0));
            }
            m.pointer_cell(buffer.clone(), &num(length - 1.0))?;
            let mut index = 0.0;
            loop {
                while index < length && u.available(&m)? {
                    let cell = m.pointer_cell(buffer.clone(), &num(index))?;
                    index += 1.0;
                    let [value, ..] = u.read(&m)?;
                    m.set(&cell, num(value))?;
                }
                if index == length {
                    return Ok(num(0.0));
                }
                let left = timeout - (m.micro_time.get() / 1000.0 - start);
                if left <= 1e-9 {
                    return Ok(num(3.0));
                }
                stop(&m, Request::Wait(left.min(1.0))).await;
            }
        })
    }
    // ---- this board as the I2C / SPI slave of another STM32 board
    /// What HAL_I2C_Init and HAL_SPI_Init set of it: the own address, and whether the SPI is a slave.
    pub fn slave_is(&self, address: Option<f64>, spi: Option<bool>) {
        if let Some(a) = address {
            self.slave.address.set(a);
        }
        if let Some(on) = spi {
            self.slave.spi.set(on);
        }
    }
    pub fn slave_mode(&self) -> bool {
        self.slave.spi.get()
    }
    fn waiting(&self, slot: Slot) -> Option<Rc<SlaveJob>> {
        self.slave
            .jobs
            .borrow()
            .iter()
            .find(|j| j.slot == slot)
            .cloned()
    }
    fn drop_job(&self, job: &Rc<SlaveJob>) {
        self.slave.jobs.borrow_mut().retain(|j| !Rc::ptr_eq(j, job));
    }
    fn arm(
        &self,
        m: &Rc<Machine>,
        name: &str,
        args: &[Value],
        interrupt: bool,
    ) -> R<Option<Rc<SlaveJob>>> {
        let arg = |i: usize| args.get(i).cloned().unwrap_or(Value::Undefined);
        let (i2c, both) = (
            name.contains("I2C"),
            name.starts_with("HAL_SPI_TransmitReceive"),
        );
        let id = m
            .hal_core()?
            .require(m, &arg(0), if i2c { "I2C" } else { "SPI" })?;
        if i2c && id != "I2C1" {
            return fail(format!("{id}: 내장 해석기의 I2C 슬레이브는 I2C1만 지원합니다. ARM GCC 시뮬레이터로 실행하세요."));
        }
        if i2c && self.slave.address.get() == 0.0 {
            return fail("I2C1: 슬레이브로 쓰려면 hi2c1.Init.OwnAddress1에 주소(7비트 주소 << 1)를 넣으세요.");
        }
        if !i2c && !self.slave.spi.get() {
            return fail(format!("{name}: 이 시뮬레이터의 SPI 인터럽트 전송은 슬레이브(SPI_MODE_SLAVE)에서만 지원합니다."));
        }
        let (receive, transmit) = (name.contains("Receive"), name.contains("Transmit"));
        let given = arg(if both { 3 } else { 2 });
        let count = int(&given, 1.0, 256.0, "전송 길이")? as usize;
        let rx = if both {
            Some(arg(2))
        } else {
            receive.then(|| arg(1))
        };
        let slot = match (i2c, receive) {
            (true, true) => Slot::I2cRx,
            (true, false) => Slot::I2cTx,
            _ => Slot::Spi,
        };
        let job = Rc::new(SlaveJob {
            slot,
            handle: arg(0),
            count,
            index: Cell::new(0),
            tx: if transmit {
                Some(bytes(m, &arg(1), &given)?)
            } else {
                None
            },
            interrupt,
            done: Cell::new(false),
            irq: if i2c {
                "I2C1_EV_IRQn".into()
            } else {
                format!("{id}_IRQn")
            },
            callback: match (i2c, receive, both) {
                (true, true, _) => "HAL_I2C_SlaveRxCpltCallback",
                (true, false, _) => "HAL_I2C_SlaveTxCpltCallback",
                (_, _, true) => "HAL_SPI_TxRxCpltCallback",
                (_, true, _) => "HAL_SPI_RxCpltCallback",
                _ => "HAL_SPI_TxCpltCallback",
            },
            rx,
        });
        if let Some(rx) = &job.rx {
            m.pointer_cell(rx.clone(), &num(count as f64 - 1.0))?;
        }
        if self.waiting(slot).is_some() {
            return Ok(None);
        }
        self.slave.jobs.borrow_mut().push(job.clone());
        if interrupt {
            m.watch(&job.irq)?;
        }
        if i2c {
            self.slave.listening.set(true);
        }
        // What arrived between two calls: the bus waited (I2C clock stretching) or the shift register took it (SPI).
        if job.rx.is_some() {
            let held = if i2c {
                &self.slave.i2c_held
            } else {
                &self.slave.spi_held
            };
            while !job.done.get() {
                let Some(value) = held.borrow_mut().pop_front() else {
                    break;
                };
                self.take(m, &job, value)?;
            }
        }
        Ok(Some(job))
    }
    /// A byte from the master into the buffer.
    fn take(&self, m: &Rc<Machine>, job: &Rc<SlaveJob>, value: f64) -> R<()> {
        if let Some(rx) = &job.rx {
            m.set(
                &m.pointer_cell(rx.clone(), &num(job.index.get() as f64))?,
                num(value),
            )?;
        }
        job.index.set(job.index.get() + 1);
        if job.index.get() == job.count {
            self.finish(m, job)?;
        }
        Ok(())
    }
    fn finish(&self, m: &Rc<Machine>, done: &Rc<SlaveJob>) -> R<()> {
        done.done.set(true);
        self.drop_job(done);
        if !done.interrupt {
            return Ok(());
        }
        let slot = match done.slot {
            Slot::I2cRx => "i2cRx",
            Slot::I2cTx => "i2cTx",
            Slot::Spi => "spiJob",
        };
        job(
            m,
            &done.irq,
            &format!("{}:{slot}", done.irq),
            done.callback,
            vec![done.handle.clone()],
            nothing(),
        )?;
        m.native_event(m.micro_time.get() / 1000.0, Rc::new(|_| Ok(())))
    }
    /// Bytes a master on the bus has written: false is a NACK (the program has not listened yet, or the master sent more
    /// than was asked for).
    pub fn i2c_receive(&self, m: &Rc<Machine>, data: &[f64]) -> R<bool> {
        let Some(job) = self.waiting(Slot::I2cRx) else {
            let mut held = self.slave.i2c_held.borrow_mut();
            let deaf = !self.slave.listening.get() || self.waiting(Slot::I2cTx).is_some();
            if deaf || held.len() + data.len() > 256 {
                return Ok(false);
            }
            held.extend(data);
            return Ok(true);
        };
        for value in data {
            if job.index.get() >= job.count {
                return Ok(false);
            }
            self.take(m, &job, *value)?;
        }
        Ok(true)
    }
    /// Bytes a master on the bus reads.
    pub fn i2c_request(&self, m: &Rc<Machine>, count: usize) -> R<Vec<f64>> {
        let job = self.waiting(Slot::I2cTx);
        let mut out = Vec::with_capacity(count);
        while out.len() < count {
            out.push(match &job {
                Some(j) if j.index.get() < j.count => {
                    j.index.set(j.index.get() + 1);
                    j.tx.as_ref().map_or(255.0, |tx| tx[j.index.get() - 1])
                }
                _ => 255.0,
            });
        }
        if let Some(j) = job.filter(|j| j.index.get() == j.count) {
            self.finish(m, &j)?;
        }
        Ok(out)
    }
    /// A byte a master exchanges with this board as its SPI slave.
    pub fn spi_exchange(&self, m: &Rc<Machine>, value: f64) -> R<f64> {
        let Some(job) = self.waiting(Slot::Spi) else {
            let mut held = self.slave.spi_held.borrow_mut();
            if held.len() < 256 {
                held.push_back(value);
            }
            return Ok(255.0);
        };
        let out = job.tx.as_ref().map_or(255.0, |tx| tx[job.index.get()]);
        self.take(m, &job, value)?;
        Ok(out)
    }
    // ---- I2C and SPI as the master
    fn i2c_call(&self, m: &Rc<Machine>, name: &str, args: &[Value]) -> R<f64> {
        let arg = |i: usize| args.get(i).cloned().unwrap_or(Value::Undefined);
        let id = m.hal_core()?.require(m, &arg(0), "I2C")?;
        let to = address(&arg(1))?;
        if name == "HAL_I2C_IsDeviceReady" {
            return host(m, "bus.i2cReady", &[num(to)]).map(|v| if v.truthy() { 0.0 } else { 1.0 });
        }
        let memory = name.contains("_Mem_");
        let receive = name.contains("Receive") || name.contains("Read");
        let (buffer, count) = if memory {
            (arg(4), arg(5))
        } else {
            (arg(2), arg(3))
        };
        if name.ends_with("_DMA") || name.ends_with("_IT") {
            return self.i2c_background(m, name, &id, to, args, (memory, receive, &buffer, &count));
        }
        let length = int(&count, 1.0, if memory { 255.0 } else { 256.0 }, "I2C 길이")?;
        let timeout = int(
            &arg(if memory { 6 } else { 4 }),
            0.0,
            4_294_967_295.0,
            "I2C timeout",
        )?;
        if memory && raw(&arg(3)) != 1.0 {
            return fail("I2C 메모리는 8비트 주소를 지원합니다.");
        }
        if receive {
            m.pointer_cell(buffer.clone(), &num(length - 1.0))?;
        }
        let extra = match (memory, receive) {
            (true, true) => 2.0,
            (true, false) => 1.0,
            _ => 0.0,
        };
        let clock = raw(&host(m, "bus.i2cClock", &[])?);
        if (length + 1.0 + extra) * 9000.0 / clock > timeout {
            m.micro_time.set(m.micro_time.get() + timeout * 1000.0);
            return Ok(3.0);
        }
        let mut out = Vec::new();
        if memory {
            out.push(int(&arg(2), 0.0, 255.0, "메모리 주소")?);
        }
        if !receive {
            let data = bytes(m, &buffer, &count)?;
            out.extend(data);
        }
        if (!receive || memory) && !host(m, "bus.i2cSend", &[num(to), list(&out)])?.truthy() {
            return Ok(1.0);
        }
        if receive {
            let got = numbers(&host(m, "bus.i2cTake", &[num(to), num(length)])?);
            if got.len() as f64 != length {
                return Ok(1.0);
            }
            for (i, value) in got.into_iter().enumerate() {
                m.set(&m.pointer_cell(buffer.clone(), &num(i as f64))?, num(value))?;
            }
        }
        Ok(0.0)
    }
    /// HAL_I2C_xxx_IT and _DMA: the transaction is done on the bus at once and its bytes come in their time.
    fn i2c_background(
        &self,
        m: &Rc<Machine>,
        name: &str,
        id: &str,
        to: f64,
        args: &[Value],
        (memory, receive, buffer, count): (bool, bool, &Value, &Value),
    ) -> R<f64> {
        let arg = |i: usize| args.get(i).cloned().unwrap_or(Value::Undefined);
        let (ptr, through_dma) = (arg(0), name.ends_with("_DMA"));
        let length = int(count, 1.0, 65535.0, "I2C 길이")?;
        if memory && raw(&arg(3)) != 1.0 {
            return fail("I2C 메모리는 8비트 주소를 지원합니다.");
        }
        if self.i2c.borrow().iter().any(|(k, _)| k == id) {
            return Ok(2.0);
        }
        m.buffer_check_range(buffer, length, "I2C 버퍼")?;
        let h = at(m, &ptr)?;
        let link = if through_dma {
            let dma = dma_of(m)?;
            let (key, request, direction) = if receive {
                ("hdmarx", "_RX", 0.0)
            } else {
                ("hdmatx", "_TX", 64.0)
            };
            let link = dma.linked(m, &h, key, id)?;
            dma.check(m, &link.0, &link.1, &format!("{id}{request}"), direction)?;
            Some((dma, link))
        } else {
            None
        };
        let start = m.micro_time.get();
        let us = 9e6 / raw(&host(m, "bus.i2cClock", &[])?);
        let kind = match (memory, receive) {
            (true, true) => "MemRx",
            (true, false) => "MemTx",
            (false, true) => "MasterRx",
            _ => "MasterTx",
        };
        let error_irq = format!("{id}_ER_IRQn");
        m.watch(&error_irq)?;
        self.next.set(self.next.get() + 1);
        let mark = self.next.get();
        self.i2c.borrow_mut().push((id.into(), mark));
        let way = if through_dma { "DMA" } else { "IT" };
        let report = |what: String| {
            host(
                m,
                "bus.report",
                &[
                    text("I²C"),
                    text(&format!("0x{:x} {kind} {what}", to as u32)),
                ],
            )
        };
        let failed = |bus_error: bool, after: f64| -> R<f64> {
            put(&h, "ErrorCode", if bus_error { 1.0 } else { 4.0 });
            let (id, irq, ptr) = (id.to_string(), error_irq.clone(), ptr.clone());
            m.native_event(
                (start + after) / 1000.0,
                Rc::new(move |m| {
                    let buses = m.buses.borrow().clone();
                    buses.i2c.borrow_mut().retain(|(_, n)| *n != mark);
                    job(
                        m,
                        &irq,
                        &format!("{id}:error"),
                        "HAL_I2C_ErrorCallback",
                        vec![ptr.clone()],
                        nothing(),
                    )
                }),
            )?;
            report(format!(
                "· {}",
                if bus_error { "BUS ERROR" } else { "NACK" }
            ))?;
            Ok(0.0)
        };
        put(&h, "ErrorCode", 0.0);
        if !receive || memory {
            let mut out = Vec::new();
            if memory {
                out.push(f64::from(to_int32(raw(&arg(2))) & 255));
            }
            if !receive {
                out.extend(m.buffer_read(buffer, 0.0, length as usize)?);
            }
            // 0: done, 1: no answer, 2: an error on the bus
            let result = raw(&host(
                m,
                "bus.i2cWrite",
                &[num(to), list(&out), num(start)],
            )?);
            if result != 0.0 {
                return failed(result == 2.0, us * 2.0);
            }
            if !receive {
                report(format!("{} B · {way}", js_number(length)))?;
                host(m, "bus.changed", &[])?;
            }
        }
        let mut data = Vec::new();
        if receive {
            let from = start + if memory { 3.0 * us } else { 0.0 };
            let got = numbers(&host(m, "bus.i2cRead", &[num(to), num(length), num(from)])?);
            let result = got.first().copied().unwrap_or(1.0);
            if result != 0.0 {
                return failed(result == 2.0, us * if memory { 4.0 } else { 2.0 });
            }
            data = got[1..].to_vec();
            report(format!("{} B · {way}", js_number(length)))?;
        }
        let callback = (format!("HAL_I2C_{kind}CpltCallback"), vec![ptr.clone()]);
        let moved = Rc::new(I2cMove {
            id: id.into(),
            mark,
            kind,
            buffer: buffer.clone(),
            data: receive.then_some(data),
            length,
            us,
            callback,
        });
        if let Some((dma, (dh, st, link))) = link {
            return dma
                .start_paced(m, (&dh, &st, &link), length, us, 0, moved)
                .map(|v| raw(&v));
        }
        let first = start + (1.0 + if memory { 2.0 } else { 0.0 }) * us;
        I2cMove::step(moved, m, 0.0, first)?;
        Ok(0.0)
    }
    fn spi_call(&self, m: &Rc<Machine>, name: &str, args: &[Value]) -> R<f64> {
        let arg = |i: usize| args.get(i).cloned().unwrap_or(Value::Undefined);
        let ptr = arg(0);
        let id = m.hal_core()?.require(m, &ptr, "SPI")?;
        let h = at(m, &ptr)?;
        if let Some(what) = name.strip_prefix("HAL_SPI_DMA") {
            let mine = self
                .spi
                .borrow()
                .iter()
                .find(|(k, _)| *k == id)
                .map(|(_, st)| st.clone());
            let Some(st) = mine else {
                return Ok(0.0);
            };
            match what {
                "Stop" => {
                    st.stop();
                    self.spi.borrow_mut().retain(|(k, _)| *k != id);
                    put(&h, "State", 1.0);
                }
                _ => dma_of(m)?.act(m, &st.name().text(), if what == "Pause" { 1 } else { 2 })?,
            }
            return Ok(0.0);
        }
        let (both, through_dma) = (
            name.starts_with("HAL_SPI_TransmitReceive"),
            name.ends_with("_DMA"),
        );
        let only_receive = name.starts_with("HAL_SPI_Receive");
        let receive = both || only_receive;
        let (count, rx) = if both {
            (arg(3), arg(2))
        } else {
            (arg(2), arg(1))
        };
        if !through_dma {
            let length = int(&count, 1.0, 256.0, "SPI 길이")?;
            let timeout = int(
                &arg(if both { 4 } else { 3 }),
                0.0,
                4_294_967_295.0,
                "SPI timeout",
            )?;
            if receive {
                m.pointer_cell(rx.clone(), &num(length - 1.0))?;
            }
            let data = if only_receive {
                vec![255.0; length as usize]
            } else {
                bytes(m, &arg(1), &count)?
            };
            if length * 8000.0 / raw(&host(m, "bus.spiClock", &[])?) > timeout {
                m.micro_time.set(m.micro_time.get() + timeout * 1000.0);
                return Ok(3.0);
            }
            for (i, value) in data.into_iter().enumerate() {
                let answer = host(m, "bus.spiTransfer", &[num(value)])?;
                if receive {
                    m.set(&m.pointer_cell(rx.clone(), &num(i as f64))?, answer)?;
                }
            }
            return Ok(0.0);
        }
        if self.spi.borrow().iter().any(|(k, _)| *k == id) {
            return Ok(2.0);
        }
        let length = int(&count, 1.0, 65535.0, "SPI DMA 길이")?;
        let dma = dma_of(m)?;
        let linked = |key: &str, request: &str, direction: f64| -> R<(Value, Rc<Stream>, Value)> {
            let link = dma.linked(m, &h, key, &id)?;
            dma.check(m, &link.0, &link.1, &format!("{id}{request}"), direction)?;
            Ok(link)
        };
        let tx = (!only_receive).then(|| arg(1)).filter(Value::truthy);
        let tx_link = if tx.is_some() || !receive {
            Some(linked("hdmatx", "_TX", 64.0)?)
        } else {
            None
        };
        let rx_link = if receive {
            Some(linked("hdmarx", "_RX", 0.0)?)
        } else {
            None
        };
        let rx = receive.then_some(rx).filter(Value::truthy);
        if let Some(tx) = &tx {
            m.buffer_check_range(tx, length, "SPI DMA 송신")?;
        }
        if let Some(rx) = &rx {
            m.buffer_check_range(rx, length, "SPI DMA 수신")?;
        }
        let kind = if both {
            "TxRx"
        } else if receive {
            "Rx"
        } else {
            "Tx"
        };
        let clock = raw(&host(m, "bus.spiClock", &[])?);
        put(
            &h,
            "State",
            if both {
                5.0
            } else if receive {
                4.0
            } else {
                3.0
            },
        );
        // The stream of the other direction moves with the one that is timed.
        if let (Some(tx), Some(rx)) = (&tx_link, &rx_link) {
            if !Rc::ptr_eq(&tx.1, &rx.1) {
                tx.1.idle();
            }
        }
        let Some((dh, st, link)) = rx_link.or(tx_link) else {
            return Ok(1.0);
        };
        self.spi.borrow_mut().push((id.clone(), st.clone()));
        let us = 8e6 / clock;
        let (stream, handle) = (st.clone(), h.clone());
        let source = Moving {
            item: move |m: &Rc<Machine>, i: f64| {
                let value = match &tx {
                    Some(tx) => m.buffer_read(tx, i, 1)?.first().copied().unwrap_or(255.0),
                    None => 255.0,
                };
                let answer = host(
                    m,
                    "bus.spiExchange",
                    &[num(value), num(stream.begun() + i * us)],
                )?;
                match &rx {
                    Some(rx) => m.buffer_write_element(rx, i, 1.0, &answer),
                    None => Ok(()),
                }
            },
            done: {
                let (st, id, m2) = (st.clone(), id.clone(), Rc::downgrade(m));
                move || {
                    if st.circular() {
                        return;
                    }
                    if let Some(m) = m2.upgrade() {
                        m.buses.borrow().spi.borrow_mut().retain(|(k, _)| *k != id);
                        let what = format!(
                            "DMA {kind} {} B · {} Hz",
                            js_number(length),
                            js_number(clock)
                        );
                        // A report cannot fail.
                        let _ = host(&m, "bus.report", &[text("SPI"), text(&what)]);
                    }
                }
            },
            half: Some((format!("HAL_SPI_{kind}HalfCpltCallback"), vec![ptr.clone()])),
            full: (format!("HAL_SPI_{kind}CpltCallback"), vec![ptr]),
            before: Some(Rc::new(move || put(&handle, "State", 1.0))),
        };
        dma.start_paced(m, (&dh, &st, &link), length, us, 0, Rc::new(source))
            .map(|v| raw(&v))
    }
    /// A call of the program: None for a name that is not one of these.
    pub fn call(&self, m: &Rc<Machine>, name: &str, args: &[Value]) -> R<Option<Value>> {
        let is = |names: &[&str]| names.contains(&name);
        if is(&[
            "HAL_I2C_Slave_Receive_IT",
            "HAL_I2C_Slave_Transmit_IT",
            "HAL_SPI_Receive_IT",
            "HAL_SPI_Transmit_IT",
            "HAL_SPI_TransmitReceive_IT",
        ]) {
            let armed = self.arm(m, name, args, true)?;
            return Ok(Some(num(if armed.is_some() { 0.0 } else { 2.0 })));
        }
        let i2c = ["Master_Transmit", "Master_Receive", "Mem_Write", "Mem_Read"];
        let i2c_name = name
            .strip_prefix("HAL_I2C_")
            .map(|n| n.trim_end_matches("_DMA").trim_end_matches("_IT"));
        if name == "HAL_I2C_IsDeviceReady" || i2c_name.is_some_and(|n| i2c.contains(&n)) {
            return self.i2c_call(m, name, args).map(|v| Some(num(v)));
        }
        let spi_name = name
            .strip_prefix("HAL_SPI_")
            .map(|n| n.trim_end_matches("_DMA"));
        if spi_name.is_some_and(|n| {
            [
                "Transmit",
                "Receive",
                "TransmitReceive",
                "DMAStop",
                "DMAPause",
                "DMAResume",
            ]
            .contains(&n)
        }) {
            return self.spi_call(m, name, args).map(|v| Some(num(v)));
        }
        if is(&[
            "HAL_UART_GetState",
            "HAL_UART_Receive_IT",
            "HAL_UART_Transmit_IT",
            "HAL_UART_Transmit_DMA",
            "HAL_UART_Receive_DMA",
            "HAL_UARTEx_ReceiveToIdle_DMA",
            "HAL_UART_DMAStop",
            "HAL_UART_DMAPause",
            "HAL_UART_DMAResume",
            "HAL_UART_Abort",
            "HAL_UART_AbortReceive",
            "HAL_UART_AbortTransmit",
        ]) {
            return self.uart_call(m, name, args).map(|v| Some(num(v)));
        }
        Ok(None)
    }
}
/// HAL_UART_Transmit_DMA: the bytes go out at once one after another; the end of the transfer enables the USART's own
/// interrupt, and the callback follows the last stop bit.
struct SendDma {
    port: Rc<Uart>,
    stream: Rc<Stream>,
    handle: Value,
    ptr: Value,
    buffer: Value,
    widths: Widths,
    count: f64,
    us: f64,
    half: (String, Vec<Value>),
    full: (String, Vec<Value>),
}
impl Source for SendDma {
    fn item(&self, m: &Rc<Machine>, i: f64) -> R<()> {
        let from = if self.widths.minc { i } else { 0.0 };
        let value = m.buffer_read_element(&self.buffer, from, self.widths.mem)?;
        self.port.write(m, &[f64::from(to_int32(value) & 255)])
    }
    fn done(&self, _: &Rc<Machine>) -> R<()> {
        Ok(())
    }
    fn callback(&self, half: bool) -> (String, Vec<Value>) {
        if half {
            return self.half.clone();
        }
        if self.stream.circular() {
            return self.full.clone();
        }
        (String::new(), Vec::new())
    }
    fn ended(&self, m: &Rc<Machine>, half: bool) -> R<()> {
        if half || self.stream.circular() {
            return Ok(());
        }
        let end = m
            .micro_time
            .get()
            .max(self.stream.begun() + self.count * self.us);
        let (port, stream, handle, ptr) = (
            self.port.clone(),
            self.stream.clone(),
            self.handle.clone(),
            self.ptr.clone(),
        );
        m.native_event(
            end / 1000.0,
            Rc::new(move |m| {
                let (u, st, h) = (port.clone(), stream.clone(), handle.clone());
                let free: Rc<dyn Fn()> = Rc::new(move || {
                    let mine = u
                        .tx_dma
                        .borrow()
                        .as_ref()
                        .is_some_and(|x| Rc::ptr_eq(x, &st));
                    if mine {
                        u.tx_dma.borrow_mut().take();
                        put(&h, "gState", 32.0);
                    }
                });
                job(
                    m,
                    &port.irq(),
                    &format!("{}:txdma", port.id),
                    "HAL_UART_TxCpltCallback",
                    vec![ptr.clone()],
                    free,
                )
            }),
        )
    }
}
/// HAL_UART_Receive_DMA and HAL_UARTEx_ReceiveToIdle_DMA: `poll_dma` moves the bytes.
struct TakeDma {
    port: Rc<Uart>,
    job: Rc<ReceiveDma>,
    handle: Value,
    ptr: Value,
    count: f64,
}
impl Source for TakeDma {
    fn item(&self, _: &Rc<Machine>, _: f64) -> R<()> {
        Ok(())
    }
    fn done(&self, _: &Rc<Machine>) -> R<()> {
        self.job.since.set(0);
        if !self.job.stream.circular() {
            self.port.rx_dma.borrow_mut().take();
            put(&self.handle, "RxState", 32.0);
        }
        Ok(())
    }
    fn callback(&self, half: bool) -> (String, Vec<Value>) {
        if self.job.to_idle {
            let size = if half {
                (self.count / 2.0).floor()
            } else {
                self.count
            };
            return (
                "HAL_UARTEx_RxEventCallback".into(),
                vec![self.ptr.clone(), num(size)],
            );
        }
        let half = if half { "Half" } else { "" };
        (
            format!("HAL_UART_Rx{half}CpltCallback"),
            vec![self.ptr.clone()],
        )
    }
    fn served(&self, half: bool) {
        if self.job.to_idle {
            put(&self.handle, "RxEventType", f64::from(u8::from(half)));
        }
    }
}
/// The bytes of an I2C transaction in the background.
struct I2cMove {
    id: String,
    mark: u32,
    kind: &'static str,
    buffer: Value,
    /// What was read.
    data: Option<Vec<f64>>,
    length: f64,
    us: f64,
    callback: (String, Vec<Value>),
}
impl I2cMove {
    fn over(&self, m: &Machine) {
        m.buses
            .borrow()
            .i2c
            .borrow_mut()
            .retain(|(_, n)| *n != self.mark);
    }
    /// Without DMA: an event for each byte, then the interrupt.
    fn step(self: Rc<Self>, m: &Rc<Machine>, i: f64, at: f64) -> R<()> {
        m.native_event(
            at / 1000.0,
            Rc::new(move |m| {
                if !m
                    .buses
                    .borrow()
                    .i2c
                    .borrow()
                    .iter()
                    .any(|(_, n)| *n == self.mark)
                {
                    return Ok(());
                }
                Source::item(&*self, m, i)?;
                if i + 1.0 < self.length {
                    return self.clone().step(m, i + 1.0, m.micro_time.get() + self.us);
                }
                self.over(m);
                let (name, args) = self.callback.clone();
                job(
                    m,
                    &format!("{}_EV_IRQn", self.id),
                    &format!("{}:{}", self.id, self.kind),
                    &name,
                    args,
                    nothing(),
                )
            }),
        )
    }
}
impl Source for I2cMove {
    fn item(&self, m: &Rc<Machine>, i: f64) -> R<()> {
        match &self.data {
            Some(data) => {
                let value = data.get(i as usize).copied().unwrap_or(f64::NAN);
                m.buffer_write_element(&self.buffer, i, 1.0, &num(value))
            }
            None => Ok(()),
        }
    }
    fn done(&self, m: &Rc<Machine>) -> R<()> {
        self.over(m);
        Ok(())
    }
    fn callback(&self, half: bool) -> (String, Vec<Value>) {
        if half {
            (String::new(), Vec::new())
        } else {
            self.callback.clone()
        }
    }
}
