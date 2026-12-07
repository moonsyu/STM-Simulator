//! The system blocks of the STM32F446 (`src/emu/stm32f446/system.js` before the move): the FLASH interface, PWR,
//! SYSCFG, EXTI, DBGMCU, the CRC unit and the two watchdogs. The F103 uses EXTI, CRC, IWDG and WWDG as they are.

use crate::emu::periph::{bit, field, named, soc, Model, Regs};
use std::cell::{Cell, RefCell};

/// JavaScript's ToInt32 of a number.
fn to_int32(v: f64) -> i32 {
    if !v.is_finite() {
        return 0;
    }
    let m = v.trunc().rem_euclid(4_294_967_296.0);
    m as u32 as i32
}

/// FLASH interface registers (RM0390 3.8). Program/erase of the main array is not modeled.
pub struct FlashInterface {
    regs: Regs,
    keys: RefCell<Vec<u32>>,
    opt_keys: RefCell<Vec<u32>>,
}
impl Default for FlashInterface {
    fn default() -> Self {
        Self::new()
    }
}
impl FlashInterface {
    pub fn new() -> Self {
        FlashInterface {
            regs: Regs::new(0x400),
            keys: RefCell::new(Vec::new()),
            opt_keys: RefCell::new(Vec::new()),
        }
    }
    /// The last two keys written, after `v` joined them.
    fn keyed(list: &RefCell<Vec<u32>>, v: u32) -> (Option<u32>, Option<u32>) {
        let mut keys = list.borrow_mut();
        keys.push(v);
        if keys.len() > 2 {
            keys.remove(0);
        }
        (keys.first().copied(), keys.get(1).copied())
    }
}
impl Model for FlashInterface {
    fn regs(&self) -> &Regs {
        &self.regs
    }
    fn reset(&self) {
        self.regs.clear();
        self.regs.set(0x10, 0x8000_0000);
        self.regs.set(0x14, 0x0fff_aaed);
        self.keys.borrow_mut().clear();
        self.opt_keys.borrow_mut().clear();
    }
    fn write_reg(&self, off: u32, value: u32, mask: u32, _size: u32) {
        let r = &self.regs;
        let v = r.merge(off, value, mask);
        match off {
            // ACR: ICRST/DCRST self-clear
            0x00 => r.set(0, v & 0x1f0f & !0x1800),
            0x04 => {
                if Self::keyed(&self.keys, v) == (Some(0x4567_0123), Some(0xcdef_89ab)) {
                    r.clear_bits(0x10, 0x8000_0000);
                }
            }
            0x08 => {
                if Self::keyed(&self.opt_keys, v) == (Some(0x0819_2a3b), Some(0x4c5d_6e7f)) {
                    r.clear_bits(0x14, 1);
                }
            }
            // SR: write 1 to clear
            0x0c => r.set(0x0c, r.get(0x0c) & !(v & 0xf3)),
            0x10 => {
                if r.get(0x10) & 0x8000_0000 != 0 {
                    return;
                }
                r.set(0x10, v & !0x10000);
                if bit(v, 16) != 0 {
                    soc::after(10.0, 0, false);
                }
            }
            0x14 => {
                if r.get(0x14) & 1 != 0 && bit(v, 1) == 0 {
                    r.set(0x14, (r.get(0x14) & 1) | (v & !3));
                    return;
                }
                r.set(0x14, v & !2);
            }
            _ => r.set(off, v),
        }
    }
    fn event(&self, _n: u32) {
        self.regs.set_bits(0x0c, 1);
    }
    /// 0: `latency`.
    fn call(&self, _method: u32, _a: f64, _b: f64, _c: f64) -> f64 {
        f64::from(self.regs.get(0) & 0xf)
    }
}

/// PWR (RM0390 5.4): VOS, backup access, over-drive ready handshake.
pub struct Pwr {
    regs: Regs,
}
impl Default for Pwr {
    fn default() -> Self {
        Self::new()
    }
}
impl Pwr {
    pub fn new() -> Self {
        Pwr {
            regs: Regs::new(0x400),
        }
    }
}
impl Model for Pwr {
    fn regs(&self) -> &Regs {
        &self.regs
    }
    fn reset(&self) {
        self.regs.clear();
        self.regs.set(0x00, 0x0000_c000);
        self.regs.set(0x04, 0x0000_4000);
    }
    fn write_reg(&self, off: u32, value: u32, mask: u32, _size: u32) {
        let r = &self.regs;
        let v = r.merge(off, value, mask);
        if off == 0x00 {
            let old = r.get(0);
            if bit(v, 2) != 0 {
                r.clear_bits(0x04, 1);
            }
            if bit(v, 3) != 0 {
                r.clear_bits(0x04, 2);
            }
            r.set(0, v & !0xc);
            if bit(v, 16) != bit(old, 16) {
                if bit(v, 16) != 0 {
                    soc::after(20.0, 1, false);
                } else {
                    r.clear_bits(0x04, (1 << 16) | (1 << 17));
                }
            }
            if bit(v, 17) != bit(old, 17) {
                if bit(v, 17) != 0 {
                    soc::after(20.0, 2, false);
                } else {
                    r.clear_bits(0x04, 1 << 17);
                }
            }
            return;
        }
        if off == 0x04 {
            r.set(4, (r.get(4) & !0x300) | (v & 0x300));
            return;
        }
        r.set(off, v);
    }
    /// 1: the over-drive is ready; 2: the over-drive switch is.
    fn event(&self, n: u32) {
        let r = &self.regs;
        if n == 1 {
            if bit(r.get(0), 16) != 0 {
                r.set_bits(0x04, 1 << 16);
            }
        } else if bit(r.get(0), 17) != 0 && bit(r.get(0x04), 16) != 0 {
            r.set_bits(0x04, 1 << 17);
        }
    }
    /// 0: `backupAccess`.
    fn call(&self, _method: u32, _a: f64, _b: f64, _c: f64) -> f64 {
        f64::from(bit(self.regs.get(0), 8))
    }
}

/// SYSCFG: memory remap, EXTI port selection, compensation cell.
pub struct Syscfg {
    regs: Regs,
}
impl Default for Syscfg {
    fn default() -> Self {
        Self::new()
    }
}
impl Syscfg {
    pub fn new() -> Self {
        Syscfg {
            regs: Regs::new(0x400),
        }
    }
}
impl Model for Syscfg {
    fn regs(&self) -> &Regs {
        &self.regs
    }
    fn reset(&self) {
        self.regs.clear();
    }
    fn write_reg(&self, off: u32, value: u32, mask: u32, _size: u32) {
        let r = &self.regs;
        let v = r.merge(off, value, mask);
        if off == 0x20 {
            r.set(off, (v & 1) | if bit(v, 0) != 0 { 0x100 } else { 0 });
            return;
        }
        r.set(off, v);
        if (0x08..=0x14).contains(&off) {
            soc::exti_routing_changed();
        }
    }
    /// 0: `extiPort(n)`, the port index (0 = A) routed to EXTI line n.
    fn call(&self, _method: u32, a: f64, _b: f64, _c: f64) -> f64 {
        let n = a as u32;
        f64::from(field(self.regs.get(0x08 + (n >> 2) * 4), (n & 3) * 4, 4))
    }
}

/// The interrupt of an EXTI line (`EXTI_IRQ` of system.js, the F446's numbers).
fn exti_irq(n: u32) -> Option<u32> {
    Some(match n {
        0..=4 => 6 + n, // EXTI0..EXTI4
        5..=9 => 23,    // EXTI9_5
        10..=15 => 40,  // EXTI15_10
        16 => 1,        // PVD
        17 => 41,       // RTC_Alarm
        18 => 42,       // OTG_FS_WKUP
        21 => 2,        // TAMP_STAMP
        22 => 3,        // RTC_WKUP
        _ => return None,
    })
}
/// EXTI controller (RM0390 10.3): edge detection on GPIO lines selected by SYSCFG.
pub struct Exti {
    regs: Regs,
    levels: [Cell<f64>; 23],
}
impl Default for Exti {
    fn default() -> Self {
        Self::new()
    }
}
impl Exti {
    pub fn new() -> Self {
        Exti {
            regs: Regs::new(0x400),
            levels: std::array::from_fn(|_| Cell::new(0.0)),
        }
    }
    /// A selected input changed level at the current time.
    fn input(&self, line: u32, level: f64, source: f64) {
        let Some(kept) = self.levels.get(line as usize) else {
            return;
        };
        let old = kept.replace(level);
        if old == level {
            return;
        }
        let r = &self.regs;
        let m = 1u32 << line;
        let high = level != 0.0 && !level.is_nan();
        let edge = if high {
            r.get(0x08) & m
        } else {
            r.get(0x0c) & m
        };
        if edge == 0 {
            return;
        }
        if r.get(0x04) & m != 0 {
            soc::event();
        }
        if r.get(0x00) & m == 0 {
            return;
        }
        r.set_bits(0x14, m);
        soc::exti_log(line, level, source);
        self.update_irq();
    }
    fn update_irq(&self) {
        let active = self.regs.get(0x14) & self.regs.get(0x00);
        // One interrupt per group of lines, in the order the lines first name them.
        let mut groups: Vec<(u32, u32)> = Vec::new();
        for n in 0..23 {
            let Some(irq) = exti_irq(n) else { continue };
            let on = (active >> n) & 1;
            match groups.iter_mut().find(|g| g.0 == irq) {
                Some(g) => g.1 |= on,
                None => groups.push((irq, on)),
            }
        }
        for (irq, on) in groups {
            soc::irq_number(irq, "exti", on != 0);
        }
    }
}
impl Model for Exti {
    fn regs(&self) -> &Regs {
        &self.regs
    }
    fn reset(&self) {
        self.regs.clear();
        self.update_irq();
    }
    fn write_reg(&self, off: u32, value: u32, mask: u32, _size: u32) {
        let r = &self.regs;
        let v = r.merge(off, value, mask) & 0x7f_ffff;
        if off == 0x14 {
            r.set(0x14, r.get(0x14) & !v);
            r.set(0x10, r.get(0x10) & !v);
            self.update_irq();
            return;
        }
        if off == 0x10 {
            let rising = v & !r.get(0x10);
            r.set(0x10, v);
            let set = rising & r.get(0x00);
            if set != 0 {
                r.set_bits(0x14, set);
                self.update_irq();
            }
            return;
        }
        r.set(off, v);
        if off == 0x00 {
            self.update_irq();
        }
    }
    /// 0: `input(line, level)` (the source text is the caller's); 1: `gpioInput(port, n, level)`;
    /// 2: `routingChanged()`; 3: `updateIrq()`; 4: `levels[n]`.
    fn call(&self, method: u32, a: f64, b: f64, c: f64) -> f64 {
        match method {
            0 => self.input(a as u32, b, -1.0),
            1 => {
                // Only the port selected in EXTICR drives the line.
                if soc::exti_port(b as u32) == a {
                    self.input(b as u32, c, a * 16.0 + b);
                }
            }
            2 => {
                for n in 0..16u32 {
                    let port = soc::exti_port(n);
                    if port >= 0.0 {
                        if let Some(level) = soc::gpio_input_bit(port as u32, n) {
                            self.levels[n as usize].set(level);
                        }
                    }
                }
            }
            3 => self.update_irq(),
            _ => return self.levels.get(a as usize).map_or(0.0, Cell::get),
        }
        0.0
    }
}

/// DBGMCU (0xE0042000) device identification.
pub struct Dbgmcu {
    regs: Regs,
}
impl Default for Dbgmcu {
    fn default() -> Self {
        Self::new()
    }
}
impl Dbgmcu {
    pub fn new() -> Self {
        Dbgmcu {
            regs: Regs::new(0x10),
        }
    }
}
impl Model for Dbgmcu {
    fn regs(&self) -> &Regs {
        &self.regs
    }
    fn reset(&self) {
        self.regs.clear();
        self.regs.set(0, 0x1000_6421);
    }
    fn write_reg(&self, off: u32, value: u32, mask: u32, _size: u32) {
        if off != 0 {
            self.regs.set(off, self.regs.merge(off, value, mask));
        }
    }
    /// 0: `frozen(name)`, whether the peripheral stops while the core is halted.
    fn call(&self, _method: u32, a: f64, _b: f64, _c: f64) -> f64 {
        let (apb1, apb2) = (self.regs.get(0x08), self.regs.get(0x0c));
        f64::from(match named(a) {
            "TIM2" => bit(apb1, 0),
            "TIM3" => bit(apb1, 1),
            "TIM4" => bit(apb1, 2),
            "TIM5" => bit(apb1, 3),
            "IWDG" => bit(apb1, 12),
            "WWDG" => bit(apb1, 11),
            "TIM1" => bit(apb2, 0),
            "TIM8" => bit(apb2, 1),
            _ => 0,
        })
    }
}

/// CRC calculation unit: CRC-32/MPEG-2 polynomial 0x04C11DB7 over 32-bit words.
pub struct Crc {
    regs: Regs,
}
impl Default for Crc {
    fn default() -> Self {
        Self::new()
    }
}
impl Crc {
    pub fn new() -> Self {
        Crc {
            regs: Regs::new(0x400),
        }
    }
}
impl Model for Crc {
    fn regs(&self) -> &Regs {
        &self.regs
    }
    fn reset(&self) {
        self.regs.clear();
        self.regs.set(0, 0xffff_ffff);
    }
    fn write_reg(&self, off: u32, value: u32, mask: u32, _size: u32) {
        let r = &self.regs;
        match off {
            0x00 => {
                let mut crc = r.get(0) ^ value;
                for _ in 0..32 {
                    crc = if crc & 0x8000_0000 != 0 {
                        (crc << 1) ^ 0x04c1_1db7
                    } else {
                        crc << 1
                    };
                }
                r.set(0, crc);
            }
            0x04 => r.set(4, r.merge(4, value, mask) & 0xff),
            0x08 if value & 1 != 0 => r.set(0, 0xffff_ffff),
            _ => {}
        }
    }
}

/// Independent watchdog: LSI (F446 32 kHz, F103 40 kHz) / prescaler, reload counter, reset on expiry.
pub struct Iwdg {
    regs: Regs,
    unlocked: Cell<bool>,
    running: Cell<bool>,
    /// The expiry under way (0: none).
    expiry: Cell<f64>,
}
impl Default for Iwdg {
    fn default() -> Self {
        Self::new()
    }
}
/// The expiry of the IWDG; the other events of that model are the busy bits they clear.
const IWDG_EXPIRED: u32 = 0x100;
impl Iwdg {
    pub fn new() -> Self {
        Iwdg {
            regs: Regs::new(0x400),
            unlocked: Cell::new(false),
            running: Cell::new(false),
            expiry: Cell::new(0.0),
        }
    }
    fn busy(&self, bits: u32) {
        self.regs.set_bits(0x0c, bits);
        soc::after(150.0, bits, false);
    }
    fn period_us(&self) -> f64 {
        let r = &self.regs;
        (f64::from(r.get(0x08)) + 1.0) * 4.0 * f64::from(1u32 << (r.get(0x04) & 31)) / soc::lsi_hz()
            * 1e6
    }
    fn reload(&self) {
        if !self.running.get() {
            return;
        }
        soc::cancel(self.expiry.take());
        self.expiry
            .set(soc::after(self.period_us(), IWDG_EXPIRED, true));
    }
}
impl Model for Iwdg {
    fn regs(&self) -> &Regs {
        &self.regs
    }
    fn reset(&self) {
        self.regs.clear();
        self.regs.set(0x08, 0xfff);
        self.unlocked.set(false);
        self.running.set(false);
        soc::cancel(self.expiry.take());
    }
    fn write_reg(&self, off: u32, value: u32, _mask: u32, _size: u32) {
        if off == 0x00 {
            match value & 0xffff {
                0x5555 => self.unlocked.set(true),
                0xcccc => {
                    self.running.set(true);
                    self.unlocked.set(false);
                    self.reload();
                }
                0xaaaa => {
                    self.unlocked.set(false);
                    self.reload();
                }
                _ => self.unlocked.set(false),
            }
            return;
        }
        if !self.unlocked.get() {
            return;
        }
        match off {
            0x04 => {
                self.regs.set(4, value & 7);
                self.busy(1);
            }
            0x08 => {
                self.regs.set(8, value & 0xfff);
                self.busy(2);
            }
            0x10 => {
                self.regs.set(0x10, value & 0xfff);
                self.busy(4);
            }
            _ => {}
        }
    }
    fn event(&self, n: u32) {
        if n == IWDG_EXPIRED {
            self.expiry.set(0.0);
            if !soc::dbg_frozen("IWDG") {
                soc::system_reset("IWDG");
            }
        } else {
            self.regs.clear_bits(0x0c, n);
        }
    }
    /// 0: `periodUs()`; 1: `reload()`; 2: `unlocked`; 3: `running`.
    fn call(&self, method: u32, _a: f64, _b: f64, _c: f64) -> f64 {
        match method {
            0 => self.period_us(),
            1 => {
                self.reload();
                0.0
            }
            2 => f64::from(u8::from(self.unlocked.get())),
            _ => f64::from(u8::from(self.running.get())),
        }
    }
}

/// Window watchdog: 7-bit down counter at PCLK1/4096/2^WDGTB.
pub struct Wwdg {
    regs: Regs,
    /// The counter's value at a time: it counts down from there.
    anchor_value: Cell<u32>,
    anchor_us: Cell<f64>,
    events: RefCell<Vec<f64>>,
}
impl Default for Wwdg {
    fn default() -> Self {
        Self::new()
    }
}
const WWDG_EARLY: u32 = 1;
const WWDG_RESET: u32 = 2;
impl Wwdg {
    pub fn new() -> Self {
        Wwdg {
            regs: Regs::new(0x400),
            anchor_value: Cell::new(0x7f),
            anchor_us: Cell::new(0.0),
            events: RefCell::new(Vec::new()),
        }
    }
    fn cancel_events(&self) {
        let list = std::mem::take(&mut *self.events.borrow_mut());
        for handle in list {
            soc::cancel(handle);
        }
    }
    fn tick_us(&self) -> f64 {
        4096.0 * f64::from(1u32 << field(self.regs.get(4), 7, 2)) / soc::pclk1() * 1e6
    }
    fn counter(&self) -> u32 {
        let r = &self.regs;
        if bit(r.get(0), 7) == 0 {
            return r.get(0) & 0x7f;
        }
        let steps = ((soc::now_us() - self.anchor_us.get()) / self.tick_us()).floor();
        let left = f64::from(self.anchor_value.get()) - steps;
        // Math.max(0, left) & 0x7f
        let left = if left.is_nan() {
            f64::NAN
        } else {
            left.max(0.0)
        };
        (to_int32(left) & 0x7f) as u32
    }
    fn anchor(&self, value: u32) {
        self.anchor_value.set(value);
        self.anchor_us.set(soc::now_us());
    }
    fn schedule(&self) {
        self.cancel_events();
        let r = &self.regs;
        if bit(r.get(0), 7) == 0 {
            return;
        }
        let (value, t) = (self.anchor_value.get(), self.tick_us());
        if value >= 0x40 {
            let us = self.anchor_us.get();
            if bit(r.get(4), 9) != 0 {
                let early = soc::at_us(us + f64::from(value - 0x40) * t, WWDG_EARLY);
                self.events.borrow_mut().push(early);
            }
            let reset = soc::at_us(us + f64::from(value - 0x3f) * t, WWDG_RESET);
            self.events.borrow_mut().push(reset);
        } else {
            soc::system_reset("WWDG");
        }
    }
}
impl Model for Wwdg {
    fn regs(&self) -> &Regs {
        &self.regs
    }
    fn reset(&self) {
        self.regs.clear();
        self.regs.set(0, 0x7f);
        self.regs.set(4, 0x7f);
        self.anchor_value.set(0x7f);
        self.anchor_us.set(0.0);
        self.cancel_events();
    }
    fn read_reg(&self, off: u32, _size: u32, _shift: u32) -> u32 {
        if off == 0 {
            return (self.regs.get(0) & 0x80) | self.counter();
        }
        self.regs.get(off)
    }
    fn write_reg(&self, off: u32, value: u32, mask: u32, _size: u32) {
        let r = &self.regs;
        let v = r.merge(off, value, mask);
        if off == 0 {
            let active = bit(r.get(0), 7) != 0 || bit(v, 7) != 0;
            if active && bit(r.get(0), 7) != 0 && self.counter() > (r.get(4) & 0x7f) {
                soc::system_reset("WWDG");
                return;
            }
            r.set(0, (r.get(0) & 0x80) | (v & 0xff));
            self.anchor(v & 0x7f);
            self.schedule();
            return;
        }
        if off == 8 {
            r.set(8, r.get(8) & (v & 1));
            soc::irq("WWDG", "wwdg", false);
            return;
        }
        // CFR (HAL_WWDG_Init writes it after CR): a new prescaler / EWI applies to the running count from now on.
        let running = bit(r.get(0), 7) != 0;
        let now = if running { self.counter() } else { 0 };
        r.set(off, v & 0x3ff);
        if off == 4 && running {
            self.anchor(now);
            self.schedule();
        }
    }
    fn event(&self, n: u32) {
        if n == WWDG_EARLY {
            self.regs.set_bits(8, 1);
            soc::irq("WWDG", "wwdg", true);
        } else {
            soc::system_reset("WWDG");
        }
    }
    /// 0: `tickUs()`; 1: `counter()`; 2: `schedule()`; 3: `anchor.value`; 4: `anchor.us`.
    fn call(&self, method: u32, _a: f64, _b: f64, _c: f64) -> f64 {
        match method {
            0 => self.tick_us(),
            1 => f64::from(self.counter()),
            2 => {
                self.schedule();
                0.0
            }
            3 => f64::from(self.anchor_value.get()),
            _ => self.anchor_us.get(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::emu::periph::soc::mock;

    #[test]
    fn to_int32_follows_javascript() {
        assert_eq!(to_int32(f64::NAN), 0);
        assert_eq!(to_int32(f64::INFINITY), 0);
        assert_eq!(to_int32(-1.0), -1);
        assert_eq!(to_int32(4_294_967_296.0 + 5.0), 5);
        assert_eq!(to_int32(2_147_483_648.0), i32::MIN);
    }
    #[test]
    fn the_flash_control_register_opens_with_the_two_keys() {
        let f = FlashInterface::new();
        f.reset();
        f.write_reg(0x10, 1, u32::MAX, 4);
        assert_eq!(f.regs.get(0x10), 0x8000_0000, "locked");
        f.write_reg(0x04, 0x4567_0123, u32::MAX, 4);
        f.write_reg(0x04, 0xcdef_89ab, u32::MAX, 4);
        assert_eq!(f.regs.get(0x10), 0);
        f.write_reg(0x10, 1 | (1 << 16), u32::MAX, 4);
        assert_eq!(f.regs.get(0x10), 1, "STRT clears itself");
        f.event(0);
        assert_eq!(f.regs.get(0x0c), 1, "end of operation");
    }
    #[test]
    fn the_crc_unit_computes_crc32_mpeg2() {
        let c = Crc::new();
        c.reset();
        c.write_reg(0, 0x1234_5678, u32::MAX, 4);
        assert_eq!(c.regs.get(0), 0xdf8a_8a2b);
        c.write_reg(8, 1, u32::MAX, 4);
        assert_eq!(c.regs.get(0), 0xffff_ffff);
    }
    #[test]
    fn an_exti_line_latches_an_enabled_edge() {
        let e = Exti::new();
        e.reset();
        e.write_reg(0x00, 1 << 17, u32::MAX, 4); // IMR
        e.write_reg(0x08, 1 << 17, u32::MAX, 4); // RTSR
        mock::take(0);
        e.call(0, 17.0, 1.0, 0.0);
        assert_eq!(e.regs.get(0x14), 1 << 17);
        let raised = mock::take(soc::IRQ_NUMBER);
        assert!(
            raised.iter().any(|c| c.0 == 41.0 && c.2 == 1.0),
            "RTC_Alarm"
        );
        e.write_reg(0x14, 1 << 17, u32::MAX, 4);
        assert_eq!(e.regs.get(0x14), 0);
    }
    #[test]
    fn the_window_watchdog_counts_down_from_its_anchor() {
        let w = Wwdg::new();
        w.reset();
        mock::NOW_US.with(|t| t.set(0.0));
        w.write_reg(0, 0xff, u32::MAX, 4); // on, counter 0x7f
        let tick = w.tick_us();
        assert_eq!(tick, 4096.0 / 16e6 * 1e6);
        mock::NOW_US.with(|t| t.set(tick * 3.5));
        assert_eq!(w.read_reg(0, 4, 0), 0x80 | 0x7c);
    }
}
