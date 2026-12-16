//! R_IIC_MASTER_* and R_IIC_SLAVE_* of an FSP project.
//!
//! The master uses the circuit's I²C engine (on the JavaScript side), moved to this channel's pins and speed for each
//! transfer. The slave: another board's I²C master reaches it a transfer at a time, and the driver's interrupt handlers
//! (r_iic_slave.c iic_rxi_slave, iic_txi_slave, iic_tei_slave, iic_err_slave) run on it byte by byte with the same
//! bookkeeping (total, loaded, transaction_count, direction), so the callback sees the events, their order and the byte
//! counts FSP gives. The callback runs at once, inside the master's transfer: SCL is held while it runs (clock
//! stretching).

use super::*;

#[derive(Default)]
pub struct Master {
    channel: u32,
    pub open: Cell<bool>,
    /// The number of the transfer under way (0: none).
    busy: Cell<u32>,
    pins: RefCell<(String, String)>,
    rate: Cell<f64>,
    slave: Cell<f64>,
    ipl: Cell<f64>,
    callback: RefCell<Rc<str>>,
}
/// The slave channel that is open (the interpreter runs one).
#[derive(Default)]
pub struct Slaves {
    list: RefCell<Vec<Rc<Slave>>>,
}
#[derive(Clone, Copy, Default, PartialEq)]
enum Direction {
    Write,
    Read,
    #[default]
    None,
}
struct Slave {
    channel: u32,
    open: Cell<bool>,
    address: Cell<f64>,
    pins: RefCell<(String, String)>,
    callback: RefCell<Rc<str>>,
    context: RefCell<Option<Value>>,
    buffer: RefCell<Value>,
    total: Cell<f64>,
    loaded: Cell<f64>,
    count: Cell<u32>,
    direction: Cell<Direction>,
    nack: Cell<bool>,
}
// i2c_slave_event_t
const ABORTED: u32 = 1;
const RX_COMPLETE: u32 = 2;
const TX_COMPLETE: u32 = 3;
const RX_REQUEST: u32 = 4;
const TX_REQUEST: u32 = 5;
const RX_MORE_REQUEST: u32 = 6;
const TX_MORE_REQUEST: u32 = 7;
const EVENT_NAMES: [&str; 8] = [
    "",
    "ABORTED",
    "RX_COMPLETE",
    "TX_COMPLETE",
    "RX_REQUEST",
    "TX_REQUEST",
    "RX_MORE_REQUEST",
    "TX_MORE_REQUEST",
];
impl Slave {
    fn at(&self, m: &Machine) -> R<super::super::CellRef> {
        let i = self.loaded.replace(self.loaded.get() + 1.0);
        m.pointer_cell(self.buffer.borrow().clone(), &num(i))
    }
    fn more(&self) {
        self.count.set(self.count.get().wrapping_add(1));
    }
    fn one_less(&self) {
        if self.total.get() > self.loaded.get() {
            self.count.set(self.count.get().wrapping_sub(1));
        }
    }
    fn store(&self, m: &Machine, byte: f64) -> R<()> {
        m.set(&self.at(m)?, num(byte))?;
        self.more();
        Ok(())
    }
    fn load(&self, m: &Machine) -> R<f64> {
        let v = u32_of(&m.get(&self.at(m)?)?) & 255;
        self.more();
        Ok(f64::from(v))
    }
    fn event(&self, m: &Machine, event: u32, bytes: u32) -> R<()> {
        let name = self.callback.borrow().clone();
        if name.is_empty() || !defined(m, &name)? {
            return Ok(());
        }
        let ty = "i2c_slave_callback_args_t";
        let value = m.default_value(ty, Some(&m.global_scope()), 0)?;
        if let Value::Struct(s) = &value {
            put(s, "event", num(f64::from(event)));
            put(s, "bytes", num(f64::from(bytes)));
            if let Some(context) = self.context.borrow().clone() {
                put(s, "p_context", context);
            }
        }
        let shown = format!(
            "IIC{} 슬레이브 · {} · {bytes} B",
            self.channel, EVENT_NAMES[event as usize]
        );
        abi::host_fn(m, "fsp.trace", &[text("I²C"), text(&shown)])?;
        let given = pointer_to(m, value, ty);
        abi::host_fn(m, "fsp.callback", &[Value::Str(name), given]).map(|_| ())
    }
    /// iic_slave_notify: the end of a transfer (or its abort) with the bytes moved.
    fn notify(&self, m: &Machine, event: u32) -> R<()> {
        let count = self.count.replace(0);
        self.direction.set(Direction::None);
        self.event(m, event, count)
    }
    /// Asks the program for a buffer: whether the callback called Read.
    fn request(&self, m: &Machine, event: u32) -> R<bool> {
        self.direction.set(Direction::None);
        self.event(m, event, self.count.get())?;
        Ok(self.direction.get() == Direction::Read)
    }
}
impl Slaves {
    fn slave(&self, channel: u32) -> Rc<Slave> {
        let mut list = self.list.borrow_mut();
        if let Some(st) = list.iter().find(|s| s.channel == channel) {
            return st.clone();
        }
        let st = Rc::new(Slave {
            channel,
            open: Cell::new(false),
            address: Cell::new(0.0),
            pins: RefCell::default(),
            callback: RefCell::new(Rc::from("")),
            context: RefCell::default(),
            buffer: RefCell::new(Value::Null),
            total: Cell::new(0.0),
            loaded: Cell::new(0.0),
            count: Cell::new(0),
            direction: Cell::default(),
            nack: Cell::new(false),
        });
        list.push(st.clone());
        st
    }
    fn open(&self) -> Option<Rc<Slave>> {
        let list = self.list.borrow();
        list.iter().find(|s| s.open.get()).cloned()
    }
    /// The open slave's address and its SDA and SCL pins.
    pub fn info(&self) -> Option<(f64, String, String)> {
        let st = self.open()?;
        let (sda, scl) = st.pins.borrow().clone();
        Some((st.address.get(), sda, scl))
    }
    /// The master wrote `bytes` after the address. false: a byte was answered with NACK (or the transfer was aborted).
    /// No bytes (a bus scan: the address with W and a STOP): no buffer was asked for, so iic_err_slave reports
    /// TX_COMPLETE.
    pub fn receive(&self, m: &Machine, bytes: &[f64]) -> R<bool> {
        let Some(st) = self.open() else {
            return Ok(false);
        };
        let (mut notified, mut ok, mut hang, mut taken) = (false, true, false, 0);
        for b in bytes {
            // The byte's ACK is ACKBT as the handler of the byte before left it.
            let ack = !st.nack.get();
            ok &= ack;
            taken += 1;
            if !notified {
                notified = true;
                let served = st.request(m, RX_REQUEST)?;
                if !st.open.get() {
                    break;
                }
                if !served {
                    st.nack.set(true);
                    hang = true;
                    break;
                }
            }
            if st.total.get() == 0.0 {
                st.nack.set(true);
            } else if st.total.get() == st.loaded.get() {
                let served = st.request(m, RX_MORE_REQUEST)?;
                if !st.open.get() {
                    break;
                }
                if !served {
                    st.nack.set(true);
                    hang = true;
                    break;
                }
                if st.total.get() == 0.0 {
                    st.nack.set(true);
                } else {
                    st.store(m, *b)?;
                }
            } else {
                st.store(m, *b)?;
            }
            if !ack {
                break; // the master stops after a NACK
            }
        }
        let all = ok && taken == bytes.len();
        // R_IIC_SLAVE_Close in the callback (ICIER = 0, module stop): the driver takes nothing more and reports nothing
        // more.
        if !st.open.get() {
            return Ok(all);
        }
        // No R_IIC_SLAVE_Read in the callback: NACK without the dummy read, SCL stays low until the time-out → ABORTED.
        // The byte itself had its ACK before the callback ran (ACKBT was 0); only a byte after it meets the NACK.
        if hang {
            st.notify(m, ABORTED)?;
            return Ok(all);
        }
        if st.direction.get() == Direction::Read {
            st.nack.set(false);
            st.notify(m, RX_COMPLETE)?;
        } else {
            st.one_less();
            st.notify(m, TX_COMPLETE)?;
        }
        Ok(ok)
    }
    /// The master reads `count` bytes after the address; 0xFF where the slave has nothing to send.
    pub fn request(&self, m: &Machine, count: usize) -> R<Vec<f64>> {
        let mut out = Vec::new();
        let filled = |mut out: Vec<f64>| {
            out.resize(count, 255.0);
            out
        };
        let Some(st) = self.open() else {
            return Ok(filled(out));
        };
        // ICDRT moves to the shift register at once (TDRE, the next TXI), so the driver is one byte ahead.
        let (mut shift, mut hold): (Option<f64>, Option<f64>) = (None, None);
        let (mut ended, mut aborted) = (false, false);
        // iic_txi_slave: the next byte into ICDRT, as often as it empties.
        let fill = |shift: &mut Option<f64>, hold: &mut Option<f64>, ended: &mut bool| -> R<()> {
            while st.direction.get() == Direction::Write {
                if st.total.get() == st.loaded.get() {
                    *ended = true;
                    break;
                }
                let v = st.load(m)?;
                if shift.is_some() {
                    *hold = Some(v);
                    break;
                }
                *shift = Some(v);
            }
            Ok(())
        };
        st.direction.set(Direction::None);
        st.event(m, TX_REQUEST, st.count.get())?;
        if st.open.get() {
            fill(&mut shift, &mut hold, &mut ended)?;
        }
        for i in 0..count {
            if !st.open.get() {
                break;
            }
            let Some(v) = shift.take() else {
                aborted = true; // nothing in ICDRT: SCL held until the time-out
                break;
            };
            out.push(v);
            if i + 1 == count {
                break; // the master's NACK: the transfer ends
            }
            if let Some(v) = hold.take() {
                shift = Some(v);
                fill(&mut shift, &mut hold, &mut ended)?;
            } else if std::mem::take(&mut ended) {
                st.direction.set(Direction::None);
                st.event(m, TX_MORE_REQUEST, st.count.get())?;
                let more = st.direction.get() == Direction::Write && st.total.get() > 0.0;
                if st.open.get() && more {
                    shift = Some(st.load(m)?);
                    fill(&mut shift, &mut hold, &mut ended)?;
                }
            }
        }
        // Closed in the callback: 0xFF for what was not sent, and no further event.
        if !st.open.get() {
            return Ok(filled(out));
        }
        if aborted || st.direction.get() != Direction::Write {
            st.notify(m, ABORTED)?;
        } else {
            st.one_less();
            st.notify(m, TX_COMPLETE)?;
        }
        Ok(filled(out))
    }
}
impl Fsp {
    fn iic_pins(&self, channel: u32, function: &str) -> R<(String, String)> {
        let pin = |k: &str| self.pin_for(&format!("IIC{channel}_{k}"));
        match (pin("SDA"), pin("SCL")) {
            (Some(sda), Some(scl)) => Ok((sda, scl)),
            _ => fail(format!(
                "{function}: Pins에서 IIC{channel}의 SCL과 SDA 핀을 정하세요."
            )),
        }
    }
    fn master(&self, channel: u32) -> Rc<Master> {
        let mut list = self.masters.borrow_mut();
        if let Some(st) = list.iter().find(|s| s.channel == channel) {
            return st.clone();
        }
        let st = Rc::new(Master {
            channel,
            ..Master::default()
        });
        list.push(st.clone());
        st
    }
    pub fn any_master_open(&self) -> bool {
        self.masters.borrow().iter().any(|s| s.open.get())
    }
    fn master_select(&self, m: &Machine, st: &Master) -> R<()> {
        if self.active_master.get() == Some(st.channel) {
            return Ok(());
        }
        self.active_master.set(Some(st.channel));
        let (sda, scl) = st.pins.borrow().clone();
        let id = format!("IIC{}", st.channel);
        let args = [text(&id), text(&sda), text(&scl), num(st.rate.get())];
        abi::host_fn(m, "iic.select", &args).map(|_| ())
    }
    /// A transfer: the bytes are exchanged with the bus model now, but it runs in the background as on the RIIC — the
    /// caller goes on at once, the bus stays busy (FSP_ERR_IN_USE) for its 9 SCL periods a byte, then the ISR reports it.
    fn master_transfer(
        self: &Rc<Self>,
        m: &Rc<Machine>,
        st: &Rc<Master>,
        exchange: impl FnOnce() -> R<f64>,
    ) -> R<()> {
        self.master_select(m, st)?;
        let start = m.micro_time.get();
        let event = exchange()?;
        let end = m.micro_time.replace(start);
        let id = self.irq.number();
        st.busy.set(id);
        let (fsp, st) = (self.clone(), st.clone());
        let done = move |m: &Rc<Machine>| {
            if st.busy.get() != id {
                return Ok(());
            }
            st.busy.set(0);
            if !st.open.get() {
                return Ok(());
            }
            let isr = if event == 1.0 {
                "iic_master_eri_isr"
            } else {
                "iic_master_tei_isr"
            };
            fsp.queue_callback(
                m,
                &format!("IIC{}_TEI", st.channel),
                st.ipl.get(),
                isr,
                &format!("IIC{}:{id}", st.channel),
                st.callback.borrow().clone(),
                "i2c_master_callback_args_t",
                vec![("event", num(event))],
            )
        };
        m.native_event(end / 1000.0, Rc::new(done))
    }
    fn master_open(&self, m: &Machine, st: &Master, cfg: &Value, function: &str) -> R<f64> {
        if st.open.get() {
            return Ok(ALREADY_OPEN);
        }
        let cfg = struct_at(m, cfg, "i2c_master_cfg_t", function)?;
        let pins = self.iic_pins(st.channel, function)?;
        let f = |key: &str| number(&member(&cfg, key));
        if f("addr_mode") != 1.0 {
            return fail(format!(
                "{function}: 내장 해석기는 7비트 주소만 실행합니다."
            ));
        }
        st.open.set(true);
        st.busy.set(0);
        *st.pins.borrow_mut() = pins;
        st.rate.set(f("rate"));
        st.slave.set(f("slave"));
        st.ipl.set(f("ipl"));
        *st.callback.borrow_mut() = self.callback_of("iics", st.channel);
        self.active_master.set(None);
        self.master_select(m, st)?;
        Ok(SUCCESS)
    }
    pub fn master_call(
        self: &Rc<Self>,
        m: &Rc<Machine>,
        name: &str,
        args: &[Value],
    ) -> R<Option<Value>> {
        let action = name.strip_prefix("R_IIC_MASTER_").unwrap_or("");
        let known = ["Open", "SlaveAddressSet", "Write", "Read", "Abort", "Close"];
        if !known.contains(&action) {
            return Ok(None);
        }
        let a = |i: usize| arg(args, i);
        let channel = self.instance(m, &a(0), name, &IIC_MASTER)?;
        let st = self.master(channel);
        if action == "Open" {
            return self.master_open(m, &st, &a(1), name).map(|v| Some(num(v)));
        }
        if !st.open.get() {
            return Ok(Some(num(NOT_OPEN)));
        }
        if action == "Abort" || action == "Close" {
            // The bus is released, the transfer's completion is dropped and no callback comes.
            st.busy.set(0);
            self.irq.drop_jobs(&format!("IIC{channel}:"));
            if action == "Close" {
                st.open.set(false);
                if self.active_master.get() == Some(channel) {
                    self.active_master.set(None);
                }
            }
            return Ok(Some(num(SUCCESS)));
        }
        if st.busy.get() != 0 {
            return Ok(Some(num(IN_USE)));
        }
        let slave = num(st.slave.get());
        match action {
            "SlaveAddressSet" => {
                if number(&a(2)) != 1.0 {
                    return fail(format!(
                        "{name}: 내장 해석기는 7비트 주소(I2C_MASTER_ADDR_MODE_7BIT)만 실행합니다."
                    ));
                }
                st.slave
                    .set(int(&a(1), 0.0, 127.0, &format!("{name} 주소"))?);
            }
            "Write" => {
                let count = int(&a(2), 0.0, 256.0, &format!("{name} 길이"))?;
                let bytes = bytes_of(m, &a(1), count, 256.0, name)?;
                let bytes = Value::Init(Rc::new(bytes.into_iter().map(num).collect()));
                self.master_transfer(m, &st, || {
                    let sent = abi::host_fn(m, "iic.write", &[slave, bytes])?;
                    Ok(if sent.truthy() { 3.0 } else { 1.0 })
                })?;
            }
            _ => {
                let count = int(&a(2), 1.0, 256.0, &format!("{name} 길이"))?;
                m.pointer_cell(a(1), &num(count - 1.0))?;
                self.master_transfer(m, &st, || {
                    let got = abi::host_fn(m, "iic.read", &[slave, num(count)])?;
                    let Value::Init(got) = got else {
                        return Ok(1.0);
                    };
                    for (i, byte) in got.iter().enumerate() {
                        let cell = m.pointer_cell(a(1), &num(i as f64))?;
                        m.set(&cell, byte.clone())?;
                    }
                    Ok(2.0)
                })?;
            }
        }
        Ok(Some(num(SUCCESS)))
    }
    // ---- r_iic_slave (i2c_slave_api_t): Open, Read / Write (the buffer of the transfer the callback was asked for),
    // CallbackSet, Close.
    fn slave_open(&self, m: &Machine, st: &Rc<Slave>, cfg: &Value, function: &str) -> R<f64> {
        if st.open.get() {
            return Ok(ALREADY_OPEN);
        }
        let cfg = struct_at(m, cfg, "i2c_slave_cfg_t", function)?;
        let f = |key: &str| number(&member(&cfg, key));
        if f("eri_ipl") > f("ipl") {
            return Ok(INVALID_ARGUMENT);
        }
        let pins = self.iic_pins(st.channel, function)?;
        if f("addr_mode") != 1.0 {
            return fail(format!(
                "{function}: 내장 해석기는 7비트 주소(I2C_SLAVE_ADDR_MODE_7BIT)만 실행합니다."
            ));
        }
        if let Some(other) = self.slaves.open() {
            return fail(format!("{function}: 내장 해석기는 I²C 슬레이브 채널을 하나만 실행합니다(g_i2c_slave{}_ctrl이 열려 있음). 두 채널을 함께 쓰려면 ARM GCC 빌드로 실행하세요.", other.channel));
        }
        st.open.set(true);
        st.address
            .set(f64::from(u32_of(&member(&cfg, "slave")) & 0x7f));
        *st.callback.borrow_mut() = self.callback_of("iicSlaves", st.channel);
        *st.context.borrow_mut() = None;
        *st.buffer.borrow_mut() = Value::Null;
        st.total.set(0.0);
        st.loaded.set(0.0);
        st.count.set(0);
        st.direction.set(Direction::None);
        st.nack.set(false);
        // SCL and SDA are released (the bus pull-ups hold them high).
        ports::pin_mode(m, &pins.0, "INPUT")?;
        ports::pin_mode(m, &pins.1, "INPUT")?;
        *st.pins.borrow_mut() = pins;
        Ok(SUCCESS)
    }
    pub fn slave_call(&self, m: &Machine, name: &str, args: &[Value]) -> R<Option<Value>> {
        let action = name.strip_prefix("R_IIC_SLAVE_").unwrap_or("");
        if !["Open", "Read", "Write", "CallbackSet", "Close"].contains(&action) {
            return Ok(None);
        }
        let a = |i: usize| arg(args, i);
        let channel = self.instance(m, &a(0), name, &IIC_SLAVE)?;
        let st = self.slaves.slave(channel);
        let refused = match action {
            "Open" => return self.slave_open(m, &st, &a(1), name).map(|v| Some(num(v))),
            "Read" | "Write" => is_null(&a(1)),
            "CallbackSet" => !a(1).truthy(),
            _ => false,
        };
        if refused {
            return Ok(Some(num(ASSERTION)));
        }
        if !st.open.get() {
            return Ok(Some(num(NOT_OPEN)));
        }
        match action {
            "CallbackSet" => {
                *st.callback.borrow_mut() = callback_name(m, &a(1))?;
                *st.context.borrow_mut() = Some(a(2)).filter(Value::is_pointer);
            }
            "Close" => st.open.set(false),
            _ => {
                if st.direction.get() != Direction::None {
                    return Ok(Some(num(IN_USE)));
                }
                let count = int(&a(2), 0.0, 65535.0, &format!("{name} 길이"))?;
                if count > 0.0 {
                    m.pointer_cell(a(1), &num(count - 1.0))?;
                }
                *st.buffer.borrow_mut() = a(1);
                st.total.set(count);
                st.loaded.set(0.0);
                st.direction.set(if action == "Read" {
                    Direction::Read
                } else {
                    Direction::Write
                });
                st.nack.set(false);
            }
        }
        Ok(Some(num(SUCCESS)))
    }
}
