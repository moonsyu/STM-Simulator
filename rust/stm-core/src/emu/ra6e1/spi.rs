//! RA6E1 RSPI (SPI0/SPI1) as a master: `src/emu/ra6e1/spi.js` before the move, as FSP's r_spi drives it without
//! DTC: SPCR (SPRIE, SPTIE, SPEIE, MSTR, SPMS, SPE), SSLP, SPBR, SPCMD0 (CPHA, CPOL, BRDV, SSLKP, SPB, LSBF), SPCR2
//! (SCKASE), SPCR3 (CENDIE), SPSR, SPDR.
//! Setting SPTIE | SPE requests TXI with the transmit buffer empty. A write of SPDR moves to the shift register at
//! once when it is idle (SPTEF again: TXI for the next frame), each finished frame fills the receive buffer (SPRF,
//! RXI), and when the last frame is out with nothing buffered the communication ends (CENDF, TEI). In SPI
//! operation SSL0 is driven active from the first frame and, with SSLKP, kept until SPE is cleared. With
//! SPCR2.SCKASE a frame waits before its last bit while the receive buffer is full.
//!
//! The registers and the order of the flags and events are here; the JavaScript class exchanges a frame with the
//! SPI parts of the circuit and draws it (objects of the session).

use crate::emu::periph::{soc, Model, Regs};
use std::cell::Cell;

const SPCR: u32 = 0x00;
const SSLP: u32 = 0x01;
const SPSR: u32 = 0x03;
const SPDR: u32 = 0x04;
const SPBR: u32 = 0x0a;
const SPCR2: u32 = 0x0f;
const SPCMD0: u32 = 0x10;
const SPCR3: u32 = 0x21;
const OVRF: u32 = 0x01;
const IDLNF: u32 = 0x02;
const SPTEF: u32 = 0x20;
const CENDF: u32 = 0x40;
const SPRF: u32 = 0x80;
const SPE: u32 = 0x40;
const SPTIE: u32 = 0x20;
const SPRIE: u32 = 0x80;
const SPEIE: u32 = 0x10;
const MSTR: u32 = 0x08;
const TXMD: u32 = 0x02;
const SPMS: u32 = 0x01;
const SCKASE: u32 = 0x10;

/// What the JavaScript class does for the model (`_face`).
const FACE_PCLKA: u32 = 0;
/// The event `a` is raised (`soc.raiseEvent`).
const FACE_RAISE: u32 = 1;
/// What the module drives on its pins may have changed (`soc.peripheralChanged`).
const FACE_CHANGED: u32 = 2;
/// The frame `a` of `b` bits is exchanged with the SPI parts and drawn: the answer is what came back.
const FACE_EXCHANGE: u32 = 3;
/// SSL0 is asserted (`a` 1) or negated: `selectSlave` of the JavaScript class.
const FACE_SELECT: u32 = 4;

/// The frame on its way.
#[derive(Clone, Copy, PartialEq)]
enum Frame {
    None,
    /// Its end is planned (the handle).
    Running(f64),
    /// RSPCK is stopped before its last bit, until the receive buffer is read.
    Held,
}

pub struct Rspi {
    /// The bytes of the block (the JavaScript class shows them as `r`).
    regs: Regs,
    channel: Cell<u32>,
    tx: Cell<Option<u32>>,
    rx_buf: Cell<u32>,
    frame: Cell<Frame>,
    /// What the frame on its way received, and the time of one of its bits (0 once it was held).
    frame_rx: Cell<u32>,
    frame_bit: Cell<f64>,
    ssl: Cell<bool>,
    frames: Cell<f64>,
}
impl Default for Rspi {
    fn default() -> Self {
        Self::new()
    }
}
impl Rspi {
    pub fn new() -> Rspi {
        Rspi {
            regs: Regs::new(0x40),
            channel: Cell::new(0),
            tx: Cell::new(None),
            rx_buf: Cell::new(0),
            frame: Cell::new(Frame::None),
            frame_rx: Cell::new(0),
            frame_bit: Cell::new(0.0),
            ssl: Cell::new(false),
            frames: Cell::new(0.0),
        }
    }
    fn r(&self, off: u32) -> u32 {
        if off >= 0x40 {
            return 0;
        }
        (self.regs.get(off & !3) >> ((off & 3) * 8)) & 0xff
    }
    fn set_r(&self, off: u32, v: u32) {
        if off >= 0x40 {
            return;
        }
        let (word, sh) = (off & !3, (off & 3) * 8);
        self.regs.set(
            word,
            (self.regs.get(word) & !(0xff << sh)) | ((v & 0xff) << sh),
        );
    }
    fn spcr(&self) -> u32 {
        self.r(SPCR)
    }
    fn spcmd(&self) -> u32 {
        self.r(SPCMD0) | (self.r(SPCMD0 + 1) << 8)
    }
    fn master(&self) -> bool {
        self.spcr() & MSTR != 0
    }
    /// SPB: 0100-0111 = 8 bits, 1000-1111 = 9-16 bits, 0000 = 20, 0001 = 24, 0010/0011 = 32.
    fn bits(&self) -> u32 {
        let spb = (self.spcmd() >> 8) & 15;
        if spb >= 8 {
            spb + 1
        } else if spb >= 4 {
            8
        } else {
            [20, 24, 32, 32][spb as usize]
        }
    }
    fn hz(&self) -> f64 {
        soc::face(FACE_PCLKA, 0.0, 0.0)
            / (2.0 * f64::from(self.r(SPBR) + 1) * f64::from(1u32 << ((self.spcmd() >> 2) & 3)))
    }
    /// + 0 RXI, 1 TXI, 2 IDLE, 3 ERI, 4 TEI of the channel (bsp_elc.h).
    fn raise(&self, k: u32) {
        let event = match self.channel.get() {
            0 => f64::from(0x1c4 + k),
            1 => f64::from(0x1c9 + k),
            _ => f64::NAN,
        };
        soc::face(FACE_RAISE, event, 0.0);
    }
    fn changed() {
        soc::face(FACE_CHANGED, 0.0, 0.0);
    }
    /// SSL0 is asserted or negated: through the JavaScript class's `selectSlave` (a test of built firmware watches
    /// it), which comes back to `set_ssl`.
    fn select_slave(&self, on: bool) {
        soc::face(FACE_SELECT, f64::from(u8::from(on)), 0.0);
    }
    fn set_ssl(&self, on: bool) {
        if self.ssl.get() == on {
            return;
        }
        self.ssl.set(on);
        Self::changed();
    }
    /// The level the module drives on RSPCK (`role` 0), MOSI (1) or SSL0 (2): -1 when it drives nothing.
    fn output(&self, role: u32) -> f64 {
        if !self.master() {
            return -1.0;
        }
        match role {
            0 => f64::from((self.spcmd() >> 1) & 1),
            1 => 0.0,
            2 if self.spcr() & SPMS == 0 => {
                let active = self.r(SSLP) & 1;
                f64::from(if self.ssl.get() { active } else { active ^ 1 })
            }
            _ => -1.0,
        }
    }
    fn cancel_frame(&self) {
        if let Frame::Running(handle) = self.frame.replace(Frame::None) {
            soc::cancel(handle);
        }
    }
    /// A byte of the block as a read sees it: SPSR shows IDLNF while a frame is on its way.
    fn byte(&self, off: u32) -> u32 {
        if off == SPSR {
            (self.r(SPSR) & !IDLNF)
                | if self.frame.get() == Frame::None {
                    0
                } else {
                    IDLNF
                }
        } else {
            self.r(off)
        }
    }
    fn peek(&self, off: u32, size: u32) -> u32 {
        if (SPDR..SPDR + 4).contains(&off) {
            return self.rx_buf.get();
        }
        (0..size).fold(0, |v, i| v | self.byte(off + i) << (8 * i))
    }
    fn write_byte(&self, off: u32, v: u32) {
        let old = self.r(off);
        if off == SPSR {
            // flags clear by writing 0
            self.set_r(
                SPSR,
                (old & (SPTEF | SPRF)) | (old & v & !(SPTEF | SPRF | IDLNF)),
            );
            return;
        }
        self.set_r(off, v);
        if off != SPCR {
            if off == SPCMD0 || off == SSLP {
                Self::changed();
            }
            return;
        }
        let both = SPE | SPTIE;
        if v & SPE == 0 {
            // SPE = 0 stops the module: the buffers empty and SSL is negated.
            self.cancel_frame();
            self.tx.set(None);
            self.set_r(SPSR, self.r(SPSR) | SPTEF);
            self.select_slave(false);
        } else if v & both == both && old & both != both && self.r(SPSR) & SPTEF != 0 {
            self.raise(1); // transmit buffer empty
        }
        if (v ^ old) & (SPE | MSTR | SPMS) != 0 {
            Self::changed();
        }
    }
    fn write_data(&self, value: u32) {
        if self.spcr() & SPE == 0 || !self.master() {
            return;
        }
        let bits = self.bits();
        self.tx.set(Some(if bits >= 32 {
            value
        } else {
            value & ((1 << bits) - 1)
        }));
        self.set_r(SPSR, self.r(SPSR) & !SPTEF);
        if self.frame.get() == Frame::None {
            self.start_frame();
        }
    }
    fn start_frame(&self) {
        // The buffer is empty only when the JavaScript class starts a frame by itself: nothing is sent then.
        let send = self.tx.take();
        self.set_r(SPSR, (self.r(SPSR) | SPTEF) & !CENDF);
        if self.spcr() & SPMS == 0 {
            self.select_slave(true);
        }
        if self.spcr() & SPTIE != 0 {
            self.raise(1); // the buffer moved to the shift register: TXI for the next frame
        }
        let bits = self.bits();
        let us = f64::from(bits) * 1e6 / self.hz();
        let rx = soc::face(
            FACE_EXCHANGE,
            send.map_or(f64::NAN, f64::from),
            f64::from(bits),
        );
        self.frame_rx.set(rx as u32);
        self.frame_bit.set(us / f64::from(bits));
        self.frame.set(Frame::Running(soc::after(us, 0, true)));
    }
    fn end_frame(&self, rx: u32, bit: f64) {
        self.frame.set(Frame::None);
        let spcr = self.spcr();
        // SPCR2.SCKASE: with the receive buffer still full the master stops RSPCK before the frame's last bit
        // instead of overrunning; the frame ends when SPDR has been read.
        if spcr & TXMD == 0
            && self.r(SPSR) & SPRF != 0
            && spcr & MSTR != 0
            && self.r(SPCR2) & SCKASE != 0
        {
            self.frame_rx.set(rx);
            self.frame_bit.set(bit);
            self.frame.set(Frame::Held);
            return;
        }
        self.frames.set(self.frames.get() + 1.0);
        if spcr & TXMD == 0 {
            if self.r(SPSR) & SPRF != 0 {
                self.set_r(SPSR, self.r(SPSR) | OVRF);
                if spcr & SPEIE != 0 {
                    self.raise(3);
                }
            } else {
                self.rx_buf.set(rx);
                self.set_r(SPSR, self.r(SPSR) | SPRF);
                if spcr & SPRIE != 0 {
                    self.raise(0);
                }
            }
        }
        if self.tx.get().is_some() {
            self.start_frame();
            return;
        }
        // Communication end: nothing left in the transmit buffer.
        self.set_r(SPSR, self.r(SPSR) | CENDF);
        if self.r(SPCR3) & 0x10 != 0 {
            self.raise(4);
        }
        if self.r(SPCR2) & 0x04 != 0 {
            self.raise(2);
        }
        if self.spcmd() & 0x80 == 0 {
            self.select_slave(false); // SSLKP = 0: SSL is negated after the transfer
        }
    }
}
impl Model for Rspi {
    fn regs(&self) -> &Regs {
        &self.regs
    }
    fn reset(&self) {
        self.cancel_frame();
        self.regs.clear();
        self.set_r(SPSR, SPTEF);
        self.set_r(SPBR, 0xff);
        self.set_r(SPCMD0, 0x0d);
        self.set_r(SPCMD0 + 1, 0x07);
        self.tx.set(None);
        self.rx_buf.set(0);
        self.ssl.set(false);
        self.frames.set(0.0);
    }
    /// The offset and size are those of the access.
    fn read_reg(&self, off: u32, size: u32, _shift: u32) -> u32 {
        if (SPDR..SPDR + 4).contains(&off) {
            self.set_r(SPSR, self.r(SPSR) & !SPRF);
            let value = match size {
                4 => self.rx_buf.get(),
                2 => self.rx_buf.get() & 0xffff,
                _ => self.rx_buf.get() & 0xff,
            };
            // RSPCK auto-stop: a frame held before its last bit goes on once the receive buffer is read (one bit
            // time).
            if self.frame.get() == Frame::Held {
                let bit = self.frame_bit.replace(0.0);
                self.frame.set(Frame::Running(soc::after(bit, 0, true)));
            }
            return value;
        }
        self.peek(off, size)
    }
    fn write_reg(&self, off: u32, v: u32, _mask: u32, size: u32) {
        if (SPDR..SPDR + 4).contains(&off) {
            self.write_data(match size {
                4 => v,
                2 => v & 0xffff,
                _ => v & 0xff,
            });
            return;
        }
        for i in 0..size {
            self.write_byte(off + i, (v >> (8 * i)) & 0xff);
        }
    }
    /// The frame on its way ends.
    fn event(&self, _n: u32) {
        self.end_frame(self.frame_rx.get(), self.frame_bit.get());
    }
    /// 0 the channel is `a`; 1 `bits()`; 2 `hz()`; 3 the level driven on RSPCK (`a` 0), MOSI (1) or SSL0 (2), -1
    /// for none; 4 `peek(a, b)`; 5 `selectSlave(a)`; 6 `writeData(a)`; 7 `startFrame()`; 8 `endFrame(a, b)`; 9 the
    /// frame to send (-1 none); 10 the receive buffer; 11 the frame on its way (0 none, 1 running, 2 held);
    /// 12 whether SSL0 is active; 13 the frames that ended; 14 `raise(a)`.
    fn call(&self, method: u32, a: f64, b: f64, _c: f64) -> f64 {
        match method {
            0 => self.channel.set(a as u32),
            1 => return f64::from(self.bits()),
            2 => return self.hz(),
            3 => return self.output(a as u32),
            4 => return f64::from(self.peek(a as u32, b as u32)),
            5 => self.set_ssl(a != 0.0),
            6 => self.write_data(a as u32),
            7 => self.start_frame(),
            8 => self.end_frame(a as u32, b),
            9 => return self.tx.get().map_or(-1.0, f64::from),
            10 => return f64::from(self.rx_buf.get()),
            11 => {
                return match self.frame.get() {
                    Frame::None => 0.0,
                    Frame::Running(_) => 1.0,
                    Frame::Held => 2.0,
                }
            }
            12 => return f64::from(u8::from(self.ssl.get())),
            13 => return self.frames.get(),
            _ => self.raise(a as u32),
        }
        0.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spi() -> Rspi {
        let s = Rspi::new();
        s.call(0, 1.0, 0.0, 0.0);
        s.reset();
        soc::mock::take(soc::FACE);
        s
    }

    #[test]
    fn the_frame_length_comes_from_spb() {
        let s = spi();
        assert_eq!(s.bits(), 8, "the reset SPCMD0");
        for (spb, bits) in [
            (0, 20),
            (1, 24),
            (2, 32),
            (3, 32),
            (4, 8),
            (7, 8),
            (8, 9),
            (15, 16),
        ] {
            s.write_reg(SPCMD0 + 1, spb, 0, 1);
            assert_eq!(s.bits(), bits);
        }
    }

    #[test]
    fn a_frame_fills_the_receive_buffer_and_ends_the_communication() {
        let s = spi();
        s.write_reg(SPCR, SPE | MSTR | SPRIE, 0, 1);
        soc::mock::take(soc::FACE);
        s.write_reg(SPDR, 0x1a5, 0, 4);
        assert_eq!(s.tx.get(), None, "the frame went to the shift register");
        assert_eq!(s.peek(SPSR, 1) & (IDLNF | SPTEF), IDLNF | SPTEF);
        let selected = |calls: Vec<(f64, f64, f64)>| -> Vec<f64> {
            calls
                .into_iter()
                .filter(|c| c.0 == f64::from(FACE_SELECT))
                .map(|c| c.1)
                .collect()
        };
        assert_eq!(
            selected(soc::mock::take(soc::FACE)),
            [1.0],
            "SSL0 is asserted from the first frame"
        );
        s.end_frame(0x5a, 1.0);
        assert_eq!((s.rx_buf.get(), s.frames.get()), (0x5a, 1.0));
        assert_eq!(s.r(SPSR) & (SPRF | CENDF), SPRF | CENDF);
        assert_eq!(s.read_reg(SPDR, 1, 0), 0x5a);
        assert_eq!(s.r(SPSR) & SPRF, 0);
        s.write_reg(SPCR, MSTR, 0, 1);
        assert_eq!(
            selected(soc::mock::take(soc::FACE)).last(),
            Some(&0.0),
            "SPE = 0 negates SSL0"
        );
        s.set_ssl(true);
        assert!(s.ssl.get());
    }

    #[test]
    fn a_frame_waits_before_its_last_bit_while_the_buffer_is_full() {
        let s = spi();
        s.write_reg(SPCR2, SCKASE, 0, 1);
        s.write_reg(SPCR, SPE | MSTR, 0, 1);
        s.set_r(SPSR, s.r(SPSR) | SPRF);
        s.end_frame(7, 2.5);
        assert!(s.frame.get() == Frame::Held);
        assert_eq!(s.frames.get(), 0.0);
        s.read_reg(SPDR, 1, 0);
        assert!(matches!(s.frame.get(), Frame::Running(_)));
        s.event(0);
        assert_eq!(
            (s.rx_buf.get(), s.frames.get()),
            (7, 1.0),
            "what the held frame received"
        );
    }
}
