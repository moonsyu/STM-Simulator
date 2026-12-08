//! RA6E1 RIIC (IIC0/IIC1): `src/emu/ra6e1/iic.js` before the move.
//!
//! Master mode, as FSP r_iic_master drives it from its four interrupts: ICCR2.ST → START (ERI) and TDRE (TXI) → the
//! address, then the data bytes; the last byte's TEND (TEI) → ICCR2.SP → STOP (ERI). Receive: after the address
//! with R/W = 1, RDRF (RXI) asks for a dummy ICDRR read, which starts each next byte; ACKBT answers the last byte
//! with NACK; a NACK from the slave sets NACKF. Each byte takes nine SCL periods of the ICBRH/ICBRL/CKS setting.
//!
//! Slave mode, as FSP r_iic_slave drives it. The master is another board: its I²C adapter calls the slave interface
//! (`slaveListens` / `slaveAddress` / `slaveWrite` / `slaveRead` / `slaveNack` / `slaveStop`), and the bus events
//! it stands for are played to the registers one at a time, each when the program has taken the one before. SCL
//! held longer than the time-out (ICFER.TMOE) sets TMOF.
//!
//! The device on the bus and the log of what went over it are objects of the JavaScript class.

use crate::emu::periph::{soc, Model, Regs};
use std::cell::{Cell, RefCell};
use std::collections::VecDeque;

const ICCR1: u32 = 0x00;
const ICCR2: u32 = 0x01;
const ICMR1: u32 = 0x02;
const ICMR2: u32 = 0x03;
const ICMR3: u32 = 0x04;
const ICFER: u32 = 0x05;
const ICSER: u32 = 0x06;
const ICIER: u32 = 0x07;
const ICSR1: u32 = 0x08;
const ICSR2: u32 = 0x09;
const SARL0: u32 = 0x0a;
const SARU0: u32 = 0x0b;
const ICBRL: u32 = 0x10;
const ICBRH: u32 = 0x11;
const ICDRT: u32 = 0x12;
const ICDRR: u32 = 0x13;
const TDRE: u32 = 0x80;
const TEND: u32 = 0x40;
const RDRF: u32 = 0x20;
const ERR_FLAGS: u32 = 0x1f;
const NACKF: u32 = 0x10;
const STOP: u32 = 0x08;
const START: u32 = 0x04;
const TMOF: u32 = 0x01;
const SLAVE_GAP_US: f64 = 10.0;
const SLAVE_FORCE_TRIES: u32 = 200;
const SLAVE_QUEUE: usize = 512;

/// What the JavaScript class does for the model (`_face`).
const FACE_PCLKB: u32 = 0;
/// The event `a` is raised (`soc.raiseEvent`).
const FACE_RAISE: u32 = 1;
/// Something of the device on the bus (`DEV_*`: `a`), with a byte `b`; the answer is what the device said.
const FACE_DEVICE: u32 = 2;
/// A line of the log: `a` its kind (`LOG_*`), `b` its byte or address with the flags above it.
const FACE_LOG: u32 = 3;
/// Whether the module is in the module-stop state (`soc.iicStopped`).
const FACE_STOPPED: u32 = 4;
/// The log starts over.
const FACE_LOG_RESET: u32 = 5;

/// The bus is asked for the device on the pins: 1 when there is one.
const DEV_ACQUIRE: f64 = 0.0;
const DEV_RESTART: f64 = 1.0;
/// The device is told of the STOP and let go.
const DEV_STOP: f64 = 2.0;
/// The address byte `b`: 1 when the device acknowledges.
const DEV_ADDRESS: f64 = 3.0;
/// The data byte `b`: 1 when the device acknowledges.
const DEV_WRITE: f64 = 4.0;
/// The byte the device gives (0xFF without one).
const DEV_READ: f64 = 5.0;
const DEV_NACK: f64 = 6.0;
/// The device is let go without a STOP.
const DEV_DROP: f64 = 7.0;

const LOG_START: f64 = 0.0;
const LOG_RESTART: f64 = 1.0;
const LOG_STOP: f64 = 2.0;
/// `b`: the address, bit 8 read, bit 9 acknowledged.
const LOG_ADDRESS: f64 = 3.0;
/// `b`: the byte, bit 9 acknowledged.
const LOG_WRITE: f64 = 4.0;
const LOG_READ: f64 = 5.0;
const LOG_SLAVE_TX: f64 = 6.0;
/// `b`: the own address, bit 8 read.
const LOG_SLAVE_ADDRESS: f64 = 7.0;
const LOG_SLAVE_RX: f64 = 8.0;
const LOG_SLAVE_STOP: f64 = 9.0;
const LOG_SLAVE_TIMEOUT: f64 = 10.0;

const EV_START: u32 = 0;
const EV_RESTART: u32 = 1;
const EV_STOP: u32 = 2;
const EV_SENT: u32 = 3;
const EV_SHIFT_IN: u32 = 4;
const EV_PUMP: u32 = 5;
const EV_HOLD: u32 = 6;

#[derive(Clone, Copy, PartialEq)]
enum State {
    Idle,
    Active,
    Stopping,
}
#[derive(Clone, Copy, PartialEq)]
enum Slave {
    None,
    Rx,
    Tx,
}
/// A bus event of the master on the other board, waiting for the program.
#[derive(Clone, Copy, PartialEq)]
enum OpKind {
    Address { read: bool },
    Byte(u32),
    Stop,
}
struct Op {
    kind: OpKind,
    tries: u32,
}

pub struct Iic {
    /// The bytes of the block (the JavaScript class shows them as `r`).
    regs: Regs,
    channel: Cell<u32>,
    state: Cell<State>,
    tx: Cell<Option<u32>>,
    rx: Cell<u32>,
    shifting: Cell<bool>,
    /// The byte being shifted out.
    byte: Cell<u32>,
    ev: Cell<f64>,
    condition: Cell<f64>,
    pump_ev: Cell<f64>,
    hold_ev: Cell<f64>,
    address_phase: Cell<bool>,
    reading: Cell<bool>,
    dummy: Cell<bool>,
    pending_stop: Cell<bool>,
    slave: Cell<Slave>,
    ops: RefCell<VecDeque<Op>>,
    last_op: Cell<f64>,
    tx_shift: Cell<Option<u32>>,
    tx_hold: Cell<Option<u32>>,
    outstanding: Cell<bool>,
    /// The master answered the last byte with NACK (kept through a reset, as it was).
    nacked: Cell<bool>,
}
impl Default for Iic {
    fn default() -> Self {
        Self::new()
    }
}
impl Iic {
    pub fn new() -> Iic {
        Iic {
            regs: Regs::new(0x20),
            channel: Cell::new(0),
            state: Cell::new(State::Idle),
            tx: Cell::new(None),
            rx: Cell::new(0xff),
            shifting: Cell::new(false),
            byte: Cell::new(0),
            ev: Cell::new(0.0),
            condition: Cell::new(0.0),
            pump_ev: Cell::new(0.0),
            hold_ev: Cell::new(0.0),
            address_phase: Cell::new(false),
            reading: Cell::new(false),
            dummy: Cell::new(false),
            pending_stop: Cell::new(false),
            slave: Cell::new(Slave::None),
            ops: RefCell::new(VecDeque::new()),
            last_op: Cell::new(f64::NEG_INFINITY),
            tx_shift: Cell::new(None),
            tx_hold: Cell::new(None),
            outstanding: Cell::new(false),
            nacked: Cell::new(false),
        }
    }
    fn r(&self, off: u32) -> u32 {
        if off >= 0x20 {
            return 0;
        }
        (self.regs.get(off & !3) >> ((off & 3) * 8)) & 0xff
    }
    fn set_r(&self, off: u32, v: u32) {
        if off >= 0x20 {
            return;
        }
        let (word, sh) = (off & !3, (off & 3) * 8);
        self.regs.set(
            word,
            (self.regs.get(word) & !(0xff << sh)) | ((v & 0xff) << sh),
        );
    }
    fn or_r(&self, off: u32, bits: u32) {
        self.set_r(off, self.r(off) | bits);
    }
    fn and_r(&self, off: u32, bits: u32) {
        self.set_r(off, self.r(off) & bits);
    }
    fn device(what: f64, byte: u32) -> f64 {
        soc::face(FACE_DEVICE, what, f64::from(byte))
    }
    fn log(kind: f64, value: u32) {
        soc::face(FACE_LOG, kind, f64::from(value));
    }
    fn ops_len(&self) -> usize {
        self.ops.borrow().len()
    }
    /// The whole block goes back to its reset values (the log is the JavaScript class's).
    fn reset_registers(&self) {
        self.regs.clear();
        self.set_r(ICBRL, 0xff);
        self.set_r(ICBRH, 0xff);
        self.set_r(ICMR1, 0x08);
        self.internal_reset();
    }
    /// ICCR1.IICRST with ICE = 1: the bus state, the status flags and the shift registers start over; the settings
    /// stay.
    fn internal_reset(&self) {
        for e in [&self.ev, &self.condition, &self.pump_ev, &self.hold_ev] {
            soc::cancel(e.take());
        }
        self.set_r(ICSR1, 0);
        self.set_r(ICSR2, 0);
        self.set_r(ICCR2, 0);
        self.and_r(ICMR3, !0x04);
        self.state.set(State::Idle);
        Self::device(DEV_DROP, 0);
        self.tx.set(None);
        self.rx.set(0xff);
        self.shifting.set(false);
        self.address_phase.set(false);
        self.reading.set(false);
        self.dummy.set(false);
        self.pending_stop.set(false);
        self.slave.set(Slave::None);
        self.ops.borrow_mut().clear();
        self.last_op.set(f64::NEG_INFINITY);
        self.tx_shift.set(None);
        self.tx_hold.set(None);
        self.outstanding.set(false);
    }
    // ------------------------------------------------------------ timing and events
    fn cks(&self) -> i32 {
        ((self.r(ICMR1) >> 4) & 7) as i32
    }
    fn bit_us(&self) -> f64 {
        let reference = soc::face(FACE_PCLKB, 0.0, 0.0) / 2f64.powi(self.cks());
        f64::from((self.r(ICBRH) & 31) + (self.r(ICBRL) & 31) + 2) / reference * 1e6 + 0.24
    }
    /// + 0 RXI, 1 TXI, 2 TEI, 3 ERI of the channel (bsp_elc.h).
    fn raise(&self, k: u32) {
        let event = match self.channel.get() {
            0 => f64::from(0x73 + k),
            1 => f64::from(0x78 + k),
            _ => f64::NAN,
        };
        soc::face(FACE_RAISE, event, 0.0);
    }
    fn set_status(&self, bits: u32) {
        let (old, ier) = (self.r(ICSR2), self.r(ICIER));
        self.or_r(ICSR2, bits);
        let rise = bits & !old;
        if rise & TDRE != 0 && ier & 0x80 != 0 {
            self.raise(1);
        }
        if rise & RDRF != 0 && ier & 0x20 != 0 {
            self.raise(0);
        }
        if rise & TEND != 0 && ier & 0x40 != 0 {
            self.raise(2);
        }
        if rise & ERR_FLAGS & ier != 0 {
            self.raise(3);
        }
    }
    fn clear_status(&self, bits: u32) {
        self.and_r(ICSR2, !bits);
    }
    // ------------------------------------------------------------ bus conditions
    fn start(&self, repeated: bool) {
        soc::cancel(self.condition.take());
        self.condition.set(soc::after(
            self.bit_us(),
            if repeated { EV_RESTART } else { EV_START },
            true,
        ));
    }
    fn started(&self, repeated: bool) {
        self.condition.set(0.0);
        if repeated {
            Self::device(DEV_RESTART, 0);
        }
        Self::device(DEV_ACQUIRE, 0);
        self.state.set(State::Active);
        self.address_phase.set(true);
        self.reading.set(false);
        self.dummy.set(false);
        self.tx.set(None);
        self.set_r(ICCR2, (self.r(ICCR2) & !0x06) | 0xe0); // BBSY, MST, TRS
        self.clear_status(TEND | RDRF);
        self.set_status(START | TDRE);
        Self::log(if repeated { LOG_RESTART } else { LOG_START }, 0);
    }
    fn stop(&self) {
        self.pending_stop.set(false);
        self.state.set(State::Stopping);
        soc::cancel(self.condition.take());
        self.condition.set(soc::after(self.bit_us(), EV_STOP, true));
    }
    fn stopped(&self) {
        self.condition.set(0.0);
        Self::device(DEV_STOP, 0);
        self.state.set(State::Idle);
        self.and_r(ICCR2, !0xe8); // BBSY, MST, TRS, SP
        self.clear_status(TDRE | TEND);
        self.set_status(STOP);
        Self::log(LOG_STOP, 0);
    }
    // ------------------------------------------------------------ transmit
    fn shift_out(&self) {
        if self.shifting.get() || self.state.get() != State::Active {
            return;
        }
        let Some(byte) = self.tx.take() else {
            return;
        };
        self.shifting.set(true);
        self.set_status(TDRE); // ICDRT → ICDRS: the next byte can be written
        self.byte.set(byte);
        self.ev.set(soc::after(9.0 * self.bit_us(), EV_SENT, true));
    }
    fn sent(&self) {
        let byte = self.byte.get();
        self.ev.set(0.0);
        self.shifting.set(false);
        let ack;
        if self.address_phase.get() {
            self.address_phase.set(false);
            self.reading.set(byte & 1 != 0);
            ack = Self::device(DEV_ADDRESS, byte) != 0.0;
            Self::log(
                LOG_ADDRESS,
                (byte >> 1) | (byte & 1) << 8 | u32::from(ack) << 9,
            );
        } else {
            ack = Self::device(DEV_WRITE, byte) != 0.0;
            Self::log(LOG_WRITE, byte | u32::from(ack) << 9);
        }
        self.set_r(ICMR3, (self.r(ICMR3) & !0x04) | if ack { 0 } else { 0x04 }); // ACKBR
        if !ack {
            self.tx.set(None);
            self.set_status(NACKF);
        } else if self.reading.get() {
            // receive mode: dummy read first
            self.and_r(ICCR2, !0x20);
            self.dummy.set(true);
            self.clear_status(TDRE);
            self.set_status(RDRF);
        } else if self.tx.get().is_some() {
            self.shift_out();
        } else {
            self.set_status(TEND);
        }
        if self.pending_stop.get() {
            self.stop();
        }
    }
    // ------------------------------------------------------------ receive
    fn shift_in(&self) {
        if self.shifting.get() || self.state.get() != State::Active {
            return;
        }
        self.shifting.set(true);
        self.ev
            .set(soc::after(9.0 * self.bit_us(), EV_SHIFT_IN, true));
    }
    fn shifted_in(&self) {
        self.ev.set(0.0);
        self.shifting.set(false);
        let v = Self::device(DEV_READ, 0) as u32 & 0xff;
        let nack = self.r(ICMR3) & 0x08 != 0;
        if nack {
            Self::device(DEV_NACK, 0);
        }
        self.rx.set(v);
        Self::log(LOG_READ, v | u32::from(!nack) << 9);
        self.set_status(RDRF);
        if self.pending_stop.get() {
            self.stop();
        }
    }
    // ------------------------------------------------------------ slave side
    fn slave_address_value(&self) -> u32 {
        self.r(SARL0) >> 1
    }
    fn slave_listens(&self, addr: f64) -> bool {
        // A stopped module has no clock: it does not answer its address.
        soc::face(FACE_STOPPED, 0.0, 0.0) == 0.0
            && self.r(ICCR1) & 0xc0 == 0x80
            && self.r(ICSER) & 1 != 0
            && self.r(SARU0) & 1 == 0
            && f64::from(self.slave_address_value()) == addr
            && self.state.get() == State::Idle
            && self.r(ICCR2) & 0x40 == 0
    }
    fn slave_busy(&self) -> bool {
        self.slave.get() != Slave::None || self.ops_len() > 0
    }
    fn push(&self, kind: OpKind) {
        self.ops.borrow_mut().push_back(Op { kind, tries: 0 });
        self.pump();
    }
    /// The ACK of a byte is ACKBT as it stands now; a byte the slave answers with NACK is still received (RDRF).
    fn slave_write(&self, byte: u32) -> bool {
        let waits = self
            .ops
            .borrow()
            .iter()
            .any(|o| o.kind == OpKind::Address { read: false });
        if self.slave.get() != Slave::Rx && !waits {
            return false;
        }
        if self.ops_len() >= SLAVE_QUEUE {
            return false;
        }
        let ack = self.r(ICMR3) & 0x08 == 0;
        self.push(OpKind::Byte(byte & 0xff));
        ack
    }
    /// -1: no byte in the shift register yet (the program has not written ICDRT) — SCL is held, the master asks
    /// again.
    fn slave_read(&self) -> f64 {
        if self.ops_len() > 0 {
            self.pump();
            if self.ops_len() > 0 {
                return -1.0;
            }
        }
        if self.slave.get() != Slave::Tx {
            return 255.0;
        }
        if self.outstanding.get() {
            // the master took the last byte and wants another: that was its ACK
            self.outstanding.set(false);
            self.and_r(ICMR3, !0x04);
            self.tx_shift.set(None);
            if let Some(held) = self.tx_hold.take() {
                self.tx_shift.set(Some(held));
                self.set_status(TDRE);
            } else {
                self.set_status(TEND);
                self.hold_start();
            }
        }
        let Some(byte) = self.tx_shift.get() else {
            return -1.0;
        };
        self.outstanding.set(true);
        Self::log(LOG_SLAVE_TX, byte);
        f64::from(byte)
    }
    fn slave_nack(&self) {
        if self.slave.get() != Slave::Tx || !self.outstanding.get() {
            return;
        }
        self.outstanding.set(false);
        self.tx_shift.set(None);
        self.nacked.set(true);
        self.or_r(ICMR3, 0x04);
        self.hold_end();
        self.set_status(if self.tx_hold.get().is_none() {
            NACKF | TEND
        } else {
            NACKF
        });
    }
    fn plan_pump(&self) {
        self.pump_ev.set(soc::after(SLAVE_GAP_US, EV_PUMP, true));
    }
    /// The pump is asked for when bus events wait and it is not planned yet.
    fn pump_soon(&self) {
        if self.ops_len() > 0 && self.pump_ev.get() == 0.0 {
            self.plan_pump();
        }
    }
    /// The next bus event goes to the registers when the program has dealt with the one before it.
    fn pump(&self) {
        soc::cancel(self.pump_ev.take());
        loop {
            let (kind, tries) = match self.ops.borrow().front() {
                Some(op) => (op.kind, op.tries),
                None => return,
            };
            let (s, ier) = (self.r(ICSR2), self.r(ICIER));
            let forced = tries > SLAVE_FORCE_TRIES;
            let mut ready;
            let mut poll = true;
            if let OpKind::Address { .. } = kind {
                ready = self.slave.get() == Slave::None && (s & ier & STOP == 0 || forced);
            } else if self.slave.get() == Slave::None {
                // the transfer was reset under the master (time-out)
                self.ops.borrow_mut().pop_front();
                continue;
            } else if self.slave.get() == Slave::Rx {
                // waits for the read of ICDRR
                ready = s & RDRF == 0;
                poll = false;
            } else {
                ready = kind != OpKind::Stop || s & ier & NACKF == 0 || forced;
            }
            if ready && soc::now_us() - self.last_op.get() < SLAVE_GAP_US {
                ready = false;
                poll = true;
            }
            if !ready {
                if poll {
                    if let Some(op) = self.ops.borrow_mut().front_mut() {
                        op.tries += 1;
                    }
                    self.plan_pump();
                }
                return;
            }
            self.ops.borrow_mut().pop_front();
            self.last_op.set(soc::now_us());
            self.slave_apply(kind);
        }
    }
    fn slave_apply(&self, kind: OpKind) {
        match kind {
            OpKind::Address { read } => {
                if self.r(ICCR1) & 0xc0 != 0x80 || self.r(ICSER) & 1 == 0 {
                    // closed meanwhile
                    self.ops
                        .borrow_mut()
                        .retain(|o| matches!(o.kind, OpKind::Address { .. }));
                    return;
                }
                self.or_r(ICSR1, 1);
                self.tx_shift.set(None);
                self.tx_hold.set(None);
                self.outstanding.set(false);
                self.nacked.set(false);
                Self::log(
                    LOG_SLAVE_ADDRESS,
                    self.slave_address_value() | u32::from(read) << 8,
                );
                if read {
                    self.slave.set(Slave::Tx);
                    self.set_r(ICCR2, (self.r(ICCR2) & !0x40) | 0xa0);
                    self.clear_status(RDRF | TEND);
                    self.set_status(START);
                    self.and_r(ICSR2, !TDRE);
                    self.set_status(TDRE);
                } else {
                    self.slave.set(Slave::Rx);
                    self.set_r(ICCR2, (self.r(ICCR2) & !0x60) | 0x80);
                    self.clear_status(TDRE | TEND);
                    self.set_status(START);
                    self.rx.set(self.r(SARL0) & 0xfe);
                    self.set_status(RDRF);
                }
                self.hold_start();
            }
            OpKind::Byte(byte) => {
                self.rx.set(byte);
                Self::log(LOG_SLAVE_RX, byte);
                self.set_status(RDRF);
                self.hold_start();
            }
            OpKind::Stop => {
                self.slave.set(Slave::None);
                self.tx_shift.set(None);
                self.tx_hold.set(None);
                self.outstanding.set(false);
                self.hold_end();
                self.and_r(ICCR2, !0xa0);
                self.and_r(ICSR1, !1);
                self.clear_status(TDRE | TEND);
                Self::log(LOG_SLAVE_STOP, 0);
                self.set_status(STOP);
            }
        }
    }
    /// SCL held by the slave (a byte not read, or nothing to send): the time-out function counts it.
    fn timeout_us(&self) -> f64 {
        (if self.r(ICMR2) & 1 != 0 {
            16384.0
        } else {
            65536.0
        }) * 2f64.powi(self.cks())
            / soc::face(FACE_PCLKB, 0.0, 0.0)
            * 1e6
    }
    fn hold_start(&self) {
        soc::cancel(self.hold_ev.take());
        self.hold_ev
            .set(soc::after(self.timeout_us(), EV_HOLD, true));
    }
    fn hold_end(&self) {
        soc::cancel(self.hold_ev.take());
    }
    fn held_too_long(&self) {
        self.hold_ev.set(0.0);
        let held = match self.slave.get() {
            Slave::None => return,
            Slave::Rx => self.r(ICSR2) & RDRF != 0,
            Slave::Tx => self.tx_shift.get().is_none() && !self.nacked.get(),
        };
        if !held {
            return;
        }
        if self.r(ICFER) & 1 != 0 {
            Self::log(LOG_SLAVE_TIMEOUT, 0);
            self.set_status(TMOF);
        } else {
            self.hold_start();
        }
    }
    // ------------------------------------------------------------ registers
    fn read_byte(&self, off: u32) -> u32 {
        if off == ICCR1 {
            return (self.r(ICCR1) & 0xfc) | 3; // SCLI, SDAI: lines released high
        }
        if off == ICDRR && self.slave_busy() {
            let v = self.rx.get();
            self.clear_status(RDRF);
            if self.slave.get() == Slave::Rx {
                self.hold_end();
                self.pump_soon();
            }
            return v;
        }
        if off == ICDRR {
            let v = if self.dummy.get() {
                0xff
            } else {
                self.rx.get()
            };
            self.clear_status(RDRF);
            if self.state.get() == State::Active && self.reading.get() {
                self.dummy.set(false);
                self.shift_in();
            }
            return v;
        }
        self.r(off)
    }
    fn write_byte(&self, off: u32, v: u32) {
        match off {
            ICCR1 => {
                // IICRST: with ICE = 0 every register goes back to its reset value (the log stays); with ICE = 1
                // (internal reset) the settings stay.
                if v & 0x40 != 0 {
                    if v & 0x80 != 0 {
                        self.internal_reset();
                    } else {
                        self.reset_registers();
                    }
                }
                self.set_r(ICCR1, v);
            }
            ICCR2 => {
                if v & 0x02 != 0 && self.r(ICCR2) & 0x80 == 0 {
                    self.or_r(ICCR2, 0x02);
                    self.start(false);
                } else if v & 0x04 != 0 && self.state.get() == State::Active {
                    self.or_r(ICCR2, 0x04);
                    self.start(true);
                }
                if v & 0x08 != 0 && self.state.get() == State::Active {
                    self.or_r(ICCR2, 0x08);
                    if self.shifting.get() {
                        self.pending_stop.set(true);
                    } else {
                        self.stop();
                    }
                }
            }
            ICMR3 => {
                // ACKBT changes only while ACKWP is written 1 in the same write
                let ackbt = if v & 0x10 != 0 {
                    v & 0x08
                } else {
                    self.r(ICMR3) & 0x08
                };
                self.set_r(ICMR3, (v & !0x0c) | ackbt | (self.r(ICMR3) & 0x04));
            }
            ICIER => {
                let old = self.r(ICIER);
                self.set_r(ICIER, v);
                let (on, s) = (v & !old, self.r(ICSR2));
                if on & 0x40 != 0 && s & TEND != 0 {
                    self.raise(2);
                }
                if on & 0x80 != 0 && s & TDRE != 0 {
                    self.raise(1);
                }
                // Slave: a status already set asks for its interrupt when the driver enables it.
                if self.slave.get() != Slave::None {
                    if on & 0x20 != 0 && s & RDRF != 0 {
                        self.raise(0);
                    }
                    if on & s & ERR_FLAGS != 0 {
                        self.raise(3);
                    }
                }
                self.pump_soon();
            }
            ICSR2 => {
                let s = self.r(ICSR2);
                self.set_r(ICSR2, (s & !ERR_FLAGS) | (s & v & ERR_FLAGS));
                self.pump_soon();
            }
            ICDRT => {
                self.set_r(ICDRT, v);
                if self.slave.get() == Slave::Tx {
                    // slave transmit: one byte ahead of the shift register
                    self.clear_status(TDRE | TEND);
                    self.hold_end();
                    if self.tx_shift.get().is_none() && !self.nacked.get() {
                        self.tx_shift.set(Some(v));
                        self.set_status(TDRE);
                    } else {
                        self.tx_hold.set(Some(v));
                    }
                    return;
                }
                self.tx.set(Some(v));
                self.clear_status(TDRE | TEND);
                self.shift_out();
            }
            _ => self.set_r(off, v),
        }
    }
}
impl Model for Iic {
    fn regs(&self) -> &Regs {
        &self.regs
    }
    fn reset(&self) {
        soc::face(FACE_LOG_RESET, 0.0, 0.0);
        self.reset_registers();
    }
    /// The offset and size are those of the access.
    fn read_reg(&self, off: u32, size: u32, _shift: u32) -> u32 {
        (0..size).fold(0, |v, i| v | self.read_byte(off + i) << (8 * i))
    }
    fn write_reg(&self, off: u32, value: u32, _mask: u32, size: u32) {
        for i in 0..size {
            self.write_byte(off + i, (value >> (8 * i)) & 0xff);
        }
    }
    fn event(&self, n: u32) {
        match n {
            EV_START => self.started(false),
            EV_RESTART => self.started(true),
            EV_STOP => self.stopped(),
            EV_SENT => self.sent(),
            EV_SHIFT_IN => self.shifted_in(),
            EV_PUMP => self.pump(),
            _ => self.held_too_long(),
        }
    }
    /// 0 the channel is `a`; 1 `bitUs()`; 2 `timeoutUs()`; 3 `slaveListens(a)`; 4 `slaveBusy()`;
    /// 5 `slaveSettled()`; 6 `slaveAddress(a)`; 7 `slaveWrite(a)`; 8 `slaveRead()` (-1: none yet); 9 `slaveNack()`;
    /// 10 `slaveStop()`; 11 `peek(a)`; 12 the bus state (0 idle, 1 active, 2 stopping); 13 the slave state (0 none,
    /// 1 receiving, 2 sending); 14 the byte to send (-1 none); 15 the byte received; 16 a flag (`a`: 0 shifting,
    /// 1 the address phase, 2 reading, 3 the dummy read, 4 a stop waits, 5 a byte is out, 6 the master's NACK);
    /// 17 the bus events that wait; 18 19 the slave's shift and hold bytes (-1 none); 20 a planned event (`a`: 0 a
    /// byte, 1 a condition, 2 the pump, 3 the hold); 21 the time of the last bus event; 22 the own address.
    fn call(&self, method: u32, a: f64, _b: f64, _c: f64) -> f64 {
        let flag = |v: bool| f64::from(u8::from(v));
        let byte = |v: Option<u32>| v.map_or(-1.0, f64::from);
        match method {
            0 => {
                self.channel.set(a as u32);
                0.0
            }
            1 => self.bit_us(),
            2 => self.timeout_us(),
            3 => flag(self.slave_listens(a)),
            4 => flag(self.slave_busy()),
            // The program has taken every byte the master sent so far (or the transfer is gone).
            5 => flag(
                self.ops_len() == 0
                    && !(self.slave.get() == Slave::Rx && self.r(ICSR2) & RDRF != 0),
            ),
            6 => {
                self.push(OpKind::Address { read: a != 0.0 });
                1.0
            }
            7 => flag(self.slave_write(a as u32)),
            8 => self.slave_read(),
            9 => {
                self.slave_nack();
                0.0
            }
            10 => {
                if self.slave_busy() {
                    self.push(OpKind::Stop);
                }
                0.0
            }
            11 => {
                let off = a as u32;
                f64::from(if off == ICDRR {
                    self.rx.get()
                } else {
                    self.r(off)
                })
            }
            12 => f64::from(self.state.get() as u8),
            13 => f64::from(self.slave.get() as u8),
            14 => byte(self.tx.get()),
            15 => f64::from(self.rx.get()),
            16 => flag(match a as u32 {
                0 => self.shifting.get(),
                1 => self.address_phase.get(),
                2 => self.reading.get(),
                3 => self.dummy.get(),
                4 => self.pending_stop.get(),
                5 => self.outstanding.get(),
                _ => self.nacked.get(),
            }),
            17 => self.ops_len() as f64,
            18 => byte(self.tx_shift.get()),
            19 => byte(self.tx_hold.get()),
            20 => flag(
                match a as u32 {
                    0 => &self.ev,
                    1 => &self.condition,
                    2 => &self.pump_ev,
                    _ => &self.hold_ev,
                }
                .get()
                    != 0.0,
            ),
            21 => self.last_op.get(),
            _ => f64::from(self.slave_address_value()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn iic() -> Iic {
        let i = Iic::new();
        i.call(0, 1.0, 0.0, 0.0);
        i.reset();
        soc::mock::take(soc::FACE);
        i
    }
    fn raised() -> Vec<f64> {
        soc::mock::take(soc::FACE)
            .into_iter()
            .filter(|c| c.0 == f64::from(FACE_RAISE))
            .map(|c| c.1)
            .collect()
    }

    #[test]
    fn a_start_makes_the_bus_busy_and_asks_for_the_address() {
        let i = iic();
        i.write_byte(ICIER, 0x84); // TIE, STIE
        i.write_byte(ICCR2, 0x02);
        assert!(i.condition.get() != 0.0);
        i.event(EV_START);
        assert_eq!(i.r(ICCR2), 0xe0, "BBSY, MST, TRS; ST reads back 0");
        assert_eq!(i.r(ICSR2), START | TDRE);
        assert_eq!(raised(), [121.0, 123.0], "TXI, then ERI of IIC1");
        i.write_byte(ICDRT, 0xa0);
        assert!(i.shifting.get());
        i.event(EV_SENT);
        assert_eq!(i.r(ICSR2) & NACKF, NACKF, "the mock bus has no device");
        assert_eq!(i.r(ICMR3) & 0x04, 0x04, "ACKBR");
    }

    #[test]
    fn ackbt_changes_only_with_ackwp() {
        let i = iic();
        i.write_byte(ICMR3, 0x08);
        assert_eq!(i.r(ICMR3) & 0x08, 0);
        i.write_byte(ICMR3, 0x18);
        assert_eq!(i.r(ICMR3), 0x18);
        i.write_byte(ICMR3, 0x00);
        assert_eq!(i.r(ICMR3) & 0x08, 0x08, "kept without ACKWP");
    }

    #[test]
    fn a_slave_takes_its_address_then_bytes_as_the_program_reads_them() {
        let i = iic();
        i.write_byte(SARL0, 0x48 << 1);
        i.write_byte(ICSER, 1);
        i.write_byte(ICCR1, 0x80);
        assert!(i.slave_listens(72.0));
        assert!(!i.slave_listens(73.0));
        i.push(OpKind::Address { read: false });
        assert!(i.slave.get() == Slave::Rx);
        assert_eq!(
            (i.r(ICSR2) & (RDRF | START), i.rx.get()),
            (RDRF | START, 0x90)
        );
        assert!(i.slave_write(0x55));
        assert_eq!(i.ops_len(), 1, "the byte waits for the read of the address");
        assert_eq!(i.read_byte(ICDRR), 0x90);
        assert!(i.pump_ev.get() != 0.0);
    }
}
