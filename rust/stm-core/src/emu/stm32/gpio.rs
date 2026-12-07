//! GPIO ports: `src/emu/stm32f446/gpio.js` (RM0390 7.4) and the port of `src/emu/stm32f103/gpio.js` (RM0008 9.2)
//! before the move. The registers, the set / reset writes, the lock sequence and which pins a write changes are
//! here; what a pin is to the circuit (an object the bridge reads, with whatever a peripheral drives on it) is made
//! by the JavaScript class from `describe`, and it reads the levels of the inputs.

use crate::emu::periph::{soc, Model, Regs};
use std::cell::Cell;

/// What the JavaScript class does for the model (`_face`).
/// The pin `a`, which `b` describes, is told to the circuit again (`publish` of one pin).
const FACE_PUBLISH: u32 = 0;
/// The configuration of the pins of the mask `a` changed (`soc.routingChanged`).
const FACE_ROUTING: u32 = 1;
/// The input data register is read: its value.
const FACE_IDR: u32 = 2;

/// The lock sequence (LCKK 1, 0, 1 with the same pins, then a read).
#[derive(Default)]
struct Lock {
    state: Cell<u32>,
    keys: Cell<u32>,
    value: Cell<u32>,
}
impl Lock {
    fn locked(&self) -> bool {
        (self.value.get() >> 16) & 1 != 0
    }
    /// A write of the lock register; the answer is what the register holds after it.
    fn write(&self, v: u32) -> Option<u32> {
        let (lckk, keys) = ((v >> 16) & 1 != 0, v & 0xffff);
        if self.locked() {
            return None;
        }
        match self.state.get() {
            0 if lckk => {
                self.state.set(1);
                self.keys.set(keys);
            }
            1 if !lckk && keys == self.keys.get() => self.state.set(2),
            2 if lckk && keys == self.keys.get() => {
                self.state.set(0);
                self.value.set(0x10000 | keys);
                return Some(self.value.get());
            }
            _ => self.state.set(0),
        }
        Some(keys)
    }
    fn reset(&self) {
        self.state.set(0);
        self.value.set(0);
    }
}

pub struct Gpio {
    regs: Regs,
    f1: bool,
    /// The port's letter as a number (A is 0).
    port: Cell<u32>,
    /// The input levels at the last `refreshInputs` (kept through a reset, as the JavaScript model kept them).
    inputs: Cell<u32>,
    lock: Lock,
}
impl Gpio {
    pub fn new(f1: bool) -> Gpio {
        Gpio {
            regs: Regs::new(0x400),
            f1,
            port: Cell::new(0),
            inputs: Cell::new(0),
            lock: Lock::default(),
        }
    }
    fn get(&self, off: u32) -> u32 {
        self.regs.get(off)
    }
    fn odr(&self) -> u32 {
        if self.f1 {
            0x0c
        } else {
            0x14
        }
    }
    fn lckr(&self) -> u32 {
        if self.f1 {
            0x18
        } else {
            0x1c
        }
    }
    /// The 4-bit CNF/MODE field of a pin of the F1.
    fn cfg(&self, n: u32) -> u32 {
        (self.get(if n < 8 { 0x00 } else { 0x04 }) >> ((n & 7) * 4)) & 15
    }
    /// 0 input, 1 output, 2 alternate function, 3 analog (the F1's fields seen the same way).
    fn moder(&self, n: u32) -> u32 {
        if self.f1 {
            let c = self.cfg(n);
            let (mode, cnf) = (c & 3, c >> 2);
            if mode == 0 {
                if cnf == 0 {
                    3
                } else {
                    0
                }
            } else if cnf >= 2 {
                2
            } else {
                1
            }
        } else {
            (self.get(0x00) >> (n * 2)) & 3
        }
    }
    fn output_bit(&self, n: u32) -> u32 {
        (self.get(self.odr()) >> n) & 1
    }
    /// The pull of a pin: 1 up, 2 down (on the F1 the output bit of a pulled input selects it).
    fn pupd(&self, n: u32) -> u32 {
        if self.f1 {
            let c = self.cfg(n);
            if c & 3 == 0 && c >> 2 == 2 {
                if self.output_bit(n) != 0 {
                    1
                } else {
                    2
                }
            } else {
                0
            }
        } else {
            (self.get(0x0c) >> (n * 2)) & 3
        }
    }
    fn af(&self, n: u32) -> u32 {
        if self.f1 {
            0
        } else {
            (self.get(if n < 8 { 0x20 } else { 0x24 }) >> ((n & 7) * 4)) & 15
        }
    }
    fn open_drain(&self, n: u32) -> u32 {
        if self.f1 {
            (self.cfg(n) >> 2) & 1
        } else {
            (self.get(0x04) >> n) & 1
        }
    }
    /// A pin in one number: mode (2 bits), pull (2), open drain (1), output bit (1), then the alternate function
    /// of the F4 or the CNF/MODE field of the F1 (4).
    fn describe(&self, n: u32) -> u32 {
        self.moder(n)
            | self.pupd(n) << 2
            | self.open_drain(n) << 4
            | self.output_bit(n) << 5
            | (if self.f1 { self.cfg(n) } else { self.af(n) }) << 6
    }
    fn publish(&self, pins: u32) {
        for n in (0..16).filter(|n| pins & (1 << n) != 0) {
            soc::face(FACE_PUBLISH, f64::from(n), f64::from(self.describe(n)));
        }
    }
    /// The output data changed for the pins of `mask`: those it shows on are told again.
    fn outputs_changed(&self, mask: u32) {
        let mut pins = 0;
        for n in 0..16 {
            if mask & (1 << n) == 0 {
                continue;
            }
            let shows = if self.f1 {
                // ODR drives general-purpose outputs and selects pull-up/pull-down of pulled inputs.
                let c = self.cfg(n);
                (c & 3 != 0 && c >> 2 < 2) || (c & 3 == 0 && c >> 2 == 2)
            } else {
                self.moder(n) == 1
            };
            if shows {
                pins |= 1 << n;
            }
        }
        if pins != 0 {
            self.publish(pins);
        }
    }
    fn set_outputs(&self, next: u32) {
        let before = self.get(self.odr());
        self.regs.set(self.odr(), next & 0xffff);
        let changed = before ^ self.get(self.odr());
        if changed != 0 {
            self.outputs_changed(changed);
        }
    }
    fn lock_write(&self, v: u32) {
        if let Some(value) = self.lock.write(v) {
            self.regs.set(self.lckr(), value);
        }
    }
    fn write_f4(&self, off: u32, value: u32, mask: u32) {
        let r = &self.regs;
        if off == 0x18 {
            // BSRR: set wins over reset
            let (set, clear) = (value & mask & 0xffff, (value >> 16) & (mask >> 16));
            self.set_outputs((self.get(0x14) & !clear) | set);
            return;
        }
        if off == 0x10 {
            return;
        }
        if off == 0x1c {
            self.lock_write(r.merge(off, value, mask));
            return;
        }
        let mut v = r.merge(off, value, mask);
        let old = r.get(off);
        if self.lock.locked() && off <= 0x0c {
            let lock_mask = self.get(0x1c) & 0xffff;
            let wide = if off == 0x04 {
                lock_mask
            } else {
                (0..16)
                    .filter(|n| lock_mask & (1 << n) != 0)
                    .fold(0, |m, n| m | (3 << (n * 2)))
            };
            v = (old & wide) | (v & !wide);
        }
        if off == 0x14 {
            v &= 0xffff;
        }
        r.set(off, v);
        let diff = old ^ v;
        if diff == 0 {
            return;
        }
        if off == 0x14 {
            self.outputs_changed(diff);
            return;
        }
        let mut pins = 0;
        if off == 0x04 {
            pins = diff & 0xffff;
        } else if off <= 0x0c {
            for n in 0..16 {
                if (diff >> (n * 2)) & 3 != 0 {
                    pins |= 1 << n;
                }
            }
        } else if off == 0x20 || off == 0x24 {
            let base = if off == 0x20 { 0 } else { 8 };
            for i in 0..8 {
                if (diff >> (i * 4)) & 15 != 0 {
                    pins |= 1 << (base + i);
                }
            }
        }
        if pins != 0 {
            self.publish(pins);
            soc::face(FACE_ROUTING, f64::from(pins), 0.0);
        }
    }
    fn write_f1(&self, off: u32, value: u32, mask: u32) {
        let r = &self.regs;
        if off == 0x10 {
            // BSRR: set wins over reset
            let (set, clear) = (value & mask & 0xffff, (value >> 16) & (mask >> 16));
            self.set_outputs((self.get(0x0c) & !clear) | set);
            return;
        }
        if off == 0x14 {
            self.set_outputs(self.get(0x0c) & !(value & mask & 0xffff));
            return;
        }
        if off == 0x08 {
            return;
        }
        if off == 0x18 {
            self.lock_write(r.merge(off, value, mask));
            return;
        }
        let mut v = r.merge(off, value, mask);
        let old = r.get(off);
        let base = if off == 0 { 0 } else { 8 };
        if off <= 0x04 && self.lock.locked() {
            let locked = self.get(0x18) & 0xffff;
            let wide = (0..8)
                .filter(|i| (locked >> (base + i)) & 1 != 0)
                .fold(0, |m, i| m | (0xf << (i * 4)));
            v = (old & wide) | (v & !wide);
        }
        if off == 0x0c {
            self.set_outputs(v);
            return;
        }
        r.set(off, v);
        let diff = old ^ v;
        if diff == 0 || off > 0x04 {
            return;
        }
        let mut pins = 0;
        for i in 0..8 {
            if (diff >> (i * 4)) & 15 != 0 {
                pins |= 1 << (base + i);
            }
        }
        self.publish(pins);
        soc::face(FACE_ROUTING, f64::from(pins), 0.0);
    }
}

impl Model for Gpio {
    fn regs(&self) -> &Regs {
        &self.regs
    }
    fn reset(&self) {
        let r = &self.regs;
        r.clear();
        if self.f1 {
            // floating inputs
            r.set(0x00, 0x4444_4444);
            r.set(0x04, 0x4444_4444);
        } else if self.port.get() == 0 {
            r.set(0x00, 0xa800_0000);
            r.set(0x08, 0x0c00_0000);
            r.set(0x0c, 0x6400_0000);
        } else if self.port.get() == 1 {
            r.set(0x00, 0x0000_0280);
            r.set(0x08, 0x0000_00c0);
            r.set(0x0c, 0x0000_0100);
        }
        self.lock.reset();
        self.publish(0xffff);
    }
    fn read_reg(&self, off: u32, _size: u32, _shift: u32) -> u32 {
        let (idr, write_only) = if self.f1 {
            (0x08, off == 0x10 || off == 0x14)
        } else {
            (0x10, off == 0x18)
        };
        if off == idr {
            soc::face(FACE_IDR, 0.0, 0.0) as u32
        } else if write_only {
            0
        } else {
            self.get(off)
        }
    }
    fn write_reg(&self, off: u32, value: u32, mask: u32, _size: u32) {
        if self.f1 {
            self.write_f1(off, value, mask);
        } else {
            self.write_f4(off, value, mask);
        }
    }
    fn event(&self, _n: u32) {}
    /// 0 the port's number is `a` (before the first reset); 1 `describe(a)`; 2 whether the pin `a` is locked;
    /// 3 the input levels are now `a`: the answer is which changed; 4 the input levels kept; 5 the step of the
    /// lock sequence; 6 the lock's value.
    fn call(&self, method: u32, a: f64, _b: f64, _c: f64) -> f64 {
        match method {
            0 => {
                self.port.set(a as u32);
                0.0
            }
            1 => f64::from(self.describe(a as u32 & 15)),
            2 => f64::from(u8::from(
                self.lock.locked() && (self.get(self.lckr()) >> (a as u32 & 15)) & 1 != 0,
            )),
            3 => {
                let now = a as u32;
                let changed = now ^ self.inputs.get();
                self.inputs.set(now);
                f64::from(changed)
            }
            4 => f64::from(self.inputs.get()),
            5 => f64::from(self.lock.state.get()),
            _ => f64::from(self.lock.value.get()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn port(f1: bool, n: u32) -> Gpio {
        let g = Gpio::new(f1);
        g.call(0, f64::from(n), 0.0, 0.0);
        g.reset();
        soc::mock::take(soc::FACE);
        g
    }
    fn published() -> Vec<f64> {
        soc::mock::take(soc::FACE)
            .into_iter()
            .filter(|c| c.0 == f64::from(FACE_PUBLISH))
            .map(|c| c.1)
            .collect()
    }

    #[test]
    fn a_set_wins_over_a_reset_and_only_outputs_are_told() {
        let g = port(false, 2);
        g.write_reg(0x00, 0b0101, u32::MAX, 4); // pins 0 and 1 are outputs
        assert_eq!(published(), [0.0, 1.0]);
        g.write_reg(0x18, 0x0001_0007, u32::MAX, 4);
        assert_eq!(g.get(0x14), 7, "bit 0 is set though it is reset as well");
        assert_eq!(published(), [0.0, 1.0], "pin 2 is an input");
        assert_eq!(g.read_reg(0x18, 4, 0), 0);
    }

    #[test]
    fn the_lock_sequence_freezes_the_configuration_of_its_pins() {
        let g = port(false, 2);
        for v in [0x1_0003, 0x0_0003, 0x1_0003] {
            g.write_reg(0x1c, v, u32::MAX, 4);
        }
        assert_eq!(g.get(0x1c), 0x1_0003);
        g.write_reg(0x00, 0xffff_ffff, u32::MAX, 4);
        assert_eq!(g.get(0x00), 0xffff_fff0, "pins 0 and 1 keep their mode");
        g.write_reg(0x1c, 0, u32::MAX, 4);
        assert_eq!(g.get(0x1c), 0x1_0003, "the lock stays until a reset");
        assert_eq!(g.call(2, 1.0, 0.0, 0.0), 1.0);
    }

    #[test]
    fn the_reset_values_are_those_of_the_port() {
        assert_eq!(port(false, 0).get(0x00), 0xa800_0000);
        assert_eq!(port(false, 1).get(0x0c), 0x100);
        assert_eq!(port(false, 2).get(0x00), 0);
        let f1 = port(true, 0);
        assert_eq!(f1.get(0x04), 0x4444_4444);
        assert_eq!(f1.describe(0) & 3, 0, "a floating input");
    }

    #[test]
    fn an_f1_output_bit_selects_the_pull_of_a_pulled_input() {
        let g = port(true, 0);
        g.write_reg(0x00, 0x8, 0xf, 4); // pin 0: input with pull
        published();
        g.write_reg(0x10, 1, u32::MAX, 4);
        assert_eq!(published(), [0.0]);
        assert_eq!((g.describe(0) >> 2) & 3, 1, "pulled up");
        g.write_reg(0x14, 1, u32::MAX, 4);
        assert_eq!((g.describe(0) >> 2) & 3, 2, "pulled down");
    }
}
