//! R_SCI_UART_* of an FSP project: each channel has its own UART line to the circuit (kept on the JavaScript side).
//!
//! The UART's own DTC (r_sci_uart with p_transfer_tx / p_transfer_rx) is run here: the bytes and the callback times are
//! the driver's with the DTC (TX_DATA_EMPTY when the DTC has written the last byte).

use super::transfer::Transfer;
use super::*;

/// What a Write with the DTC sends.
struct Sending {
    start: f64,
    count: f64,
    frame: f64,
    transfer: Rc<Transfer>,
}
struct Receiving {
    buffer: Value,
    count: f64,
    index: f64,
}
#[derive(Default)]
pub struct Uart {
    channel: u32,
    pub open: Cell<bool>,
    ipl: Cell<f64>,
    callback: RefCell<Rc<str>>,
    dtc_tx: RefCell<Option<Rc<Transfer>>>,
    dtc_rx: RefCell<Option<Rc<Transfer>>>,
    receiving: RefCell<Option<Receiving>>,
    sending: RefCell<Option<Sending>>,
    /// When a Write may follow, and when the last byte has gone out (µs).
    free: Cell<f64>,
    end: Cell<f64>,
    writes: Cell<u32>,
    aborts: Cell<u32>,
}
fn one_more(n: &Cell<u32>) -> u32 {
    let next = n.get().wrapping_add(1);
    n.set(next);
    next
}
impl Uart {
    /// An aborted (or closed) transmission: the bytes not sent yet stay, its TX_DATA_EMPTY / TX_COMPLETE do not come.
    fn stop(&self, fsp: &Fsp, m: &Machine) {
        one_more(&self.aborts);
        one_more(&self.writes);
        self.free.set(0.0);
        self.end.set(m.micro_time.get());
        for isr in ["txi", "tei"] {
            fsp.irq.drop_jobs(&format!("SCI{}:{isr}:", self.channel));
        }
    }
    /// R_DTC_InfoGet on a UART's transfer: what is left of the write (each TXI moves one byte) or of the read.
    pub fn left(&self, m: &Machine, transfer: &Rc<Transfer>, receives: bool) -> f64 {
        if receives {
            // After an Abort the DTC is only disabled (r_sci_uart): its count stays where the reception stopped.
            return match &*self.receiving.borrow() {
                Some(rx) => rx.count - rx.index,
                None => transfer.rx_left.get(),
            };
        }
        match &*self.sending.borrow() {
            Some(tx) if Rc::ptr_eq(&tx.transfer, transfer) => {
                let sent = ((m.micro_time.get() - tx.start) / tx.frame + 1e-9).floor() + 1.0;
                (tx.count - 1.0 - sent.min(tx.count - 1.0)).max(0.0)
            }
            _ => 0.0,
        }
    }
}
impl Fsp {
    pub fn uart(&self, channel: u32) -> Rc<Uart> {
        let mut list = self.uarts.borrow_mut();
        if let Some(u) = list.iter().find(|u| u.channel == channel) {
            return u.clone();
        }
        let uart = Rc::new(Uart {
            channel,
            ..Uart::default()
        });
        list.push(uart.clone());
        uart
    }
    /// The bytes that have come.
    pub fn poll_uarts(self: &Rc<Self>, m: &Rc<Machine>) -> R<()> {
        let list = self.uarts.borrow().clone();
        for st in list {
            while st.open.get() {
                // A byte and its errors (parity 8, framing 16).
                let channel = num(f64::from(st.channel));
                let Value::Init(got) = abi::host_fn(m, "uart.take", &[channel])? else {
                    break;
                };
                let of = |i: usize| got.get(i).map_or(f64::NAN, number);
                let (value, errors) = (of(0), of(1));
                if errors != 0.0 {
                    self.uart_event(m, &st, errors, value, "eri")?;
                    continue;
                }
                let place = {
                    let mut rx = st.receiving.borrow_mut();
                    rx.as_mut().map(|rx| {
                        rx.index += 1.0;
                        (rx.buffer.clone(), rx.index - 1.0, rx.index == rx.count)
                    })
                };
                let Some((buffer, index, last)) = place else {
                    self.uart_event(m, &st, 4.0, value, "rxi")?;
                    continue;
                };
                m.set(&m.pointer_cell(buffer, &num(index))?, num(value))?;
                if last {
                    *st.receiving.borrow_mut() = None;
                    if let Some(t) = &*st.dtc_rx.borrow() {
                        t.enabled.set(false);
                    }
                    self.uart_event(m, &st, 1.0, 0.0, "rxi")?;
                }
            }
        }
        Ok(())
    }
    /// The SCI event goes to the ELC and DMAC consumers too (the UART's own DTC is run here, so `event` leaves it out),
    /// then the UART's interrupt with its callback.
    fn uart_event(
        self: &Rc<Self>,
        m: &Rc<Machine>,
        st: &Uart,
        event: f64,
        data: f64,
        isr: &str,
    ) -> R<()> {
        if !st.open.get() {
            return Ok(());
        }
        let irq = format!("SCI{}_{}", st.channel, isr.to_uppercase());
        self.event(
            m,
            &irq,
            Some(&|_| {
                let name = st.callback.borrow().clone();
                if name.is_empty() {
                    return Ok(());
                }
                let fields = vec![
                    ("channel", num(f64::from(st.channel))),
                    ("event", num(event)),
                    ("data", num(data)),
                ];
                let key = format!("SCI{}:{isr}:{}", st.channel, self.irq.number());
                self.queue_callback(
                    m,
                    &irq,
                    st.ipl.get(),
                    &format!("sci_uart_{isr}_isr"),
                    &key,
                    name,
                    "uart_callback_args_t",
                    fields,
                )
            }),
        )
    }
    fn uart_open(&self, m: &Machine, st: &Uart, cfg: &Value, function: &str) -> R<f64> {
        if st.open.get() {
            return Ok(ALREADY_OPEN);
        }
        let cfg = struct_at(m, cfg, "uart_cfg_t", function)?;
        let id = format!("SCI{}", st.channel);
        let p = &self.config["peripherals"][&*id];
        if p["enabled"] != true {
            return fail(format!("{function}: Stacks에서 {id} UART를 켜세요."));
        }
        let f = |key: &str| number(&member(&cfg, key));
        if f("data_bits") != 2.0 || f("parity") != 0.0 || f("stop_bits") != 0.0 {
            return fail(format!("{function}: 내장 해석기는 8비트, 패리티 없음, 정지 비트 1(8N1)만 실행합니다. 다른 형식은 ARM GCC 빌드로 실행하세요."));
        }
        let pins = ["_RXD", "_TXD"].map(|k| self.pin_for(&format!("{id}{k}")));
        let [Some(rx), Some(tx)] = pins else {
            return fail(format!("{function}: 내장 해석기는 {id}의 TXD와 RXD 핀을 모두 정한 UART만 실행합니다(Pins)."));
        };
        // The UART's DTC transfers (p_transfer_rx, then p_transfer_tx: r_sci_uart_transfer_open opens them in that
        // order).
        let mut own = [None, None];
        for (i, key) in ["transferRx", "transferTx"].iter().enumerate() {
            let Some(t) = p[*key].as_str().and_then(|id| self.uart_transfer(id)) else {
                continue;
            };
            if t.open.get() {
                if let Some(first) = &own[0] {
                    let first: &Rc<Transfer> = first;
                    first.open.set(false);
                }
                return Ok(ALREADY_OPEN);
            }
            t.open.set(true);
            t.enabled.set(false);
            t.uart.set(Some((st.channel, i == 0)));
            own[i] = Some(t);
        }
        let [own_rx, own_tx] = own;
        *st.receiving.borrow_mut() = None;
        *st.sending.borrow_mut() = None;
        st.free.set(0.0);
        st.end.set(0.0);
        let channel = num(f64::from(st.channel));
        let baud = num(p["baud"].as_f64().unwrap_or(f64::NAN));
        abi::host_fn(m, "uart.open", &[channel, text(&rx), text(&tx), baud])?;
        st.open.set(true);
        st.ipl.set(f("rxi_ipl"));
        *st.callback.borrow_mut() = Rc::from(p["callback"].as_str().unwrap_or(""));
        *st.dtc_tx.borrow_mut() = own_tx;
        *st.dtc_rx.borrow_mut() = own_rx;
        Ok(SUCCESS)
    }
    fn uart_write(
        self: &Rc<Self>,
        m: &Rc<Machine>,
        st: &Rc<Uart>,
        args: &[Value],
        function: &str,
    ) -> R<f64> {
        let dtc = st.dtc_tx.borrow().clone();
        let now = m.micro_time.get();
        // With a DTC for transmission the driver takes up to write_bytes_max (65536) bytes; without it the
        // interpreter's limit.
        let (most, label) = if dtc.is_some() {
            (65536.0, format!("{function} 길이"))
        } else {
            (
                256.0,
                format!("{function} 길이(내장 해석기는 한 번에 256바이트까지)"),
            )
        };
        let count = int(&arg(args, 2), 1.0, most, &label)?;
        if now < st.free.get() - 1e-6 {
            // With a DTC for transmission r_sci_uart does not answer FSP_ERR_IN_USE (tx_src_bytes is 0 at once): a Write
            // while TDR still holds a byte would overwrite it on the board, so the interpreter stops with the reason
            // instead.
            if dtc.is_some() {
                return fail(format!("{function}: g_uart{}의 DTC 송신이 끝나기 전에 다시 불렀습니다. DTC로 보낼 때 r_sci_uart는 FSP_ERR_IN_USE로 막지 않아 보내던 마지막 바이트가 덮어써집니다. UART_EVENT_TX_COMPLETE를 기다린 뒤 부르세요.", st.channel));
            }
            return Ok(IN_USE);
        }
        // Each byte goes out at its frame start (an Abort or a Close stops the rest). TXI takes the last byte into the
        // shift register one frame before the end (TX_DATA_EMPTY; a new Write may start then and continues the
        // transmission, so the earlier TEI does not come), TEI when the last byte of the last write has gone out
        // (TX_COMPLETE).
        let bytes = bytes_of(m, &arg(args, 1), count, most, function)?;
        let channel = num(f64::from(st.channel));
        let frame = 1e7
            / number(&abi::host_fn(
                m,
                "uart.baud",
                std::slice::from_ref(&channel),
            )?);
        let start = now.max(st.end.get());
        let write = one_more(&st.writes);
        let abort = st.aborts.get();
        for (i, byte) in bytes.into_iter().enumerate() {
            let (uart, channel) = (st.clone(), channel.clone());
            let send = move |m: &Rc<Machine>| {
                if uart.aborts.get() != abort || !uart.open.get() {
                    return Ok(());
                }
                abi::host_fn(m, "uart.write", &[channel.clone(), num(byte)]).map(|_| ())
            };
            m.native_event((start + i as f64 * frame) / 1000.0, Rc::new(send))?;
        }
        let end = start + count * frame;
        st.end.set(end);
        st.free.set(end - frame);
        // With the DTC (two bytes or more) the last transfer writes the last byte into TDR while the one before it is
        // sent, and the TXI interrupt that ends the DTC transfer reaches the CPU then: TX_DATA_EMPTY one frame earlier.
        let dtc = dtc.filter(|_| count >= 2.0);
        let empty = if dtc.is_some() {
            end - 2.0 * frame
        } else {
            end - frame
        };
        if let Some(t) = &dtc {
            t.enabled.set(true);
        }
        *st.sending.borrow_mut() = dtc.clone().map(|transfer| Sending {
            start,
            count,
            frame,
            transfer,
        });
        let (fsp, uart) = (self.clone(), st.clone());
        let emptied = move |m: &Rc<Machine>| {
            if let Some(t) = &dtc {
                let sending = uart.sending.borrow();
                if sending
                    .as_ref()
                    .is_some_and(|tx| Rc::ptr_eq(&tx.transfer, t))
                {
                    t.enabled.set(false);
                }
            }
            if uart.aborts.get() == abort {
                fsp.uart_event(m, &uart, 128.0, 0.0, "txi")?;
            }
            Ok(())
        };
        m.native_event(empty / 1000.0, Rc::new(emptied))?;
        let (fsp, uart) = (self.clone(), st.clone());
        let ended = move |m: &Rc<Machine>| {
            if uart.writes.get() == write && uart.aborts.get() == abort {
                fsp.uart_event(m, &uart, 2.0, 0.0, "tei")?;
            }
            Ok(())
        };
        m.native_event(end / 1000.0, Rc::new(ended))?;
        Ok(SUCCESS)
    }
    pub fn uart_call(
        self: &Rc<Self>,
        m: &Rc<Machine>,
        name: &str,
        args: &[Value],
    ) -> R<Option<Value>> {
        let action = name.strip_prefix("R_SCI_UART_").unwrap_or("");
        if !["Open", "Write", "Read", "Abort", "InfoGet", "Close"].contains(&action) {
            return Ok(None);
        }
        let a = |i: usize| arg(args, i);
        let channel = self.instance(m, &a(0), name, &UART)?;
        let st = self.uart(channel);
        if action == "Open" {
            return self.uart_open(m, &st, &a(1), name).map(|v| Some(num(v)));
        }
        if !st.open.get() {
            return Ok(Some(num(NOT_OPEN)));
        }
        let (tx, rx) = (st.dtc_tx.borrow().clone(), st.dtc_rx.borrow().clone());
        match action {
            "Write" => return self.uart_write(m, &st, args, name).map(|v| Some(num(v))),
            "Read" => {
                if st.receiving.borrow().is_some() {
                    return Ok(Some(num(IN_USE)));
                }
                let count = int(&a(2), 1.0, 4096.0, &format!("{name} 길이"))?;
                m.pointer_cell(a(1), &num(count - 1.0))?;
                *st.receiving.borrow_mut() = Some(Receiving {
                    buffer: a(1),
                    count,
                    index: 0.0,
                });
                if let Some(t) = rx {
                    t.enabled.set(true);
                    t.rx_left.set(0.0);
                }
            }
            "Abort" => {
                let direction = to_int32(number(&a(1)));
                if direction & 1 != 0 {
                    let was = st.receiving.borrow_mut().take();
                    if let Some(t) = rx {
                        t.enabled.set(false);
                        t.rx_left.set(was.map_or(0.0, |rx| rx.count - rx.index));
                    }
                }
                if direction & 2 != 0 {
                    st.stop(self, m);
                    if let Some(t) = tx {
                        t.enabled.set(false);
                    }
                }
            }
            "InfoGet" => {
                let v = struct_at(m, &a(1), "uart_info_t", name)?;
                let most = |t: &Option<Rc<Transfer>>, n: f64| if t.is_some() { 65536.0 } else { n };
                set_field(m, &v, "write_bytes_max", most(&tx, 256.0))?;
                set_field(m, &v, "read_bytes_max", most(&rx, 4096.0))?;
            }
            _ => {
                st.stop(self, m);
                abi::host_fn(m, "uart.close", &[num(f64::from(channel))])?;
                *st.receiving.borrow_mut() = None;
                st.open.set(false);
                for t in [rx, tx].into_iter().flatten() {
                    t.open.set(false);
                    t.enabled.set(false);
                }
                self.irq.drop_jobs(&format!("SCI{channel}:"));
            }
        }
        Ok(Some(num(SUCCESS)))
    }
}
