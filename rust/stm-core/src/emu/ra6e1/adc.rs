//! RA6E1 ADC12 unit 0 (S12AD0): `src/emu/ra6e1/adc.js` before the move, as FSP r_adc drives it (ADCSR mode and
//! ADST, ADANSA channel mask, ADCER resolution / alignment, ADDRn results).
//!
//! Channels AN000-AN008, AN012, AN013 read the voltage the circuit puts on their pin, against VREFH0 = 3.3 V. A
//! single scan takes a microsecond per selected channel, then stores every result, clears ADST and raises
//! ADC0_SCAN_END. Continuous scan keeps ADST set: ADDRn reads the pin when read, and the scan end event repeats
//! only while something takes it.

use crate::emu::periph::{soc, Model, Regs};
use std::cell::Cell;

const ADCSR: u32 = 0x00;
const ADANSA0: u32 = 0x04;
const ADANSA1: u32 = 0x06;
const ADCER: u32 = 0x0e;
const ADSTRGR: u32 = 0x10;
const ADTSDR: u32 = 0x1a;
const ADOCDR: u32 = 0x1c;
const ADDR: u32 = 0x20;
const SIZE: u32 = 0x200;
const ADC0_SCAN_END: f64 = 352.0; // 0x160
const VREF: f64 = 3.3;
/// The channels that have a pin (BSP_FEATURE_ADC_UNIT_0_CHANNELS_MASK 0x31FF).
const CHANNELS: [u32; 11] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 12, 13];

/// What the JavaScript class does for the model (`_face`).
/// The voltage on the pin of the channel `a` (`soc.analogIn`).
const FACE_ANALOG: u32 = 0;
/// Whether something takes the event `a` (`soc.listens`).
const FACE_LISTENS: u32 = 1;
/// The event `a` is raised (`soc.raiseEvent`).
const FACE_RAISE: u32 = 2;

pub struct Adc12 {
    /// 16-bit registers, two to a word (the JavaScript class shows them as `r`).
    regs: Regs,
    scans: Cell<f64>,
    elc_scans: Cell<f64>,
    ev: Cell<f64>,
}
impl Default for Adc12 {
    fn default() -> Self {
        Self::new()
    }
}
impl Adc12 {
    pub fn new() -> Adc12 {
        Adc12 {
            regs: Regs::new(SIZE as usize),
            scans: Cell::new(0.0),
            elc_scans: Cell::new(0.0),
            ev: Cell::new(0.0),
        }
    }
    /// The 16-bit register at `off` (0 past the block).
    fn get(&self, off: u32) -> u32 {
        if off >= SIZE {
            return 0;
        }
        (self.regs.get(off & !3) >> ((off & 2) * 8)) & 0xffff
    }
    fn put(&self, off: u32, v: u32) {
        if off >= SIZE {
            return;
        }
        let (word, sh) = (off & !3, (off & 2) * 8);
        self.regs.set(
            word,
            (self.regs.get(word) & !(0xffff << sh)) | ((v & 0xffff) << sh),
        );
    }
    fn selected(&self) -> impl Iterator<Item = u32> + '_ {
        let m = self.get(ADANSA0) | (self.get(ADANSA1) << 16);
        CHANNELS.into_iter().filter(move |ch| m & (1 << ch) != 0)
    }
    fn continuous(&self) -> bool {
        (self.get(ADCSR) >> 13) & 3 == 2
    }
    fn bits(&self) -> u32 {
        [12, 10, 8, 12][((self.get(ADCER) >> 1) & 3) as usize]
    }
    /// A conversion result as ADDRn holds it (resolution, then right or left alignment).
    fn code(&self, ch: u32) -> u32 {
        let v = if CHANNELS.contains(&ch) {
            soc::face(FACE_ANALOG, f64::from(ch), 0.0)
        } else {
            0.0
        };
        let bits = self.bits();
        let max = f64::from((1u32 << bits) - 1);
        // `Math.round`; a voltage that is no number converts to 0.
        let n = ((v.max(0.0) / VREF * max + 0.5).floor()).clamp(0.0, max);
        let n = if n.is_nan() { 0 } else { n as u32 };
        if (self.get(ADCER) >> 15) & 1 != 0 {
            (n << (16 - bits)) & 0xffff
        } else {
            n
        }
    }
    fn scan_us(&self) -> f64 {
        (self.selected().count().max(1)) as f64
    }
    fn start(&self) {
        soc::cancel(self.ev.take());
        if self.continuous() && soc::face(FACE_LISTENS, ADC0_SCAN_END, 0.0) == 0.0 {
            return; // results are read live
        }
        let at = soc::now_us() + self.scan_us();
        self.ev.set(soc::at_us(at, 0));
    }
    /// An ELC link to ELC_PERIPHERAL_ADC0 (group A): with the hardware trigger enabled (ADCSR.TRGE, EXTRG 0) and
    /// ADSTRGR.TRSA = ELC_AD0 (09h) or ELC_AD0/AD1 (0Bh) the event starts a scan. A trigger during a scan is
    /// ignored.
    fn elc_trigger(&self) {
        let (csr, trsa) = (self.get(ADCSR), (self.get(ADSTRGR) >> 8) & 0x3f);
        if csr & 0x200 == 0
            || csr & 0x100 != 0
            || !(trsa == 0x09 || trsa == 0x0b)
            || csr & 0x8000 != 0
        {
            return;
        }
        self.put(ADCSR, csr | 0x8000);
        self.elc_scans.set(self.elc_scans.get() + 1.0);
        self.start();
    }
    fn read(&self, off: u32, size: u32) -> u32 {
        let word = off & !1;
        let mut v = self.get(word);
        if (ADDR..ADDR + 58).contains(&word) && self.continuous() && self.get(ADCSR) & 0x8000 != 0 {
            v = self.code((word - ADDR) >> 1);
            self.put(word, v);
        }
        if word == ADOCDR {
            v = 1464; // internal reference voltage (1.18 V typ.): round(1.18 / 3.3 * 4095)
        }
        if word == ADTSDR {
            v = 0x800;
        }
        match size {
            1 => (v >> ((off & 1) * 8)) & 0xff,
            4 => v | (self.read(word + 2, 2) << 16),
            _ => v,
        }
    }
    fn write(&self, off: u32, value: u32, size: u32) {
        if size == 4 {
            self.write(off, value & 0xffff, 2);
            self.write(off + 2, value >> 16, 2);
            return;
        }
        let word = off & !1;
        let old = self.get(word);
        let v = if size == 1 {
            if off & 1 != 0 {
                (old & 0xff) | ((value & 0xff) << 8)
            } else {
                (old & 0xff00) | (value & 0xff)
            }
        } else {
            value & 0xffff
        };
        self.put(word, v);
        if word == ADCSR {
            if v & 0x8000 != 0 && old & 0x8000 == 0 {
                self.start();
            } else if v & 0x8000 == 0 {
                soc::cancel(self.ev.take());
            }
        }
    }
}
impl Model for Adc12 {
    fn regs(&self) -> &Regs {
        &self.regs
    }
    fn reset(&self) {
        soc::cancel(self.ev.take());
        self.regs.clear();
        self.scans.set(0.0);
    }
    /// The offset and size are those of the access.
    fn read_reg(&self, off: u32, size: u32, _shift: u32) -> u32 {
        self.read(off, size)
    }
    fn write_reg(&self, off: u32, value: u32, _mask: u32, size: u32) {
        self.write(off, value, size);
    }
    /// The scan that was started ends.
    fn event(&self, _n: u32) {
        self.ev.set(0.0);
        self.scans.set(self.scans.get() + 1.0);
        let channels: Vec<u32> = self.selected().collect();
        for ch in channels {
            self.put(ADDR + ch * 2, self.code(ch));
        }
        if !self.continuous() {
            self.put(ADCSR, self.get(ADCSR) & !0x8000);
        }
        soc::face(FACE_RAISE, ADC0_SCAN_END, 0.0);
        if self.continuous() && self.get(ADCSR) & 0x8000 != 0 {
            self.start();
        }
    }
    /// 0 the channels selected, as a mask; 1 `continuous()`; 2 `bits()`; 3 `code(a)`; 4 `scanUs()`; 5 `start()`;
    /// 6 `elcTrigger('A')`; 7 the scans that ended; 8 those an ELC link started; 9 whether a scan end is planned;
    /// 10 `peek(a, b)`: a register as it is kept.
    fn call(&self, method: u32, a: f64, b: f64, _c: f64) -> f64 {
        let flag = |v: bool| f64::from(u8::from(v));
        match method {
            0 => f64::from(self.selected().fold(0u32, |m, ch| m | (1 << ch))),
            1 => flag(self.continuous()),
            2 => f64::from(self.bits()),
            3 => f64::from(self.code(if (0.0..4e9).contains(&a) {
                a as u32
            } else {
                u32::MAX
            })),
            4 => self.scan_us(),
            5 => {
                self.start();
                0.0
            }
            6 => {
                self.elc_trigger();
                0.0
            }
            7 => self.scans.get(),
            8 => self.elc_scans.get(),
            9 => flag(self.ev.get() != 0.0),
            _ => {
                let off = a as u32;
                let v = self.get(off & !1);
                f64::from(if b == 1.0 {
                    (v >> ((off & 1) * 8)) & 0xff
                } else {
                    v
                })
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_registers_are_half_words_that_bytes_and_words_reach() {
        let a = Adc12::new();
        a.reset();
        a.write(ADANSA0, 0x0003_1005, 4);
        assert_eq!((a.get(ADANSA0), a.get(ADANSA1)), (0x1005, 0x0003));
        assert_eq!(a.selected().collect::<Vec<_>>(), [0, 2, 12]);
        a.write(ADCER + 1, 0x80, 1);
        assert_eq!(a.get(ADCER), 0x8000);
        assert_eq!(a.read(ADANSA0, 4), 0x0003_1005);
        assert_eq!(a.read(ADANSA0 + 1, 1), 0x10);
        assert_eq!((a.read(ADOCDR, 2), a.read(ADTSDR, 2)), (1464, 0x800));
        assert_eq!(a.read(0x1fe, 4), 0, "the word past the block reads 0");
    }

    #[test]
    fn a_result_follows_the_resolution_and_the_alignment() {
        let a = Adc12::new();
        a.reset();
        assert_eq!((a.bits(), a.code(0)), (12, 0), "the mock pin is at 0 V");
        a.write(ADCER, 0x8004, 2);
        assert_eq!(a.bits(), 8);
        assert_eq!(a.scan_us(), 1.0, "no channel: one microsecond");
    }
}
