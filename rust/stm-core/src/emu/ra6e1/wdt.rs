//! RA6E1 watchdog timers (WDT and IWDT): `src/emu/ra6e1/wdt.js` before the move, as FSP r_wdt / r_iwdt drive them:
//!   +0x00 WDTRR   refresh: 0x00 then 0xFF
//!   +0x02 WDTCR   TOPS b1:0, CKS b7:4, RPES b9:8 (window end), RPSS b13:12 (window start)
//!   +0x04 WDTSR   CNTVAL b13:0 (the down-counter), UNDFF b14, REFEF b15 (cleared by writing 0)
//!   +0x06 WDTRCR  RSTIRQS b7: 1 reset, 0 NMI
//!   +0x08 WDTCSTPR SLCSTP b7: stop while sleeping
//! The WDT counts PCLKB / CKS; the IWDT its own 15 kHz clock. Register-start mode (WDT only) takes the settings from
//! the registers and starts at the first refresh; auto-start mode (OFS0) takes them from OFS0 and counts from the
//! reset on. An underflow, or a refresh outside the window, sets UNDFF / REFEF and then resets the MCU or, with
//! RSTIRQS 0, raises the NMI. The count stops in the low power modes that stop its clock (freeze / thaw).

use crate::emu::periph::{soc, Model, Regs};
use std::cell::Cell;

const RR: u32 = 0x00;
const CR: u32 = 0x02;
const SR: u32 = 0x04;
const RCR: u32 = 0x06;
const CSTPR: u32 = 0x08;
const IWDT_HZ: f64 = 15000.0;
/// RPSS code → window start (% of the count left), RPES code → window end.
const WINDOW_START: [f64; 4] = [25.0, 50.0, 75.0, 100.0];
const WINDOW_END: [f64; 4] = [75.0, 50.0, 25.0, 0.0];

/// What the JavaScript class does for the model (`_face`).
/// OFS0 of the chip (all ones when there is none).
const FACE_OFS0: u32 = 0;
const FACE_PCLKB: u32 = 1;
/// The watchdog resets the MCU. `a`: below 0 after an underflow, else the count left (%) of a refresh outside the
/// window, whose end and start are `b` (end * 1000 + start).
const FACE_RESET: u32 = 2;
/// The watchdog raises its NMI.
const FACE_NMI: u32 = 3;

/// CKS code → divider (wdt_clock_division_t: the hardware field values).
fn divider(cks: u32) -> f64 {
    match cks {
        0 => 1.0,
        1 => 4.0,
        2 => 16.0,
        3 => 32.0,
        4 => 64.0,
        15 => 128.0,
        5 => 256.0,
        6 => 512.0,
        7 => 2048.0,
        _ => 8192.0,
    }
}

pub struct Watchdog {
    regs: Regs,
    iwdt: Cell<bool>,
    cr: Cell<u32>,
    rcr: Cell<u32>,
    cstpr: Cell<u32>,
    flags: Cell<u32>,
    armed: Cell<bool>,
    step: Cell<u32>,
    running: Cell<bool>,
    frozen: Cell<bool>,
    auto: Cell<bool>,
    count: Cell<f64>,
    t0: Cell<f64>,
    hz0: Cell<f64>,
    ev: Cell<f64>,
}
impl Default for Watchdog {
    fn default() -> Self {
        Self::new()
    }
}
impl Watchdog {
    pub fn new() -> Watchdog {
        Watchdog {
            regs: Regs::new(4),
            iwdt: Cell::new(false),
            cr: Cell::new(0x33f3),
            rcr: Cell::new(0x80),
            cstpr: Cell::new(0x80),
            flags: Cell::new(0),
            armed: Cell::new(false),
            step: Cell::new(0),
            running: Cell::new(false),
            frozen: Cell::new(false),
            auto: Cell::new(false),
            count: Cell::new(0.0),
            t0: Cell::new(0.0),
            hz0: Cell::new(0.0),
            ev: Cell::new(0.0),
        }
    }
    /// TOPS code → timeout in clocks.
    fn timeout(&self) -> f64 {
        let tops = (self.cr.get() & 3) as usize;
        if self.iwdt.get() {
            [128.0, 512.0, 1024.0, 2048.0][tops]
        } else {
            [1024.0, 4096.0, 8192.0, 16384.0][tops]
        }
    }
    fn hz(&self) -> f64 {
        let clock = if self.iwdt.get() {
            IWDT_HZ
        } else {
            soc::face(FACE_PCLKB, 0.0, 0.0)
        };
        clock / divider((self.cr.get() >> 4) & 15)
    }
    /// The counter now: it counts down from timeout - 1 at hz, and stops at 0 once it has underflowed.
    fn counter(&self) -> f64 {
        if !self.running.get() {
            return self.count.get();
        }
        let n = ((soc::now_us() - self.t0.get()) * self.hz0.get() / 1e6 + 1e-6).floor();
        (self.count.get() - n).max(0.0)
    }
    fn cancel(&self) {
        soc::cancel(self.ev.take());
    }
    fn freeze(&self) -> bool {
        if !self.running.get() || self.frozen.get() {
            return false;
        }
        self.count.set(self.counter());
        self.running.set(false);
        self.frozen.set(true);
        self.cancel();
        true
    }
    fn thaw(&self) {
        if !self.frozen.get() {
            return;
        }
        self.frozen.set(false);
        self.running.set(true);
        self.t0.set(soc::now_us());
        self.hz0.set(self.hz());
        self.plan();
    }
    fn restart(&self) {
        self.frozen.set(false);
        self.cancel();
        self.running.set(true);
        self.count.set(self.timeout() - 1.0);
        self.t0.set(soc::now_us());
        self.hz0.set(self.hz());
        self.plan();
    }
    fn plan(&self) {
        self.cancel();
        // `!this.hz0`: no clock, or none that is a number.
        if !self.running.get() || self.hz0.get() == 0.0 || self.hz0.get().is_nan() {
            return;
        }
        let at = self.t0.get() + (self.count.get() + 1.0) * 1e6 / self.hz0.get();
        self.ev.set(soc::at_us(at, 0));
    }
    /// The core clock changed: the underflow is planned again. For the WDT PCLKB changed too: the count so far
    /// stays, the rest goes at the new rate.
    fn clock_changed(&self) {
        if !self.running.get() {
            return;
        }
        if !self.iwdt.get() {
            let c = self.counter();
            self.count.set(c);
            self.t0.set(soc::now_us());
            self.hz0.set(self.hz());
        }
        self.plan();
    }
    /// `left`: below 0 for an underflow, else the count left of a refresh outside the window.
    fn expire(&self, flag: u32, left: f64, window: f64) {
        self.count.set(0.0);
        self.running.set(false);
        self.flags.set(self.flags.get() | flag);
        self.cancel();
        if self.rcr.get() & 0x80 != 0 {
            soc::face(FACE_RESET, left, window);
        } else {
            soc::face(FACE_NMI, 0.0, 0.0);
        }
    }
    fn refresh(&self) {
        // Register-start mode: the first refresh starts the counter (and locks the settings); after an NMI underflow
        // a refresh starts it again. The IWDT has no register-start mode on the RA6E1: stopped by OFS0, it stays
        // stopped.
        if !self.running.get() {
            if !self.auto.get() {
                if self.iwdt.get() {
                    return;
                }
                self.armed.set(true);
            }
            self.restart();
            return;
        }
        // Refresh-permitted window: the count left must be between the end and the start position; the end position
        // itself is inside.
        let left = (self.counter() + 1.0) / self.timeout() * 100.0;
        let start = WINDOW_START[((self.cr.get() >> 12) & 3) as usize];
        let end = WINDOW_END[((self.cr.get() >> 8) & 3) as usize];
        if left > start + 1e-9 || (end > 0.0 && left < end - 1e-9) {
            self.expire(0x8000, left, end * 1000.0 + start);
            return;
        }
        self.restart();
    }
    fn status(&self) -> u32 {
        (self.counter() as u32 & 0x3fff) | self.flags.get()
    }
}
impl Model for Watchdog {
    fn regs(&self) -> &Regs {
        &self.regs
    }
    fn reset(&self) {
        self.cancel();
        self.cr.set(0x33f3);
        self.rcr.set(0x80);
        self.cstpr.set(0x80);
        self.flags.set(0);
        self.armed.set(false);
        self.step.set(0);
        self.running.set(false);
        self.frozen.set(false);
        self.count.set(0.0);
        self.t0.set(0.0);
        self.hz0.set(0.0);
        // Auto-start: the settings come from OFS0, and the counter runs from the reset on. The WDT's fields are the
        // IWDT's moved up by 16.
        let ofs = soc::face(FACE_OFS0, 0.0, 0.0) as u32;
        let s = if self.iwdt.get() { 0 } else { 16 };
        self.auto.set((ofs >> (s + 1)) & 1 == 0);
        if self.auto.get() {
            let f = ofs >> s;
            self.cr.set(
                ((f >> 2) & 3)
                    | (((f >> 4) & 15) << 4)
                    | (((f >> 8) & 3) << 8)
                    | (((f >> 10) & 3) << 12),
            );
            self.rcr.set(((f >> 12) & 1) << 7);
            self.cstpr.set(((f >> 14) & 1) << 7);
            self.restart();
        }
    }
    /// The offset and size are those of the access.
    fn read_reg(&self, off: u32, size: u32, _shift: u32) -> u32 {
        match off {
            SR => {
                if size == 1 {
                    self.counter() as u32 & 0xff
                } else {
                    self.status()
                }
            }
            5 if size == 1 => self.status() >> 8,
            CR => {
                if size == 1 {
                    self.cr.get() & 0xff
                } else {
                    self.cr.get()
                }
            }
            3 => self.cr.get() >> 8,
            RCR => self.rcr.get(),
            CSTPR => self.cstpr.get(),
            RR => 0xff,
            _ => 0,
        }
    }
    fn write_reg(&self, off: u32, value: u32, _mask: u32, size: u32) {
        if off == RR && size == 1 {
            let v = value & 0xff;
            if v == 0x00 {
                self.step.set(1);
            } else if v == 0xff && self.step.get() == 1 {
                self.step.set(0);
                self.refresh();
            } else {
                self.step.set(0);
            }
            return;
        }
        if off == SR {
            let keep = if size == 1 { 0xffff } else { value };
            self.flags.set(self.flags.get() & keep & 0xc000);
            return;
        }
        if off == SR + 1 && size == 1 {
            self.flags.set(self.flags.get() & (value << 8) & 0xc000);
            return;
        }
        // The settings take effect only before the counter first starts (register-start mode), as on the chip.
        if self.auto.get() || self.armed.get() || self.iwdt.get() {
            return;
        }
        if off == CR && size >= 2 {
            // TOPS b1:0, CKS b7:4 (four bits: /8192 is 8, /128 is 15), RPES b9:8, RPSS b13:12
            self.cr.set(value & 0x33f3);
        } else if off == RCR {
            self.rcr.set(value & 0x80);
        } else if off == CSTPR {
            self.cstpr.set(value & 0x80);
        }
    }
    /// The planned underflow.
    fn event(&self, _n: u32) {
        self.ev.set(0.0);
        self.expire(0x4000, -1.0, 0.0);
    }
    /// 0 the watchdog is the IWDT when `a` is not 0; 1 `timeout()`; 2 `hz()`; 3 `counter()`; 4 `freeze()`;
    /// 5 `thaw()`; 6 `restart()`; 7 `plan()`; 8 `clockChanged()`; 9 `refresh()`; 10… the fields: cr, rcr, cstpr,
    /// flags, armed, step, running, frozen, auto, count, t0, hz0, whether an underflow is planned.
    fn call(&self, method: u32, a: f64, _b: f64, _c: f64) -> f64 {
        let flag = |b: bool| f64::from(u8::from(b));
        match method {
            0 => {
                self.iwdt.set(a != 0.0);
                0.0
            }
            1 => self.timeout(),
            2 => self.hz(),
            3 => self.counter(),
            4 => flag(self.freeze()),
            5 => {
                self.thaw();
                0.0
            }
            6 => {
                self.restart();
                0.0
            }
            7 => {
                self.plan();
                0.0
            }
            8 => {
                self.clock_changed();
                0.0
            }
            9 => {
                self.refresh();
                0.0
            }
            10 => f64::from(self.cr.get()),
            11 => f64::from(self.rcr.get()),
            12 => f64::from(self.cstpr.get()),
            13 => f64::from(self.flags.get()),
            14 => flag(self.armed.get()),
            15 => f64::from(self.step.get()),
            16 => flag(self.running.get()),
            17 => flag(self.frozen.get()),
            18 => flag(self.auto.get()),
            19 => self.count.get(),
            20 => self.t0.get(),
            21 => self.hz0.get(),
            _ => flag(self.ev.get() != 0.0),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_dividers_are_those_of_the_field_codes() {
        assert_eq!(
            [0, 1, 2, 3, 4, 15, 5, 6, 7, 8, 9].map(divider),
            [1.0, 4.0, 16.0, 32.0, 64.0, 128.0, 256.0, 512.0, 2048.0, 8192.0, 8192.0]
        );
    }

    #[test]
    fn the_status_flags_clear_by_writing_zero() {
        let w = Watchdog::new();
        w.flags.set(0xc000);
        w.write_reg(SR, 0x8000, 0, 2);
        assert_eq!(w.flags.get(), 0x8000);
        w.write_reg(SR + 1, 0x00, 0, 1);
        assert_eq!(w.flags.get(), 0);
        w.flags.set(0x4000);
        w.write_reg(SR, 0, 0, 1);
        assert_eq!(w.flags.get(), 0x4000, "a byte write to the low half");
    }
}
