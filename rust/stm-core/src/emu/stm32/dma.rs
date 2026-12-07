//! The DMA controllers (`src/emu/stm32f446/dma.js` and `src/emu/stm32f103/dma.js` before the move).
//!
//! F446, DMA1/DMA2 (RM0390 section 9): 8 streams x 8 channels, request mapping, P2M / M2P / M2M, normal / circular /
//! double buffer, data width packing through a byte FIFO, HT/TC/TE/FE flags and stream interrupts.
//! F103, DMA1 (RM0008 section 13): 7 channels, each wired to fixed requests, P2M / M2P / M2M, normal / circular,
//! PSIZE/MSIZE packing, GIF/TCIF/HTIF/TEIF flags per channel.
//!
//! The requests are names on the JavaScript side (`USART2_RX`, `TIM3_CH1`): its class gives each a number and tells
//! this model which numbers every stream and channel serve (`M_REQUEST`).

use crate::emu::periph::{bit, field, soc, Model, Regs};
use std::cell::{Cell, RefCell};
use std::collections::VecDeque;

/// A transfer under way: what is left, and how far the two sides have moved.
#[derive(Clone, Copy)]
struct Active {
    count: u32,
    initial: u32,
    psize: u32,
    msize: u32,
    p: u32,
    m: u32,
    half: bool,
}
/// The bytes of a value as the model queued them: `(value >>> (8 * i)) & 0xff` (the shift is JavaScript's, modulo 32).
fn byte_of(value: u32, i: u32) -> u8 {
    (value >> ((8 * i) & 31)) as u8
}
/// `v |= byte << (8 * i)`, likewise.
fn with_byte(v: u32, byte: u8, i: u32) -> u32 {
    v | (u32::from(byte) << ((8 * i) & 31))
}
/// `busRead(addr, size)`: a width of 8 (a reserved size code) reads a byte, as it did.
fn bus_read(addr: u32, size: u32, guarded: bool) -> Option<u32> {
    soc::bus_read(addr, if size == 4 || size == 2 { size } else { 1 }, guarded)
}
fn bus_write(addr: u32, value: u32, size: u32, guarded: bool) -> Option<()> {
    let size = if size == 4 || size == 2 { size } else { 1 };
    let value = match size {
        4 => value,
        2 => value & 0xffff,
        _ => value & 0xff,
    };
    soc::bus_write(addr, value, size, guarded)
}

const M_REQUEST: u32 = 0;
const M_SERVICE: u32 = 1;
const M_REMAINING: u32 = 2;
const M_TRANSFERS: u32 = 3;
const M_STREAM: u32 = 4;
/// The numbers the JavaScript class gives the model's interrupt lines and the end of a transfer (`_face`).
const FACE_IRQ: u32 = 0;
const FACE_EOT: u32 = 1;

// ---------------------------------------------------------------------------------------------------- STM32F446

const FLAG_SHIFT: [u32; 4] = [0, 6, 16, 22];

struct Stream {
    cr: Cell<u32>,
    ndtr: Cell<u32>,
    par: Cell<u32>,
    m0ar: Cell<u32>,
    m1ar: Cell<u32>,
    fcr: Cell<u32>,
    active: Cell<Option<Active>>,
    fifo: RefCell<VecDeque<u8>>,
    /// The requests of each channel selection, as the numbers the JavaScript class gave them.
    requests: RefCell<[Vec<u32>; 8]>,
}
impl Stream {
    fn new() -> Stream {
        Stream {
            cr: Cell::new(0),
            ndtr: Cell::new(0),
            par: Cell::new(0),
            m0ar: Cell::new(0),
            m1ar: Cell::new(0),
            fcr: Cell::new(0x21),
            active: Cell::new(None),
            fifo: RefCell::new(VecDeque::new()),
            requests: RefCell::new(Default::default()),
        }
    }
    fn reset(&self) {
        self.cr.set(0);
        self.ndtr.set(0);
        self.par.set(0);
        self.m0ar.set(0);
        self.m1ar.set(0);
        self.fcr.set(0x21);
        self.active.set(None);
        self.fifo.borrow_mut().clear();
    }
    fn enabled(&self) -> bool {
        self.cr.get() & 1 != 0
    }
    fn dir(&self) -> u32 {
        field(self.cr.get(), 6, 2)
    }
    fn serves(&self, request: u32) -> bool {
        self.requests.borrow()[field(self.cr.get(), 25, 3) as usize].contains(&request)
    }
    fn fifo_len(&self) -> usize {
        self.fifo.borrow().len()
    }
    fn push(&self, value: u32, bytes: u32) {
        let mut fifo = self.fifo.borrow_mut();
        for i in 0..bytes {
            fifo.push_back(byte_of(value, i));
        }
    }
    /// `bytes` bytes off the queue as a value (a byte that is not there counts as 0).
    fn pull(&self, bytes: u32) -> u32 {
        let mut fifo = self.fifo.borrow_mut();
        let mut v = 0;
        for i in 0..bytes {
            v = with_byte(v, fifo.pop_front().unwrap_or(0), i);
        }
        v
    }
    fn mem_addr(&self) -> u32 {
        let cr = self.cr.get();
        if bit(cr, 18) != 0 && bit(cr, 19) != 0 {
            self.m1ar.get()
        } else {
            self.m0ar.get()
        }
    }
}

pub struct Dma {
    regs: Regs,
    streams: [Stream; 8],
    isr: [Cell<u32>; 2],
    transfers: Cell<f64>,
}
impl Default for Dma {
    fn default() -> Self {
        Self::new()
    }
}
impl Dma {
    pub fn new() -> Dma {
        Dma {
            regs: Regs::new(0x400),
            streams: std::array::from_fn(|_| Stream::new()),
            isr: [Cell::new(0), Cell::new(0)],
            transfers: Cell::new(0.0),
        }
    }
    fn flags(&self, n: usize) -> u32 {
        (self.isr[n >> 2].get() >> FLAG_SHIFT[n & 3]) & 0x3d
    }
    fn set_flag(&self, n: usize, mask: u32) {
        let reg = &self.isr[n >> 2];
        reg.set(reg.get() | (mask << FLAG_SHIFT[n & 3]));
        self.update_irq(n);
    }
    fn update_irq(&self, n: usize) {
        let Some(s) = self.streams.get(n) else { return };
        let (f, cr) = (self.flags(n), s.cr.get());
        let on = (bit(f, 5) != 0 && bit(cr, 4) != 0)
            || (bit(f, 4) != 0 && bit(cr, 3) != 0)
            || (bit(f, 3) != 0 && bit(cr, 2) != 0)
            || (bit(f, 2) != 0 && bit(cr, 1) != 0)
            || (bit(f, 0) != 0 && bit(s.fcr.get(), 7) != 0);
        soc::face(FACE_IRQ, n as f64, f64::from(u8::from(on)));
    }
    /// Where an offset is: the stream and the register in it.
    fn place(off: u32) -> (usize, u32) {
        (((off - 0x10) / 0x18) as usize, (off - 0x10) % 0x18)
    }
    fn start(&self, n: usize) {
        let s = &self.streams[n];
        let cr = s.cr.get();
        let (psize, msize) = (1 << field(cr, 11, 2), 1 << field(cr, 13, 2));
        let ndtr = s.ndtr.get();
        s.active.set(Some(Active {
            count: ndtr,
            initial: ndtr,
            psize,
            msize,
            p: 0,
            m: 0,
            half: false,
        }));
        s.fifo.borrow_mut().clear();
        if ndtr == 0 && s.dir() != 2 {
            s.cr.set(s.cr.get() & !1);
            self.set_flag(n, 0x08);
            return;
        }
        if s.dir() == 2 {
            soc::defer(n as u32);
        } else {
            soc::dma_kick();
        }
    }
    /// Which enabled stream serves a request (by its number, or by the address of its data register)?
    fn stream_for(&self, request: f64, address: f64) -> Option<usize> {
        let live = |s: &Stream| s.enabled() && s.active.get().is_some() && s.dir() != 2;
        if request >= 0.0 {
            if let Some(n) = self
                .streams
                .iter()
                .position(|s| live(s) && s.serves(request as u32))
            {
                return Some(n);
            }
        }
        if address >= 0.0 {
            return self
                .streams
                .iter()
                .position(|s| live(s) && f64::from(s.par.get()) == address);
        }
        None
    }
    /// One request: transfer a single peripheral-sized item.
    fn transfer(&self, n: usize) {
        let s = &self.streams[n];
        let Some(mut a) = s.active.get() else { return };
        let cr = s.cr.get();
        let (pinc, minc) = (bit(cr, 9) != 0, bit(cr, 10) != 0);
        let paddr = s.par.get().wrapping_add(if pinc { a.p } else { 0 });
        let maddr = |a: &Active| s.mem_addr().wrapping_add(if minc { a.m } else { 0 });
        let done = (|| {
            if s.dir() == 0 {
                // peripheral -> memory
                let value = bus_read(paddr, a.psize, true)?;
                s.push(value, a.psize);
                while s.fifo_len() >= a.msize as usize {
                    let v = s.pull(a.msize);
                    bus_write(maddr(&a), v, a.msize, true)?;
                    a.m += a.msize;
                }
            } else {
                // memory -> peripheral
                while s.fifo_len() < a.psize as usize {
                    let v = bus_read(maddr(&a), a.msize, true)?;
                    a.m += a.msize;
                    s.push(v, a.msize);
                }
                let v = s.pull(a.psize);
                bus_write(paddr, v, a.psize, true)?;
            }
            Some(())
        })();
        if done.is_none() {
            s.cr.set(s.cr.get() & !1);
            s.active.set(None);
            self.set_flag(n, 0x08);
            return;
        }
        a.p += a.psize;
        a.count = a.count.wrapping_sub(1);
        self.transfers.set(self.transfers.get() + 1.0);
        // The access itself may have ended the transfer (it wrote the stream's own control register, or served the
        // same request again): the JavaScript model stopped with an error there; here the request just ends.
        if s.active.get().is_none() {
            return;
        }
        s.active.set(Some(a));
        self.progress(n);
    }
    fn progress(&self, n: usize) {
        let s = &self.streams[n];
        let Some(mut a) = s.active.get() else { return };
        if !a.half && a.count <= a.initial >> 1 {
            a.half = true;
            s.active.set(Some(a));
            self.set_flag(n, 0x10);
        }
        if a.count > 0 {
            return;
        }
        self.flush_fifo(n);
        let Some(mut a) = s.active.get() else { return };
        self.set_flag(n, 0x20);
        let cr = s.cr.get();
        if bit(cr, 8) != 0 || bit(cr, 18) != 0 {
            // circular / double buffer: reload
            if bit(cr, 18) != 0 {
                s.cr.set(cr ^ (1 << 19));
            }
            a.count = a.initial;
            a.p = 0;
            a.m = 0;
            a.half = false;
            s.active.set(Some(a));
        } else {
            s.cr.set(cr & !1);
            s.ndtr.set(0);
            s.active.set(None);
        }
        soc::face(FACE_EOT, n as f64, 0.0);
    }
    /// The bytes left in the queue of a peripheral-to-memory transfer go to memory one by one. A bus error here is
    /// the caller's, as it was.
    fn flush_fifo(&self, n: usize) {
        let s = &self.streams[n];
        let Some(mut a) = s.active.get() else {
            s.fifo.borrow_mut().clear();
            return;
        };
        if s.fifo_len() == 0 || s.dir() != 0 {
            s.fifo.borrow_mut().clear();
            return;
        }
        let minc = bit(s.cr.get(), 10) != 0;
        loop {
            let Some(b) = s.fifo.borrow_mut().pop_front() else {
                break;
            };
            let addr = s.mem_addr().wrapping_add(if minc { a.m } else { 0 });
            bus_write(addr, u32::from(b), 1, false);
            a.m += 1;
            s.active.set(Some(a));
        }
    }
    fn mem_to_mem(&self, n: usize) {
        let s = &self.streams[n];
        let Some(mut a) = s.active.get() else { return };
        let cr = s.cr.get();
        let (pinc, minc) = (bit(cr, 9) != 0, bit(cr, 10) != 0);
        let mut failed = false;
        while a.count > 0 {
            let moved = (|| {
                let v = bus_read(
                    s.par.get().wrapping_add(if pinc { a.p } else { 0 }),
                    a.psize,
                    true,
                )?;
                s.push(v, a.psize);
                while s.fifo_len() >= a.msize as usize {
                    let w = s.pull(a.msize);
                    bus_write(
                        s.m0ar.get().wrapping_add(if minc { a.m } else { 0 }),
                        w,
                        a.msize,
                        true,
                    )?;
                    a.m += a.msize;
                }
                Some(())
            })();
            if moved.is_none() {
                failed = true;
                break;
            }
            a.p += a.psize;
            a.count -= 1;
            if !a.half && a.count <= a.initial >> 1 {
                a.half = true;
                s.active.set(Some(a));
                self.set_flag(n, 0x10);
            }
        }
        if failed {
            s.cr.set(s.cr.get() & !1);
            s.active.set(None);
            self.set_flag(n, 0x08);
            return;
        }
        s.active.set(Some(a));
        self.flush_fifo(n);
        s.cr.set(s.cr.get() & !1);
        s.ndtr.set(0);
        s.active.set(None);
        self.set_flag(n, 0x20);
    }
}
impl Model for Dma {
    fn regs(&self) -> &Regs {
        &self.regs
    }
    fn reset(&self) {
        self.regs.clear();
        for s in &self.streams {
            s.reset();
        }
        self.isr[0].set(0);
        self.isr[1].set(0);
        for n in 0..8 {
            self.update_irq(n);
        }
    }
    fn read_reg(&self, off: u32, _size: u32, _shift: u32) -> u32 {
        match off {
            0x00 => return self.isr[0].get(),
            0x04 => return self.isr[1].get(),
            0x08 | 0x0c => return 0,
            _ => {}
        }
        let (n, r) = Self::place(off);
        let Some(s) = self.streams.get(n) else {
            return 0;
        };
        match r {
            0x00 => s.cr.get(),
            0x04 => match s.active.get() {
                Some(a) if s.enabled() => a.count,
                _ => s.ndtr.get(),
            },
            0x08 => s.par.get(),
            0x0c => s.m0ar.get(),
            0x10 => s.m1ar.get(),
            0x14 => {
                let len = s.fifo_len() as u32;
                let level = if len == 0 {
                    4
                } else if len >= 16 {
                    5
                } else {
                    (len >> 2).min(3)
                };
                (s.fcr.get() & !0x38) | (level << 3)
            }
            _ => 0,
        }
    }
    fn write_reg(&self, off: u32, value: u32, mask: u32, size: u32) {
        let v = (self.read_reg(off, size, 0) & !mask) | (value & mask);
        if off == 0x08 || off == 0x0c {
            let reg = usize::from(off == 0x0c);
            self.isr[reg].set(self.isr[reg].get() & !(value & mask));
            for i in 0..4 {
                self.update_irq(reg * 4 + i);
            }
            return;
        }
        if off < 0x10 {
            return;
        }
        let (n, r) = Self::place(off);
        let Some(s) = self.streams.get(n) else { return };
        if r == 0x00 {
            let was = s.enabled();
            if was {
                // only EN, CT (when DBM) and interrupt enables may change while enabled
                let mut cr = (s.cr.get() & !0x1f) | (v & 0x1f);
                if bit(cr, 18) != 0 {
                    cr = (cr & !(1 << 19)) | (v & (1 << 19));
                }
                s.cr.set(cr);
            } else {
                s.cr.set(v);
            }
            if !was && s.enabled() {
                self.start(n);
            }
            if was && !s.enabled() {
                self.flush_fifo(n);
                if let Some(a) = s.active.take() {
                    s.ndtr.set(a.count);
                }
            }
            self.update_irq(n);
            return;
        }
        // registers locked while enabled
        if s.enabled() && r != 0x10 && !(r == 0x0c && bit(s.cr.get(), 18) != 0) {
            return;
        }
        match r {
            0x04 => s.ndtr.set(v & 0xffff),
            0x08 => s.par.set(v),
            0x0c => s.m0ar.set(v),
            0x10 => s.m1ar.set(v),
            0x14 => s.fcr.set((s.fcr.get() & 0x38) | (v & 0x87)),
            _ => {}
        }
    }
    /// The deferred start of a memory-to-memory transfer of stream `n`.
    fn event(&self, n: u32) {
        if (n as usize) < 8 {
            self.mem_to_mem(n as usize);
        }
    }
    fn call(&self, method: u32, a: f64, b: f64, c: f64) -> f64 {
        match method {
            // Stream a serves, with channel b selected, request c.
            M_REQUEST => {
                if let Some(s) = self.streams.get(a as usize) {
                    s.requests.borrow_mut()[(b as usize) & 7].push(c as u32);
                }
                0.0
            }
            // `service(name)`: the request's number (or -1) and the address of its data register (or -1).
            M_SERVICE => {
                let Some(n) = self.stream_for(a, b) else {
                    return 0.0;
                };
                match self.streams[n].active.get() {
                    Some(active) if active.count > 0 => {
                        self.transfer(n);
                        1.0
                    }
                    _ => 0.0,
                }
            }
            M_REMAINING => self
                .stream_for(a, b)
                .and_then(|n| self.streams[n].active.get())
                .map_or(0.0, |active| f64::from(active.count)),
            M_TRANSFERS => self.transfers.get(),
            // The registers of a stream as the JavaScript class shows them: cr, ndtr, par, m0ar, m1ar, fcr, the
            // length of the queue, whether a transfer is under way.
            M_STREAM => {
                let Some(s) = self.streams.get(a as usize) else {
                    return 0.0;
                };
                match b as u32 {
                    0 => f64::from(s.cr.get()),
                    1 => f64::from(s.ndtr.get()),
                    2 => f64::from(s.par.get()),
                    3 => f64::from(s.m0ar.get()),
                    4 => f64::from(s.m1ar.get()),
                    5 => f64::from(s.fcr.get()),
                    6 => s.fifo_len() as f64,
                    _ => s
                        .active
                        .get()
                        .map_or(-1.0, |active| f64::from(active.count)),
                }
            }
            _ => 0.0,
        }
    }
}

// ---------------------------------------------------------------------------------------------------- STM32F103

struct Channel {
    ccr: Cell<u32>,
    cndtr: Cell<u32>,
    cpar: Cell<u32>,
    cmar: Cell<u32>,
    active: Cell<Option<Active>>,
    requests: RefCell<Vec<u32>>,
}
impl Channel {
    fn new() -> Channel {
        Channel {
            ccr: Cell::new(0),
            cndtr: Cell::new(0),
            cpar: Cell::new(0),
            cmar: Cell::new(0),
            active: Cell::new(None),
            requests: RefCell::new(Vec::new()),
        }
    }
    fn reset(&self) {
        self.ccr.set(0);
        self.cndtr.set(0);
        self.cpar.set(0);
        self.cmar.set(0);
        self.active.set(None);
    }
    fn enabled(&self) -> bool {
        self.ccr.get() & 1 != 0
    }
    fn mem_to_mem(&self) -> bool {
        bit(self.ccr.get(), 14) != 0
    }
    fn to_peripheral(&self) -> bool {
        bit(self.ccr.get(), 4) != 0
    }
}

pub struct DmaF1 {
    regs: Regs,
    channels: [Channel; 7],
    isr: Cell<u32>,
    transfers: Cell<f64>,
}
impl Default for DmaF1 {
    fn default() -> Self {
        Self::new()
    }
}
impl DmaF1 {
    pub fn new() -> DmaF1 {
        DmaF1 {
            regs: Regs::new(0x400),
            channels: std::array::from_fn(|_| Channel::new()),
            isr: Cell::new(0),
            transfers: Cell::new(0.0),
        }
    }
    fn set_flag(&self, n: usize, mask: u32) {
        self.isr
            .set(self.isr.get() | (((mask | 1) & 0xf) << (n * 4)));
        self.update_irq(n);
    }
    fn update_irq(&self, n: usize) {
        let Some(c) = self.channels.get(n) else {
            return;
        };
        let (f, cr) = ((self.isr.get() >> (n * 4)) & 0xf, c.ccr.get());
        let on = (bit(f, 1) != 0 && bit(cr, 1) != 0)
            || (bit(f, 2) != 0 && bit(cr, 2) != 0)
            || (bit(f, 3) != 0 && bit(cr, 3) != 0);
        soc::face(FACE_IRQ, n as f64, f64::from(u8::from(on)));
    }
    fn place(off: u32) -> (usize, u32) {
        (((off - 0x08) / 20) as usize, (off - 0x08) % 20)
    }
    fn start(&self, n: usize) {
        let c = &self.channels[n];
        let ccr = c.ccr.get();
        let cndtr = c.cndtr.get();
        c.active.set(Some(Active {
            count: cndtr,
            initial: cndtr,
            psize: 1 << field(ccr, 8, 2),
            msize: 1 << field(ccr, 10, 2),
            p: 0,
            m: 0,
            half: false,
        }));
        if cndtr == 0 {
            return; // stays enabled without transferring
        }
        if c.mem_to_mem() {
            soc::defer(n as u32);
        } else {
            soc::dma_kick();
        }
    }
    fn channel_for(&self, request: f64) -> Option<usize> {
        if request < 0.0 {
            return None;
        }
        self.channels.iter().position(|c| {
            c.enabled()
                && c.active.get().is_some()
                && !c.mem_to_mem()
                && c.requests.borrow().contains(&(request as u32))
        })
    }
    /// One item: the source is read at its own width and written at the destination width (RM0008 table 80).
    fn move_one(&self, n: usize, a: &mut Active) -> Option<()> {
        let c = &self.channels[n];
        let ccr = c.ccr.get();
        let (pinc, minc) = (bit(ccr, 6) != 0, bit(ccr, 7) != 0);
        let paddr = c.cpar.get().wrapping_add(if pinc { a.p } else { 0 });
        let maddr = c.cmar.get().wrapping_add(if minc { a.m } else { 0 });
        // DIR=1 reads memory (CMAR); memory-to-memory with DIR=0 reads CPAR like a peripheral-to-memory transfer.
        if c.to_peripheral() {
            let value = bus_read(maddr, a.msize, true)?;
            bus_write(paddr, value, a.psize, true)?;
        } else {
            let value = bus_read(paddr, a.psize, true)?;
            bus_write(maddr, value, a.msize, true)?;
        }
        a.p += a.psize;
        a.m += a.msize;
        a.count = a.count.wrapping_sub(1);
        self.transfers.set(self.transfers.get() + 1.0);
        Some(())
    }
    fn fail(&self, n: usize) {
        let c = &self.channels[n];
        c.ccr.set(c.ccr.get() & !1);
        c.active.set(None);
        self.set_flag(n, 0x8);
    }
    fn transfer(&self, n: usize) {
        let c = &self.channels[n];
        let Some(mut a) = c.active.get() else { return };
        if self.move_one(n, &mut a).is_none() {
            self.fail(n);
            return;
        }
        // As for the F446 model: an access that ended the transfer itself ends the request.
        if c.active.get().is_none() {
            return;
        }
        c.active.set(Some(a));
        // progress
        if !a.half && a.count <= a.initial >> 1 {
            a.half = true;
            c.active.set(Some(a));
            self.set_flag(n, 0x4);
        }
        if a.count > 0 {
            return;
        }
        self.set_flag(n, 0x2);
        if bit(c.ccr.get(), 5) != 0 && !c.mem_to_mem() {
            a.count = a.initial;
            a.p = 0;
            a.m = 0;
            a.half = false;
            c.active.set(Some(a));
        } else {
            c.cndtr.set(0);
            c.active.set(None);
        }
    }
    fn mem_to_mem(&self, n: usize) {
        let c = &self.channels[n];
        let Some(mut a) = c.active.get() else { return };
        while a.count > 0 {
            if self.move_one(n, &mut a).is_none() {
                self.fail(n);
                return;
            }
            if !a.half && a.count <= a.initial >> 1 {
                a.half = true;
                c.active.set(Some(a));
                self.set_flag(n, 0x4);
            }
        }
        c.cndtr.set(0);
        c.active.set(None);
        self.set_flag(n, 0x2);
    }
}
impl Model for DmaF1 {
    fn regs(&self) -> &Regs {
        &self.regs
    }
    fn reset(&self) {
        self.regs.clear();
        for c in &self.channels {
            c.reset();
        }
        self.isr.set(0);
        for n in 0..7 {
            self.update_irq(n);
        }
    }
    fn read_reg(&self, off: u32, _size: u32, _shift: u32) -> u32 {
        match off {
            0x00 => return self.isr.get(),
            0x04 => return 0,
            _ => {}
        }
        let (n, r) = Self::place(off);
        let Some(c) = self.channels.get(n) else {
            return 0;
        };
        match r {
            0 => c.ccr.get(),
            4 => match c.active.get() {
                Some(a) if c.enabled() => a.count,
                _ => c.cndtr.get(),
            },
            8 => c.cpar.get(),
            12 => c.cmar.get(),
            _ => 0,
        }
    }
    fn write_reg(&self, off: u32, value: u32, mask: u32, size: u32) {
        let v = (self.read_reg(off, size, 0) & !mask) | (value & mask);
        if off == 0x04 {
            // IFCR: CGIFx clears all flags of channel x.
            let mut clear = value & mask;
            for n in 0..7 {
                if (clear >> (n * 4)) & 1 != 0 {
                    clear |= 0xf << (n * 4);
                }
            }
            self.isr.set(self.isr.get() & !clear);
            for n in 0..7 {
                self.update_irq(n);
            }
            return;
        }
        if off < 0x08 {
            return;
        }
        let (n, r) = Self::place(off);
        let Some(c) = self.channels.get(n) else {
            return;
        };
        if r == 0 {
            let was = c.enabled();
            // only EN and interrupt enables change while enabled
            c.ccr.set(if was {
                (c.ccr.get() & !0xf) | (v & 0xf)
            } else {
                v & 0x7fff
            });
            if !was && c.enabled() {
                self.start(n);
            }
            if was && !c.enabled() {
                if let Some(a) = c.active.take() {
                    c.cndtr.set(a.count);
                }
            }
            self.update_irq(n);
            return;
        }
        if c.enabled() {
            return; // CNDTR/CPAR/CMAR are locked while the channel is enabled
        }
        match r {
            4 => c.cndtr.set(v & 0xffff),
            8 => c.cpar.set(v),
            12 => c.cmar.set(v),
            _ => {}
        }
    }
    fn event(&self, n: u32) {
        if (n as usize) < 7 {
            self.mem_to_mem(n as usize);
        }
    }
    fn call(&self, method: u32, a: f64, _b: f64, c: f64) -> f64 {
        match method {
            // Channel a serves request c.
            M_REQUEST => {
                if let Some(ch) = self.channels.get(a as usize) {
                    ch.requests.borrow_mut().push(c as u32);
                }
                0.0
            }
            M_SERVICE => {
                let Some(n) = self.channel_for(a) else {
                    return 0.0;
                };
                match self.channels[n].active.get() {
                    // `c.active.count <= 0`: nothing left to move.
                    Some(active) if active.count > 0 => {
                        self.transfer(n);
                        1.0
                    }
                    _ => 0.0,
                }
            }
            M_REMAINING => self
                .channel_for(a)
                .and_then(|n| self.channels[n].active.get())
                .map_or(0.0, |active| f64::from(active.count)),
            M_TRANSFERS => self.transfers.get(),
            _ => 0.0,
        }
    }
}
