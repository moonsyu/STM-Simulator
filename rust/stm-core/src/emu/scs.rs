//! System control space and private peripheral bus (0xE000_0000..0xE00F_FFFF): the NVIC (exception state), SCB,
//! SysTick, DWT, ITM, CoreDebug and the FPU control registers (`src/emu/scs.js` before the move).

use super::cpu::Cpu;
use super::{host, Flag};
use crate::raconfig::js_round;
use serde_json::{json, Value};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::mem::offset_of;

pub const EXC_RESET: usize = 1;
pub const EXC_NMI: usize = 2;
pub const EXC_HARDFAULT: usize = 3;
pub const EXC_MEMMANAGE: usize = 4;
pub const EXC_BUSFAULT: usize = 5;
pub const EXC_USAGEFAULT: usize = 6;
pub const EXC_SVCALL: usize = 11;
pub const EXC_DEBUGMON: usize = 12;
pub const EXC_PENDSV: usize = 14;
pub const EXC_SYSTICK: usize = 15;
pub const NUM_IRQ: usize = 96;
pub const NUM_EXC: usize = 16 + NUM_IRQ;
const PRIO_MASK: u32 = 0xf0;

/// CFSR bits.
pub mod cfsr {
    pub const IACCVIOL: u32 = 1 << 0;
    pub const MMARVALID: u32 = 1 << 7;
    pub const IBUSERR: u32 = 1 << 8;
    pub const PRECISERR: u32 = 1 << 9;
    pub const UNSTKERR: u32 = 1 << 11;
    pub const STKERR: u32 = 1 << 12;
    pub const BFARVALID: u32 = 1 << 15;
    pub const UNDEFINSTR: u32 = 1 << 16;
    pub const INVSTATE: u32 = 1 << 17;
    pub const INVPC: u32 = 1 << 18;
    pub const NOCP: u32 = 1 << 19;
    pub const UNALIGNED: u32 = 1 << 24;
    pub const DIVBYZERO: u32 = 1 << 25;
}

/// Which exceptions are active and pending and their priorities, by exception number (IRQn + 16).
#[repr(C)]
pub struct Nvic {
    pub pending: [Cell<u8>; NUM_EXC],
    pub active: [Cell<u8>; NUM_EXC],
    pub enabled: [Cell<u8>; NUM_EXC],
    pub lines: [Cell<u8>; NUM_IRQ],
    pub prio: [Cell<i16>; NUM_EXC],
    pub prigroup: Cell<u32>,
    pub group_mask: Cell<u32>,
    pub dirty: Flag,
    pub active_count: Cell<i32>,
    pub active_group: Cell<i32>,
    pub sev_on_pend: Flag,
    pub cpu: Cell<*const Cpu>,
}
impl Nvic {
    fn new() -> Nvic {
        let nvic = Nvic {
            pending: [const { Cell::new(0) }; NUM_EXC],
            active: [const { Cell::new(0) }; NUM_EXC],
            enabled: [const { Cell::new(0) }; NUM_EXC],
            lines: [const { Cell::new(0) }; NUM_IRQ],
            prio: [const { Cell::new(0) }; NUM_EXC],
            prigroup: Cell::new(0),
            group_mask: Cell::new(0xfe),
            dirty: Cell::new(1),
            active_count: Cell::new(0),
            active_group: Cell::new(256),
            sev_on_pend: Cell::new(0),
            cpu: Cell::new(std::ptr::null()),
        };
        nvic.reset();
        nvic
    }
    pub fn reset(&self) {
        for n in 0..NUM_EXC {
            self.pending[n].set(0);
            self.active[n].set(0);
            self.enabled[n].set(0);
            self.prio[n].set(0);
        }
        for line in &self.lines {
            line.set(0);
        }
        self.prio[EXC_RESET].set(-3);
        self.prio[EXC_NMI].set(-2);
        self.prio[EXC_HARDFAULT].set(-1);
        for n in [EXC_NMI, EXC_HARDFAULT, EXC_SVCALL, EXC_PENDSV, EXC_SYSTICK] {
            self.enabled[n].set(1);
        }
        self.set_pri_group(0);
        self.active_count.set(0);
        self.active_group.set(256);
        self.dirty.set(1);
        self.sev_on_pend.set(0);
    }
    pub fn set_pri_group(&self, g: u32) {
        self.prigroup.set(g & 7);
        self.group_mask
            .set((0xff << (self.prigroup.get() + 1)) & 0xff);
        self.recompute_active();
        self.dirty.set(1);
    }
    #[inline]
    pub fn group_pri(&self, p: i32) -> i32 {
        if p < 0 {
            p
        } else {
            p & self.group_mask.get() as i32
        }
    }
    #[inline]
    pub fn prio(&self, n: usize) -> i32 {
        i32::from(self.prio[n].get())
    }
    // ---- for the peripheral models ----
    pub fn set_pending(&self, irq: i32) {
        if irq >= 0 && (irq as usize) < NUM_IRQ {
            self.set_pending_exc(irq as usize + 16);
        }
    }
    pub fn clear_pending(&self, irq: i32) {
        if irq >= 0 && (irq as usize) < NUM_IRQ {
            self.clear_pending_exc(irq as usize + 16);
        }
    }
    pub fn set_line(&self, irq: i32, active: bool) {
        if irq < 0 || irq as usize >= NUM_IRQ {
            return;
        }
        let (irq, on) = (irq as usize, u8::from(active));
        if self.lines[irq].get() == on {
            return;
        }
        self.lines[irq].set(on);
        if on != 0 && self.active[irq + 16].get() == 0 {
            self.set_pending_exc(irq + 16);
        }
    }
    pub fn set_pending_exc(&self, n: usize) {
        if n >= NUM_EXC || self.pending[n].get() != 0 {
            return;
        }
        self.pending[n].set(1);
        self.dirty.set(1);
        if self.sev_on_pend.get() != 0 && n >= 16 {
            // SAFETY: the core this NVIC belongs to, set when the core was made; null before that.
            if let Some(cpu) = unsafe { self.cpu.get().as_ref() } {
                cpu.event_reg.set(1);
            }
        }
    }
    pub fn clear_pending_exc(&self, n: usize) {
        if n >= NUM_EXC || self.pending[n].get() == 0 {
            return;
        }
        // A level signal still holds it.
        if n >= 16 && self.lines[n - 16].get() != 0 && self.active[n].get() == 0 {
            return;
        }
        self.pending[n].set(0);
        self.dirty.set(1);
    }
    pub fn set_enabled(&self, n: usize, on: bool) {
        if n < NUM_EXC && self.enabled[n].get() != u8::from(on) {
            self.enabled[n].set(u8::from(on));
            self.dirty.set(1);
        }
    }
    pub fn set_priority(&self, n: usize, p: u32) {
        if n <= EXC_HARDFAULT || n >= NUM_EXC {
            return;
        }
        self.prio[n].set((p & PRIO_MASK) as i16);
        if self.active[n].get() != 0 {
            self.recompute_active();
        }
        self.dirty.set(1);
    }
    pub fn activate(&self, n: usize) {
        self.pending[n].set(0);
        if self.active[n].get() == 0 {
            self.active[n].set(1);
            self.active_count.set(self.active_count.get() + 1);
        }
        let g = self.group_pri(self.prio(n));
        if g < self.active_group.get() {
            self.active_group.set(g);
        }
        self.dirty.set(1);
    }
    pub fn deactivate(&self, n: usize) {
        if self.active[n].get() != 0 {
            self.active[n].set(0);
            self.active_count.set(self.active_count.get() - 1);
        }
        // Level type: pending again while the signal stays.
        if n >= 16 && self.lines[n - 16].get() != 0 {
            self.pending[n].set(1);
        }
        self.recompute_active();
        self.dirty.set(1);
    }
    fn recompute_active(&self) {
        let (mut g, mut c) = (256, 0);
        for n in 1..NUM_EXC {
            if self.active[n].get() != 0 {
                c += 1;
                let p = self.group_pri(self.prio(n));
                if p < g {
                    g = p;
                }
            }
        }
        self.active_group.set(g);
        self.active_count.set(c);
    }
    /// The pending exception of the highest priority (enabled ones only, unless told); 0 when there is none.
    pub fn best_pending(&self, include_disabled: bool) -> usize {
        let (mut best, mut bp) = (0, 1000);
        for n in 1..NUM_EXC {
            if self.pending[n].get() != 0 && (include_disabled || self.enabled[n].get() != 0) {
                let p = self.prio(n);
                if p < bp {
                    bp = p;
                    best = n;
                }
            }
        }
        best
    }
    pub fn any_external_pending(&self) -> bool {
        (16..NUM_EXC).any(|n| self.pending[n].get() != 0)
    }
}

const SYST_CSR: u32 = 0xe010;
const DWT_BASE: u32 = 0x1000;
const SCS_BASE: u32 = 0xe000;

/// The PPB device: `bus.map(0xE0000000, 0x100000, scs, 'PPB')`.
#[repr(C)]
pub struct Scs {
    pub st_div: Cell<f64>,
    pub nvic: Nvic,
    pub cpu: Cell<*const Cpu>,
    // SCB
    pub vtor: Cell<u32>,
    pub aircr: Cell<u32>,
    pub scr: Cell<u32>,
    pub ccr: Cell<u32>,
    pub shcsr_bits: Cell<u32>,
    pub cfsr: Cell<u32>,
    pub hfsr: Cell<u32>,
    pub dfsr: Cell<u32>,
    pub mmfar: Cell<u32>,
    pub bfar: Cell<u32>,
    pub afsr: Cell<u32>,
    pub actlr: Cell<u32>,
    pub cpacr: Cell<u32>,
    pub fpccr: Cell<u32>,
    pub fpcar: Cell<u32>,
    pub fpdscr: Cell<u32>,
    // SysTick
    pub st_ctrl: Cell<u32>,
    pub st_load: Cell<u32>,
    pub st_val: Cell<u32>,
    // DWT
    pub dwt_ctrl: Cell<u32>,
    pub cyccnt: Cell<u32>,
    // ITM
    pub itm_ter: Cell<u32>,
    pub itm_tpr: Cell<u32>,
    pub itm_tcr: Cell<u32>,
    // CoreDebug
    pub dhcsr: Cell<u32>,
    pub demcr: Cell<u32>,
    pub dcrdr: Cell<u32>,
    // MPU (kept, not enforced)
    pub mpu_ctrl: Cell<u32>,
    pub mpu_rnr: Cell<u32>,
    pub mpu_rbar: [Cell<u32>; 8],
    pub mpu_rasr: [Cell<u32>; 8],
    pub unalign_trp: Flag,
    pub div0_trp: Flag,
    dwt_regs: RefCell<HashMap<u32, u32>>,
    misc: RefCell<HashMap<u32, u32>>,
    /// The cycle count the core's own timers (SysTick, the DWT cycle counter) were last brought to by `sync_to`.
    synced: Cell<f64>,
}
fn merge(old: u32, v: u32, mask: u32) -> u32 {
    (old & !mask) | (v & mask)
}
impl Scs {
    pub fn new() -> Scs {
        let zero = || Cell::new(0);
        let scs = Scs {
            st_div: Cell::new(0.0),
            nvic: Nvic::new(),
            cpu: Cell::new(std::ptr::null()),
            vtor: zero(),
            aircr: zero(),
            scr: zero(),
            ccr: zero(),
            shcsr_bits: zero(),
            cfsr: zero(),
            hfsr: zero(),
            dfsr: zero(),
            mmfar: zero(),
            bfar: zero(),
            afsr: zero(),
            actlr: zero(),
            cpacr: zero(),
            fpccr: zero(),
            fpcar: zero(),
            fpdscr: zero(),
            st_ctrl: zero(),
            st_load: zero(),
            st_val: zero(),
            dwt_ctrl: zero(),
            cyccnt: zero(),
            itm_ter: zero(),
            itm_tpr: zero(),
            itm_tcr: zero(),
            dhcsr: zero(),
            demcr: zero(),
            dcrdr: zero(),
            mpu_ctrl: zero(),
            mpu_rnr: zero(),
            mpu_rbar: [const { Cell::new(0) }; 8],
            mpu_rasr: [const { Cell::new(0) }; 8],
            unalign_trp: zero(),
            div0_trp: zero(),
            dwt_regs: RefCell::new(HashMap::new()),
            misc: RefCell::new(HashMap::new()),
            synced: Cell::new(0.0),
        };
        scs.reset();
        scs
    }
    /// `machine._sync` for this device: the cycles since the last time pass (none when the count went back).
    pub fn sync_to(&self, now: f64) {
        let passed = now - self.synced.get();
        if passed > 0.0 {
            self.synced.set(now);
            self.tick(passed);
        }
    }
    pub fn reset(&self) {
        self.synced.set(0.0);
        self.nvic.reset();
        for field in [
            &self.vtor,
            &self.aircr,
            &self.scr,
            &self.shcsr_bits,
            &self.cfsr,
            &self.hfsr,
            &self.dfsr,
            &self.mmfar,
            &self.bfar,
            &self.afsr,
            &self.actlr,
            &self.cpacr,
            &self.fpcar,
            &self.fpdscr,
            &self.st_ctrl,
            &self.st_load,
            &self.st_val,
            &self.cyccnt,
            &self.itm_ter,
            &self.itm_tpr,
            &self.itm_tcr,
            &self.dhcsr,
            &self.demcr,
            &self.dcrdr,
            &self.mpu_ctrl,
            &self.mpu_rnr,
            &self.unalign_trp,
            &self.div0_trp,
        ] {
            field.set(0);
        }
        self.ccr.set(0x200); // STKALIGN
        self.fpccr.set(0xc000_0000); // ASPEN | LSPEN
        self.st_div.set(0.0);
        self.dwt_ctrl.set(0x4000_0000);
        for i in 0..8 {
            self.mpu_rbar[i].set(0);
            self.mpu_rasr[i].set(0);
        }
        self.dwt_regs.borrow_mut().clear();
        self.misc.borrow_mut().clear();
    }
    pub fn sleep_on_exit(&self) -> bool {
        self.scr.get() & 2 != 0
    }
    /// A register this model only keeps (`dwtRegs`, `misc` of scs.js).
    pub fn kept(&self, dwt: bool, offset: u32) -> u32 {
        let map = if dwt { &self.dwt_regs } else { &self.misc };
        map.borrow().get(&offset).copied().unwrap_or(0)
    }
    fn cpu(&self) -> Option<&Cpu> {
        // SAFETY: the core this SCS belongs to, set when the core was made; null before that.
        unsafe { self.cpu.get().as_ref() }
    }

    // ---- SysTick ----
    pub fn tick(&self, cycles: f64) {
        if self.dwt_ctrl.get() & 1 != 0 && self.demcr.get() & (1 << 24) != 0 {
            // (cyccnt + cycles) >>> 0
            let sum = f64::from(self.cyccnt.get()) + cycles;
            self.cyccnt.set((sum.rem_euclid(4_294_967_296.0)) as u32);
        }
        if self.st_ctrl.get() & 1 == 0 {
            return;
        }
        let n = if self.st_ctrl.get() & 4 != 0 {
            cycles
        } else {
            let total = self.st_div.get() + cycles;
            let n = (total / 8.0).floor();
            self.st_div.set(total - n * 8.0);
            n
        };
        if n <= 0.0 || n.is_nan() {
            return;
        }
        self.systick_count(n);
    }
    fn systick_count(&self, mut n: f64) {
        let mut val = f64::from(self.st_val.get());
        let load = f64::from(self.st_load.get());
        while n > 0.0 {
            if val == 0.0 {
                if load == 0.0 {
                    break; // RVR = 0 stops it
                }
                val = load; // reloaded on the clock after 0
                n -= 1.0;
                continue;
            }
            if n < val {
                val -= n;
                break;
            }
            n -= val;
            val = 0.0;
            self.systick_wrap();
            let period = load + 1.0;
            if n >= period && load > 0.0 {
                n -= (n / period).floor() * period;
                self.systick_wrap();
            }
        }
        self.st_val.set(val as u32);
    }
    fn systick_wrap(&self) {
        self.st_ctrl.set(self.st_ctrl.get() | 0x10000);
        if self.st_ctrl.get() & 2 != 0 {
            self.nvic.set_pending_exc(EXC_SYSTICK);
        }
    }
    /// Core cycles (absolute) until the next SysTick interrupt; infinity when there is none coming.
    pub fn next_event(&self, now: f64) -> f64 {
        if self.st_ctrl.get() & 3 != 3 {
            return f64::INFINITY;
        }
        let (val, load) = (f64::from(self.st_val.get()), f64::from(self.st_load.get()));
        let counts = if val == 0.0 { load + 1.0 } else { val };
        if load == 0.0 && val == 0.0 {
            return f64::INFINITY;
        }
        let cyc = if self.st_ctrl.get() & 4 != 0 {
            counts
        } else {
            counts * 8.0 - self.st_div.get()
        };
        now + if cyc > 1.0 { cyc } else { 1.0 }
    }

    // ---- the bus interface ----
    pub fn read(&self, offset: u32, size: u32) -> u32 {
        let v = self.read32(offset & !3);
        if size == 4 {
            return v;
        }
        (v >> ((offset & 3) * 8)) & if size == 2 { 0xffff } else { 0xff }
    }
    pub fn peek(&self, offset: u32, size: u32) -> u32 {
        let al = offset & !3;
        let v = if al == SYST_CSR {
            self.st_ctrl.get()
        } else {
            self.read32(al)
        };
        if size == 4 {
            return v;
        }
        (v >> ((offset & 3) * 8)) & if size == 2 { 0xffff } else { 0xff }
    }
    pub fn write(&self, offset: u32, value: u32, size: u32) {
        let sh = (offset & 3) * 8;
        let mask = if size == 4 {
            0xffff_ffff
        } else {
            (if size == 2 { 0xffff } else { 0xff }) << sh
        };
        let v = if size == 4 {
            value
        } else {
            (value << sh) & mask
        };
        self.write32(offset & !3, v, mask, size);
    }
    fn icsr(&self) -> u32 {
        let nv = &self.nvic;
        let ipsr = self.cpu().map_or(0, |cpu| cpu.ipsr.get());
        let mut v = ipsr & 0x1ff;
        // RETTOBASE: no active exception but the current one
        if ipsr != 0 && nv.active_count.get() <= 1 {
            v |= 1 << 11;
        }
        v |= (nv.best_pending(false) as u32 & 0x1ff) << 12;
        if nv.any_external_pending() {
            v |= 1 << 22;
        }
        if nv.pending[EXC_SYSTICK].get() != 0 {
            v |= 1 << 26;
        }
        if nv.pending[EXC_PENDSV].get() != 0 {
            v |= 1 << 28;
        }
        if nv.pending[EXC_NMI].get() != 0 {
            v |= 1 << 31;
        }
        v
    }
    fn shcsr(&self) -> u32 {
        let nv = &self.nvic;
        let mut v = 0;
        for (exc, bit) in [
            (EXC_MEMMANAGE, 0),
            (EXC_BUSFAULT, 1),
            (EXC_USAGEFAULT, 3),
            (EXC_SVCALL, 7),
            (EXC_DEBUGMON, 8),
            (EXC_PENDSV, 10),
            (EXC_SYSTICK, 11),
        ] {
            if nv.active[exc].get() != 0 {
                v |= 1 << bit;
            }
        }
        for (exc, bit) in [
            (EXC_USAGEFAULT, 12),
            (EXC_MEMMANAGE, 13),
            (EXC_BUSFAULT, 14),
            (EXC_SVCALL, 15),
        ] {
            if nv.pending[exc].get() != 0 {
                v |= 1 << bit;
            }
        }
        for (exc, bit) in [
            (EXC_MEMMANAGE, 16),
            (EXC_BUSFAULT, 17),
            (EXC_USAGEFAULT, 18),
        ] {
            if nv.enabled[exc].get() != 0 {
                v |= 1 << bit;
            }
        }
        v
    }
    fn bits(list: &[Cell<u8>; NUM_EXC], word: u32) -> u32 {
        let base = 16 + word as usize * 32;
        let mut v = 0;
        for i in 0..32 {
            if base + i < NUM_EXC && list[base + i].get() != 0 {
                v |= 1 << i;
            }
        }
        v
    }
    fn prio4(&self, n0: usize) -> u32 {
        let mut v = 0;
        for i in 0..4 {
            let n = n0 + i;
            let pv = if n <= 3 {
                0
            } else {
                self.nvic.prio(n) as u32 & 0xff
            };
            v |= pv << (8 * i);
        }
        v
    }
    fn calib(&self) -> u32 {
        let tenms = js_round(host::hclk() / 8.0 / 100.0);
        let tenms = (if tenms > 1.0 { tenms } else { 1.0 }) - 1.0;
        0x4000_0000 | ((tenms as i64 as u32) & 0xff_ffff)
    }
    pub fn read32(&self, off: u32) -> u32 {
        let nv = &self.nvic;
        // ITM
        if off < 0x1000 {
            if off < 0x80 {
                return 1; // FIFOREADY
            }
            return match off {
                0xe00 => self.itm_ter.get(),
                0xe40 => self.itm_tpr.get(),
                0xe80 => self.itm_tcr.get(),
                0xfb4 => 0x3,
                _ => 0,
            };
        }
        if (DWT_BASE..0x2000).contains(&off) {
            let o = off - DWT_BASE;
            return match o {
                0 => self.dwt_ctrl.get(),
                4 => self.cyccnt.get(),
                0xfb4 => 0x3,
                _ => self.kept(true, o),
            };
        }
        if !(SCS_BASE..0xf000).contains(&off) {
            return 0;
        }
        let o = off - SCS_BASE;
        if (0x100..0x500).contains(&o) {
            if o < 0x180 {
                return Self::bits(&nv.enabled, (o - 0x100) >> 2);
            }
            if o < 0x200 {
                return Self::bits(&nv.enabled, (o - 0x180) >> 2);
            }
            if o < 0x280 {
                return Self::bits(&nv.pending, (o - 0x200) >> 2);
            }
            if o < 0x300 {
                return Self::bits(&nv.pending, (o - 0x280) >> 2);
            }
            if o < 0x380 {
                return Self::bits(&nv.active, (o - 0x300) >> 2);
            }
            if o >= 0x400 && ((o - 0x400) as usize) < NUM_IRQ {
                let n = 16 + (o - 0x400) as usize;
                let at = |k: usize| {
                    if n + k < NUM_EXC {
                        nv.prio(n + k) as u32
                    } else {
                        0
                    }
                };
                return at(0) | (at(1) << 8) | (at(2) << 16) | (at(3) << 24);
            }
            return 0;
        }
        match o {
            0x004 => (NUM_IRQ / 32) as u32 - 1,
            0x008 => self.actlr.get(),
            0x010 => {
                let v = self.st_ctrl.get();
                self.st_ctrl.set(v & !0x10000);
                v
            }
            0x014 => self.st_load.get(),
            0x018 => self.st_val.get(),
            0x01c => self.calib(),
            0xd00 => 0x410f_c241,
            0xd04 => self.icsr(),
            0xd08 => self.vtor.get(),
            0xd0c => 0xfa05_0000 | (nv.prigroup.get() << 8),
            0xd10 => self.scr.get(),
            0xd14 => self.ccr.get(),
            0xd18 => self.prio4(4),
            0xd1c => self.prio4(8),
            0xd20 => self.prio4(12),
            0xd24 => self.shcsr(),
            0xd28 => self.cfsr.get(),
            0xd2c => self.hfsr.get(),
            0xd30 => self.dfsr.get(),
            0xd34 => self.mmfar.get(),
            0xd38 => self.bfar.get(),
            0xd3c => self.afsr.get(),
            0xd40 => 0x0000_0030,
            0xd44 => 0x0000_0200,
            0xd48 => 0x0010_0000,
            0xd4c | 0xd54 | 0xd5c | 0xdf4 => 0,
            0xd50 => 0x0010_0030,
            0xd58 => 0x0100_0000,
            0xd60 => 0x0110_1110,
            0xd64 => 0x0211_1000,
            0xd68 => 0x2111_2231,
            0xd6c => 0x0111_1110,
            0xd70 => 0x0131_0132,
            0xd88 => self.cpacr.get(),
            0xd90 => 0x800,
            0xd94 => self.mpu_ctrl.get(),
            0xd98 => self.mpu_rnr.get(),
            0xd9c | 0xda4 | 0xdac | 0xdb4 => {
                let rnr = self.mpu_rnr.get() & 7;
                (self.mpu_rbar[rnr as usize].get() & !0x1f) | rnr
            }
            0xda0 | 0xda8 | 0xdb0 | 0xdb8 => self.mpu_rasr[(self.mpu_rnr.get() & 7) as usize].get(),
            0xdf0 => {
                let cpu = self.cpu();
                (self.dhcsr.get() & 0x2f)
                    | (1 << 16)
                    | if cpu.is_some_and(|c| c.sleeping.get() != 0) {
                        1 << 18
                    } else {
                        0
                    }
                    | if cpu.is_some_and(|c| c.locked_up.get() != 0) {
                        1 << 19
                    } else {
                        0
                    }
            }
            0xdf8 => self.dcrdr.get(),
            0xdfc => self.demcr.get(),
            0xf34 => self.fpccr.get(),
            0xf38 => self.fpcar.get(),
            0xf3c => self.fpdscr.get(),
            0xf40 => 0x1011_0021,
            0xf44 => 0x1100_0011,
            _ => self.kept(false, o),
        }
    }
    fn each_bit(v: u32, word: u32, mut f: impl FnMut(usize)) {
        let base = 16 + word as usize * 32;
        for i in 0..32 {
            if (v >> i) & 1 != 0 && base + i < NUM_EXC {
                f(base + i);
            }
        }
    }
    pub fn write32(&self, off: u32, v: u32, mask: u32, size: u32) {
        let nv = &self.nvic;
        let set = |field: &Cell<u32>| field.set(merge(field.get(), v, mask));
        if off < 0x1000 {
            if off < 0x80 {
                let port = off >> 2;
                if self.itm_tcr.get() & 1 != 0 && (self.itm_ter.get() >> port) & 1 != 0 {
                    // the lowest byte the access wrote
                    let sh = 31 - (mask & mask.wrapping_neg()).leading_zeros();
                    for i in 0..size {
                        host::itm(port, v.wrapping_shr(sh + 8 * i) & 0xff);
                    }
                }
                return;
            }
            match off {
                0xe00 => set(&self.itm_ter),
                0xe40 => set(&self.itm_tpr),
                0xe80 => set(&self.itm_tcr),
                _ => {}
            }
            return;
        }
        if (DWT_BASE..0x2000).contains(&off) {
            let o = off - DWT_BASE;
            match o {
                0 => self
                    .dwt_ctrl
                    .set((merge(self.dwt_ctrl.get(), v, mask) & 0x0fff_ffff) | 0x4000_0000),
                4 => set(&self.cyccnt),
                _ => {
                    let now = merge(self.kept(true, o), v, mask);
                    self.dwt_regs.borrow_mut().insert(o, now);
                }
            }
            return;
        }
        if !(SCS_BASE..0xf000).contains(&off) {
            return;
        }
        let o = off - SCS_BASE;
        if (0x100..0x500).contains(&o) {
            if o < 0x180 {
                Self::each_bit(v, (o - 0x100) >> 2, |n| nv.set_enabled(n, true));
            } else if o < 0x200 {
                Self::each_bit(v, (o - 0x180) >> 2, |n| nv.set_enabled(n, false));
            } else if o < 0x280 {
                Self::each_bit(v, (o - 0x200) >> 2, |n| nv.set_pending_exc(n));
            } else if o < 0x300 {
                Self::each_bit(v, (o - 0x280) >> 2, |n| nv.clear_pending_exc(n));
            } else if o >= 0x400 && ((o - 0x400) as usize) < NUM_IRQ {
                for i in 0..4 {
                    if (mask >> (8 * i)) & 0xff != 0 {
                        let n = 16 + (o - 0x400) as usize + i;
                        if n < NUM_EXC {
                            nv.set_priority(n, (v >> (8 * i)) & 0xff);
                        }
                    }
                }
            }
            return;
        }
        match o {
            0x008 => set(&self.actlr),
            0x010 => {
                let now = merge(self.st_ctrl.get(), v, mask);
                self.st_ctrl.set((self.st_ctrl.get() & 0x10000) | (now & 7));
            }
            0x014 => self
                .st_load
                .set(merge(self.st_load.get(), v, mask) & 0xff_ffff),
            0x018 => {
                self.st_val.set(0);
                self.st_ctrl.set(self.st_ctrl.get() & !0x10000);
                self.st_div.set(0.0);
            }
            0xd04 => {
                if v & (1 << 31) != 0 {
                    nv.set_pending_exc(EXC_NMI);
                }
                if v & (1 << 28) != 0 {
                    nv.set_pending_exc(EXC_PENDSV);
                } else if v & (1 << 27) != 0 {
                    nv.clear_pending_exc(EXC_PENDSV);
                }
                if v & (1 << 26) != 0 {
                    nv.set_pending_exc(EXC_SYSTICK);
                } else if v & (1 << 25) != 0 {
                    nv.clear_pending_exc(EXC_SYSTICK);
                }
            }
            0xd08 => self.vtor.set(merge(self.vtor.get(), v, mask) & 0x3fff_ff80),
            0xd0c => {
                if size != 4 || (v >> 16) != 0x05fa {
                    return;
                }
                nv.set_pri_group((v >> 8) & 7);
                if v & 4 != 0 {
                    host::reset_request();
                }
            }
            0xd10 => {
                self.scr.set(merge(self.scr.get(), v, mask) & 0x16);
                nv.sev_on_pend.set(u32::from(self.scr.get() & 0x10 != 0));
            }
            0xd14 => {
                self.ccr
                    .set((merge(self.ccr.get(), v, mask) & 0x31b) | 0x200);
                self.unalign_trp.set(u32::from(self.ccr.get() & 8 != 0));
                self.div0_trp.set(u32::from(self.ccr.get() & 0x10 != 0));
            }
            0xd18 | 0xd1c | 0xd20 => {
                let n0 = 4 + (o - 0xd18) as usize;
                for i in 0..4 {
                    if (mask >> (8 * i)) & 0xff != 0 {
                        nv.set_priority(n0 + i, (v >> (8 * i)) & 0xff);
                    }
                }
            }
            0xd24 => {
                let now = merge(self.shcsr(), v, mask);
                nv.set_enabled(EXC_MEMMANAGE, now & (1 << 16) != 0);
                nv.set_enabled(EXC_BUSFAULT, now & (1 << 17) != 0);
                nv.set_enabled(EXC_USAGEFAULT, now & (1 << 18) != 0);
                for (bit, n) in [
                    (12, EXC_USAGEFAULT),
                    (13, EXC_MEMMANAGE),
                    (14, EXC_BUSFAULT),
                    (15, EXC_SVCALL),
                ] {
                    if now & (1 << bit) != 0 {
                        nv.set_pending_exc(n);
                    } else if nv.pending[n].get() != 0 {
                        nv.pending[n].set(0);
                        nv.dirty.set(1);
                    }
                }
            }
            0xd28 => self.cfsr.set(self.cfsr.get() & !(v & mask)),
            0xd2c => self.hfsr.set(self.hfsr.get() & !(v & mask)),
            0xd30 => self.dfsr.set(self.dfsr.get() & !(v & mask)),
            0xd34 => set(&self.mmfar),
            0xd38 => set(&self.bfar),
            0xd3c => self.afsr.set(self.afsr.get() & !(v & mask)),
            0xd88 => self
                .cpacr
                .set(merge(self.cpacr.get(), v, mask) & 0x00f0_0000),
            0xd94 => self.mpu_ctrl.set(merge(self.mpu_ctrl.get(), v, mask) & 7),
            0xd98 => self.mpu_rnr.set(merge(self.mpu_rnr.get(), v, mask) & 0xff),
            0xd9c | 0xda4 | 0xdac | 0xdb4 => {
                let now = merge(
                    self.mpu_rbar[(self.mpu_rnr.get() & 7) as usize].get(),
                    v,
                    mask,
                );
                if now & 0x10 != 0 {
                    self.mpu_rnr.set(now & 7);
                }
                self.mpu_rbar[(self.mpu_rnr.get() & 7) as usize].set(now & !0x1f);
            }
            0xda0 | 0xda8 | 0xdb0 | 0xdb8 => set(&self.mpu_rasr[(self.mpu_rnr.get() & 7) as usize]),
            0xdf0 => {
                if (v >> 16) == 0xa05f {
                    self.dhcsr.set(v & 0x2f);
                }
            }
            0xdf8 => set(&self.dcrdr),
            0xdfc => {
                self.demcr
                    .set(merge(self.demcr.get(), v, mask) & 0x010f_07f1);
                nv.set_enabled(EXC_DEBUGMON, self.demcr.get() & (1 << 16) != 0);
            }
            0xf00 => {
                if ((v & 0x1ff) as usize) < NUM_IRQ {
                    nv.set_pending_exc(16 + (v & 0x1ff) as usize);
                }
            }
            0xf34 => self
                .fpccr
                .set(merge(self.fpccr.get(), v, mask) & 0xc000_01fb),
            0xf38 => self.fpcar.set(merge(self.fpcar.get(), v, mask) & !7),
            0xf3c => self
                .fpdscr
                .set(merge(self.fpdscr.get(), v, mask) & 0x07c0_0000),
            _ => {
                let now = merge(self.kept(false, o), v, mask);
                self.misc.borrow_mut().insert(o, now);
            }
        }
    }
    /// ITM switched on as a SWV debugger would (a debugger being connected).
    pub fn enable_swv(&self) {
        self.demcr.set(self.demcr.get() | (1 << 24));
        self.itm_tcr.set(self.itm_tcr.get() | 1);
        self.itm_ter.set(self.itm_ter.get() | 1);
    }
}
impl Default for Scs {
    fn default() -> Self {
        Self::new()
    }
}

/// Where the fields of `Scs` are, by the names scs.js has for them.
pub fn layout() -> Value {
    macro_rules! at {
        ($field:ident, $kind:literal) => {
            json!([offset_of!(Scs, $field), $kind, 1])
        };
        ($field:ident, $kind:literal, $count:expr) => {
            json!([offset_of!(Scs, $field), $kind, $count])
        };
    }
    json!({
        "nvicAt": offset_of!(Scs, nvic),
        "stDiv": at!(st_div, "f64"),
        "vtor": at!(vtor, "u32"), "aircr": at!(aircr, "u32"), "scr": at!(scr, "u32"), "ccr": at!(ccr, "u32"),
        "shcsrBits": at!(shcsr_bits, "u32"), "cfsr": at!(cfsr, "u32"), "hfsr": at!(hfsr, "u32"),
        "dfsr": at!(dfsr, "u32"), "mmfar": at!(mmfar, "u32"), "bfar": at!(bfar, "u32"), "afsr": at!(afsr, "u32"),
        "actlr": at!(actlr, "u32"), "cpacr": at!(cpacr, "u32"), "fpccr": at!(fpccr, "u32"),
        "fpcar": at!(fpcar, "u32"), "fpdscr": at!(fpdscr, "u32"), "stCtrl": at!(st_ctrl, "u32"),
        "stLoad": at!(st_load, "u32"), "stVal": at!(st_val, "u32"), "dwtCtrl": at!(dwt_ctrl, "u32"),
        "cyccnt": at!(cyccnt, "u32"), "itmTer": at!(itm_ter, "u32"), "itmTpr": at!(itm_tpr, "u32"),
        "itmTcr": at!(itm_tcr, "u32"), "dhcsr": at!(dhcsr, "u32"), "demcr": at!(demcr, "u32"),
        "dcrdr": at!(dcrdr, "u32"), "mpuCtrl": at!(mpu_ctrl, "u32"), "mpuRnr": at!(mpu_rnr, "u32"),
        "mpuRbar": at!(mpu_rbar, "u32", 8), "mpuRasr": at!(mpu_rasr, "u32", 8),
        "unalignTrp": at!(unalign_trp, "bool"), "div0Trp": at!(div0_trp, "bool"),
    })
}
/// Where the fields of the `Nvic` are, counted from the start of the `Scs` it is in.
pub fn nvic_layout() -> Value {
    let base = offset_of!(Scs, nvic);
    macro_rules! at {
        ($field:ident, $kind:literal, $count:expr) => {
            json!([base + offset_of!(Nvic, $field), $kind, $count])
        };
    }
    json!({
        "pending": at!(pending, "u8", NUM_EXC), "active": at!(active, "u8", NUM_EXC),
        "enabled": at!(enabled, "u8", NUM_EXC), "lines": at!(lines, "u8", NUM_IRQ),
        "prio": at!(prio, "i16", NUM_EXC), "prigroup": at!(prigroup, "u32", 1),
        "groupMask": at!(group_mask, "u32", 1), "dirty": at!(dirty, "bool", 1),
        "activeCount": at!(active_count, "i32", 1), "_activeGroup": at!(active_group, "i32", 1),
        "sevOnPend": at!(sev_on_pend, "bool", 1),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn priorities_and_pending() {
        let scs = Scs::new();
        let nv = &scs.nvic;
        assert_eq!(nv.best_pending(false), 0);
        nv.set_pending(5);
        assert_eq!(nv.best_pending(false), 0, "not enabled");
        assert_eq!(nv.best_pending(true), 21);
        scs.write(0xe100, 1 << 5, 4);
        assert_eq!(nv.best_pending(false), 21);
        // IPR of IRQ 5 and 6: the lower number wins among equals, the lower priority value among all
        scs.write(0xe406, 0x10, 1);
        scs.write(0xe100, 1 << 6, 4);
        nv.set_pending(6);
        scs.write(0xe405, 0x20, 1);
        assert_eq!(nv.best_pending(false), 22);
        assert_eq!(scs.read(0xe404, 4), 0x0010_2000);
        nv.activate(22);
        assert_eq!((nv.active_count.get(), nv.active_group.get()), (1, 0x10));
        nv.deactivate(22);
        assert_eq!(nv.active_group.get(), 256);
        // a level line keeps its interrupt pending
        nv.set_line(7, true);
        nv.clear_pending(7);
        assert_eq!(nv.pending[23].get(), 1);
    }

    #[test]
    fn systick_counts_down_and_wraps() {
        let scs = Scs::new();
        scs.write(0xe014, 99, 4);
        scs.write(0xe010, 7, 4);
        scs.tick(50.0);
        assert_eq!(
            scs.st_val.get(),
            50,
            "reloaded on the first clock, then 49 more"
        );
        assert_eq!(scs.next_event(1000.0), 1050.0);
        scs.tick(50.0);
        assert_eq!(scs.nvic.pending[EXC_SYSTICK].get(), 1);
        assert_eq!(scs.read(0xe010, 4) & 0x10000, 0x10000);
        assert_eq!(scs.read(0xe010, 4) & 0x10000, 0, "COUNTFLAG clears on read");
        assert_eq!(scs.read(0xe01c, 4), 0x4000_0000 | 19_999);
    }
}
