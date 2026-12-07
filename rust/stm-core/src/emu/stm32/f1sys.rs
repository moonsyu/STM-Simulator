//! The system blocks of the STM32F103 that differ from the F446's (`Afio`, `FlashF1`, `DbgmcuF1` and `PwrF1` of
//! `src/emu/stm32f103/gpio.js` before the move).

use crate::emu::periph::{bit, field, named, soc, Model, Regs};
use std::cell::RefCell;

/// AFIO (RM0008 9.4): MAPR selects pin remaps, EXTICR1..4 the port of each EXTI line.
/// Stands in for the F4 SYSCFG so the shared EXTI model finds the routing (`extiPort`).
pub struct Afio {
    regs: Regs,
}
impl Default for Afio {
    fn default() -> Self {
        Self::new()
    }
}
impl Afio {
    pub fn new() -> Afio {
        Afio {
            regs: Regs::new(0x400),
        }
    }
}
impl Model for Afio {
    fn regs(&self) -> &Regs {
        &self.regs
    }
    fn reset(&self) {
        self.regs.clear();
    }
    fn write_reg(&self, off: u32, value: u32, mask: u32, _size: u32) {
        let r = &self.regs;
        let v = r.merge(off, value, mask);
        if off == 0x04 {
            let old = r.get(4);
            r.set(4, v & !0x0700_0000); // SWJ_CFG is write-only
            if (old ^ r.get(4)) & 0x0000_ffff != 0 {
                soc::remapped();
            }
            return;
        }
        r.set(off, v);
        if (0x08..=0x14).contains(&off) {
            soc::exti_routing_changed();
        }
    }
    /// 0: `extiPort(n)`.
    fn call(&self, _method: u32, a: f64, _b: f64, _c: f64) -> f64 {
        let n = a as u32;
        f64::from(field(self.regs.get(0x08 + (n >> 2) * 4), (n & 3) * 4, 4))
    }
}

/// FLASH interface (RM0008 3.3.3): ACR latency / prefetch; programming of the array is not modeled.
pub struct FlashF1 {
    regs: Regs,
    keys: RefCell<Vec<u32>>,
}
impl Default for FlashF1 {
    fn default() -> Self {
        Self::new()
    }
}
impl FlashF1 {
    pub fn new() -> FlashF1 {
        FlashF1 {
            regs: Regs::new(0x400),
            keys: RefCell::new(Vec::new()),
        }
    }
}
impl Model for FlashF1 {
    fn regs(&self) -> &Regs {
        &self.regs
    }
    fn reset(&self) {
        let r = &self.regs;
        r.clear();
        r.set(0x00, 0x30);
        r.set(0x10, 0x80);
        r.set(0x1c, 0x03ff_fffc);
        r.set(0x20, 0xffff_ffff);
        self.keys.borrow_mut().clear();
    }
    fn write_reg(&self, off: u32, value: u32, mask: u32, _size: u32) {
        let r = &self.regs;
        let v = r.merge(off, value, mask);
        match off {
            // PRFTBS follows PRFTBE
            0x00 => r.set(0, (v & 0x1f) | (bit(v, 4) << 5)),
            0x04 => {
                let mut keys = self.keys.borrow_mut();
                keys.push(v);
                if keys.len() > 2 {
                    keys.remove(0);
                }
                if keys[..] == [0x4567_0123, 0xcdef_89ab] {
                    r.clear_bits(0x10, 0x80);
                }
            }
            0x0c => r.set(0x0c, r.get(0x0c) & !(v & 0x34)),
            0x10 => {
                if bit(r.get(0x10), 7) == 0 {
                    r.set(0x10, v);
                }
            }
            0x1c | 0x20 => {}
            _ => r.set(off, v),
        }
    }
    /// 0: `latency`.
    fn call(&self, _method: u32, _a: f64, _b: f64, _c: f64) -> f64 {
        f64::from(self.regs.get(0) & 7)
    }
}

/// DBGMCU of the medium-density F1: IDCODE (DEV_ID 0x410) and peripheral freeze bits in CR.
pub struct DbgmcuF1 {
    regs: Regs,
}
impl Default for DbgmcuF1 {
    fn default() -> Self {
        Self::new()
    }
}
impl DbgmcuF1 {
    pub fn new() -> DbgmcuF1 {
        DbgmcuF1 {
            regs: Regs::new(0x10),
        }
    }
}
impl Model for DbgmcuF1 {
    fn regs(&self) -> &Regs {
        &self.regs
    }
    fn reset(&self) {
        self.regs.clear();
        self.regs.set(0, 0x2003_6410);
    }
    fn write_reg(&self, off: u32, value: u32, mask: u32, _size: u32) {
        if off != 0 {
            self.regs.set(off, self.regs.merge(off, value, mask));
        }
    }
    /// 0: `frozen(name)`.
    fn call(&self, _method: u32, a: f64, _b: f64, _c: f64) -> f64 {
        let cr = self.regs.get(0x04);
        f64::from(match named(a) {
            "IWDG" => bit(cr, 8),
            "WWDG" => bit(cr, 9),
            "TIM1" => bit(cr, 10),
            "TIM2" => bit(cr, 11),
            "TIM3" => bit(cr, 12),
            "TIM4" => bit(cr, 13),
            _ => 0,
        })
    }
}

/// PWR: backup domain access (DBP) and the PVD; the F1 has no voltage scaling.
pub struct PwrF1 {
    regs: Regs,
}
impl Default for PwrF1 {
    fn default() -> Self {
        Self::new()
    }
}
impl PwrF1 {
    pub fn new() -> PwrF1 {
        PwrF1 {
            regs: Regs::new(0x400),
        }
    }
}
impl Model for PwrF1 {
    fn regs(&self) -> &Regs {
        &self.regs
    }
    fn reset(&self) {
        self.regs.clear();
    }
    fn write_reg(&self, off: u32, value: u32, mask: u32, _size: u32) {
        let r = &self.regs;
        let v = r.merge(off, value, mask);
        match off {
            0x00 => {
                if bit(v, 2) != 0 {
                    r.clear_bits(0x04, 1);
                }
                if bit(v, 3) != 0 {
                    r.clear_bits(0x04, 2);
                }
                r.set(0, v & !0xc);
            }
            0x04 => r.set(4, (r.get(4) & !0x100) | (v & 0x100)),
            _ => r.set(off, v),
        }
    }
    /// 0: `backupAccess`.
    fn call(&self, _method: u32, _a: f64, _b: f64, _c: f64) -> f64 {
        f64::from(bit(self.regs.get(0), 8))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_f1_flash_control_register_opens_with_the_two_keys() {
        let f = FlashF1::new();
        f.reset();
        f.write_reg(0x10, 1, u32::MAX, 4);
        assert_eq!(f.regs.get(0x10), 0x80, "locked");
        f.write_reg(0x04, 0x4567_0123, u32::MAX, 4);
        f.write_reg(0x04, 0xcdef_89ab, u32::MAX, 4);
        f.write_reg(0x10, 1, u32::MAX, 4);
        assert_eq!(f.regs.get(0x10), 1);
        f.write_reg(0x00, 0x12, u32::MAX, 4);
        assert_eq!(f.regs.get(0), 0x32, "PRFTBS follows PRFTBE");
    }
}
