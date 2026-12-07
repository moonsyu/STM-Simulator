//! I2C1..3 (RM0390 section 24): `src/emu/stm32f446/i2c.js` before the move. Master mode: START/SB, address phase
//! with ADDR or AF, TxE/BTF transmit pipelining, RxNE/BTF receive with ACK/POS, deferred STOP/RESTART after the
//! byte in progress, interrupts and DMA (LAST). Slave mode, for another emulated board's master: own address OAR1
//! with ACK set, ADDR/TRA, RxNE (bytes the program has not read yet wait, like a stretched clock), TxE (the
//! master's read waits for the program to write DR), STOPF and AF.
//!
//! The registers and the sequencing are here. The device on the bus (an object of the session), the waveform on
//! the signal lines and the log are the JavaScript class's: the model asks its face to address the device, to hand
//! it a byte or take one, and to draw what went over the wires.

use crate::emu::periph::{bit, soc, Model, Regs};
use std::cell::{Cell, RefCell};

const CR1: u32 = 0x00;
const CR2: u32 = 0x04;
const OAR1: u32 = 0x08;
const DR: u32 = 0x10;
const SR1: u32 = 0x14;
const SR2: u32 = 0x18;
const CCR: u32 = 0x1c;
const TRISE: u32 = 0x20;

/// What the JavaScript class does for the model (`_face`).
const FACE_RESET: u32 = 0;
/// A start condition (a: repeated): the device before is told of a restart, the bus is asked for the device, the
/// start is drawn.
const FACE_START: u32 = 1;
const FACE_STOP: u32 = 2;
const FACE_ABORT: u32 = 3;
/// The address byte goes out: the answer is whether a device acknowledged it.
const FACE_ADDRESS: u32 = 4;
/// A data byte goes out: the answer is whether the device acknowledged it.
const FACE_WRITE: u32 = 5;
/// The device gives a byte: -1 while it stretches the clock.
const FACE_READ: u32 = 6;
const FACE_CORRUPT: u32 = 7;
/// The byte read is drawn with the acknowledge the master gave (b), and the device is told of a NACK.
const FACE_READ_DONE: u32 = 8;
/// The interrupt lines: event (a = 0) or error (a = 1).
const FACE_IRQ: u32 = 9;

/// The timed continuations of the model: the kind in the low byte, what it carries above it.
const EV_START: u32 = 1;
const EV_STOP: u32 = 2;
const EV_ADDRESS: u32 = 3;
const EV_SHIFT: u32 = 4;
const EV_READ_RETRY: u32 = 5;
const EV_READ: u32 = 6;

#[derive(Clone, Copy, PartialEq, Debug)]
enum State {
    Idle,
    Address,
    Nack,
    TxAddr,
    RxAddr,
    Tx,
    Rx,
}
#[derive(Clone, Copy, PartialEq, Debug)]
enum Slave {
    TxAddr,
    RxAddr,
    Tx,
    Rx,
}

pub struct I2c {
    regs: Regs,
    event: Cell<f64>,
    state: Cell<State>,
    shifting: Cell<bool>,
    tx_hold: Cell<Option<u32>>,
    rx_shift: Cell<Option<u32>>,
    sr1_read: Cell<bool>,
    pending_start: Cell<bool>,
    pending_stop: Cell<bool>,
    transmitter: Cell<bool>,
    prev_ack: Cell<u32>,
    last_ack: Cell<u32>,
    stretch: Cell<f64>,
    slave_state: Cell<Option<Slave>>,
    held: RefCell<Vec<u32>>,
    stop_seen: Cell<bool>,
}
impl Default for I2c {
    fn default() -> Self {
        Self::new()
    }
}
impl I2c {
    pub fn new() -> I2c {
        I2c {
            regs: Regs::new(0x400),
            event: Cell::new(0.0),
            state: Cell::new(State::Idle),
            shifting: Cell::new(false),
            tx_hold: Cell::new(None),
            rx_shift: Cell::new(None),
            sr1_read: Cell::new(false),
            pending_start: Cell::new(false),
            pending_stop: Cell::new(false),
            transmitter: Cell::new(false),
            prev_ack: Cell::new(1),
            last_ack: Cell::new(1),
            stretch: Cell::new(0.0),
            slave_state: Cell::new(None),
            held: RefCell::new(Vec::new()),
            stop_seen: Cell::new(false),
        }
    }
    fn get(&self, off: u32) -> u32 {
        self.regs.get(off)
    }
    fn scl_hz(&self) -> f64 {
        let ccr = self.get(CCR);
        let value = match ccr & 0xfff {
            0 => 4.0,
            v => f64::from(v),
        };
        let pclk = soc::clock(2);
        if bit(ccr, 15) == 0 {
            return pclk / (2.0 * value);
        }
        pclk / (if bit(ccr, 14) != 0 { 25.0 } else { 3.0 } * value)
    }
    fn bit_us(&self) -> f64 {
        1e6 / self.scl_hz()
    }
    fn enabled(&self) -> bool {
        bit(self.get(CR1), 0) != 0
    }
    /// `after(bits, fn)`: the one continuation of the model (the one before is dropped).
    fn after(&self, bits: f64, continuation: u32) {
        soc::cancel(self.event.take());
        self.event
            .set(soc::after(bits * self.bit_us(), continuation, true));
    }
    fn reset_state(&self) {
        self.state.set(State::Idle);
        self.shifting.set(false);
        self.tx_hold.set(None);
        self.rx_shift.set(None);
        self.sr1_read.set(false);
        self.pending_start.set(false);
        self.pending_stop.set(false);
        self.transmitter.set(false);
        self.prev_ack.set(1);
        self.last_ack.set(1);
        self.slave_state.set(None);
        self.held.borrow_mut().clear();
        self.stop_seen.set(false);
    }

    // ------------------------------------------------------------ sequencing
    fn abort_all(&self) {
        soc::cancel(self.event.take());
        self.state.set(State::Idle);
        self.shifting.set(false);
        self.tx_hold.set(None);
        self.rx_shift.set(None);
        self.pending_start.set(false);
        self.pending_stop.set(false);
        soc::face(FACE_ABORT, 0.0, 0.0);
    }
    fn request_start(&self) {
        if !self.enabled() {
            return;
        }
        if self.shifting.get() {
            self.pending_start.set(true);
            return;
        }
        self.generate_start();
    }
    fn generate_start(&self) {
        self.pending_start.set(false);
        let repeated = self.state.get() != State::Idle;
        soc::face(FACE_START, f64::from(u8::from(repeated)), 0.0);
        self.after(1.0, EV_START);
    }
    fn request_stop(&self) {
        if self.state.get() == State::Idle {
            self.regs.clear_bits(CR1, 1 << 9);
            return;
        }
        if self.shifting.get() {
            self.pending_stop.set(true);
            return;
        }
        self.generate_stop();
    }
    fn generate_stop(&self) {
        self.pending_stop.set(false);
        soc::face(FACE_STOP, 0.0, 0.0);
        self.after(1.0, EV_STOP);
    }
    fn write_dr(&self, byte: u32) {
        let r = &self.regs;
        r.set(DR, byte);
        if self.slave_state.get() == Some(Slave::Tx) {
            if self.sr1_read.get() && bit(r.get(SR1), 2) != 0 {
                r.clear_bits(SR1, 4);
            }
            self.sr1_read.set(false);
            r.clear_bits(SR1, 0x80);
            return;
        }
        let sr1 = r.get(SR1);
        if self.state.get() == State::Address && bit(sr1, 0) != 0 {
            // SB cleared by SR1 read + DR write
            if self.sr1_read.get() {
                r.clear_bits(SR1, 1);
            }
            self.sr1_read.set(false);
            self.send_address(byte);
            return;
        }
        if self.sr1_read.get() && bit(sr1, 2) != 0 {
            r.clear_bits(SR1, 4);
        }
        self.sr1_read.set(false);
        if self.state.get() != State::Tx {
            return;
        }
        if !self.shifting.get() && bit(r.get(SR1), 1) == 0 {
            self.shift_out(byte);
        } else {
            self.tx_hold.set(Some(byte));
            r.clear_bits(SR1, 1 << 7);
        }
    }
    fn send_address(&self, byte: u32) {
        self.shifting.set(true);
        let read = byte & 1;
        let ack = soc::face(FACE_ADDRESS, f64::from(byte), 0.0) != 0.0;
        self.after(9.0, EV_ADDRESS | (u32::from(ack) << 8) | (read << 9));
    }
    fn addr_cleared(&self) {
        match self.state.get() {
            State::TxAddr => {
                self.state.set(State::Tx);
                self.regs.set_bits(SR1, 0x80);
                if let Some(b) = self.tx_hold.take() {
                    self.shift_out(b);
                }
            }
            State::RxAddr => {
                self.state.set(State::Rx);
                self.receive_next();
            }
            _ => {}
        }
    }
    fn shift_out(&self, byte: u32) {
        self.shifting.set(true);
        self.regs.set_bits(SR1, 0x80);
        let ack = soc::face(FACE_WRITE, f64::from(byte), 0.0) != 0.0;
        self.after(9.0, EV_SHIFT | (u32::from(ack) << 8));
    }
    fn receive_next(&self) {
        if self.state.get() != State::Rx
            || self.shifting.get()
            || self.pending_stop.get()
            || self.pending_start.get()
        {
            return;
        }
        self.shifting.set(true);
        self.read_byte();
    }
    fn read_byte(&self) {
        let mut byte = soc::face(FACE_READ, 0.0, 0.0);
        // A slave board stretching SCL: the byte is still in progress (a STOP waits for it); ask again a bit
        // later, and give up after a second like a stuck bus.
        if byte < 0.0 {
            self.stretch.set(self.stretch.get() + 1.0);
            if self.stretch.get() * self.bit_us() < 1e6 {
                self.after(1.0, EV_READ_RETRY);
                return;
            }
            byte = 255.0;
        }
        self.stretch.set(0.0);
        let byte = soc::face(FACE_CORRUPT, byte, 0.0) as i64 as u32;
        self.after(9.0, EV_READ | ((byte & 0xffff) << 8));
    }
    fn after_dr_read(&self) {
        let r = &self.regs;
        if self.slave_state.get() == Some(Slave::Rx) {
            let next = {
                let mut held = self.held.borrow_mut();
                if held.is_empty() {
                    None
                } else {
                    Some(held.remove(0))
                }
            };
            if let Some(byte) = next {
                r.set(DR, byte);
                r.set_bits(SR1, 1 << 6);
            } else if self.stop_seen.get() {
                self.slave_rx_done();
            }
            return;
        }
        if self.state.get() == State::Rx {
            if let Some(byte) = self.rx_shift.take() {
                r.set(DR, byte);
                r.set_bits(SR1, 1 << 6);
                r.clear_bits(SR1, 4);
                if self.last_ack.get() != 0 {
                    self.receive_next();
                }
            }
        }
    }
    fn after_byte(&self) {
        if self.pending_start.get() {
            self.regs.clear_bits(SR1, 0x84);
            self.generate_start();
            return;
        }
        if self.pending_stop.get() {
            self.generate_stop();
        }
    }

    // ------------------------------------------------------------ slave side
    fn slave_listens(&self, addr: f64) -> bool {
        self.slave_state.get().is_none()
            && self.enabled()
            && bit(self.get(CR1), 10) != 0
            && self.state.get() == State::Idle
            && f64::from((self.get(OAR1) >> 1) & 0x7f) == addr
            && bit(self.get(OAR1), 15) == 0
    }
    fn slave_address(&self, read: bool) {
        self.slave_state
            .set(Some(if read { Slave::TxAddr } else { Slave::RxAddr }));
        self.held.borrow_mut().clear();
        self.stop_seen.set(false);
        let r = &self.regs;
        r.set_bits(SR1, 2);
        r.set_bits(SR2, if read { 6 } else { 2 });
        if !read {
            r.clear_bits(SR2, 4);
        }
        self.update();
    }
    fn take_held(&self) -> Option<u32> {
        let mut held = self.held.borrow_mut();
        if held.is_empty() {
            None
        } else {
            Some(held.remove(0))
        }
    }
    fn slave_addr_cleared(&self) {
        match self.slave_state.get() {
            Some(Slave::TxAddr) => {
                self.slave_state.set(Some(Slave::Tx));
                self.regs.set_bits(SR1, 0x80);
            }
            Some(Slave::RxAddr) => {
                self.slave_state.set(Some(Slave::Rx));
                if let Some(byte) = self.take_held() {
                    self.regs.set(DR, byte);
                    self.regs.set_bits(SR1, 1 << 6);
                } else if self.stop_seen.get() {
                    self.slave_rx_done();
                }
            }
            _ => {}
        }
    }
    /// The master wrote a byte: whether this slave acknowledges it.
    fn slave_write(&self, byte: u32) -> bool {
        let state = self.slave_state.get();
        if !matches!(state, Some(Slave::Rx | Slave::RxAddr)) {
            return false;
        }
        if state == Some(Slave::Rx) && bit(self.get(SR1), 6) == 0 {
            self.regs.set(DR, byte);
            self.regs.set_bits(SR1, 1 << 6);
        } else if self.held.borrow().len() < 256 {
            self.held.borrow_mut().push(byte);
        } else {
            return false;
        }
        self.update();
        bit(self.get(CR1), 10) != 0
    }
    /// The master reads a byte: None while the program has not written DR yet.
    fn slave_read(&self) -> Option<u32> {
        if self.slave_state.get() != Some(Slave::Tx) || bit(self.get(SR1), 7) != 0 {
            return None;
        }
        let byte = self.get(DR);
        self.regs.set_bits(SR1, 0x80);
        self.update();
        Some(byte)
    }
    fn slave_nack(&self) {
        if self.slave_state.get() == Some(Slave::Tx) {
            self.regs.set_bits(SR1, 1 << 10);
            self.update();
        }
    }
    /// The master may finish before this board's program has read everything: STOPF comes once it has.
    fn slave_stop(&self) {
        let Some(state) = self.slave_state.get() else {
            return;
        };
        if matches!(state, Slave::Rx | Slave::RxAddr) {
            self.stop_seen.set(true);
            if state == Slave::Rx && self.held.borrow().is_empty() && bit(self.get(SR1), 6) == 0 {
                self.slave_rx_done();
            }
            return;
        }
        self.slave_state.set(None);
        self.regs.clear_bits(SR2, 6);
        self.regs.clear_bits(SR1, 0x80);
        self.update();
    }
    fn slave_rx_done(&self) {
        self.slave_state.set(None);
        self.stop_seen.set(false);
        self.regs.set_bits(SR1, 1 << 4);
        self.regs.clear_bits(SR2, 6);
        self.update();
    }

    // ------------------------------------------------------------ irq / dma
    fn update(&self) {
        let (sr1, cr2) = (self.get(SR1), self.get(CR2));
        let evt = bit(cr2, 9) != 0 && (sr1 & 0x1f != 0 || (bit(cr2, 10) != 0 && sr1 & 0xc0 != 0));
        let err = bit(cr2, 8) != 0 && sr1 & 0xdf00 != 0;
        soc::face(FACE_IRQ, 0.0, f64::from(u8::from(evt)));
        soc::face(FACE_IRQ, 1.0, f64::from(u8::from(err)));
        let dma = bit(cr2, 11) != 0;
        soc::dma_line_of(
            soc::SUFFIX_TX,
            dma && self.state.get() == State::Tx
                && bit(sr1, 7) != 0
                && bit(sr1, 2) == 0
                && self.tx_hold.get().is_none(),
        );
        soc::dma_line_of(soc::SUFFIX_RX, dma && bit(sr1, 6) != 0);
    }
}

const M_SCL_HZ: u32 = 0;
const M_ENABLED: u32 = 1;
const M_STATE: u32 = 2;
const M_SLAVE_STATE: u32 = 3;
const M_BUSY: u32 = 4;
const M_SLAVE_LISTENS: u32 = 5;
const M_SLAVE_ADDRESS: u32 = 6;
const M_SLAVE_WRITE: u32 = 7;
const M_SLAVE_READ: u32 = 8;
const M_SLAVE_NACK: u32 = 9;
const M_SLAVE_STOP: u32 = 10;
const M_UPDATE: u32 = 11;
const M_FLAG: u32 = 12;

impl Model for I2c {
    fn regs(&self) -> &Regs {
        &self.regs
    }
    fn reset(&self) {
        self.regs.clear();
        self.regs.set(TRISE, 0x0002);
        soc::cancel(self.event.take());
        self.reset_state();
        soc::face(FACE_RESET, 0.0, 0.0);
    }
    fn read_reg(&self, off: u32, _size: u32, _shift: u32) -> u32 {
        let r = &self.regs;
        match off {
            SR1 => {
                self.sr1_read.set(true);
                r.get(SR1)
            }
            SR2 => {
                let v = r.get(SR2);
                if self.sr1_read.get() && bit(r.get(SR1), 1) != 0 {
                    r.clear_bits(SR1, 2);
                    if self.slave_state.get().is_some() {
                        self.slave_addr_cleared();
                    } else {
                        self.addr_cleared();
                    }
                }
                self.sr1_read.set(false);
                v
            }
            DR => {
                let v = r.get(DR);
                r.clear_bits(SR1, 1 << 6);
                if self.sr1_read.get() && bit(r.get(SR1), 2) != 0 {
                    r.clear_bits(SR1, 4);
                }
                self.sr1_read.set(false);
                self.after_dr_read();
                self.update();
                v
            }
            _ => r.get(off),
        }
    }
    fn write_reg(&self, off: u32, value: u32, mask: u32, _size: u32) {
        let r = &self.regs;
        let old = r.get(off);
        let v = r.merge(off, value, mask);
        match off {
            CR1 => {
                if bit(v, 15) != 0 {
                    self.reset();
                    r.set(CR1, 0x8000);
                    return;
                }
                r.set(CR1, v);
                // STOPF: SR1 read, then CR1 write
                if self.sr1_read.get() && bit(r.get(SR1), 4) != 0 {
                    r.clear_bits(SR1, 1 << 4);
                    self.sr1_read.set(false);
                }
                if bit(v, 0) == 0 {
                    self.abort_all();
                    r.set(SR1, 0);
                    r.set(SR2, 0);
                    r.set(CR1, v & !0x300);
                } else {
                    if bit(v, 8) != 0 && bit(old, 8) == 0 {
                        self.request_start();
                    }
                    if bit(v, 9) != 0 && bit(old, 9) == 0 {
                        self.request_stop();
                    }
                }
            }
            // error flags rc_w0
            SR1 => r.set(SR1, old & (v | !0xdf00)),
            DR => self.write_dr(v & 0xff),
            _ => r.set(off, v),
        }
        self.update();
    }
    fn event(&self, n: u32) {
        let r = &self.regs;
        self.event.set(0.0);
        match n & 0xff {
            EV_START => {
                r.clear_bits(CR1, 1 << 8);
                r.set_bits(SR1, 1); // SB
                r.set_bits(SR2, 3); // MSL, BUSY
                self.state.set(State::Address);
                self.transmitter.set(false);
            }
            EV_STOP => {
                r.clear_bits(CR1, 1 << 9);
                r.clear_bits(SR2, 0x07);
                r.clear_bits(SR1, 0x84);
                self.state.set(State::Idle);
                self.tx_hold.set(None);
                self.rx_shift.set(None);
            }
            EV_ADDRESS => {
                let (ack, read) = (bit(n, 8) != 0, bit(n, 9) != 0);
                self.shifting.set(false);
                if !ack {
                    r.set_bits(SR1, 1 << 10);
                    self.state.set(State::Nack);
                    self.after_byte();
                } else {
                    self.transmitter.set(!read);
                    if read {
                        r.clear_bits(SR2, 4);
                    } else {
                        r.set_bits(SR2, 4);
                    }
                    r.set_bits(SR1, if read { 2 } else { 2 | 0x80 });
                    self.state
                        .set(if read { State::RxAddr } else { State::TxAddr });
                    self.prev_ack.set(bit(r.get(CR1), 10));
                    self.after_byte();
                }
            }
            EV_SHIFT => {
                let ack = bit(n, 8) != 0;
                self.shifting.set(false);
                if !ack {
                    r.set_bits(SR1, 1 << 10);
                    self.after_byte();
                } else {
                    if self.tx_hold.get().is_some()
                        && !self.pending_stop.get()
                        && !self.pending_start.get()
                    {
                        if let Some(b) = self.tx_hold.take() {
                            self.shift_out(b);
                        }
                    } else if self.tx_hold.get().is_none() {
                        r.set_bits(SR1, 0x84); // TxE + BTF
                    }
                    self.after_byte();
                }
            }
            EV_READ_RETRY => self.read_byte(),
            EV_READ => {
                let byte = (n >> 8) & 0xffff;
                self.shifting.set(false);
                let cr1 = r.get(CR1);
                let pos = bit(cr1, 11) != 0;
                let mut ack = if pos {
                    self.prev_ack.get()
                } else {
                    bit(cr1, 10)
                };
                // LAST
                if bit(r.get(CR2), 12) != 0
                    && bit(r.get(CR2), 11) != 0
                    && soc::dma_remaining_of(soc::SUFFIX_RX) <= 1.0
                {
                    ack = 0;
                }
                self.prev_ack.set(bit(cr1, 10));
                self.last_ack.set(ack);
                soc::face(FACE_READ_DONE, f64::from(byte), f64::from(ack));
                if bit(r.get(SR1), 6) == 0 {
                    r.set(DR, byte);
                    r.set_bits(SR1, 1 << 6);
                } else {
                    self.rx_shift.set(Some(byte));
                    r.set_bits(SR1, 1 << 2);
                }
                self.after_byte();
                if ack != 0 && self.rx_shift.get().is_none() {
                    self.receive_next();
                }
            }
            _ => {}
        }
        self.update();
    }
    fn call(&self, method: u32, a: f64, _b: f64, _c: f64) -> f64 {
        let flag = |on: bool| f64::from(u8::from(on));
        match method {
            M_SCL_HZ => self.scl_hz(),
            M_ENABLED => flag(self.enabled()),
            // 0 idle, 1 address, 2 nack, 3 tx-addr, 4 rx-addr, 5 tx, 6 rx
            M_STATE => f64::from(self.state.get() as u8),
            // 0 none, 1 tx-addr, 2 rx-addr, 3 tx, 4 rx
            M_SLAVE_STATE => self
                .slave_state
                .get()
                .map_or(0.0, |s| f64::from(s as u8) + 1.0),
            M_BUSY => flag(self.shifting.get() || self.event.get() != 0.0),
            M_SLAVE_LISTENS => flag(self.slave_listens(a)),
            M_SLAVE_ADDRESS => {
                self.slave_address(a != 0.0);
                1.0
            }
            M_SLAVE_WRITE => flag(self.slave_write(a as i64 as u32)),
            M_SLAVE_READ => self.slave_read().map_or(-1.0, f64::from),
            M_SLAVE_NACK => {
                self.slave_nack();
                0.0
            }
            M_SLAVE_STOP => {
                self.slave_stop();
                0.0
            }
            M_UPDATE => {
                self.update();
                0.0
            }
            // The flags of the sequencing by number, for the JavaScript fields of the same names.
            M_FLAG => match a as u32 {
                0 => flag(self.shifting.get()),
                1 => self.tx_hold.get().map_or(-1.0, f64::from),
                2 => self.rx_shift.get().map_or(-1.0, f64::from),
                3 => flag(self.sr1_read.get()),
                4 => flag(self.pending_start.get()),
                5 => flag(self.pending_stop.get()),
                6 => flag(self.transmitter.get()),
                7 => f64::from(self.prev_ack.get()),
                8 => f64::from(self.last_ack.get()),
                9 => self.held.borrow().len() as f64,
                _ => flag(self.stop_seen.get()),
            },
            _ => 0.0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_slave_takes_its_address_and_the_bytes_the_master_writes() {
        let i = I2c::new();
        i.reset();
        i.write_reg(OAR1, 0x50 << 1, u32::MAX, 4);
        i.write_reg(CR1, 1 | (1 << 10), u32::MAX, 4); // PE, ACK
        assert!(i.slave_listens(80.0) && !i.slave_listens(81.0));
        i.slave_address(false);
        assert_eq!(i.get(SR1) & 2, 2, "ADDR");
        assert!(i.slave_write(0x11), "held until ADDR is cleared");
        i.read_reg(SR1, 4, 0);
        i.read_reg(SR2, 4, 0);
        assert_eq!(i.get(SR1) & 0x42, 0x40, "ADDR cleared, RxNE");
        assert!(i.slave_write(0x22));
        i.slave_stop();
        assert_eq!(i.read_reg(DR, 4, 0), 0x11);
        assert_eq!(i.read_reg(DR, 4, 0), 0x22);
        assert_eq!(i.get(SR1) & 0x10, 0x10, "STOPF once everything was read");
    }
    #[test]
    fn the_clock_follows_ccr() {
        let i = I2c::new();
        i.reset();
        i.write_reg(CCR, 80, u32::MAX, 4);
        assert_eq!(i.scl_hz(), 16e6 / 160.0);
        i.write_reg(CCR, 0x8000 | 13, u32::MAX, 4);
        assert_eq!(i.scl_hz(), 16e6 / 39.0);
    }
}
