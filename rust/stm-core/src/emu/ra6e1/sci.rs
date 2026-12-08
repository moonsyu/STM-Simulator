//! RA6E1 SCI in asynchronous mode (UART) and as a simple SPI master: `src/emu/ra6e1/sci.js` before the move, as
//! FSP's r_sci_uart and r_sci_spi drive it without FIFO or DTC: SMR (CHR, PE/PM, STOP, CKS, CM), BRR, SEMR (ABCS,
//! ABCSE, BGDM, BRME), MDDR, SCR (TIE, RIE, TE, RE, TEIE), SSR (TDRE, RDRF, ORER, FER, PER, TEND), TDR/RDR, SPMR.
//! TXI is requested when TDR moves to the shift register, TEI when the last frame has gone (TEND with TEIE), RXI
//! when RDR fills, ERI on errors.
//!
//! The registers and the order of the flags and events are here. The JavaScript class draws a frame on the TXD
//! pin's signal line, reads the lines that drive RXD (its receiver), and exchanges a byte with the SPI parts of the
//! circuit: those are objects of the session.

use crate::emu::periph::{soc, Model, Regs};
use std::cell::Cell;

const SMR: u32 = 0x00;
const BRR: u32 = 0x01;
const SCR: u32 = 0x02;
const TDR: u32 = 0x03;
const SSR: u32 = 0x04;
const RDR: u32 = 0x05;
const SCMR: u32 = 0x06;
const SEMR: u32 = 0x07;
const SPMR: u32 = 0x0d;
const MDDR: u32 = 0x12;
const TDRE: u32 = 0x80;
const RDRF: u32 = 0x40;
const ORER: u32 = 0x20;
const FER: u32 = 0x10;
const PER: u32 = 0x08;
const TEND: u32 = 0x04;

/// What the JavaScript class does for the model (`_face`).
const FACE_PCLKA: u32 = 0;
/// The event `a` is raised (`soc.raiseEvent`).
const FACE_RAISE: u32 = 1;
/// What the module drives on its pins may have changed (`soc.peripheralChanged`).
const FACE_CHANGED: u32 = 2;
/// The receiver starts to look at the RXD line.
const FACE_RECEIVER: u32 = 3;
/// A byte was received (`a` 0) or sent (`a` 1): `b` (`soc.uartEvent`).
const FACE_UART: u32 = 4;
/// The frame `a` (data and parity bit) is drawn on the TXD pins: the answer is when it ends.
const FACE_FRAME: u32 = 5;
/// The byte `a` is exchanged with the SPI parts and drawn: the answer is the byte that came back.
const FACE_EXCHANGE: u32 = 6;

const EV_TX: u32 = 0;
const EV_SYNC: u32 = 1;

pub struct Sci {
    /// The bytes of the block (the JavaScript class shows them as `r`).
    regs: Regs,
    channel: Cell<u32>,
    tx_busy: Cell<bool>,
    tx_pending: Cell<Option<u32>>,
    tx_event: Cell<f64>,
    /// What the frame on its way carries: the data sent, and for a simple SPI frame the byte that came back.
    sent: Cell<u32>,
    came: Cell<u32>,
    rdr: Cell<u32>,
    /// The byte in RDR the session has not been told of yet (kept through a reset, as it was).
    last_rx: Cell<Option<u32>>,
    stats: [Cell<f64>; 2],
}
impl Default for Sci {
    fn default() -> Self {
        Self::new()
    }
}
impl Sci {
    pub fn new() -> Sci {
        Sci {
            regs: Regs::new(0x40),
            channel: Cell::new(0),
            tx_busy: Cell::new(false),
            tx_pending: Cell::new(None),
            tx_event: Cell::new(0.0),
            sent: Cell::new(0),
            came: Cell::new(0),
            rdr: Cell::new(0),
            last_rx: Cell::new(None),
            stats: Default::default(),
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
    fn ssr_set(&self, bits: u32) {
        self.set_r(SSR, self.r(SSR) | bits);
    }
    fn scr(&self) -> u32 {
        self.r(SCR)
    }
    fn tx_enabled(&self) -> bool {
        self.scr() & 0x20 != 0
    }
    fn rx_enabled(&self) -> bool {
        self.scr() & 0x10 != 0
    }
    fn pclka() -> f64 {
        soc::face(FACE_PCLKA, 0.0, 0.0)
    }
    /// Asynchronous baud: PCLKA / (C x 2^(2n-1) x (N+1)), C = 64 (ABCS = BGDM = 0), 32 with one, 16 with both, 12
    /// with ABCSE; BRME scales by MDDR / 256.
    fn baud(&self) -> f64 {
        let (n, big_n, semr) = (self.r(SMR) & 3, self.r(BRR), self.r(SEMR));
        let (abcs, bgdm, abcse) = ((semr >> 4) & 1, (semr >> 6) & 1, (semr >> 3) & 1);
        let c = if abcse != 0 {
            12.0
        } else {
            f64::from(64u32 >> (abcs + bgdm))
        };
        let mut b = Self::pclka() / (c * 2f64.powi(2 * n as i32 - 1) * f64::from(big_n + 1));
        if (semr >> 2) & 1 != 0 {
            b *= f64::from(self.r(MDDR)) / 256.0;
        }
        b
    }
    fn data_bits(&self) -> u32 {
        if self.r(SMR) & 0x40 != 0 {
            7
        } else {
            8
        }
    }
    /// 0 none, 1 even, 2 odd.
    fn parity(&self) -> u32 {
        let smr = self.r(SMR);
        if smr & 0x20 == 0 {
            0
        } else if smr & 0x10 != 0 {
            2
        } else {
            1
        }
    }
    fn stop_bits(&self) -> u32 {
        if self.r(SMR) & 0x08 != 0 {
            2
        } else {
            1
        }
    }
    fn frame_bits(&self) -> u32 {
        self.data_bits() + u32::from(self.parity() != 0)
    }
    fn frame_us(&self) -> f64 {
        let b = self.baud();
        // `b ? … : 0`: no baud, or none that is a number.
        if b == 0.0 || b.is_nan() {
            0.0
        } else {
            f64::from(1 + self.frame_bits() + self.stop_bits()) * 1e6 / b
        }
    }
    fn sync(&self) -> bool {
        self.r(SMR) & 0x80 != 0
    }
    fn sync_hz(&self) -> f64 {
        let mut hz = Self::pclka()
            / (4.0 * 4f64.powi((self.r(SMR) & 3) as i32) * f64::from(self.r(BRR) + 1));
        if (self.r(SEMR) >> 2) & 1 != 0 {
            hz *= f64::from(self.r(MDDR)) / 256.0;
        }
        hz
    }
    /// r_sci_spi: CPHA = 0 is CKPH = 1 with CKPOL = CPOL; CPHA = 1 is CKPH = 0 with CKPOL = !CPOL. The answer is
    /// (cpha, cpol, LSB first).
    fn spi_mode(&self) -> (u32, u32, bool) {
        let spmr = self.r(SPMR);
        let (ckph, ckpol) = ((spmr >> 7) & 1, (spmr >> 6) & 1);
        (
            u32::from(ckph == 0),
            if ckph != 0 { ckpol } else { ckpol ^ 1 },
            (self.r(SCMR) >> 3) & 1 == 0,
        )
    }
    /// 0 RXI, 1 TXI, 2 TEI, 3 ERI of the channel (bsp_elc.h).
    fn raise(&self, k: u32) {
        let base = match self.channel.get() {
            0 => 0x180,
            1 => 0x186,
            2 => 0x18c,
            3 => 0x192,
            4 => 0x198,
            9 => 0x1b6,
            _ => {
                soc::face(FACE_RAISE, f64::NAN, 0.0);
                return;
            }
        };
        soc::face(FACE_RAISE, f64::from(base + k), 0.0);
    }
    /// The level the module drives on TXD (`role` 0) or SCK (1): -1 when it drives nothing.
    fn output(&self, role: u32) -> f64 {
        if role == 0 && self.tx_enabled() {
            return 1.0;
        }
        // Clock synchronous mode with the internal clock (CKE = 0x): SCK idles at the SPI clock polarity.
        if role == 1 && self.sync() && self.r(SCR) & 0x02 == 0 {
            return f64::from(self.spi_mode().1);
        }
        -1.0
    }
    fn start_sync(&self) {
        if self.tx_busy.get() {
            return;
        }
        let Some(data) = self.tx_pending.take() else {
            return;
        };
        self.ssr_set(TDRE);
        self.tx_busy.set(true);
        if self.scr() & 0x80 != 0 {
            self.raise(1);
        }
        let (us, t0) = (8e6 / self.sync_hz(), soc::now_us());
        self.came
            .set(soc::face(FACE_EXCHANGE, f64::from(data), 0.0) as u32);
        self.tx_event.set(soc::at_us(t0 + us, EV_SYNC));
    }
    fn start_tx(&self) {
        if self.tx_busy.get() {
            return;
        }
        let Some(data) = self.tx_pending.take() else {
            return;
        };
        let n = self.data_bits();
        self.ssr_set(TDRE);
        self.tx_busy.set(true);
        let mut frame = data & ((1 << n) - 1);
        if self.parity() != 0 {
            let ones = frame.count_ones() & 1;
            frame |= (if self.parity() == 1 { ones } else { ones ^ 1 }) << n;
        }
        let end = soc::face(FACE_FRAME, f64::from(frame), 0.0);
        if self.scr() & 0x80 != 0 {
            self.raise(1); // TDR → shift register: TXI
        }
        self.sent.set(data);
        self.tx_event.set(soc::at_us(end, EV_TX));
    }
    fn write_tdr(&self, data: u32) {
        if !self.tx_enabled() {
            return;
        }
        self.set_r(SSR, self.r(SSR) & !(TDRE | TEND));
        self.tx_pending.set(Some(data));
        if self.sync() {
            self.start_sync();
        } else {
            self.start_tx();
        }
    }
    fn read_rdr(&self) -> u32 {
        self.set_r(SSR, self.r(SSR) & !RDRF);
        if self.last_rx.get().is_some() && !self.sync() {
            soc::face(FACE_UART, 0.0, f64::from(self.rdr.get() & 0xff));
            self.last_rx.set(None);
        }
        self.rdr.get()
    }
    /// The end of a frame: the transmitter is free, the next byte goes or the line is idle (TEND, TEI).
    fn frame_done(&self, sync: bool) {
        if self.tx_pending.get().is_some() {
            if sync {
                self.start_sync();
            } else {
                self.start_tx();
            }
        } else {
            self.ssr_set(TEND);
            if self.scr() & 0x04 != 0 {
                self.raise(2);
            }
        }
    }
    fn received(&self, value: u32, framing: bool, parity: bool) {
        if !self.rx_enabled() || self.sync() {
            return;
        }
        self.stats[1].set(self.stats[1].get() + 1.0);
        if self.r(SSR) & RDRF != 0 {
            self.ssr_set(ORER);
            if self.scr() & 0x40 != 0 {
                self.raise(3);
            }
            return;
        }
        self.rdr.set(value & 0xff);
        self.last_rx.set(Some(value & 0xff));
        if framing {
            self.ssr_set(FER);
        }
        if parity {
            self.ssr_set(PER);
        }
        self.ssr_set(RDRF);
        if self.scr() & 0x40 != 0 {
            self.raise(if framing || parity { 3 } else { 0 });
        }
    }
}
impl Model for Sci {
    fn regs(&self) -> &Regs {
        &self.regs
    }
    fn reset(&self) {
        self.regs.clear();
        self.set_r(SSR, TDRE | TEND);
        self.set_r(BRR, 0xff);
        self.set_r(MDDR, 0xff);
        self.tx_busy.set(false);
        self.tx_pending.set(None);
        soc::cancel(self.tx_event.take());
        self.rdr.set(0);
        for s in &self.stats {
            s.set(0.0);
        }
    }
    /// The offset and size are those of the access.
    fn read_reg(&self, off: u32, size: u32, _shift: u32) -> u32 {
        if size != 1 {
            return match off {
                0x10 => self.read_rdr(),
                0x0e => 0,
                _ => self.r(off) | (self.r(off + 1) << 8),
            };
        }
        if off == RDR {
            return self.read_rdr();
        }
        self.r(off)
    }
    fn write_reg(&self, off: u32, v: u32, _mask: u32, size: u32) {
        if size == 2 && off == 0x0e {
            self.write_tdr(v & 0x1ff);
            return;
        }
        if size != 1 {
            self.set_r(off, v & 0xff);
            self.set_r(off + 1, (v >> 8) & 0xff);
            return;
        }
        let old = self.r(off);
        match off {
            TDR => self.write_tdr(v & 0xff),
            SSR => {
                // error flags and RDRF clear by writing 0 (TDRE/TEND are read-only in this mode)
                let clearable = RDRF | ORER | FER | PER;
                self.set_r(SSR, (old & !clearable) | (old & v & clearable));
            }
            SCR => {
                self.set_r(SCR, v & 0xff);
                if self.rx_enabled() && old & 0x10 == 0 && !self.sync() {
                    soc::face(FACE_RECEIVER, 0.0, 0.0);
                }
                if !self.tx_enabled() {
                    self.ssr_set(TDRE | TEND);
                    self.tx_pending.set(None);
                }
                let idle = self.tx_pending.get().is_none();
                // Clock synchronous mode: TE and TIE set by one write request TXI with TDR empty.
                if self.sync()
                    && v & 0xa0 == 0xa0
                    && old & 0xa0 != 0xa0
                    && self.r(SSR) & TDRE != 0
                    && idle
                {
                    self.raise(1);
                }
                // TEIE set after the last frame has gone requests TEI at once.
                if v & 0x04 != 0
                    && old & 0x04 == 0
                    && self.r(SSR) & TEND != 0
                    && self.tx_enabled()
                    && !self.tx_busy.get()
                    && self.tx_pending.get().is_none()
                {
                    self.raise(2);
                }
                if v & 0x30 != old & 0x30 {
                    soc::face(FACE_CHANGED, 0.0, 0.0);
                }
            }
            _ => {
                self.set_r(off, v & 0xff);
                if (off == SMR || off == SPMR) && old != self.r(off) {
                    soc::face(FACE_CHANGED, 0.0, 0.0);
                }
            }
        }
    }
    fn event(&self, n: u32) {
        self.tx_event.set(0.0);
        self.tx_busy.set(false);
        self.stats[0].set(self.stats[0].get() + 1.0);
        if n == EV_TX {
            soc::face(FACE_UART, 1.0, f64::from(self.sent.get() & 0xff));
            self.frame_done(false);
            return;
        }
        if self.rx_enabled() {
            if self.r(SSR) & RDRF != 0 {
                self.ssr_set(ORER);
                if self.scr() & 0x40 != 0 {
                    self.raise(3);
                }
            } else {
                self.rdr.set(self.came.get());
                self.ssr_set(RDRF);
                if self.scr() & 0x40 != 0 {
                    self.raise(0);
                }
            }
        }
        self.frame_done(true);
    }
    /// 0 the channel is `a`; 1 `baud()`; 2 `dataBits()`; 3 the parity (0 none, 1 even, 2 odd); 4 `stopBits()`;
    /// 5 `frameBits()`; 6 `frameUs()`; 7 `sync()`; 8 `syncHz()`; 9 the SPI mode (bit 0 CPHA, bit 1 CPOL, bit 2 LSB
    /// first); 10 the level driven on TXD (`a` 0) or SCK (1), -1 for none; 11 a frame was received: `a` its value,
    /// `b` bit 0 a framing error, bit 1 a parity error; 12 `writeTdr(a)`; 13 `readRdr()`; 14 `peek(a)`;
    /// 15 `startTx()`; 16 `startSync()`; 17 whether a frame is on its way; 18 the byte waiting in TDR (-1 none);
    /// 19 whether its end is planned; 20 RDR; 21 22 the frames sent / received; 23 the byte in RDR the session
    /// was not told of (-1 none); 24 `event(a)`.
    fn call(&self, method: u32, a: f64, b: f64, _c: f64) -> f64 {
        let flag = |v: bool| f64::from(u8::from(v));
        match method {
            0 => self.channel.set(a as u32),
            1 => return self.baud(),
            2 => return f64::from(self.data_bits()),
            3 => return f64::from(self.parity()),
            4 => return f64::from(self.stop_bits()),
            5 => return f64::from(self.frame_bits()),
            6 => return self.frame_us(),
            7 => return flag(self.sync()),
            8 => return self.sync_hz(),
            9 => {
                let (cpha, cpol, lsb) = self.spi_mode();
                return f64::from(cpha | cpol << 1 | u32::from(lsb) << 2);
            }
            10 => return self.output(a as u32),
            11 => self.received(a as u32, b as u32 & 1 != 0, b as u32 & 2 != 0),
            12 => self.write_tdr(a as u32),
            13 => return f64::from(self.read_rdr()),
            14 => {
                let off = a as u32;
                return f64::from(if off == RDR {
                    self.rdr.get()
                } else {
                    self.r(off)
                });
            }
            15 => self.start_tx(),
            16 => self.start_sync(),
            17 => return flag(self.tx_busy.get()),
            18 => return self.tx_pending.get().map_or(-1.0, f64::from),
            19 => return flag(self.tx_event.get() != 0.0),
            20 => return f64::from(self.rdr.get()),
            21 | 22 => return self.stats[method as usize - 21].get(),
            23 => return self.last_rx.get().map_or(-1.0, f64::from),
            _ => self.raise(a as u32),
        }
        0.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sci() -> Sci {
        let s = Sci::new();
        s.call(0, 9.0, 0.0, 0.0);
        s.reset();
        soc::mock::take(soc::FACE);
        s
    }

    #[test]
    fn the_frame_follows_smr() {
        let s = sci();
        assert_eq!(
            (s.data_bits(), s.parity(), s.stop_bits(), s.frame_bits()),
            (8, 0, 1, 8)
        );
        s.write_reg(SMR, 0x40 | 0x20 | 0x10 | 0x08, 0, 1);
        assert_eq!(
            (s.data_bits(), s.parity(), s.stop_bits(), s.frame_bits()),
            (7, 2, 2, 8)
        );
        assert_eq!(s.spi_mode(), (1, 1, true), "the reset SPMR and SCMR");
    }

    #[test]
    fn a_received_byte_fills_rdr_once_and_overruns_after() {
        let s = sci();
        s.write_reg(SCR, 0x50, 0, 1); // RE, RIE
        soc::mock::take(soc::FACE);
        s.received(0x141, false, false);
        assert_eq!((s.rdr.get(), s.r(SSR) & RDRF), (0x41, RDRF));
        s.received(0x42, false, false);
        assert_eq!(s.r(SSR) & ORER, ORER);
        let raised: Vec<f64> = soc::mock::take(soc::FACE)
            .into_iter()
            .filter(|c| c.0 == f64::from(FACE_RAISE))
            .map(|c| c.1)
            .collect();
        assert_eq!(raised, [438.0, 441.0], "RXI then ERI of SCI9");
        assert_eq!(s.read_reg(RDR, 1, 0), 0x41);
        assert_eq!(s.r(SSR) & RDRF, 0);
        s.write_reg(SSR, 0, 0, 1);
        assert_eq!(
            s.r(SSR),
            TDRE | TEND,
            "the error clears, TDRE and TEND stay"
        );
    }

    #[test]
    fn a_byte_is_sent_only_while_the_transmitter_is_on() {
        let s = sci();
        s.write_reg(TDR, 0x55, 0, 1);
        assert_eq!(s.tx_pending.get(), None);
        s.write_reg(SCR, 0x20, 0, 1);
        s.write_reg(TDR, 0x55, 0, 1);
        assert!(s.tx_busy.get());
        assert_eq!(
            s.r(SSR) & (TDRE | TEND),
            TDRE,
            "the byte went to the shift register"
        );
        s.event(EV_TX);
        assert_eq!((s.r(SSR) & TEND, s.stats[0].get()), (TEND, 1.0));
    }
}
