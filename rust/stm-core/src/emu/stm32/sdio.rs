//! SDIO host (RM0390 section 29): `src/emu/stm32f446/sdio.js` before the move. Command path state machine with
//! short/long responses and timeouts, data path with 32-word FIFO, block transfers, polling / interrupt / DMA
//! (DMA2 stream 3/6 channel 4).
//!
//! The card is the model of sdcard.rs: the JavaScript class of this host answers which card is in the slot
//! (`soc.sdCard()`) with the card's own pointer, and keeps the log of commands.

use super::sdcard::{DataPhase, Kind, SdCard, State};
use crate::emu::periph::{bit, field, soc, Model, Regs};
use std::cell::{Cell, RefCell};
use std::collections::VecDeque;

const POWER: u32 = 0x00;
const CLKCR: u32 = 0x04;
const ARG: u32 = 0x08;
const CMD: u32 = 0x0c;
const RESPCMD: u32 = 0x10;
const RESP1: u32 = 0x14;
const DLEN: u32 = 0x28;
const DCTRL: u32 = 0x2c;
const DCOUNT: u32 = 0x30;
const STA: u32 = 0x34;
const ICR: u32 = 0x38;
const MASK: u32 = 0x3c;
const FIFOCNT: u32 = 0x48;

/// What the JavaScript class does for the model (`_face`).
/// The card in the slot: its pointer, 0 when there is none.
const FACE_CARD: u32 = 0;
/// A command was answered (a: index and kind of answer, b: argument): a line of the log.
const FACE_LOG: u32 = 1;
const FACE_RESET: u32 = 2;
const EV_COMMAND: u32 = 1;

/// A data transfer under way.
struct Transfer {
    read: bool,
    remaining: f64,
    total: f64,
    card: *const SdCard,
    block: f64,
    bytes: Option<Vec<u8>>,
    offset: f64,
    wbuf: Vec<u8>,
    block_size: f64,
    /// The block being read, and how far into it.
    buf: Option<Vec<u8>>,
    buf_pos: usize,
}
/// The command on its way: answered when its time is over.
#[derive(Clone, Copy)]
struct Command {
    index: u32,
    arg: u32,
    wait_resp: u32,
    card: *const SdCard,
}

pub struct Sdio {
    regs: Regs,
    fifo: RefCell<VecDeque<u32>>,
    xfer: RefCell<Option<Transfer>>,
    pending_data: RefCell<Option<(DataPhase, *const SdCard)>>,
    event: Cell<f64>,
    cmd_active: Cell<bool>,
    command: Cell<Option<Command>>,
}
impl Default for Sdio {
    fn default() -> Self {
        Self::new()
    }
}
impl Sdio {
    pub fn new() -> Sdio {
        Sdio {
            regs: Regs::new(0x400),
            fifo: RefCell::new(VecDeque::new()),
            xfer: RefCell::new(None),
            pending_data: RefCell::new(None),
            event: Cell::new(0.0),
            cmd_active: Cell::new(false),
            command: Cell::new(None),
        }
    }
    fn get(&self, off: u32) -> u32 {
        self.regs.get(off)
    }
    fn fifo_len(&self) -> usize {
        self.fifo.borrow().len()
    }
    /// The card in the slot.
    fn card(&self) -> *const SdCard {
        soc::face(FACE_CARD, 0.0, 0.0) as usize as *const SdCard
    }
    fn clock_hz(&self) -> f64 {
        let c = self.get(CLKCR);
        if bit(c, 10) != 0 {
            48e6
        } else {
            48e6 / f64::from(field(c, 0, 8) + 2)
        }
    }
    fn status(&self) -> u32 {
        let mut s = self.get(STA) & 0x00c0_07ff;
        let len = self.fifo_len();
        match self.xfer.borrow().as_ref().map(|x| x.read) {
            Some(true) => {
                if len != 0 {
                    s |= (1 << 21) | (1 << 13);
                }
                if len >= 8 {
                    s |= 1 << 15;
                }
                if len >= 32 {
                    s |= 1 << 17;
                }
                if len == 0 {
                    s |= 1 << 19;
                }
            }
            Some(false) => s |= (1 << 12) | (1 << 14) | (1 << 18),
            None => s |= (1 << 18) | (1 << 19),
        }
        if self.event.get() != 0.0 && self.cmd_active.get() {
            s |= 1 << 11;
        }
        s
    }
    fn send_command(&self, index: u32, arg: u32, wait_resp: u32) {
        let card = if field(self.get(POWER), 0, 2) == 3 {
            self.card()
        } else {
            std::ptr::null()
        };
        let cmd_us = 48.0 * 1e6 / self.clock_hz() + 2.0;
        self.cmd_active.set(true);
        soc::cancel(self.event.take());
        self.command.set(Some(Command {
            index,
            arg,
            wait_resp,
            card,
        }));
        self.event.set(soc::after(
            cmd_us + if wait_resp != 0 { cmd_us } else { 0.0 },
            EV_COMMAND,
            true,
        ));
    }
    fn data_enabled(&self) {
        if self.pending_data.borrow().is_none() || bit(self.get(DCTRL), 0) == 0 {
            return;
        }
        let Some((d, card)) = self.pending_data.borrow_mut().take() else {
            return;
        };
        let read = bit(self.get(DCTRL), 1) != 0;
        let len = f64::from(self.get(DLEN) & 0x1ff_ffff);
        let block_size = f64::from(1u32 << field(self.get(DCTRL), 4, 4));
        *self.xfer.borrow_mut() = Some(Transfer {
            read,
            remaining: len,
            total: len,
            card,
            block: d.start.map_or(0.0, f64::from),
            bytes: d.bytes,
            offset: 0.0,
            wbuf: Vec::new(),
            block_size,
            buf: None,
            buf_pos: 0,
        });
        self.regs.clear_bits(DCTRL, 1);
        if read {
            self.fill();
        }
        self.update();
    }
    /// Card → FIFO (read). Data arrives as fast as the FIFO drains (flow control).
    fn fill(&self) {
        let mut failed = false;
        {
            let mut guard = self.xfer.borrow_mut();
            let Some(x) = guard.as_mut().filter(|x| x.read) else {
                return;
            };
            'words: while self.fifo_len() < 32 && x.offset < x.total {
                let mut word = 0u32;
                for i in 0..4 {
                    let byte = if let Some(bytes) = &x.bytes {
                        bytes.get(x.offset as usize).copied().unwrap_or(0)
                    } else {
                        if x.buf.is_none() || x.buf_pos >= 512 {
                            // SAFETY: the card of a transfer is the one that answered its command; the JavaScript
                            // `SdCard` that owns it is held by the session while the chip runs.
                            let block = unsafe { &*x.card }.read_block(x.block);
                            x.block += 1.0;
                            x.buf_pos = 0;
                            x.buf = block;
                            if x.buf.is_none() {
                                failed = true;
                                break 'words;
                            }
                        }
                        let b = x.buf.as_ref().and_then(|b| b.get(x.buf_pos)).copied();
                        x.buf_pos += 1;
                        b.unwrap_or(0)
                    };
                    word |= u32::from(byte) << (8 * i);
                    x.offset += 1.0;
                }
                self.fifo.borrow_mut().push_back(word);
                if x.offset % x.block_size == 0.0 {
                    self.regs.set_bits(STA, 1 << 10);
                }
            }
            if !failed && x.offset >= x.total {
                self.regs.set_bits(STA, 1 << 8);
            }
        }
        if failed {
            self.regs.set_bits(STA, 1 << 3);
            *self.xfer.borrow_mut() = None;
            self.update();
        }
    }
    fn fifo_read(&self) -> u32 {
        let v = self.fifo.borrow_mut().pop_front().unwrap_or(0);
        let reading = self.xfer.borrow().as_ref().is_some_and(|x| x.read);
        if reading {
            if let Some(x) = self.xfer.borrow_mut().as_mut() {
                x.remaining = (x.remaining - 4.0).max(0.0);
            }
            self.fill();
            // The transfer may have ended in `fill` (a block past the card): the JavaScript model stopped with an
            // error there; here the read just ends.
            let done = self
                .xfer
                .borrow()
                .as_ref()
                .is_some_and(|x| self.fifo_len() == 0 && x.offset >= x.total);
            if done {
                self.finish_read();
            }
        }
        self.update();
        v
    }
    fn finish_read(&self) {
        let Some(x) = self.xfer.borrow_mut().take() else {
            return;
        };
        // SAFETY: see `fill`.
        let card = unsafe { &*x.card };
        if card.state.get() == State::Data {
            card.state.set(State::Tran);
        }
    }
    fn fifo_write(&self, v: u32) {
        let mut block = None;
        let mut over = None;
        {
            let mut guard = self.xfer.borrow_mut();
            let Some(x) = guard.as_mut().filter(|x| !x.read) else {
                return;
            };
            x.wbuf.extend(v.to_le_bytes());
            x.remaining = (x.remaining - 4.0).max(0.0);
            if x.wbuf.len() >= 512 {
                block = Some((x.card, x.block, x.wbuf.drain(..512).collect::<Vec<u8>>()));
                x.block += 1.0;
            }
            if x.remaining == 0.0 {
                over = Some(x.card);
            }
        }
        if let Some((card, n, data)) = block {
            // SAFETY: see `fill`.
            unsafe { &*card }.write_block(n, &data);
            self.regs.set_bits(STA, 1 << 10);
        }
        if let Some(card) = over {
            self.regs.set_bits(STA, 1 << 8);
            // SAFETY: see `fill`.
            let card = unsafe { &*card };
            if card.state.get() == State::Rcv {
                card.state.set(State::Tran);
            }
            *self.xfer.borrow_mut() = None;
        }
        self.update();
    }
    fn update(&self) {
        let (sta, m) = (self.status(), self.get(MASK));
        soc::irq_number_own(49, sta & m != 0); // IRQ.SDIO
        let dma = bit(self.get(DCTRL), 3) != 0;
        let wants = self.xfer.borrow().as_ref().is_some_and(|x| {
            if x.read {
                self.fifo_len() > 0
            } else {
                x.remaining > 0.0
            }
        });
        soc::dma_line(dma && wants);
    }
}

impl Model for Sdio {
    fn regs(&self) -> &Regs {
        &self.regs
    }
    fn reset(&self) {
        self.regs.clear();
        self.fifo.borrow_mut().clear();
        *self.xfer.borrow_mut() = None;
        *self.pending_data.borrow_mut() = None;
        soc::cancel(self.event.take());
        soc::face(FACE_RESET, 0.0, 0.0);
    }
    fn read_reg(&self, off: u32, _size: u32, _shift: u32) -> u32 {
        if (0x80..0x100).contains(&off) {
            return self.fifo_read();
        }
        match off {
            STA => self.status(),
            FIFOCNT => self
                .xfer
                .borrow()
                .as_ref()
                .map_or(0, |x| (x.remaining / 4.0).ceil() as u32),
            DCOUNT => self
                .xfer
                .borrow()
                .as_ref()
                .map_or(0, |x| x.remaining as u32),
            _ => self.get(off),
        }
    }
    fn write_reg(&self, off: u32, value: u32, mask: u32, _size: u32) {
        let r = &self.regs;
        let v = r.merge(off, value, mask);
        if (0x80..0x100).contains(&off) {
            self.fifo_write(v);
            return;
        }
        if off == ICR {
            r.set(STA, r.get(STA) & !(v & 0x00c0_07ff));
            self.update();
            return;
        }
        r.set(off, v);
        if off == CMD && bit(v, 10) != 0 {
            self.send_command(v & 0x3f, r.get(ARG), field(v, 6, 2));
        }
        if off == DCTRL && bit(v, 0) != 0 {
            self.data_enabled();
        }
        if off == MASK {
            self.update();
        }
    }
    fn event(&self, _n: u32) {
        let r = &self.regs;
        self.event.set(0.0);
        self.cmd_active.set(false);
        let Some(Command {
            index,
            arg,
            wait_resp,
            card,
        }) = self.command.take()
        else {
            return;
        };
        // SAFETY: see `fill`; a null card is no card.
        let answer = unsafe { card.as_ref() }.and_then(|c| c.command(index, arg));
        // The log: the index and what kind of answer came (7: none came in time).
        let kind = answer.as_ref().map_or(7.0, |a| f64::from(a.kind as u8));
        soc::face(FACE_LOG, f64::from(index) + kind * 256.0, f64::from(arg));
        if wait_resp == 0 {
            r.set_bits(STA, 1 << 7);
        } else {
            match &answer {
                Some(a) if a.kind != Kind::None => {
                    let long = wait_resp == 3;
                    r.set(RESPCMD, if long { 0x3f } else { index });
                    if long {
                        for (i, w) in a.resp.iter().enumerate() {
                            r.set(RESP1 + i as u32 * 4, *w);
                        }
                    } else {
                        r.set(RESP1, a.resp.first().copied().unwrap_or(0));
                    }
                    // R3 has no CRC: CCRCFAIL
                    r.set_bits(STA, if a.kind == Kind::R3 { 1 } else { 1 << 6 });
                }
                _ => r.set_bits(STA, 1 << 2),
            }
        }
        if let Some(data) = answer.and_then(|a| a.data) {
            *self.pending_data.borrow_mut() = Some((data, card));
            self.data_enabled();
        }
        self.update();
    }
    /// 0 `clockHz()`; 1 `width()`; 2 whether a transfer is under way (0 none, 1 read, 2 write); 3 what is left of
    /// it; 4 the FIFO's length; 5 `update()`.
    fn call(&self, method: u32, _a: f64, _b: f64, _c: f64) -> f64 {
        match method {
            0 => self.clock_hz(),
            1 => [1.0, 4.0, 8.0]
                .get(field(self.get(CLKCR), 11, 2) as usize)
                .copied()
                .unwrap_or(1.0),
            2 => self
                .xfer
                .borrow()
                .as_ref()
                .map_or(0.0, |x| if x.read { 1.0 } else { 2.0 }),
            3 => self.xfer.borrow().as_ref().map_or(0.0, |x| x.remaining),
            4 => self.fifo_len() as f64,
            _ => {
                self.update();
                0.0
            }
        }
    }
}
