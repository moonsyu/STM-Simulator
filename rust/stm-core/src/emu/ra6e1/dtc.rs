//! RA6E1 Data Transfer Controller: `src/emu/ra6e1/dtc.js` before the move, as FSP r_dtc drives it: DTCCR (RRS b4)
//! 0x00, DTCVBR 0x04, DTCADMOD 0x08, DTCST (b0) 0x0C. A flat (secure) project writes DTCCR_SEC 0x10 and DTCVBR_SEC
//! 0x14: the same registers here.
//!
//! An ICU slot n whose IELSRn.DTCE is set hands its event to the DTC: it reads the address of the transfer
//! information from the vector table (DTCVBR + 4n) and runs it. The information in memory is FSP's
//! transfer_info_t: word 0 = MRA (b31:24: MD b7:6, SZ b5:4, SM b3:2) and MRB (b23:16: CHNE b7, CHNS b6, DISEL b5,
//! DTS b4, DM b3:2), then SAR, DAR, CRB (+12) and CRA (+14). After the transfer SAR, DAR, CRA and CRB are written
//! back.
//!   normal: one unit per activation, CRA counts down (0 = 65536); at 0 the transfer ends.
//!   repeat: one unit, CRAL counts down; at 0 it reloads from CRAH and the repeat area's address goes back.
//!   block:  CRAH units (0 = 256) per activation, the block area's address back after each block, CRB counts.
//! Chain (CHNE): the next information (+16) runs in the same activation, every time (CHNS 0) or when the counter
//! reached 0 (CHNS 1). The CPU gets the interrupt when an information with DISEL set ran, or when a normal or block
//! transfer ended; an end without DISEL also clears DTCE. An access the bus refuses stops the transfer.

use crate::emu::periph::{soc, Model, Regs};
use std::cell::Cell;

/// What one transfer information did.
struct Ran {
    chne: bool,
    chns: bool,
    disel: bool,
    ended: bool,
    zero: bool,
}

pub struct Dtc {
    regs: Regs,
    dtccr: Cell<u32>,
    dtcvbr: Cell<u32>,
    dtcadmod: Cell<u32>,
    dtcst: Cell<u32>,
    transfers: Cell<f64>,
    activations: Cell<f64>,
}
impl Default for Dtc {
    fn default() -> Self {
        Self::new()
    }
}
impl Dtc {
    pub fn new() -> Dtc {
        Dtc {
            regs: Regs::new(4),
            dtccr: Cell::new(0x08),
            dtcvbr: Cell::new(0),
            dtcadmod: Cell::new(0),
            dtcst: Cell::new(0),
            transfers: Cell::new(0.0),
            activations: Cell::new(0.0),
        }
    }
    fn read_bus(addr: u32, size: u32) -> Option<u32> {
        soc::bus_read(addr, size, true)
    }
    fn write_bus(addr: u32, value: u32, size: u32) -> Option<()> {
        soc::bus_write(addr, value, size, true)
    }
    /// An activation from an ICU slot: whether the IR flag is set for the CPU (bit 0) and DTCE cleared (bit 1).
    fn activate(&self, slot: u32) -> u32 {
        self.activations.set(self.activations.get() + 1.0);
        let vector = match Self::read_bus(self.dtcvbr.get().wrapping_add(slot.wrapping_mul(4)), 4) {
            Some(v) if v != 0 => v,
            _ => return 1,
        };
        let (mut addr, mut cpu, mut clear) = (vector, false, false);
        for _ in 0..64 {
            let Some(r) = self.run(addr) else {
                return 1;
            };
            if r.disel {
                cpu = true;
            }
            if r.ended {
                cpu = true;
                if !r.disel {
                    clear = true;
                }
            }
            if !r.chne || (r.chns && !r.zero) {
                break;
            }
            addr = addr.wrapping_add(16);
        }
        u32::from(cpu) | u32::from(clear) << 1
    }
    /// One transfer information at `addr`: the transfer of this activation and the write-back.
    fn run(&self, addr: u32) -> Option<Ran> {
        let word = Self::read_bus(addr, 4)?;
        let (mra, mrb) = ((word >> 24) & 0xff, (word >> 16) & 0xff);
        let (md, sz, sm) = ((mra >> 6) & 3, (mra >> 4) & 3, (mra >> 2) & 3);
        let (dm, dts) = ((mrb >> 2) & 3, (mrb >> 4) & 1 != 0);
        if sz == 3 || md == 3 {
            return None;
        }
        let bytes = 1u32 << sz;
        // The step of an address mode, as a number to add (to wrap around).
        let step = |m: u32| match m {
            2 => bytes,
            3 => bytes.wrapping_neg(),
            _ => 0,
        };
        let sar0 = Self::read_bus(addr.wrapping_add(4), 4);
        let dar0 = Self::read_bus(addr.wrapping_add(8), 4);
        let crb0 = Self::read_bus(addr.wrapping_add(12), 2);
        let cra0 = Self::read_bus(addr.wrapping_add(14), 2);
        let (mut sar, mut dar, mut crb, mut cra) = (sar0?, dar0?, crb0?, cra0?);
        let moved = |sar: &mut u32, dar: &mut u32| -> Option<()> {
            let v = Self::read_bus(*sar, bytes)?;
            Self::write_bus(*dar, v, bytes)?;
            *sar = sar.wrapping_add(step(sm));
            *dar = dar.wrapping_add(step(dm));
            self.transfers.set(self.transfers.get() + 1.0);
            Some(())
        };
        let (mut ended, mut zero) = (false, false);
        if md == 0 {
            moved(&mut sar, &mut dar)?;
            let c = (if cra != 0 { cra } else { 0x10000 }) - 1;
            cra = c & 0xffff;
            ended = c == 0;
            zero = ended;
        } else {
            let crah = (cra >> 8) & 0xff;
            let size = if crah != 0 { crah } else { 256 };
            let back =
                |address: u32, mode: u32| address.wrapping_sub(step(mode).wrapping_mul(size));
            if md == 1 {
                moved(&mut sar, &mut dar)?;
                let cral = (if cra & 0xff != 0 { cra & 0xff } else { 256 }) - 1;
                if cral == 0 {
                    zero = true;
                    cra = (crah << 8) | crah;
                    if dts {
                        sar = back(sar, sm);
                    } else {
                        dar = back(dar, dm);
                    }
                } else {
                    cra = (crah << 8) | cral;
                }
            } else {
                for _ in 0..size {
                    moved(&mut sar, &mut dar)?;
                }
                if dts {
                    sar = back(sar, sm);
                } else {
                    dar = back(dar, dm);
                }
                let c = (if crb != 0 { crb } else { 0x10000 }) - 1;
                crb = c & 0xffff;
                ended = c == 0;
                zero = ended;
            }
        }
        Self::write_bus(addr.wrapping_add(4), sar, 4)?;
        Self::write_bus(addr.wrapping_add(8), dar, 4)?;
        Self::write_bus(addr.wrapping_add(12), crb, 2)?;
        Self::write_bus(addr.wrapping_add(14), cra, 2)?;
        Some(Ran {
            chne: mrb & 0x80 != 0,
            chns: mrb & 0x40 != 0,
            disel: mrb & 0x20 != 0,
            ended,
            zero,
        })
    }
}
impl Model for Dtc {
    fn regs(&self) -> &Regs {
        &self.regs
    }
    fn reset(&self) {
        self.dtccr.set(0x08);
        self.dtcvbr.set(0);
        self.dtcadmod.set(0);
        self.dtcst.set(0);
        self.transfers.set(0.0);
        self.activations.set(0.0);
    }
    /// The offset and size are those of the access.
    fn read_reg(&self, off: u32, size: u32, _shift: u32) -> u32 {
        let off = if (0x10..0x18).contains(&off) {
            off - 0x10
        } else {
            off
        };
        match off {
            0x00 => self.dtccr.get(),
            0x04 => match size {
                4 => self.dtcvbr.get(),
                2 => self.dtcvbr.get() & 0xffff,
                _ => self.dtcvbr.get() & 0xff,
            },
            0x08 => self.dtcadmod.get(),
            0x0c => self.dtcst.get(),
            _ => 0, // DTCSTS (0x0E): not active; the other registers read 0
        }
    }
    fn write_reg(&self, off: u32, v: u32, _mask: u32, size: u32) {
        let off = if (0x10..0x18).contains(&off) {
            off - 0x10
        } else {
            off
        };
        match off {
            0x00 => self.dtccr.set(v & 0x18),
            0x04..=0x07 => {
                let sh = (off & 3) * 8;
                let mask = match size {
                    4 => 0xffff_ffff_u32,
                    2 => 0xffff,
                    _ => 0xff,
                } << sh;
                self.dtcvbr
                    .set((self.dtcvbr.get() & !mask) | ((v << sh) & mask));
            }
            0x08 => self.dtcadmod.set(v & 1),
            0x0c => self.dtcst.set(v & 1),
            _ => {}
        }
    }
    fn event(&self, _n: u32) {}
    /// 0 `enabled()`; 1 `activate(a)`: bit 0 the CPU gets the interrupt, bit 1 DTCE is cleared; 2 the units
    /// transferred; 3 the activations; 4 DTCCR; 5 DTCVBR; 6 DTCADMOD; 7 DTCST.
    fn call(&self, method: u32, a: f64, _b: f64, _c: f64) -> f64 {
        match method {
            0 => f64::from(self.dtcst.get() & 1),
            1 => f64::from(self.activate(a as u32)),
            2 => self.transfers.get(),
            3 => self.activations.get(),
            4 => f64::from(self.dtccr.get()),
            5 => f64::from(self.dtcvbr.get()),
            6 => f64::from(self.dtcadmod.get()),
            _ => f64::from(self.dtcst.get()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_secure_registers_are_the_same_registers() {
        let d = Dtc::new();
        d.reset();
        assert_eq!(d.read_reg(0x00, 1, 0), 0x08);
        d.write_reg(0x14, 0x2000_0100, 0, 4);
        assert_eq!(d.read_reg(0x04, 4, 0), 0x2000_0100);
        d.write_reg(0x05, 0xab, 0, 1);
        assert_eq!(d.dtcvbr.get(), 0x2000_ab00);
        assert_eq!(
            d.read_reg(0x05, 1, 0),
            0,
            "only the register's own offset reads"
        );
        d.write_reg(0x1c, 1, 0, 1);
        assert_eq!(d.dtcst.get(), 0, "0x1C is no register");
        d.write_reg(0x0c, 0xff, 0, 1);
        assert_eq!(d.call(0, 0.0, 0.0, 0.0), 1.0);
    }

    #[test]
    fn a_vector_the_bus_refuses_leaves_the_event_to_the_cpu() {
        let d = Dtc::new();
        d.reset();
        assert_eq!(d.activate(3), 1, "the mock bus refuses every read");
        assert_eq!(d.activations.get(), 1.0);
    }
}
