//! bxCAN1/2 (RM0390 section 30): `src/emu/stm32f446/can.js` before the move. Init/normal/sleep handshake, 3 TX
//! mailboxes, 2 RX FIFOs, identifier filters (32/16-bit, mask/list), loopback and silent test modes. In normal
//! mode a frame is acknowledged only by another active CAN controller on the same bus (CAN1⇄CAN2 through the chip's
//! hook); otherwise an ACK error is reported.
//!
//! A frame crosses to the JavaScript side as eight numbers (TIR, IDE, RTR, STID, EXID, DLC, TDLR, TDHR): the bus
//! and the other controller hold frames as objects there.

use crate::emu::periph::{bit, field, soc, Model, Regs};
use std::cell::{Cell, RefCell};

const MCR: u32 = 0x00;
const MSR: u32 = 0x04;
const TSR: u32 = 0x08;
const RF0R: u32 = 0x0c;
const RF1R: u32 = 0x10;
const IER: u32 = 0x14;
const ESR: u32 = 0x18;
const BTR: u32 = 0x1c;

/// What the JavaScript class does for the model (`_face`).
/// A register of the filter banks (they live in CAN1).
const FACE_FILTER: u32 = 0;
/// The frame in flight goes on the bus: whether another controller acknowledged it.
const FACE_BUS: u32 = 1;
/// The frame in flight was sent: the JavaScript side keeps it in `sent`.
const FACE_SENT: u32 = 2;
const FACE_IRQ: u32 = 3;
const FACE_RESET: u32 = 4;
/// The events: MSR follows MCR; the others are the numbers of frames in flight.
const EV_MCR: u32 = 0;

#[derive(Clone, Copy, Default)]
struct Frame {
    tir: u32,
    ide: u32,
    rtr: u32,
    stid: u32,
    exid: u32,
    dlc: u32,
    tdlr: u32,
    tdhr: u32,
}
impl Frame {
    fn numbers(&self) -> [f64; 8] {
        [
            self.tir, self.ide, self.rtr, self.stid, self.exid, self.dlc, self.tdlr, self.tdhr,
        ]
        .map(f64::from)
    }
    fn of(n: &[f64]) -> Frame {
        let at = |i: usize| n.get(i).map_or(0, |v| *v as i64 as u32);
        Frame {
            tir: at(0),
            ide: at(1),
            rtr: at(2),
            stid: at(3),
            exid: at(4),
            dlc: at(5),
            tdlr: at(6),
            tdhr: at(7),
        }
    }
}
/// A received frame as the FIFO registers show it.
#[derive(Clone, Copy)]
struct Received {
    rir: u32,
    rdtr: u32,
    rdlr: u32,
    rdhr: u32,
}

pub struct Can {
    regs: Regs,
    /// CAN1 has the filter banks; CAN2 asks for them.
    first: Cell<bool>,
    fifos: [RefCell<Vec<Received>>; 2],
    events: RefCell<Vec<f64>>,
    /// The frames in flight: the event's number, the mailbox and the frame.
    flights: RefCell<Vec<(u32, u32, Frame)>>,
    next_flight: Cell<u32>,
    /// The mailboxes with a frame to send: the mailbox, the number of its request and the frame.
    waiting: RefCell<Vec<(u32, u32, Frame)>>,
    requests: Cell<u32>,
    /// The mailbox whose frame is on the bus now, and the mailboxes asked to give up (ABRQ) while theirs is.
    sending: Cell<Option<u32>>,
    aborting: [Cell<bool>; 3],
    /// The frame the JavaScript side is being told of.
    current: Cell<Frame>,
    stats: [Cell<f64>; 3],
}
impl Default for Can {
    fn default() -> Self {
        Self::new()
    }
}
impl Can {
    pub fn new() -> Can {
        Can {
            regs: Regs::new(0x400),
            first: Cell::new(true),
            fifos: [RefCell::new(Vec::new()), RefCell::new(Vec::new())],
            events: RefCell::new(Vec::new()),
            flights: RefCell::new(Vec::new()),
            next_flight: Cell::new(1),
            waiting: RefCell::new(Vec::new()),
            requests: Cell::new(0),
            sending: Cell::new(None),
            aborting: [Cell::new(false), Cell::new(false), Cell::new(false)],
            current: Cell::new(Frame::default()),
            stats: [Cell::new(0.0), Cell::new(0.0), Cell::new(0.0)],
        }
    }
    fn get(&self, off: u32) -> u32 {
        self.regs.get(off)
    }
    fn count(&self, which: usize) {
        self.stats[which].set(self.stats[which].get() + 1.0);
    }
    fn fifo_len(&self, n: usize) -> usize {
        self.fifos[n].borrow().len()
    }
    /// A register of the filter banks.
    fn filter(&self, off: u32) -> u32 {
        if self.first.get() {
            self.get(off)
        } else {
            soc::face(FACE_FILTER, f64::from(off), 0.0) as i64 as u32
        }
    }
    fn bitrate(&self) -> f64 {
        let btr = self.get(BTR);
        let (brp, ts1, ts2) = (
            field(btr, 0, 10) + 1,
            field(btr, 16, 4) + 1,
            field(btr, 20, 3) + 1,
        );
        soc::clock(2) / f64::from(brp * (1 + ts1 + ts2))
    }
    fn init_mode(&self) -> bool {
        bit(self.get(MSR), 0) != 0
    }
    fn later(&self, us: f64, n: u32) {
        let handle = soc::after(us, n, true);
        self.events.borrow_mut().push(handle);
    }
    fn fly(&self, us: f64, mb: u32, frame: Frame) {
        let n = self.next_flight.get();
        self.next_flight
            .set(if n >= 0x7fff_ffff { 1 } else { n + 1 });
        self.flights.borrow_mut().push((n, mb, frame));
        self.later(us, n);
    }
    /// ABRQ: a mailbox that waits is emptied at once; the frame on the bus is finished and not sent again; an empty
    /// mailbox has nothing to abort. Answers TSR after it.
    fn abort(&self, mb: u32, tsr: u32) -> u32 {
        if bit(tsr, 26 + mb) != 0 {
            return tsr;
        }
        if self.sending.get() == Some(mb) {
            self.aborting[mb as usize].set(true);
            return tsr;
        }
        self.waiting.borrow_mut().retain(|w| w.0 != mb);
        self.regs.clear_bits(0x180 + mb * 0x10, 1);
        (tsr & !(0xf << (mb * 8))) | (1 << (26 + mb)) | (1 << (mb * 8))
    }
    /// TXRQ: the mailbox is filled, and its frame goes when the bus is free.
    fn request(&self, mb: u32) {
        self.regs
            .clear_bits(TSR, (1 << (26 + mb)) | (0xf << (mb * 8)));
        let base = 0x180 + mb * 0x10;
        let (tir, tdtr) = (self.get(base), self.get(base + 4));
        let frame = Frame {
            tir,
            ide: bit(tir, 2),
            rtr: bit(tir, 1),
            stid: tir >> 21,
            exid: (tir >> 3) & 0x3ffff,
            dlc: (tdtr & 0xf).min(8),
            tdlr: self.get(base + 8),
            tdhr: self.get(base + 12),
        };
        self.requests.set(self.requests.get().wrapping_add(1));
        self.waiting
            .borrow_mut()
            .push((mb, self.requests.get(), frame));
        self.kick();
    }
    /// The waiting mailboxes, the next to send first: in the order of the requests (TXFP), else by the identifier as the
    /// bus arbitrates it, the lower mailbox first among equals.
    fn order(&self) -> Vec<u32> {
        let by_request = bit(self.get(MCR), 2) != 0;
        let key = |(mb, request, f): &(u32, u32, Frame)| {
            if by_request {
                return (*request, 0);
            }
            let id = if f.ide != 0 {
                (f.stid << 20) | (3 << 18) | f.exid
            } else {
                (f.stid << 20) | (f.rtr << 19)
            };
            (id, *mb)
        };
        let mut list: Vec<_> = self
            .waiting
            .borrow()
            .iter()
            .map(|w| (key(w), w.0))
            .collect();
        list.sort_unstable();
        list.into_iter().map(|w| w.1).collect()
    }
    /// TSR with what the hardware works out: the next free mailbox, or the one of the lowest priority when all are
    /// filled (CODE), and the one of the lowest priority among several (LOW).
    fn mailboxes(&self) -> u32 {
        let tsr = self.get(TSR) & 0x1cff_ffff;
        let free = (tsr >> 26) & 7;
        let order = self.order();
        let last = order.last().copied().unwrap_or(0);
        let code = if free != 0 {
            free.trailing_zeros()
        } else {
            last
        };
        tsr | (code << 24) | if order.len() > 1 { 1 << (29 + last) } else { 0 }
    }
    /// Puts the next frame on the bus when none is there and the controller is in normal mode.
    fn kick(&self) {
        if self.sending.get().is_some() || self.get(MSR) & 3 != 0 {
            return;
        }
        let Some(mb) = self.order().first().copied() else {
            return;
        };
        let frame = self
            .waiting
            .borrow()
            .iter()
            .find(|w| w.0 == mb)
            .map(|w| w.2);
        let Some(frame) = frame else { return };
        self.sending.set(Some(mb));
        let bits = 47 + 8 * frame.dlc + if frame.ide != 0 { 20 } else { 0 };
        self.fly(f64::from(bits) * 1e6 / self.bitrate(), mb, frame);
    }
    fn complete(&self, mb: u32, frame: Frame) {
        let r = &self.regs;
        let base = 0x180 + mb * 0x10;
        self.sending.set(None);
        let given_up = self.aborting[mb as usize].replace(false);
        let btr = r.get(BTR);
        let (looped, silent) = (bit(btr, 30) != 0, bit(btr, 31) != 0);
        let mut acked = looped;
        if !looped && !silent {
            self.current.set(frame);
            acked = soc::face(FACE_BUS, 0.0, 0.0) != 0.0;
        }
        if looped {
            self.receive(frame);
        }
        let done = |bits: u32| {
            self.waiting.borrow_mut().retain(|w| w.0 != mb);
            r.clear_bits(base, 1);
            r.set_bits(TSR, (bits << (mb * 8)) | (1 << (26 + mb)));
        };
        if acked {
            done(3);
            self.count(0);
            self.current.set(frame);
            soc::face(FACE_SENT, 0.0, 0.0);
            r.set(ESR, r.get(ESR) & !0x70);
        } else {
            self.count(2);
            let tec = (field(r.get(ESR), 16, 8) + 8).min(255);
            r.set(
                ESR,
                (r.get(ESR) & 0xff00_ff8f)
                    | (3 << 4)
                    | (tec << 16)
                    | u32::from(tec > 95)
                    | if tec > 127 { 2 } else { 0 },
            );
            r.set_bits(MSR, 4);
            // Without the automatic retransmission, or given up: the mailbox is empty. Else it waits its turn again.
            if bit(r.get(MCR), 4) != 0 || given_up {
                done(9);
            }
        }
        self.kick();
        self.update();
    }
    /// Acceptance filtering (filter banks live in CAN1; CAN2 starts at CAN2SB): the FIFO and the filter match index.
    fn matched(&self, frame: &Frame) -> Option<(usize, u32)> {
        let fmr = self.filter(0x200);
        let start = field(fmr, 8, 6);
        let banks = if self.first.get() {
            0..start
        } else {
            start..28
        };
        let id32 = (frame.stid << 21) | (frame.exid << 3) | (frame.ide << 2) | (frame.rtr << 1);
        let id16 =
            ((frame.stid << 5) | (frame.rtr << 4) | (frame.ide << 3) | ((frame.exid >> 15) & 7))
                & 0xffff;
        let mut fmi = 0;
        for b in banks {
            // A bank past the registers reads as nothing (the shift is JavaScript's, modulo 32).
            let flag = |off: u32| bit(self.filter(off), b & 31) != 0;
            let (active, list, scale32) = (flag(0x21c), flag(0x204), flag(0x20c));
            let fifo = usize::from(flag(0x214));
            let (r1, r2) = (self.filter(0x240 + b * 8), self.filter(0x244 + b * 8));
            if scale32 {
                if active {
                    let hit = if list {
                        id32 == r1 || id32 == r2
                    } else {
                        (id32 & r2) == (r1 & r2)
                    };
                    if hit {
                        return Some((fifo, if list && id32 == r2 { fmi + 1 } else { fmi }));
                    }
                }
                fmi += if list { 2 } else { 1 };
            } else {
                if active {
                    let a = [r1 & 0xffff, r1 >> 16, r2 & 0xffff, r2 >> 16];
                    if list {
                        if let Some(i) = a.iter().position(|x| *x == id16) {
                            return Some((fifo, fmi + i as u32));
                        }
                    } else {
                        if (id16 & a[1]) == (a[0] & a[1]) {
                            return Some((fifo, fmi));
                        }
                        if (id16 & a[3]) == (a[2] & a[3]) {
                            return Some((fifo, fmi + 1));
                        }
                    }
                }
                fmi += if list { 4 } else { 2 };
            }
        }
        None
    }
    fn receive(&self, frame: Frame) -> bool {
        if self.init_mode() {
            return false;
        }
        // Asleep the controller does not take the frame: it tells of the activity on the bus (WKUI) and, with the
        // automatic wake up (AWUM), leaves the sleep mode.
        if bit(self.get(MSR), 1) != 0 {
            self.regs.set_bits(MSR, 8);
            if bit(self.get(MCR), 5) != 0 {
                self.regs.clear_bits(MCR, 2);
                self.regs.clear_bits(MSR, 0x12);
                self.kick();
            }
            self.update();
            return false;
        }
        let Some((fifo, fmi)) = self.matched(&frame) else {
            return false;
        };
        let reg = if fifo != 0 { RF1R } else { RF0R };
        if self.fifo_len(fifo) >= 3 {
            if bit(self.get(MCR), 3) != 0 {
                self.regs.set_bits(reg, 0x10);
                self.update();
                return true;
            }
            self.fifos[fifo].borrow_mut().pop();
            self.regs.set_bits(reg, 0x10);
        }
        self.fifos[fifo].borrow_mut().push(Received {
            rir: frame.tir & !1,
            rdtr: frame.dlc | (fmi << 8),
            rdlr: frame.tdlr,
            rdhr: frame.tdhr,
        });
        if self.fifo_len(fifo) == 3 {
            self.regs.set_bits(reg, 8);
        }
        self.count(1);
        self.update();
        true
    }
    fn update(&self) {
        let (ier, tsr, msr) = (self.get(IER), self.get(TSR), self.get(MSR));
        let tx = bit(ier, 0) != 0 && tsr & 0x10101 != 0;
        let rx = |n: usize, reg: u32, shift: u32| {
            (bit(ier, shift) != 0 && self.fifo_len(n) != 0)
                || (bit(ier, shift + 1) != 0 && bit(self.get(reg), 3) != 0)
                || (bit(ier, shift + 2) != 0 && bit(self.get(reg), 4) != 0)
        };
        let sce = (bit(ier, 15) != 0 && bit(msr, 2) != 0)
            || (bit(ier, 16) != 0 && bit(msr, 3) != 0)
            || (bit(ier, 17) != 0 && bit(msr, 4) != 0);
        for (i, on) in [tx, rx(0, RF0R, 1), rx(1, RF1R, 4), sce]
            .into_iter()
            .enumerate()
        {
            soc::face(FACE_IRQ, i as f64, f64::from(u8::from(on)));
        }
    }
}

const M_CONFIGURE: u32 = 0;
const M_BITRATE: u32 = 1;
const M_INIT_MODE: u32 = 2;
const M_RECEIVE: u32 = 3;
const M_CURRENT: u32 = 4;
const M_STAT: u32 = 5;
const M_FIFO: u32 = 6;
const M_UPDATE: u32 = 7;

impl Model for Can {
    fn regs(&self) -> &Regs {
        &self.regs
    }
    fn reset(&self) {
        let r = &self.regs;
        r.clear();
        r.set(MCR, 0x0001_0002);
        r.set(MSR, 0x0000_0c02);
        r.set(TSR, 0x1c00_0000);
        r.set(BTR, 0x0123_0000);
        if self.first.get() {
            r.set(0x200, 0x2a1c_0e01);
        }
        self.fifos[0].borrow_mut().clear();
        self.fifos[1].borrow_mut().clear();
        let events = std::mem::take(&mut *self.events.borrow_mut());
        for handle in events {
            soc::cancel(handle);
        }
        self.flights.borrow_mut().clear();
        self.waiting.borrow_mut().clear();
        self.sending.set(None);
        self.aborting.iter().for_each(|a| a.set(false));
        for s in &self.stats {
            s.set(0.0);
        }
        soc::face(FACE_RESET, 0.0, 0.0);
    }
    fn read_reg(&self, off: u32, _size: u32, _shift: u32) -> u32 {
        if off == RF0R || off == RF1R {
            let n = usize::from(off == RF1R);
            return (self.get(off) & 0x18) | (self.fifo_len(n) as u32).min(3);
        }
        if off == TSR {
            return self.mailboxes();
        }
        if (0x1b0..0x1d0).contains(&off) {
            let fifo = self.fifos[usize::from(off >= 0x1c0)].borrow();
            let Some(f) = fifo.first() else { return 0 };
            return [f.rir, f.rdtr, f.rdlr, f.rdhr][((off & 0xf) >> 2) as usize];
        }
        self.get(off)
    }
    fn write_reg(&self, off: u32, value: u32, mask: u32, _size: u32) {
        let r = &self.regs;
        let old = r.get(off);
        let v = r.merge(off, value, mask);
        match off {
            MCR => {
                if bit(v, 15) != 0 {
                    self.reset();
                    return;
                }
                r.set(MCR, v);
                // leaving init needs 11 recessive bits
                let delay = if bit(v, 0) != 0 {
                    1.0
                } else {
                    let rate = self.bitrate();
                    // Math.max(1000, rate)
                    11.0 * 1e6
                        / if rate.is_nan() {
                            f64::NAN
                        } else {
                            rate.max(1000.0)
                        }
                };
                self.later(delay, EV_MCR);
            }
            MSR => {
                r.set(MSR, old & !(v & 0x1c));
                self.update();
            }
            TSR => {
                let mut t = old;
                for mb in 0..3 {
                    if bit(v, mb * 8) != 0 {
                        t &= !(0xf << (mb * 8)); // RQCP clears TXOK/ALST/TERR
                    }
                    if bit(v, mb * 8 + 7) != 0 {
                        t = self.abort(mb, t);
                    }
                }
                r.set(TSR, t);
                self.update();
            }
            RF0R | RF1R => {
                let n = usize::from(off == RF1R);
                let mut reg = r.get(off) & !(v & 0x18);
                if bit(v, 5) != 0 && self.fifo_len(n) != 0 {
                    self.fifos[n].borrow_mut().remove(0);
                    reg &= !8;
                }
                r.set(off, reg);
                self.update();
            }
            ESR => r.set(ESR, (old & !0x70) | (v & 0x70)),
            BTR => {
                if self.init_mode() {
                    r.set(BTR, v);
                }
            }
            _ => {
                // The registers of a mailbox with a frame to send are write protected.
                if (0x180..0x1b0).contains(&off) && bit(r.get(TSR), 26 + ((off - 0x180) >> 4)) == 0
                {
                    return;
                }
                r.set(off, v);
                if (0x180..0x1b0).contains(&off) && off & 0xf == 0 && bit(v, 0) != 0 {
                    self.request((off - 0x180) >> 4);
                }
                if off == IER {
                    self.update();
                }
            }
        }
    }
    fn event(&self, n: u32) {
        if n == EV_MCR {
            let r = &self.regs;
            let mut m = r.get(MSR);
            let mcr = r.get(MCR);
            m = if bit(mcr, 0) != 0 { m | 1 } else { m & !1 };
            // Entering the sleep mode is told of (SLAKI) when its interrupt is on; leaving it clears that.
            let slept = bit(mcr, 1) != 0 && bit(m, 1) == 0 && bit(r.get(IER), 17) != 0;
            m = if bit(mcr, 1) != 0 { m | 2 } else { m & !0x12 };
            if slept {
                m |= 0x10;
            }
            r.set(MSR, m);
            self.kick();
            self.update();
            return;
        }
        let flight = {
            let mut flights = self.flights.borrow_mut();
            flights
                .iter()
                .position(|f| f.0 == n)
                .map(|at| flights.remove(at))
        };
        if let Some((_, mb, frame)) = flight {
            self.complete(mb, frame);
        }
    }
    fn call(&self, method: u32, a: f64, b: f64, _c: f64) -> f64 {
        match method {
            // Whether this is CAN1 (it has the filter banks).
            M_CONFIGURE => {
                self.first.set(a != 0.0);
                0.0
            }
            M_BITRATE => self.bitrate(),
            M_INIT_MODE => f64::from(u8::from(self.init_mode())),
            // `receive(frame)`: the frame's eight numbers are the input.
            M_RECEIVE => {
                let frame = crate::emu::stm32::signals::input(8, Frame::of);
                f64::from(u8::from(self.receive(frame)))
            }
            // A number of the frame the JavaScript side is being told of.
            M_CURRENT => self
                .current
                .get()
                .numbers()
                .get(a as usize)
                .copied()
                .unwrap_or(0.0),
            M_STAT => self.stats.get(a as usize).map_or(0.0, Cell::get),
            // A FIFO's length (b < 0), or a word (rir, rdtr, rdlr, rdhr) of its entry b / 4.
            M_FIFO => {
                let fifo = self.fifos[usize::from(a != 0.0)].borrow();
                if b < 0.0 {
                    return fifo.len() as f64;
                }
                let (entry, word) = ((b as usize) / 4, (b as usize) % 4);
                fifo.get(entry)
                    .map_or(0.0, |f| f64::from([f.rir, f.rdtr, f.rdlr, f.rdhr][word]))
            }
            M_UPDATE => {
                self.update();
                0.0
            }
            _ => 0.0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn can() -> Can {
        let c = Can::new();
        c.reset();
        c.write_reg(MCR, 0, u32::MAX, 4);
        c.event(EV_MCR); // normal mode
        c
    }
    fn standard(id: u32) -> Frame {
        Frame {
            tir: id << 21,
            stid: id,
            dlc: 2,
            tdlr: 0x1234,
            ..Frame::default()
        }
    }
    #[test]
    fn a_mask_filter_accepts_the_identifiers_it_covers() {
        let c = can();
        // Bank 0: 32-bit mask, identifier 0x123 with every identifier bit compared, FIFO 1.
        c.write_reg(0x20c, 1, u32::MAX, 4);
        c.write_reg(0x214, 1, u32::MAX, 4);
        c.write_reg(0x240, 0x123 << 21, u32::MAX, 4);
        c.write_reg(0x244, 0x7ff << 21, u32::MAX, 4);
        c.write_reg(0x21c, 1, u32::MAX, 4);
        assert_eq!(c.matched(&standard(0x123)), Some((1, 0)));
        assert_eq!(c.matched(&standard(0x124)), None);
        assert!(c.receive(standard(0x123)));
        assert_eq!(c.read_reg(RF1R, 4, 0) & 3, 1);
        assert_eq!(c.read_reg(0x1c0, 4, 0), 0x123 << 21);
        assert_eq!(c.read_reg(0x1c8, 4, 0), 0x1234);
    }
    #[test]
    fn a_full_fifo_overruns() {
        let c = can();
        c.write_reg(0x20c, 1, u32::MAX, 4);
        c.write_reg(0x21c, 1, u32::MAX, 4); // bank 0 accepts everything (mask 0)
        for _ in 0..4 {
            assert!(c.receive(standard(1)));
        }
        assert_eq!(c.read_reg(RF0R, 4, 0), 0x18 | 3, "full and overrun");
        assert_eq!(c.stats[1].get(), 4.0);
    }
}
