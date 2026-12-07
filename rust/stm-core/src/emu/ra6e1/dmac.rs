//! RA6E1 DMA Controller (DMAC, 8 channels): `src/emu/ra6e1/dmac.js` before the move, as FSP r_dmac drives it.
//! Channel n at 0x40 n: DMSAR 0x00, DMDAR 0x04, DMCRA 0x08 (DMCRAL b15:0, DMCRAH b25:16), DMCRB 0x0C, DMTMD 0x10
//! (DCTG b1:0, SZ b9:8, DTS b13:12, MD b15:14), DMINT 0x13 (DTIE b4, ESIE b3, RPTIE b2), DMAMD 0x14 (DM b7:6, SM
//! b15:14), DMOFR 0x18, DMCNT 0x1C (DTE), DMREQ 0x1D (SWREQ b0, CLRS b4), DMSTS 0x1E (ESIF b0, DTIF b4, ACT b7).
//! DMAST (DMST) at 0x200. The activation event of channel n is ICU DELSRn.
//!
//! A request (the DELSR event with DCTG = 01b, or DMREQ.SWREQ with DCTG = 00b) moves:
//!   normal: one unit, DMCRA counts down; at 0 the transfer ends;
//!   repeat: one unit, DMCRAL counts down; at 0 it reloads from DMCRAH, the repeat area (DTS) goes back to its start
//!           and DMCRB counts down (the end at 0); with RPTIE each repeat-size end stops the channel and interrupts;
//!   block:  DMCRAH units per request, the block area back after each block, DMCRB counts the blocks.
//! The end clears DTE, sets DTIF and, with DTIE, raises DMACn_INT (event 0x20 + n). A software start with CLRS = 1
//! keeps requesting until the channel stops. Transfers take no time. Repeat-block mode (MD 11b) is not modelled.

use crate::emu::periph::{soc, Model, Regs};
use std::cell::Cell;

const CHANNELS: u32 = 8;
const MAX_UNITS: u32 = 1 << 20;
const DMAST: u32 = 0x200;
const SIZE: u32 = 0x300;

/// What the JavaScript class does for the model (`_face`).
/// The activation event of channel `a` (ICU DELSRn).
const FACE_DELSR: u32 = 0;
/// A channel started or stopped listening (`soc.listenersChanged`).
const FACE_LISTENERS: u32 = 1;
/// The event `a` is raised (`soc.raiseEvent`).
const FACE_RAISE: u32 = 2;

pub struct Dmac {
    /// The channels' bytes (0x40 each), then the common block from 0x200 (DMAST apart).
    regs: Regs,
    dmast: Cell<u32>,
    transfers: Cell<f64>,
}
impl Default for Dmac {
    fn default() -> Self {
        Self::new()
    }
}
impl Dmac {
    pub fn new() -> Dmac {
        Dmac {
            regs: Regs::new(SIZE as usize),
            dmast: Cell::new(0),
            transfers: Cell::new(0.0),
        }
    }
    fn byte(&self, at: u32) -> u32 {
        if at >= SIZE {
            return 0;
        }
        (self.regs.get(at & !3) >> ((at & 3) * 8)) & 0xff
    }
    fn set_byte(&self, at: u32, v: u32) {
        if at >= SIZE {
            return;
        }
        let (word, sh) = (at & !3, (at & 3) * 8);
        self.regs.set(
            word,
            (self.regs.get(word) & !(0xff << sh)) | ((v & 0xff) << sh),
        );
    }
    /// A register of channel `n`, little-endian (the bytes past the channel's block read 0).
    fn reg(&self, n: u32, off: u32, size: u32) -> u32 {
        (0..size)
            .filter(|i| off + i < 0x40)
            .fold(0, |v, i| v | self.byte(n * 0x40 + off + i) << (8 * i))
    }
    fn put(&self, n: u32, off: u32, v: u32, size: u32) {
        for i in (0..size).filter(|i| off + i < 0x40) {
            self.set_byte(n * 0x40 + off + i, v >> (8 * i));
        }
    }
    fn delsr(n: u32) -> f64 {
        soc::face(FACE_DELSR, f64::from(n), 0.0)
    }
    fn active(&self, n: u32) -> bool {
        self.dmast.get() & 1 != 0 && self.reg(n, 0x1c, 1) & 1 != 0
    }
    /// The channels that wait for `event` (DELSR with DCTG = 01b and DTE set).
    fn waiting(&self, event: f64) -> impl Iterator<Item = u32> + '_ {
        (0..CHANNELS).filter(move |&n| {
            self.active(n) && self.reg(n, 0x10, 2) & 3 == 1 && Self::delsr(n) == event
        })
    }
    /// DMREQ.SWREQ with DCTG = 00b: one request, or (CLRS) requests until the channel stops.
    fn software(&self, n: u32) {
        if !self.active(n) || self.reg(n, 0x10, 2) & 3 != 0 {
            return;
        }
        let repeat = self.reg(n, 0x1d, 1) & 0x10 != 0;
        // A request that moves nothing (repeat-block mode, 8-byte size: not modelled) ends the loop.
        let mut units = 0;
        loop {
            let moved = self.request(n);
            units += moved;
            if !(moved != 0
                && repeat
                && self.active(n)
                && self.reg(n, 0x1d, 1) & 1 != 0
                && units < MAX_UNITS)
            {
                break;
            }
        }
        if !repeat || !self.active(n) {
            self.put(n, 0x1d, self.reg(n, 0x1d, 1) & !1, 1);
        }
    }
    /// One request on channel `n`; the answer is the units moved.
    fn request(&self, n: u32) -> u32 {
        let (tmd, amd) = (self.reg(n, 0x10, 2), self.reg(n, 0x14, 2));
        let (md, sz, dts) = ((tmd >> 14) & 3, (tmd >> 8) & 3, (tmd >> 12) & 3);
        if md == 3 || sz == 3 {
            return 0;
        }
        let bytes = 1u32 << sz;
        let (sm, dm, ofr) = ((amd >> 14) & 3, (amd >> 6) & 3, self.reg(n, 0x18, 4));
        // The step of an address mode, as a number to add (to wrap around): offset, increment, decrement.
        let step = |m: u32| match m {
            1 => ofr,
            2 => bytes,
            3 => bytes.wrapping_neg(),
            _ => 0,
        };
        let (mut sar, mut dar) = (self.reg(n, 0x00, 4), self.reg(n, 0x04, 4));
        let (mut units, mut stop) = (0u32, false);
        let mut moved = |sar: &mut u32, dar: &mut u32, stop: &mut bool| {
            let done =
                soc::bus_read(*sar, bytes, true).and_then(|v| soc::bus_write(*dar, v, bytes, true));
            if done.is_none() {
                *stop = true;
                return;
            }
            *sar = sar.wrapping_add(step(sm));
            *dar = dar.wrapping_add(step(dm));
            units += 1;
            self.transfers.set(self.transfers.get() + 1.0);
        };
        let cra = self.reg(n, 0x08, 4);
        let crah = (cra >> 16) & 0x3ff;
        let size = if crah != 0 { crah } else { 1024 };
        let back = |address: u32, mode: u32| address.wrapping_sub(step(mode).wrapping_mul(size));
        let (mut end, mut escape) = (false, false);
        if md == 0 {
            moved(&mut sar, &mut dar, &mut stop);
            let c = (cra & 0x3ff_ffff).wrapping_sub(1) & 0x3ff_ffff;
            self.put(n, 0x08, c, 4);
            end = c == 0;
        } else {
            let crb = self.reg(n, 0x0c, 4) & 0xffff;
            let mut cral = cra & 0xffff;
            let mut blocks_left = if crb != 0 { crb } else { 0x10000 };
            let mut wrapped = false;
            if md == 1 {
                moved(&mut sar, &mut dar, &mut stop);
                cral = (if cral != 0 { cral } else { size }) - 1;
                if cral == 0 {
                    cral = crah;
                    wrapped = true;
                }
            } else {
                for _ in 0..size {
                    if stop {
                        break;
                    }
                    moved(&mut sar, &mut dar, &mut stop);
                }
                wrapped = true;
            }
            if wrapped {
                if dts == 1 {
                    sar = back(sar, sm);
                } else if dts == 0 {
                    dar = back(dar, dm);
                }
                blocks_left -= 1;
                self.put(n, 0x0c, blocks_left & 0xffff, 4);
                if blocks_left == 0 {
                    end = true;
                } else if self.reg(n, 0x13, 1) & 0x04 != 0 {
                    escape = true;
                }
            }
            self.put(n, 0x08, (crah << 16) | (cral & 0xffff), 4);
        }
        self.put(n, 0x00, sar, 4);
        self.put(n, 0x04, dar, 4);
        if stop {
            self.put(n, 0x1c, 0, 1);
            return units;
        }
        let dmint = self.reg(n, 0x13, 1);
        if end {
            self.put(n, 0x1c, 0, 1);
            self.put(n, 0x1e, self.reg(n, 0x1e, 1) | 0x10, 1);
            if dmint & 0x10 != 0 {
                soc::face(FACE_RAISE, f64::from(0x20 + n), 0.0);
            }
        } else if escape {
            self.put(n, 0x1c, 0, 1);
            self.put(n, 0x1e, self.reg(n, 0x1e, 1) | 0x01, 1);
            soc::face(FACE_RAISE, f64::from(0x20 + n), 0.0);
        }
        units
    }
    fn write(&self, off: u32, v: u32, size: u32) {
        if off >= DMAST {
            if off == DMAST {
                self.dmast.set(v & 1);
                soc::face(FACE_LISTENERS, 0.0, 0.0);
            } else {
                self.set_byte(off, v);
            }
            return;
        }
        let (n, r) = (off >> 6, off & 0x3f);
        if size == 4 && r == 0x1c {
            self.write(off, v & 0xff, 1);
            self.write(off + 1, (v >> 8) & 0xff, 1);
            self.write(off + 2, (v >> 16) & 0xff, 1);
            return;
        }
        if r == 0x1e {
            // flags clear by writing 0
            self.put(n, 0x1e, self.reg(n, 0x1e, 1) & v & 0x11, 1);
            return;
        }
        self.put(n, r, v, size);
        if r == 0x1c {
            soc::face(FACE_LISTENERS, 0.0, 0.0);
        }
        if r == 0x1d && v & 1 != 0 {
            self.software(n);
        }
    }
}
impl Model for Dmac {
    fn regs(&self) -> &Regs {
        &self.regs
    }
    fn reset(&self) {
        self.regs.clear();
        self.dmast.set(0);
        self.transfers.set(0.0);
    }
    /// The offset and size are those of the access.
    fn read_reg(&self, off: u32, size: u32, _shift: u32) -> u32 {
        if off >= DMAST {
            return if off == DMAST {
                self.dmast.get()
            } else {
                self.byte(off)
            };
        }
        let (n, r) = (off >> 6, off & 0x3f);
        if r == 0x1e {
            return self.reg(n, 0x1e, 1) & 0x11; // DMSTS: ACT reads 0 (a transfer takes no time)
        }
        self.reg(n, r, size)
    }
    fn write_reg(&self, off: u32, value: u32, _mask: u32, size: u32) {
        self.write(off, value, size);
    }
    fn event(&self, _n: u32) {}
    /// 0 `listens(a)`; 1 `event(a)`; 2 `reg(a, b, c)`; 3 `active(a)`; 4 `software(a)`; 5 `request(a)`; 6 DMAST;
    /// 7 the units transferred.
    fn call(&self, method: u32, a: f64, b: f64, c: f64) -> f64 {
        let n = a as u32 & 7;
        match method {
            0 => f64::from(u8::from(self.waiting(a).next().is_some())),
            1 => {
                // The channels are looked at one after the other: a request may stop or start another.
                for n in 0..CHANNELS {
                    if self.active(n) && self.reg(n, 0x10, 2) & 3 == 1 && Self::delsr(n) == a {
                        self.request(n);
                    }
                }
                0.0
            }
            2 => f64::from(self.reg(n, b as u32 & 0x3f, c as u32)),
            3 => f64::from(u8::from(self.active(n))),
            4 => {
                self.software(n);
                0.0
            }
            5 => f64::from(self.request(n)),
            6 => f64::from(self.dmast.get()),
            _ => self.transfers.get(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_registers_of_a_channel_are_bytes_read_in_any_size() {
        let d = Dmac::new();
        d.reset();
        d.write(0x40 + 0x10, 0x4201, 2);
        d.write(0x40 + 0x13, 0x14, 1);
        assert_eq!(d.reg(1, 0x10, 4), 0x1400_4201);
        assert_eq!(d.read_reg(0x40 + 0x10, 2, 0), 0x4201);
        d.write(0x40 + 0x1c, 0x00ff_0001, 4);
        assert_eq!(d.reg(1, 0x1c, 1), 1, "DTE");
        assert_eq!(d.reg(1, 0x1e, 1), 0, "the status flags only clear");
        assert!(!d.active(1), "DMAST is off");
        d.write(DMAST, 1, 1);
        assert!(d.active(1));
        d.write(0x234, 0xab, 1);
        assert_eq!(
            d.read_reg(0x234, 1, 0),
            0xab,
            "the common block keeps bytes"
        );
    }

    #[test]
    fn a_transfer_the_bus_refuses_stops_the_channel() {
        let d = Dmac::new();
        d.reset();
        d.write(DMAST, 1, 1);
        d.write(0x08, 4, 4);
        d.write(0x1c, 1, 1);
        assert_eq!(d.request(0), 0, "the mock bus refuses every access");
        assert_eq!(d.reg(0, 0x1c, 1), 0, "DTE cleared");
        assert_eq!(d.reg(0, 0x08, 4), 3, "the count went down all the same");
    }
}
