//! RA6E1 AGT0-5 (16-bit Low Power Asynchronous General Purpose Timer) in timer mode: `src/emu/ra6e1/agt.js` before
//! the move, as FSP r_agt drives it (AGTCR start / stop / forced stop, AGTMR1 count source, AGTMR2 LOCO divider,
//! AGT = period - 1).
//!
//! The counter counts down from the reload value and underflows to it again; each underflow sets TUNDF and raises
//! AGTn_INT. Underflows are scheduled only while something takes that event (the count is computed when read
//! otherwise).

use crate::emu::periph::{soc, Model, Regs};
use std::cell::Cell;

const AGT: u32 = 0x00;
const AGTCMA: u32 = 0x02;
const AGTCMB: u32 = 0x04;
const AGTCR: u32 = 0x08;
const AGTMR1: u32 = 0x09;
const AGTMR2: u32 = 0x0a;
const LOCO_HZ: f64 = 32768.0;

/// What the JavaScript class does for the model (`_face`).
/// PCLKB of the chip.
const FACE_PCLKB: u32 = 0;
/// Whether something takes the event `a` (`soc.listens`).
const FACE_LISTENS: u32 = 1;
/// The event `a` is raised (`soc.raiseEvent`).
const FACE_RAISE: u32 = 2;

pub struct Agt {
    /// The sixteen bytes of the block as they were written (the JavaScript class shows them as `b`).
    regs: Regs,
    channel: Cell<u32>,
    reload: Cell<u32>,
    counter: Cell<f64>,
    cma: Cell<u32>,
    cmb: Cell<u32>,
    running: Cell<bool>,
    t0: Cell<f64>,
    underflows: Cell<f64>,
    /// The underflow that is planned: its handle (0: none) and its time.
    ev: Cell<f64>,
    at: Cell<f64>,
}
impl Default for Agt {
    fn default() -> Self {
        Self::new()
    }
}
impl Agt {
    pub fn new() -> Agt {
        Agt {
            regs: Regs::new(16),
            channel: Cell::new(0),
            reload: Cell::new(0xffff),
            counter: Cell::new(65535.0),
            cma: Cell::new(0xffff),
            cmb: Cell::new(0xffff),
            running: Cell::new(false),
            t0: Cell::new(0.0),
            underflows: Cell::new(0.0),
            ev: Cell::new(0.0),
            at: Cell::new(0.0),
        }
    }
    fn b(&self, off: u32) -> u32 {
        (self.regs.get(off & !3) >> ((off & 3) * 8)) & 0xff
    }
    fn set_b(&self, off: u32, v: u32) {
        let shift = (off & 3) * 8;
        let word = self.regs.get(off & !3);
        self.regs
            .set(off & !3, (word & !(0xff << shift)) | ((v & 0xff) << shift));
    }
    /// ELC_EVENT_AGTn_INT (bsp_elc.h).
    fn event_number(&self) -> f64 {
        f64::from(0x40 + 3 * self.channel.get())
    }
    fn hz(&self) -> f64 {
        let (tck, cks) = ((self.b(AGTMR1) >> 4) & 7, self.b(AGTMR2) & 7);
        match tck {
            0 => soc::face(FACE_PCLKB, 0.0, 0.0),
            1 => soc::face(FACE_PCLKB, 0.0, 0.0) / 8.0,
            3 => soc::face(FACE_PCLKB, 0.0, 0.0) / 2.0,
            // AGTLCLK (LOCO) / AGTSCLK (sub-clock, 32.768 kHz)
            4 | 6 => LOCO_HZ / f64::from(1u32 << cks),
            // event and underflow counting are not modelled
            _ => 0.0,
        }
    }
    fn period(&self) -> f64 {
        f64::from(self.reload.get()) + 1.0
    }
    fn count(&self) -> f64 {
        let hz = self.hz();
        if !self.running.get() || hz == 0.0 {
            return self.counter.get();
        }
        let n = ((soc::now_us() - self.t0.get()) * hz / 1e6 + 1e-6).floor();
        let p = self.period();
        (self.counter.get() - (n % p) + p) % p
    }
    fn start(&self) {
        if self.running.get() {
            return;
        }
        self.running.set(true);
        self.t0.set(soc::now_us());
        self.plan();
    }
    fn stop(&self) {
        if !self.running.get() {
            return;
        }
        self.counter.set(self.count());
        self.running.set(false);
        soc::cancel(self.ev.take());
    }
    fn plan(&self) {
        if !self.running.get() || self.ev.get() != 0.0 {
            return;
        }
        let hz = self.hz();
        if hz == 0.0 || soc::face(FACE_LISTENS, self.event_number(), 0.0) == 0.0 {
            return;
        }
        let (c, now) = (self.count(), soc::now_us());
        self.counter.set(c);
        self.t0.set(now);
        let at = now + (c + 1.0) * 1e6 / hz;
        self.at.set(at);
        self.ev.set(soc::at_us(at, 0));
    }
    /// The count as a 16-bit value of a register read.
    fn count_bits(&self) -> u32 {
        self.count() as u32
    }
    fn read(&self, off: u32, size: u32) -> u32 {
        if off == AGT && size >= 2 {
            return if size == 4 {
                self.count_bits() | (self.cma.get() << 16)
            } else {
                self.count_bits()
            };
        }
        if off == AGTCMA && size == 2 {
            return self.cma.get();
        }
        if off == AGTCMB && size == 2 {
            return self.cmb.get();
        }
        if off == AGTCR {
            let v = (self.b(AGTCR) & 0xf0) | if self.running.get() { 3 } else { 0 };
            return if size == 1 {
                v
            } else {
                v | (self.b(AGTMR1) << 8)
            };
        }
        if size == 1 {
            return if off < 8 {
                let v = [self.count_bits(), self.cma.get(), self.cmb.get(), 0][(off >> 1) as usize];
                (v >> ((off & 1) * 8)) & 0xff
            } else if off < 16 {
                self.b(off)
            } else {
                0
            };
        }
        self.read(off, 1) | (self.read(off + 1, 1) << 8)
    }
    fn write(&self, off: u32, value: u32, size: u32) {
        if off == AGT && size >= 2 {
            let was = self.running.get();
            self.stop();
            self.reload.set(value & 0xffff);
            self.counter.set(f64::from(value & 0xffff));
            if was {
                self.start();
            }
            return;
        }
        if off == AGTCMA && size == 2 {
            self.cma.set(value & 0xffff);
            return;
        }
        if off == AGTCMB && size == 2 {
            self.cmb.set(value & 0xffff);
            return;
        }
        if size != 1 {
            for i in 0..size {
                self.write(off + i, (value >> (8 * i)) & 0xff, 1);
            }
            return;
        }
        if off == AGTCR {
            let (v, old) = (value & 0xff, self.b(AGTCR));
            if v & 0x04 != 0 {
                // TSTOP: forced stop
                self.stop();
                self.counter.set(f64::from(self.reload.get()));
                self.set_b(AGTCR, 0);
                return;
            }
            self.set_b(AGTCR, old & v & 0xf0); // status flags clear by writing 0
            if v & 1 != 0 {
                self.start();
            } else {
                self.stop();
            }
            return;
        }
        let was = self.running.get() && (off == AGTMR1 || off == AGTMR2);
        if was {
            self.stop();
        }
        if off < 16 {
            self.set_b(off, value);
        }
        if was {
            self.start();
        }
    }
}
impl Model for Agt {
    fn regs(&self) -> &Regs {
        &self.regs
    }
    fn reset(&self) {
        soc::cancel(self.ev.take());
        self.reload.set(0xffff);
        self.counter.set(65535.0);
        self.cma.set(0xffff);
        self.cmb.set(0xffff);
        self.regs.clear();
        self.running.set(false);
        self.t0.set(0.0);
        self.underflows.set(0.0);
    }
    /// The offset and size are those of the access.
    fn read_reg(&self, off: u32, size: u32, _shift: u32) -> u32 {
        self.read(off, size)
    }
    fn write_reg(&self, off: u32, value: u32, _mask: u32, size: u32) {
        self.write(off, value, size);
    }
    /// The planned underflow.
    fn event(&self, _n: u32) {
        self.ev.set(0.0);
        self.underflows.set(self.underflows.get() + 1.0);
        self.counter.set(f64::from(self.reload.get()));
        self.t0.set(self.at.get());
        self.set_b(AGTCR, self.b(AGTCR) | 0x20); // TUNDF
        soc::face(FACE_RAISE, self.event_number(), 0.0);
        self.plan();
    }
    /// 0 the channel is `a`; 1 `hz()`; 2 `period()`; 3 `count()`; 4 `plan()`; 5 whether it runs; 6 the underflows;
    /// 7 the reload value; 8 the counter kept; 9 10 AGTCMA / AGTCMB; 11 the time counting started; 12 whether an
    /// underflow is planned; 13 `start()`; 14 `stop()`.
    fn call(&self, method: u32, a: f64, _b: f64, _c: f64) -> f64 {
        match method {
            0 => {
                self.channel.set(a as u32);
                0.0
            }
            1 => self.hz(),
            2 => self.period(),
            3 => self.count(),
            4 => {
                self.plan();
                0.0
            }
            5 => f64::from(u8::from(self.running.get())),
            6 => self.underflows.get(),
            7 => f64::from(self.reload.get()),
            8 => self.counter.get(),
            9 => f64::from(self.cma.get()),
            10 => f64::from(self.cmb.get()),
            11 => self.t0.get(),
            12 => f64::from(u8::from(self.ev.get() != 0.0)),
            13 => {
                self.start();
                0.0
            }
            _ => {
                self.stop();
                0.0
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::emu::periph::soc::mock::NOW_US;

    #[test]
    fn the_counter_counts_down_on_the_low_speed_clock() {
        let t = Agt::new();
        t.reset();
        t.write(AGTMR1, 0x40, 1); // AGTLCLK
        t.write(AGT, 99, 2);
        t.write(AGTCR, 0x01, 1);
        assert_eq!(t.read(AGTCR, 1), 3, "TSTART and TCSTF");
        NOW_US.with(|n| n.set(10.0 * 1e6 / LOCO_HZ));
        assert_eq!(t.read(AGT, 2), 89);
        NOW_US.with(|n| n.set(105.0 * 1e6 / LOCO_HZ));
        assert_eq!(t.read(AGT, 2), 94, "wrapped to the reload value");
        t.write(AGTCR, 0x04, 1);
        assert_eq!((t.read(AGT, 2), t.read(AGTCR, 1)), (99, 0), "forced stop");
        NOW_US.with(|n| n.set(0.0));
    }

    #[test]
    fn the_bytes_of_the_registers_are_read_one_at_a_time() {
        let t = Agt::new();
        t.reset();
        t.write(AGTCMA, 0x1234, 2);
        assert_eq!(t.read(AGT, 4), 0x1234_ffff);
        assert_eq!((t.read(2, 1), t.read(3, 1)), (0x34, 0x12));
        t.write(AGTMR1, 0x0340, 2);
        assert_eq!((t.b(AGTMR1), t.b(AGTMR2)), (0x40, 0x03));
        assert_eq!(t.read(AGTMR1, 2), 0x0340);
        assert_eq!(t.read(0x20, 1), 0, "past the block");
    }
}
