//! RA6E1 CAN module (R_CAN0) in normal mailbox mode with a virtual CAN node on the bus: `src/emu/ra6e1/can.js`
//! before the move, as FSP r_can drives it.
//!
//! Registers: the mailboxes MB0-31 (ID, DL, D0-7, TS), MKR0-7, FIDCR0-1, MKIVLR, MIER, MCTL 0-31 (one byte each),
//! CTLR, STR (read only), BCR, EIER, EIFR, RECR / TECR (0), ECSR, CSSR, MSSR (read only) / MSMR, TSR, TCR; the
//! others are kept as written.
//!   CTLR.CANM / SLPM take effect at once; TSRC reads back 0. Entering CAN reset mode clears every MCTL, EIFR, MSMR,
//!   ECSR's error flags and the time stamp counter.
//!   MCTL: bit 0 (NEWDATA / SENTDATA) and bit 2 (MSGLOST / TRMABT) are cleared by writing 0; SENTDATA is not cleared
//!   by the write that also clears TRMREQ. A mailbox with RECREQ is a receive mailbox.
//!   MSSR: the lowest mailbox found by MSMR's mode; SEST (b7) when none.
//! The bus (one frame at a time; fixed frame lengths without bit stuffing): in CAN operation mode a mailbox with
//! TRMREQ goes out, the lowest ID first (CTLR.TPM: the lowest mailbox first); the virtual node's frames take part
//! in the same arbitration. At the end of the frame: SENTDATA and the transmit interrupt. Reception: the first
//! receive mailbox whose IDE and RTR match and whose ID matches under the mask takes the frame (NEWDATA, the
//! receive interrupt); if NEWDATA was still set, MSGLOST — overwrite (MLM 0) or overrun with EIFR.ORIF (MLM 1).
//! Test modes (TCR): internal loopback, external loopback, listen only. The module does nothing in the module-stop
//! state.
//!
//! What the virtual node shows (the lines for the serial monitor) is the JavaScript class's; the frames it has
//! not sent yet wait here.

use crate::emu::periph::{soc, Model, Regs};
use std::cell::{Cell, RefCell};
use std::collections::VecDeque;

const SIZE: u32 = 0x85c;
const MB: u32 = 0x200;
const MKR: u32 = 0x400;
const MKIVLR: u32 = 0x428;
const MIER: u32 = 0x42c;
const MCTL: u32 = 0x820;
const CTLR: u32 = 0x840;
const STR: u32 = 0x842;
const BCR: u32 = 0x844;
const EIER: u32 = 0x84c;
const EIFR: u32 = 0x84d;
const RECR: u32 = 0x84e;
const TECR: u32 = 0x84f;
const ECSR: u32 = 0x850;
const CSSR: u32 = 0x851;
const MSSR: u32 = 0x852;
const MSMR: u32 = 0x853;
const TSR: u32 = 0x854;
const TCR: u32 = 0x858;
const CTLR_RESET: u32 = 0x0500; // CANM 01b (reset), SLPM 1 (sleep)
/// At most this many frames of the node wait (the oldest goes first).
const QUEUE: usize = 1000;

/// What the JavaScript class does for the model (`_face`).
/// PCLKB of the chip (0 when the chip has none).
const FACE_PCLKB: u32 = 0;
/// The event `a` is raised (`soc.raiseEvent`).
const FACE_RAISE: u32 = 1;
/// Whether the module is in the module-stop state.
const FACE_STOPPED: u32 = 2;
/// The node heard a frame of the board (the frame is read with the call `HEARD`).
const FACE_HEARD: u32 = 3;

const EVENT_ERROR: u32 = 0xa1;
const EVENT_MAILBOX_RX: u32 = 0xa4;
const EVENT_MAILBOX_TX: u32 = 0xa5;

#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Frame {
    id: u32,
    extended: bool,
    remote: bool,
    dlc: u32,
    data: [u8; 8],
}
impl Frame {
    /// The data bytes the frame carries.
    fn len(&self) -> usize {
        if self.remote {
            0
        } else {
            self.dlc.min(8) as usize
        }
    }
    /// Bits a frame takes on the bus, with the interframe space and without stuff bits.
    fn bits(&self) -> f64 {
        (if self.extended { 67.0 } else { 47.0 }) + 8.0 * self.len() as f64
    }
    /// The arbitration field as a number: the lower wins (base ID, then a standard data frame before a standard
    /// remote frame before an extended frame, then the extended ID, then data before remote).
    fn arbitration(&self) -> f64 {
        let sid = if self.extended {
            (self.id >> 18) & 0x7ff
        } else {
            self.id & 0x7ff
        };
        let kind = if self.extended {
            2
        } else {
            u32::from(self.remote)
        };
        let low = if self.extended { self.id & 0x3ffff } else { 0 };
        (f64::from(sid * 4 + kind) * 262_144.0 + f64::from(low)) * 2.0
            + f64::from(u8::from(self.extended && self.remote))
    }
    /// The flags of a frame in one number: bit 0 extended, bit 1 remote, then the DLC.
    fn flags(&self) -> u32 {
        u32::from(self.extended) | u32::from(self.remote) << 1 | self.dlc << 2
    }
    fn word(&self, high: bool) -> u32 {
        let at = if high { 4 } else { 0 };
        u32::from_le_bytes([
            self.data[at],
            self.data[at + 1],
            self.data[at + 2],
            self.data[at + 3],
        ])
    }
}

#[derive(Clone, Copy, Default)]
struct Mctl {
    flag: u32,
    lost: u32,
    oneshot: u32,
    recreq: u32,
    trmreq: u32,
    active: u32,
}
/// The frame on the bus.
#[derive(Clone, Copy)]
struct Busy {
    /// The mailbox of a frame of the board; none for a frame of the node.
    mailbox: Option<usize>,
    frame: Frame,
    dropped: bool,
    /// The number of the event that ends it.
    event: u32,
}

pub struct Can {
    /// The bytes of the block as they were written.
    regs: Regs,
    ctlr: Cell<u32>,
    eifr: Cell<u32>,
    ecsr: Cell<u32>,
    msmr: Cell<u32>,
    tcr: Cell<u32>,
    ts_base: Cell<f64>,
    mctl: [Cell<Mctl>; 32],
    busy: Cell<Option<Busy>>,
    events: Cell<u32>,
    /// The frames the node has not sent yet.
    queue: RefCell<VecDeque<Frame>>,
    /// The frame the node heard last, and the data of the frame it is about to send.
    heard: Cell<Frame>,
    staged: Cell<[u32; 2]>,
}
impl Default for Can {
    fn default() -> Self {
        Self::new()
    }
}
impl Can {
    pub fn new() -> Can {
        Can {
            regs: Regs::new(0x860),
            ctlr: Cell::new(CTLR_RESET),
            eifr: Cell::new(0),
            ecsr: Cell::new(0),
            msmr: Cell::new(0),
            tcr: Cell::new(0),
            ts_base: Cell::new(0.0),
            mctl: Default::default(),
            busy: Cell::new(None),
            events: Cell::new(0),
            queue: RefCell::new(VecDeque::new()),
            heard: Cell::new(Frame::default()),
            staged: Cell::new([0, 0]),
        }
    }
    fn mem(&self, at: u32) -> u32 {
        if at >= SIZE {
            return 0;
        }
        (self.regs.get(at & !3) >> ((at & 3) * 8)) & 0xff
    }
    fn set_mem(&self, at: u32, v: u32) {
        if at >= SIZE {
            return;
        }
        let (word, sh) = (at & !3, (at & 3) * 8);
        self.regs.set(
            word,
            (self.regs.get(word) & !(0xff << sh)) | ((v & 0xff) << sh),
        );
    }
    fn mem32(&self, at: u32) -> u32 {
        (0..4).fold(0, |v, i| v | self.mem(at + i) << (8 * i))
    }
    fn set_mem16(&self, at: u32, v: u32) {
        self.set_mem(at, v);
        self.set_mem(at + 1, v >> 8);
    }
    fn stopped() -> bool {
        soc::face(FACE_STOPPED, 0.0, 0.0) != 0.0
    }
    // ------------------------------------------------------------ state
    fn canm(&self) -> u32 {
        (self.ctlr.get() >> 8) & 3
    }
    fn sleeping(&self) -> bool {
        self.ctlr.get() & 0x400 != 0 && self.canm() != 0
    }
    /// 0 operation, 1 halt, 2 reset, 3 sleep.
    fn mode(&self) -> u32 {
        if self.sleeping() {
            return 3;
        }
        match self.canm() {
            0 => 0,
            2 => 1,
            _ => 2,
        }
    }
    /// The test mode TCR selects: 0 normal, 1 listen, 2 external loopback, 3 internal loopback.
    fn test(&self) -> u32 {
        if self.tcr.get() & 1 != 0 {
            (self.tcr.get() >> 1) & 3
        } else {
            0
        }
    }
    fn idfm(&self) -> u32 {
        (self.ctlr.get() >> 1) & 3
    }
    /// Whether the board takes the node's frames now.
    fn hears_bus(&self) -> bool {
        !Self::stopped() && self.mode() == 0 && self.test() != 3
    }
    fn str(&self) -> u32 {
        let mut v = 0;
        for m in self.mctl.iter().map(Cell::get) {
            if m.flag != 0 {
                v |= if m.recreq != 0 { 0x0001 } else { 0x0002 };
            }
            if m.lost != 0 {
                v |= if m.recreq != 0 { 0x0010 } else { 0x0040 };
            }
        }
        let (mode, under_halt) = (self.mode(), self.canm() == 2);
        if mode == 2 || (mode == 3 && !under_halt) {
            v |= 0x0100;
        }
        if mode == 1 || (mode == 3 && under_halt) {
            v |= 0x0200;
        }
        if mode == 3 {
            v |= 0x0400;
        }
        match self.busy.get() {
            Some(b) if b.mailbox.is_some() => v |= 0x2000,
            Some(_) if self.hears_bus() => v |= 0x4000,
            _ => {}
        }
        v
    }
    fn mctl_byte(&self, j: usize) -> u32 {
        let m = self.mctl[j].get();
        m.flag
            | (if m.recreq != 0 { 0 } else { m.active << 1 })
            | (m.lost << 2)
            | (m.oneshot << 4)
            | (m.recreq << 6)
            | (m.trmreq << 7)
    }
    fn search(&self) -> u32 {
        let mode = self.msmr.get() & 3;
        if mode == 3 {
            let c = self.mem(CSSR);
            return (0..8).find(|i| c & (1 << i) != 0).unwrap_or(0x80);
        }
        (0..32)
            .find(|&j| {
                let m = self.mctl[j].get();
                (mode == 0 && m.recreq != 0 && m.flag != 0)
                    || (mode == 1 && m.recreq == 0 && m.flag != 0)
                    || (mode == 2 && m.recreq != 0 && m.lost != 0)
            })
            .map_or(0x80, |j| j as u32)
    }
    fn bit_us(&self) -> f64 {
        let bcr = self.mem32(BCR);
        // CANMCLK: the board has no main crystal
        let hz = if bcr & 1 != 0 {
            0.0
        } else {
            soc::face(FACE_PCLKB, 0.0, 0.0)
        };
        if hz == 0.0 || hz.is_nan() {
            return 0.0;
        }
        let brp = ((bcr >> 16) & 0x3ff) + 1;
        let tq = 1 + ((bcr >> 28) & 0xf) + 1 + ((bcr >> 8) & 7) + 1;
        f64::from(brp * tq) * 1e6 / hz
    }
    fn tsr(&self) -> u32 {
        let bit = self.bit_us();
        if bit == 0.0 {
            return 0;
        }
        let div = f64::from(1u32 << ((self.ctlr.get() >> 6) & 3));
        // `Math.floor(x) & 0xffff`
        let ticks = ((soc::now_us() - self.ts_base.get()) / bit / div).floor();
        if ticks.is_finite() {
            (ticks.rem_euclid(4_294_967_296.0) as u32) & 0xffff
        } else {
            0
        }
    }
    // ------------------------------------------------------------ registers
    fn byte(&self, a: u32) -> u32 {
        if (MCTL..MCTL + 32).contains(&a) {
            return self.mctl_byte((a - MCTL) as usize);
        }
        match a {
            CTLR => self.ctlr.get() & 0xff,
            0x841 => self.ctlr.get() >> 8,
            STR => self.str() & 0xff,
            0x843 => self.str() >> 8,
            EIFR => self.eifr.get(),
            RECR | TECR => 0,
            ECSR => self.ecsr.get(),
            MSSR => self.search(),
            MSMR => self.msmr.get(),
            TSR => self.tsr() & 0xff,
            0x855 => self.tsr() >> 8,
            TCR => self.tcr.get(),
            _ => self.mem(a),
        }
    }
    fn peek(&self, off: u32, size: u32) -> u32 {
        if Self::stopped() || off + size > SIZE {
            return 0;
        }
        (0..size).fold(0, |v, i| v | self.byte(off + i) << (8 * i))
    }
    fn write_byte(&self, a: u32, b: u32) {
        if (MCTL..MCTL + 32).contains(&a) {
            self.mctl_write((a - MCTL) as usize, b);
            return;
        }
        match a {
            CTLR => self.ctlr.set((self.ctlr.get() & 0xff00) | b),
            0x841 => self.ctlr.set((self.ctlr.get() & 0x00ff) | (b << 8)),
            STR | 0x843 | RECR | TECR | MSSR | TSR | 0x855 => {} // read only
            EIFR => self.eifr.set(self.eifr.get() & b),          // a 0 clears a flag, a 1 leaves it
            // error flags: 0 clears; EDPM as written
            ECSR => self.ecsr.set((self.ecsr.get() & b & 0x7f) | (b & 0x80)),
            MSMR => self.msmr.set(b & 3),
            TCR => self.tcr.set(b & 7),
            _ => self.set_mem(a, b),
        }
    }
    fn ctlr_written(&self, before: u32) {
        if self.ctlr.get() & 0x20 != 0 {
            // TSRC: the counter restarts, the bit reads 0
            self.ctlr.set(self.ctlr.get() & !0x20);
            self.ts_base.set(soc::now_us());
        }
        if self.ctlr.get() & 0x400 != 0 && self.canm() == 0 {
            self.ctlr.set(self.ctlr.get() & !0x400); // SLPM in CAN operation mode: ignored
        }
        if self.canm() & 1 != 0 && (before >> 8) & 1 == 0 {
            self.enter_reset();
        }
    }
    fn enter_reset(&self) {
        for m in &self.mctl {
            m.set(Mctl::default());
        }
        if let Some(mut b) = self.busy.get().filter(|b| b.mailbox.is_some()) {
            b.dropped = true;
            self.busy.set(Some(b));
        }
        self.eifr.set(0);
        self.msmr.set(0);
        self.ecsr.set(self.ecsr.get() & 0x80);
        self.ts_base.set(soc::now_us());
    }
    fn mctl_write(&self, j: usize, b: u32) {
        let mut m = self.mctl[j].get();
        let had_trm = m.trmreq != 0;
        if b & 1 == 0 && (m.recreq != 0 || !had_trm) {
            m.flag = 0;
        }
        if b & 4 == 0 {
            m.lost = 0;
        }
        m.oneshot = (b >> 4) & 1;
        m.recreq = (b >> 6) & 1;
        m.trmreq = if m.recreq != 0 { 0 } else { (b >> 7) & 1 };
        self.mctl[j].set(m);
    }
    // ------------------------------------------------------------ the bus
    fn frame_of(&self, j: usize) -> Frame {
        let base = MB + 16 * j as u32;
        let (id, idfm) = (self.mem32(base), self.idfm());
        let extended = idfm == 1 || (idfm == 2 && id >> 31 != 0);
        // A remote frame carries no data.
        let (remote, dlc) = (id & 0x4000_0000 != 0, self.mem(base + 4) & 0xf);
        let mut data = [0u8; 8];
        if !remote {
            for (i, d) in data.iter_mut().enumerate().take(dlc.min(8) as usize) {
                *d = self.mem(base + 6 + i as u32) as u8;
            }
        }
        Frame {
            id: if extended {
                id & 0x1fff_ffff
            } else {
                (id >> 18) & 0x7ff
            },
            extended,
            remote,
            dlc,
            data,
        }
    }
    /// The transmit mailbox that wins the bus next.
    fn next_mailbox(&self) -> Option<usize> {
        let (mut best, mut key) = (None, f64::INFINITY);
        for j in 0..32 {
            let m = self.mctl[j].get();
            if m.trmreq == 0 || m.recreq != 0 || m.flag != 0 || m.active != 0 {
                continue;
            }
            let k = if self.ctlr.get() & 0x10 != 0 {
                j as f64
            } else {
                self.frame_of(j).arbitration()
            };
            if k < key {
                key = k;
                best = Some(j);
            }
        }
        best
    }
    /// Starts the next frame when the bus is free: the board's best mailbox or the node's next frame, by
    /// arbitration.
    fn kick(&self) {
        if self.busy.get().is_some() {
            return;
        }
        let bit = self.bit_us();
        if bit == 0.0 {
            return;
        }
        let sends = !Self::stopped() && self.mode() == 0 && self.test() != 1;
        let board = if sends {
            self.next_mailbox().map(|j| (j, self.frame_of(j)))
        } else {
            None
        };
        let node = self.queue.borrow().front().copied();
        let (mailbox, frame) = match (board, node) {
            (Some((j, f)), Some(n)) if f.arbitration() <= n.arbitration() => (Some(j), f),
            (Some((j, f)), None) => (Some(j), f),
            (_, Some(n)) => {
                self.queue.borrow_mut().pop_front();
                (None, n)
            }
            (None, None) => return,
        };
        if let Some(j) = mailbox {
            let mut m = self.mctl[j].get();
            m.active = 1;
            self.mctl[j].set(m);
        }
        let event = self.events.get().wrapping_add(1) & 0x7fff_ffff;
        self.events.set(event);
        self.busy.set(Some(Busy {
            mailbox,
            frame,
            dropped: false,
            event,
        }));
        soc::after(frame.bits() * bit, event, false);
    }
    fn finish(&self, f: Busy) {
        self.busy.set(None);
        match f.mailbox {
            Some(j) => {
                // The mailbox is no longer on the bus, whether or not the module was stopped meanwhile.
                let mut m = self.mctl[j].get();
                m.active = 0;
                self.mctl[j].set(m);
                if !f.dropped && !Self::stopped() {
                    let test = self.test();
                    if test == 3 || test == 2 {
                        self.receive(&f.frame);
                    }
                    if test != 3 {
                        self.heard.set(f.frame);
                        soc::face(FACE_HEARD, 0.0, 0.0);
                    }
                    let mut m = self.mctl[j].get();
                    if m.trmreq != 0 {
                        m.flag = 1;
                        self.mctl[j].set(m);
                        if self.mier(j) {
                            soc::face(FACE_RAISE, f64::from(EVENT_MAILBOX_TX), 0.0);
                        }
                    }
                }
            }
            None => {
                if self.hears_bus() {
                    self.receive(&f.frame);
                }
            }
        }
        self.kick();
    }
    fn mier(&self, j: usize) -> bool {
        self.mem32(MIER) & (1 << j) != 0
    }
    /// A frame on the bus at its end: into the first receive mailbox that accepts it.
    fn receive(&self, f: &Frame) -> f64 {
        let (idfm, mkivlr) = (self.idfm(), self.mem32(MKIVLR));
        for j in 0..32usize {
            let mut m = self.mctl[j].get();
            if m.recreq == 0 {
                continue;
            }
            let reg = self.mem32(MB + 16 * j as u32);
            let ext = idfm == 1 || (idfm == 2 && reg >> 31 != 0);
            if ext != f.extended || (reg & 0x4000_0000 != 0) != f.remote {
                continue;
            }
            let mask = if mkivlr & (1 << j) != 0 {
                0x1fff_ffff
            } else {
                self.mem32(MKR + 4 * (j as u32 >> 2)) & 0x1fff_ffff
            };
            let rx = if f.extended {
                f.id & 0x1fff_ffff
            } else {
                (f.id & 0x7ff) << 18
            };
            let own = if ext {
                reg & 0x1fff_ffff
            } else {
                reg & 0x1ffc_0000
            };
            if (rx ^ own) & (if f.extended { mask } else { mask & 0x1ffc_0000 }) != 0 {
                continue;
            }
            if m.flag != 0 {
                m.lost = 1;
                self.mctl[j].set(m);
                if self.ctlr.get() & 0x08 != 0 {
                    // overrun: dropped
                    self.eifr.set(self.eifr.get() | 0x20);
                    if self.mem(EIER) & 0x20 != 0 {
                        soc::face(FACE_RAISE, f64::from(EVENT_ERROR), 0.0);
                    }
                    return j as f64;
                }
            }
            self.store(j, f);
            m.flag = 1;
            self.mctl[j].set(m);
            if self.mier(j) {
                soc::face(FACE_RAISE, f64::from(EVENT_MAILBOX_RX), 0.0);
            }
            return j as f64;
        }
        -1.0
    }
    fn store(&self, j: usize, f: &Frame) {
        let (base, idfm) = (MB + 16 * j as u32, self.idfm());
        let id = (if f.extended {
            f.id & 0x1fff_ffff
        } else {
            (f.id & 0x7ff) << 18
        }) | (if f.remote { 0x4000_0000 } else { 0 })
            | (if idfm == 2 && f.extended {
                0x8000_0000
            } else {
                0
            });
        for i in 0..4 {
            self.set_mem(base + i, id >> (8 * i));
        }
        self.set_mem16(base + 4, f.dlc & 0xf);
        // (a remote frame: the ID and the DLC only, the data bytes stay as they were)
        for (i, byte) in f.data.iter().take(f.len()).enumerate() {
            self.set_mem(base + 6 + i as u32, u32::from(*byte));
        }
        self.set_mem16(base + 14, self.tsr());
    }
    /// A frame of the node goes on the bus (lost when the board does not hear the bus).
    fn node_send(&self, f: Frame) {
        if !self.hears_bus() {
            return;
        }
        {
            let mut q = self.queue.borrow_mut();
            q.push_back(f);
            while q.len() > QUEUE {
                q.pop_front();
            }
        }
        self.kick();
    }
    fn frame_from(&self, id: f64, flags: f64) -> Frame {
        let (flags, [low, high]) = (flags as u32, self.staged.get());
        let mut data = [0u8; 8];
        data[..4].copy_from_slice(&low.to_le_bytes());
        data[4..].copy_from_slice(&high.to_le_bytes());
        Frame {
            id: id as u32,
            extended: flags & 1 != 0,
            remote: flags & 2 != 0,
            dlc: flags >> 2,
            data,
        }
    }
}
impl Model for Can {
    fn regs(&self) -> &Regs {
        &self.regs
    }
    fn reset(&self) {
        self.regs.clear();
        self.ctlr.set(CTLR_RESET);
        self.eifr.set(0);
        self.ecsr.set(0);
        self.msmr.set(0);
        self.tcr.set(0);
        self.ts_base.set(0.0);
        for m in &self.mctl {
            m.set(Mctl::default());
        }
        // An event of the frame that was on the bus does nothing any more.
        self.busy.set(None);
        self.queue.borrow_mut().clear();
    }
    /// The offset and size are those of the access.
    fn read_reg(&self, off: u32, size: u32, _shift: u32) -> u32 {
        self.peek(off, size)
    }
    fn write_reg(&self, off: u32, value: u32, _mask: u32, size: u32) {
        if Self::stopped() || off + size > SIZE {
            return;
        }
        let before = self.ctlr.get();
        for i in 0..size {
            self.write_byte(off + i, (value >> (8 * i)) & 0xff);
        }
        if off < CTLR + 2 && off + size > CTLR {
            self.ctlr_written(before);
        }
        self.kick();
    }
    /// The frame on the bus ends (an event of a frame that is gone does nothing).
    fn event(&self, n: u32) {
        if let Some(b) = self.busy.get().filter(|b| b.event == n) {
            self.finish(b);
        }
    }
    /// 0 the mode (0 operation, 1 halt, 2 reset, 3 sleep); 1 the test mode (0 normal, 1 listen, 2 external,
    /// 3 internal); 2 `hearsBus()`; 3 `str()`; 4 `mctlByte(a)`; 5 `search()`; 6 `bitUs()`; 7 `tsr()`; 8 a field
    /// (`a`: 0 ctlr, 1 eifr, 2 ecsr, 3 msmr, 4 tcr, 5 tsBase); 9 `kick()`; 10 the data of the node's next frame is
    /// `a` (bytes 0-3) and `b` (bytes 4-7); 11 the node sends the frame of the ID `a` and the flags `b` (bit 0
    /// extended, bit 1 remote, then the DLC); 12 the frames of the node that wait; 13 one of them (`a`), 14 the
    /// frame the node heard last, 15 the frame on the bus — each by `b`: 0 the ID, 1 the flags, 2 3 the data;
    /// 16 who is on the bus (0 nobody, 1 the board, 2 the node), 17 its mailbox, 18 whether it was dropped;
    /// 19 `receive` of the frame of the ID `a` and the flags `b` (the data as for 11): the mailbox, or -1;
    /// 20 `nextMailbox()` (-1 none).
    fn call(&self, method: u32, a: f64, b: f64, _c: f64) -> f64 {
        let part = |f: Frame, which: f64| match which as u32 {
            0 => f64::from(f.id),
            1 => f64::from(f.flags()),
            2 => f64::from(f.word(false)),
            _ => f64::from(f.word(true)),
        };
        match method {
            0 => f64::from(self.mode()),
            1 => f64::from(self.test()),
            2 => f64::from(u8::from(self.hears_bus())),
            3 => f64::from(self.str()),
            4 => f64::from(self.mctl_byte(a as usize & 31)),
            5 => f64::from(self.search()),
            6 => self.bit_us(),
            7 => f64::from(self.tsr()),
            8 => match a as u32 {
                0 => f64::from(self.ctlr.get()),
                1 => f64::from(self.eifr.get()),
                2 => f64::from(self.ecsr.get()),
                3 => f64::from(self.msmr.get()),
                4 => f64::from(self.tcr.get()),
                _ => self.ts_base.get(),
            },
            9 => {
                self.kick();
                0.0
            }
            10 => {
                self.staged.set([a as u32, b as u32]);
                0.0
            }
            11 => {
                self.node_send(self.frame_from(a, b));
                0.0
            }
            12 => self.queue.borrow().len() as f64,
            13 => {
                let frame = self.queue.borrow().get(a as usize).copied();
                frame.map_or(-1.0, |f| part(f, b))
            }
            14 => part(self.heard.get(), b),
            15 => self.busy.get().map_or(-1.0, |x| part(x.frame, b)),
            16 => self
                .busy
                .get()
                .map_or(0.0, |x| if x.mailbox.is_some() { 1.0 } else { 2.0 }),
            17 => self
                .busy
                .get()
                .and_then(|x| x.mailbox)
                .map_or(-1.0, |j| j as f64),
            18 => f64::from(u8::from(self.busy.get().is_some_and(|x| x.dropped))),
            19 => self.receive(&self.frame_from(a, b)),
            _ => self.next_mailbox().map_or(-1.0, |j| j as f64),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn can() -> Can {
        let c = Can::new();
        c.reset();
        soc::mock::take(soc::FACE);
        c
    }
    fn standard(id: u32, data: &[u8]) -> Frame {
        let mut f = Frame {
            id,
            dlc: data.len() as u32,
            ..Frame::default()
        };
        f.data[..data.len()].copy_from_slice(data);
        f
    }

    #[test]
    fn the_lower_identifier_wins_and_a_frame_has_its_length() {
        let (a, b) = (standard(0x100, &[1, 2]), standard(0x101, &[]));
        assert!(a.arbitration() < b.arbitration());
        let extended = Frame {
            id: 0x100 << 18,
            extended: true,
            ..Frame::default()
        };
        assert!(
            a.arbitration() < extended.arbitration(),
            "standard before extended of the same base"
        );
        let remote = Frame {
            remote: true,
            dlc: 4,
            ..a
        };
        assert!(a.arbitration() < remote.arbitration(), "data before remote");
        assert_eq!(
            (a.bits(), extended.bits(), remote.bits()),
            (63.0, 67.0, 47.0)
        );
    }

    #[test]
    fn the_modes_follow_ctlr_and_reset_mode_clears_the_mailboxes() {
        let c = can();
        assert_eq!(
            (c.mode(), c.str()),
            (3, 0x0500),
            "sleep over reset after a reset"
        );
        c.write_reg(CTLR, 0x0100, 0, 2);
        assert_eq!((c.mode(), c.str()), (2, 0x0100));
        c.write_reg(CTLR, 0x0000, 0, 2);
        assert_eq!(c.mode(), 0);
        c.write_reg(MCTL + 3, 0x80, 0, 1);
        assert_eq!(c.byte(MCTL + 3), 0x80);
        c.write_reg(CTLR + 1, 0x01, 0, 1);
        assert_eq!(c.byte(MCTL + 3), 0, "reset mode clears MCTL");
    }

    #[test]
    fn a_receive_mailbox_takes_the_frame_its_identifier_and_mask_accept() {
        let c = can();
        c.write_reg(CTLR, 0x0000, 0, 2);
        c.write_reg(MB, 0x123 << 18, 0, 4);
        c.write_reg(MKR, 0x7ff << 18, 0, 4);
        c.write_reg(MCTL, 0x40, 0, 1);
        assert_eq!(c.receive(&standard(0x124, &[9])), -1.0);
        assert_eq!(c.receive(&standard(0x123, &[7, 8])), 0.0);
        assert_eq!((c.mem(MB + 4), c.mem(MB + 6), c.mem(MB + 7)), (2, 7, 8));
        assert_eq!((c.byte(MCTL), c.search()), (0x41, 0));
        c.receive(&standard(0x123, &[5]));
        assert_eq!(
            (c.byte(MCTL), c.mem(MB + 6)),
            (0x45, 5),
            "overwrite mode: lost, and the new frame"
        );
    }
}
