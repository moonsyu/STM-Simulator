//! RA6E1 Event Link Controller: `src/emu/ra6e1/elc.js` before the move (RA6E1 User's Manual 18; R_ELC_Type):
//! ELCR (ELCON b7) at 0x00, ELSEGR0/1 (software events: WI b7, WE b6, SEG b0) at 0x02 / 0x04, ELSRn (ELS b8:0) at
//! 0x10 + 4n.
//!
//! An event a peripheral raises reaches the ELSRn slots that select it while ELCON is set. The modelled consumer is
//! ADC0 (ELSR8); a link to another peripheral is kept as written and does nothing. A SEG write with WE already set
//! raises ELC_SOFTWARE_EVENT_n (0xB5 + n).

use crate::emu::periph::{soc, Model, Regs};
use std::cell::Cell;

const ELSR_COUNT: usize = 23;
/// What the JavaScript class does for the model (`_face`).
/// The links changed: the timers plan their events again (`soc.listenersChanged`).
const FACE_LISTENERS: u32 = 0;
/// The event `a` is raised (`soc.raiseEvent`).
const FACE_RAISE: u32 = 1;
/// The link to ADC0 fired (`soc.adc0.elcTrigger('A')`).
const FACE_ADC0: u32 = 2;

pub struct Elc {
    regs: Regs,
    elcr: Cell<u32>,
    elsegr: [Cell<u32>; 2],
    elsr: [Cell<u32>; ELSR_COUNT],
    links: Cell<f64>,
}
impl Default for Elc {
    fn default() -> Self {
        Self::new()
    }
}
impl Elc {
    pub fn new() -> Elc {
        Elc {
            regs: Regs::new(4),
            elcr: Cell::new(0),
            elsegr: Default::default(),
            elsr: Default::default(),
            links: Cell::new(0.0),
        }
    }
    fn enabled(&self) -> bool {
        self.elcr.get() & 0x80 != 0
    }
    /// The slot of an offset (ELSRn), when it is the start of one.
    fn slot(off: u32) -> Option<usize> {
        let n = (off.wrapping_sub(0x10) >> 2) as usize;
        (off >= 0x10 && n < ELSR_COUNT).then_some(n)
    }
    fn event(&self, event: u32) {
        if !self.enabled() {
            return;
        }
        for n in 0..ELSR_COUNT {
            if self.elsr[n].get() == event {
                self.links.set(self.links.get() + 1.0);
                if n == 8 {
                    soc::face(FACE_ADC0, 0.0, 0.0);
                }
            }
        }
    }
}
impl Model for Elc {
    fn regs(&self) -> &Regs {
        &self.regs
    }
    fn reset(&self) {
        self.elcr.set(0);
        for r in self.elsegr.iter().chain(&self.elsr) {
            r.set(0);
        }
        self.links.set(0.0);
    }
    /// The offset and size are those of the access (the registers are bytes and half-words).
    fn read_reg(&self, off: u32, size: u32, _shift: u32) -> u32 {
        if off == 0x00 {
            return self.elcr.get();
        }
        if off == 0x02 || off == 0x04 {
            return self.elsegr[((off - 2) >> 1) as usize].get();
        }
        if let Some(n) = Self::slot(off) {
            let v = if off & 3 == 0 { self.elsr[n].get() } else { 0 };
            return if size == 1 { v & 0xff } else { v };
        }
        0
    }
    fn write_reg(&self, off: u32, v: u32, _mask: u32, _size: u32) {
        if off == 0x00 {
            self.elcr.set(v & 0x80);
            soc::face(FACE_LISTENERS, 0.0, 0.0);
            return;
        }
        if off == 0x02 || off == 0x04 {
            // WE can be changed only while WI is written 0; SEG takes a 1 only while WE is already set (r_elc's
            // three writes).
            let n = (off - 2) >> 1;
            let old = self.elsegr[n as usize].get();
            if v & 0x80 != 0 {
                return;
            }
            let generate = v & 0x40 != 0 && old & 0x40 != 0 && v & 1 != 0;
            self.elsegr[n as usize].set(v & 0x40);
            if generate {
                soc::face(FACE_RAISE, f64::from(0xb5 + n), 0.0);
            }
            return;
        }
        if let Some(n) = Self::slot(off).filter(|_| off & 3 == 0) {
            self.elsr[n].set(v & 0x1ff);
            soc::face(FACE_LISTENERS, 0.0, 0.0);
        }
    }
    fn event(&self, _n: u32) {}
    /// 0 `enabled()`; 1 `listens(a)`; 2 `event(a)`; 3 the links that fired; 4 ELCR; 5 ELSEGRa; 6 ELSRa.
    fn call(&self, method: u32, a: f64, _b: f64, _c: f64) -> f64 {
        let n = a as usize;
        match method {
            0 => f64::from(u8::from(self.enabled())),
            1 => f64::from(u8::from(
                self.enabled() && self.elsr.iter().any(|s| f64::from(s.get()) == a),
            )),
            2 => {
                // An event that is no whole number selects no slot.
                if a >= 0.0 && a.fract() == 0.0 {
                    self.event(a as u32);
                }
                0.0
            }
            3 => self.links.get(),
            4 => f64::from(self.elcr.get()),
            5 => f64::from(self.elsegr.get(n).map_or(0, Cell::get)),
            _ => f64::from(self.elsr.get(n).map_or(0, Cell::get)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_software_event_needs_the_three_writes() {
        let e = Elc::new();
        e.reset();
        soc::mock::take(soc::FACE);
        e.write_reg(0x02, 0x41, 0, 1);
        assert!(soc::mock::take(soc::FACE).is_empty(), "WE was not set yet");
        e.write_reg(0x02, 0x41, 0, 1);
        assert_eq!(
            soc::mock::take(soc::FACE),
            [(f64::from(FACE_RAISE), 181.0, 0.0)]
        );
        e.write_reg(0x04, 0xc1, 0, 1);
        assert_eq!(e.read_reg(0x04, 1, 0), 0, "WI set: the write is ignored");
    }

    #[test]
    fn a_link_takes_its_event_only_while_the_controller_is_on() {
        let e = Elc::new();
        e.reset();
        e.write_reg(0x10 + 8 * 4, 0x123, 0, 2);
        assert_eq!(e.read_reg(0x10 + 8 * 4, 2, 0), 0x123);
        assert_eq!(e.read_reg(0x10 + 8 * 4, 1, 0), 0x23);
        assert_eq!(e.read_reg(0x10 + 8 * 4 + 2, 2, 0), 0);
        assert_eq!(e.call(1, 291.0, 0.0, 0.0), 0.0);
        e.write_reg(0x00, 0xff, 0, 1);
        assert_eq!(e.call(1, 291.0, 0.0, 0.0), 1.0);
        soc::mock::take(soc::FACE);
        e.call(2, 291.0, 0.0, 0.0);
        assert_eq!(e.call(3, 0.0, 0.0, 0.0), 1.0);
        assert_eq!(
            soc::mock::take(soc::FACE),
            [(f64::from(FACE_ADC0), 0.0, 0.0)]
        );
    }
}
