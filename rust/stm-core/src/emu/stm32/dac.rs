//! DAC1 with two 12-bit channels (RM0390 14): OUT1 on PA4, OUT2 on PA5, VREF+ = 3.3 V (`src/emu/stm32f446/dac.js`
//! before the move).
//! CR holds per channel (channel 2 shifted by 16): EN 0, BOFF 1, TEN 2, TSEL 5:3, WAVE 7:6, MAMP 11:8, DMAEN 12.
//! Data written to a DHR register reaches DOR (and the pin) at once without a trigger (TEN = 0), or at the selected
//! trigger: TIM6/8/7/5/2/4 TRGO, EXTI line 9 or SWTRIGR. A triggered conversion may add the noise (LFSR) or triangle
//! wave and asks DMA (DAC1 = DMA1 stream 5, DAC2 = stream 6, channel 7) for the next DHR value.

use crate::emu::periph::{bit, field, soc, Model, Regs};
use std::cell::Cell;

/// The triggers TSEL selects, by its value (`emu_stm32_tables.dacTsel`).
pub const TSEL: [&str; 8] = [
    "TIM6_TRGO",
    "TIM8_TRGO",
    "TIM7_TRGO",
    "TIM5_TRGO",
    "TIM2_TRGO",
    "TIM4_TRGO",
    "EXTI9",
    "SWTRIG",
];

struct Config {
    en: bool,
    ten: bool,
    tsel: u32,
    wave: u32,
    mamp: u32,
    dmaen: bool,
}
pub struct Dac {
    regs: Regs,
    dhr: [Cell<u32>; 2],
    dor: [Cell<u32>; 2],
    lfsr: [Cell<u32>; 2],
    /// The triangle counter of a channel and whether it goes up.
    tri: [Cell<(i32, bool)>; 2],
}
impl Default for Dac {
    fn default() -> Self {
        Self::new()
    }
}
impl Dac {
    pub fn new() -> Dac {
        Dac {
            regs: Regs::new(0x400),
            dhr: [Cell::new(0), Cell::new(0)],
            dor: [Cell::new(0), Cell::new(0)],
            lfsr: [Cell::new(0xaaa), Cell::new(0xaaa)],
            tri: [Cell::new((0, true)), Cell::new((0, true))],
        }
    }
    fn cfg(&self, ch: usize) -> Config {
        let cr = self.regs.get(0) >> (16 * ch as u32);
        Config {
            en: bit(cr, 0) != 0,
            ten: bit(cr, 2) != 0,
            tsel: field(cr, 3, 3),
            wave: field(cr, 6, 2),
            mamp: field(cr, 8, 4),
            dmaen: bit(cr, 12) != 0,
        }
    }
    /// The pins of the two channels are published again.
    fn publish(&self) {
        soc::gpio_publish(0, (1 << 4) | (1 << 5));
    }
    fn load(&self, ch: usize, val: u32, stored: Option<(u32, u32)>) {
        if let Some((off, raw)) = stored {
            self.regs.set(off, raw);
        }
        self.dhr[ch].set(val);
        let c = self.cfg(ch);
        if c.en && !c.ten {
            self.dor[ch].set(val);
            self.publish();
        }
    }
    fn convert(&self, ch: usize) {
        let c = self.cfg(ch);
        let mask = (1i32 << (c.mamp + 1)) - 1;
        let mut v = self.dhr[ch].get() as i32;
        if c.wave == 1 {
            // 12-bit LFSR X^12 + X^6 + X^4 + X + 1, preloaded with 0xAAA; MAMP unmasks bits 0..n.
            let l = self.lfsr[ch].get();
            let fb = ((l >> 11) ^ (l >> 5) ^ (l >> 3) ^ l) & 1;
            let next = ((l << 1) | fb) & 0xfff;
            self.lfsr[ch].set(next);
            v = (v + (next as i32 & mask)).min(0xfff);
        } else if c.wave >= 2 {
            // Triangle: a counter added to DHR goes 0 → 2^(n+1)-1 → 0, one step per trigger.
            let (mut t, mut up) = self.tri[ch].get();
            v = (v + t).min(0xfff);
            if up {
                if t >= mask {
                    up = false;
                    t -= 1;
                } else {
                    t += 1;
                }
            } else if t <= 0 {
                up = true;
                t += 1;
            } else {
                t -= 1;
            }
            self.tri[ch].set((t, up));
        }
        self.dor[ch].set(v as u32);
        self.publish();
        if c.dmaen {
            soc::defer(ch as u32);
        }
    }
    fn selected(&self, ch: usize, tsel: f64) -> bool {
        let c = self.cfg(ch);
        c.en && c.ten && f64::from(c.tsel) == tsel
    }
}
impl Model for Dac {
    fn regs(&self) -> &Regs {
        &self.regs
    }
    fn reset(&self) {
        self.regs.clear();
        for ch in 0..2 {
            self.dhr[ch].set(0);
            self.dor[ch].set(0);
            self.lfsr[ch].set(0xaaa);
            self.tri[ch].set((0, true));
        }
        self.publish();
    }
    fn read_reg(&self, off: u32, _size: u32, _shift: u32) -> u32 {
        match off {
            0x2c => self.dor[0].get(),
            0x30 => self.dor[1].get(),
            _ => self.regs.get(off),
        }
    }
    fn write_reg(&self, off: u32, value: u32, mask: u32, _size: u32) {
        let r = &self.regs;
        let v = r.merge(off, value, mask);
        match off {
            0x00 => {
                let old = r.get(0);
                r.set(0, v & 0x3fff_3fff);
                for ch in 0..2usize {
                    if bit(v, 16 * ch as u32) != 0 && bit(old, 16 * ch as u32) == 0 {
                        self.tri[ch].set((0, true));
                        if !self.cfg(ch).ten {
                            self.dor[ch].set(self.dhr[ch].get());
                        }
                    }
                }
                self.publish();
                soc::triggers_changed();
            }
            // SWTRIGR clears itself
            0x04 => {
                for ch in 0..2usize {
                    let c = self.cfg(ch);
                    if bit(v, ch as u32) != 0 && c.en && c.ten && c.tsel == 7 {
                        self.convert(ch);
                    }
                }
            }
            0x08 => self.load(0, v & 0xfff, Some((off, v))), // DHR12R1
            0x0c => self.load(0, (v >> 4) & 0xfff, Some((off, v))), // DHR12L1
            0x10 => self.load(0, (v & 0xff) << 4, Some((off, v))), // DHR8R1
            0x14 => self.load(1, v & 0xfff, Some((off, v))), // DHR12R2
            0x18 => self.load(1, (v >> 4) & 0xfff, Some((off, v))), // DHR12L2
            0x1c => self.load(1, (v & 0xff) << 4, Some((off, v))), // DHR8R2
            // DHR12RD, DHR12LD, DHR8RD: both channels
            0x20 => {
                self.load(0, v & 0xfff, Some((off, v)));
                self.load(1, (v >> 16) & 0xfff, None);
            }
            0x24 => {
                self.load(0, (v >> 4) & 0xfff, Some((off, v)));
                self.load(1, (v >> 20) & 0xfff, None);
            }
            0x28 => {
                self.load(0, (v & 0xff) << 4, Some((off, v)));
                self.load(1, ((v >> 8) & 0xff) << 4, None);
            }
            // DMAUDR flags: write 1 to clear
            0x34 => r.set(0x34, r.get(0x34) & !v),
            _ => r.set(off, v),
        }
    }
    /// The DMA request of a channel, after its conversion.
    fn event(&self, n: u32) {
        soc::dma_pulse_named(if n != 0 { "DAC2" } else { "DAC1" });
    }
    /// 0: `trigger(name)` with the name as its TSEL value; 1: `wants(name)`; 2: `output(pin)` of a channel (NaN:
    /// not driven by the DAC).
    fn call(&self, method: u32, a: f64, _b: f64, _c: f64) -> f64 {
        match method {
            0 => {
                for ch in 0..2 {
                    if self.selected(ch, a) {
                        self.convert(ch);
                    }
                }
                0.0
            }
            1 => f64::from(u8::from((0..2).any(|ch| self.selected(ch, a)))),
            _ => {
                let ch = a as usize;
                if ch < 2 && self.cfg(ch).en {
                    f64::from(self.dor[ch].get()) / 4095.0 * 3.3
                } else {
                    f64::NAN
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn data_reaches_the_output_at_once_without_a_trigger() {
        let d = Dac::new();
        d.reset();
        d.write_reg(0x00, 1, u32::MAX, 4);
        d.write_reg(0x08, 0x800, u32::MAX, 4);
        assert_eq!(d.read_reg(0x2c, 4, 0), 0x800);
        assert_eq!(d.call(2, 0.0, 0.0, 0.0), 2048.0 / 4095.0 * 3.3);
        assert!(d.call(2, 1.0, 0.0, 0.0).is_nan(), "channel 2 is off");
    }
    #[test]
    fn a_software_trigger_steps_the_triangle() {
        let d = Dac::new();
        d.reset();
        // EN, TEN, TSEL = software, WAVE = triangle, MAMP = 1 (amplitude 3)
        d.write_reg(0x00, 1 | 4 | (7 << 3) | (2 << 6) | (1 << 8), u32::MAX, 4);
        d.write_reg(0x08, 100, u32::MAX, 4);
        let mut seen = Vec::new();
        for _ in 0..8 {
            d.write_reg(0x04, 1, u32::MAX, 4);
            seen.push(d.read_reg(0x2c, 4, 0));
        }
        assert_eq!(seen, [100, 101, 102, 103, 102, 101, 100, 101]);
    }
}
