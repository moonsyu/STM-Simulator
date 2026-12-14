//! ARM Cortex-M4 (ARMv7E-M) core: the state, the run loop and the exception model (`src/emu/cpu.js` before the
//! move; the instructions are in `exec.rs`, the FPv4-SP arithmetic in `fp.rs`).

use super::scs::{cfsr, Scs, EXC_BUSFAULT, EXC_HARDFAULT, EXC_MEMMANAGE, EXC_NMI, EXC_USAGEFAULT};
use super::{host, Bus, Fault, Flag, R};
use serde_json::{json, Value};
use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::mem::offset_of;

/// Why a run stopped (`STOP` of cpu.js).
pub mod stop {
    pub const CYCLES: i32 = 0;
    pub const SLEEP: i32 = 1;
    pub const BREAK: i32 = 2;
    pub const BKPT: i32 = 3;
    pub const LOCKUP: i32 = 4;
}

#[repr(C)]
pub struct Cpu {
    pub cycles: Cell<f64>,
    pub instructions: Cell<f64>,
    pub ret_cycles: Cell<f64>,
    /// Registers as int32.
    pub r: [Cell<i32>; 16],
    /// FP registers S0–S31 as bit patterns.
    pub s: [Cell<u32>; 32],
    pub n: Flag,
    pub z: Flag,
    pub c: Flag,
    pub v: Flag,
    pub q: Flag,
    pub ge: Cell<u32>,
    /// Carry out of the last shift.
    pub sc: Cell<u32>,
    pub it: Cell<u32>,
    pub ipsr: Cell<u32>,
    pub tbit: Cell<u32>,
    pub primask: Cell<u32>,
    pub faultmask: Cell<u32>,
    pub basepri: Cell<u32>,
    pub control: Cell<u32>,
    pub sp_is_psp: Flag,
    pub msp: Cell<u32>,
    pub psp: Cell<u32>,
    pub msplim: Cell<u32>,
    pub psplim: Cell<u32>,
    pub fpscr: Cell<u32>,
    pub event_reg: Cell<u32>,
    pub sleeping: Flag,
    pub sleep_wfe: Flag,
    pub locked_up: Flag,
    pub exc_ret: Cell<i32>,
    pub stop: Cell<i32>,
    pub pc: Cell<u32>,
    pub npc: Cell<u32>,
    pub last_pc: Cell<u32>,
    /// Extra cycles of a taken branch (pipeline refill): 2 on the STM32 Cortex-M3/M4 models; the RA6E1 (Cortex-M33)
    /// sets 1, the cycle count FSP's R_BSP_SoftwareDelay is calibrated for (bsp_delay.c: BNE = 2 cycles).
    pub branch_penalty: Cell<u32>,
    /// The last fault: whether there is one, then exc, target, bits, whether it has an address, the address, pc.
    pub last_fault: [Cell<u32>; 7],
    /// The lockup: whether the core is in one, the message (0 none, 1 reset vector, 2 vector table), exc, pc, ipsr.
    pub lockup: [Cell<u32>; 5],
    /// The address of the exclusive access monitor, or -1.
    pub(super) ex_addr: Cell<i64>,
    pub(super) bus: *const Bus,
    pub(super) scs: *const Scs,
    pub breakpoints: RefCell<HashSet<u32>>,
    /// The fault `stm_emu_cpu_step` ended in, until the JavaScript side hands it back.
    pub thrown: Cell<Option<Fault>>,
    /// Set by the JavaScript side while `run_slices` is under way (an event of the machine was scheduled): the run
    /// goes back to it after the slice.
    pub yield_slices: Flag,
}

impl Cpu {
    pub fn new(bus: *const Bus, scs: *const Scs) -> Cpu {
        let cpu = Cpu {
            cycles: Cell::new(0.0),
            instructions: Cell::new(0.0),
            ret_cycles: Cell::new(-1.0),
            r: [const { Cell::new(0) }; 16],
            s: [const { Cell::new(0) }; 32],
            n: Cell::new(0),
            z: Cell::new(0),
            c: Cell::new(0),
            v: Cell::new(0),
            q: Cell::new(0),
            ge: Cell::new(0),
            sc: Cell::new(0),
            it: Cell::new(0),
            ipsr: Cell::new(0),
            tbit: Cell::new(1),
            primask: Cell::new(0),
            faultmask: Cell::new(0),
            basepri: Cell::new(0),
            control: Cell::new(0),
            sp_is_psp: Cell::new(0),
            msp: Cell::new(0),
            psp: Cell::new(0),
            msplim: Cell::new(0),
            psplim: Cell::new(0),
            fpscr: Cell::new(0),
            event_reg: Cell::new(0),
            sleeping: Cell::new(0),
            sleep_wfe: Cell::new(0),
            locked_up: Cell::new(0),
            exc_ret: Cell::new(0),
            stop: Cell::new(0),
            pc: Cell::new(0),
            npc: Cell::new(0),
            last_pc: Cell::new(0),
            branch_penalty: Cell::new(2),
            last_fault: [const { Cell::new(0) }; 7],
            lockup: [const { Cell::new(0) }; 5],
            ex_addr: Cell::new(-1),
            bus,
            scs,
            breakpoints: RefCell::new(HashSet::new()),
            thrown: Cell::new(None),
            yield_slices: Cell::new(0),
        };
        cpu.clear_state();
        cpu
    }
    #[inline]
    pub(super) fn bus(&self) -> &Bus {
        // SAFETY: the bus this core was made with; the JavaScript `Cpu` keeps its `Bus` alive.
        unsafe { &*self.bus }
    }
    #[inline]
    pub(super) fn scs(&self) -> &Scs {
        // SAFETY: as for `bus`.
        unsafe { &*self.scs }
    }
    #[inline]
    pub(super) fn reg(&self, i: u32) -> i32 {
        self.r[(i & 15) as usize].get()
    }
    #[inline]
    pub(super) fn set_reg(&self, i: u32, v: i32) {
        self.r[(i & 15) as usize].set(v);
    }
    #[inline]
    pub(super) fn add_cycles(&self, n: u32) {
        self.cycles.set(self.cycles.get() + f64::from(n));
    }

    pub fn clear_state(&self) {
        for r in &self.r {
            r.set(0);
        }
        for s in &self.s {
            s.set(0);
        }
        for flag in [
            &self.n,
            &self.z,
            &self.c,
            &self.v,
            &self.q,
            &self.ge,
            &self.sc,
            &self.it,
            &self.ipsr,
            &self.primask,
            &self.faultmask,
            &self.basepri,
            &self.control,
            &self.sp_is_psp,
            &self.msp,
            &self.psp,
            &self.fpscr,
            &self.event_reg,
            &self.sleeping,
            &self.sleep_wfe,
            &self.locked_up,
            &self.pc,
            &self.npc,
            &self.last_pc,
        ] {
            flag.set(0);
        }
        self.tbit.set(1);
        self.exc_ret.set(0);
        self.ex_addr.set(-1);
        self.stop.set(0);
        self.last_fault[0].set(0);
        self.lockup[0].set(0);
        self.ret_cycles.set(-1.0);
    }

    // ---- reset ----
    pub fn reset(&self) {
        self.clear_state();
        let vtor = self.scs().vtor.get();
        let vectors = self
            .bus()
            .read32(vtor)
            .and_then(|sp| Ok((sp, self.bus().read32(vtor.wrapping_add(4))?)));
        match vectors {
            Ok((sp, pc)) => {
                self.msp.set((sp & !3) as u32);
                self.r[13].set(sp & !3);
                self.r[14].set(-1);
                self.pc.set((pc & !1) as u32);
                self.tbit.set((pc & 1) as u32);
            }
            Err(_) => self.enter_lockup(1, EXC_HARDFAULT as u32),
        }
        self.scs().nvic.dirty.set(1);
    }

    // ---- state ----
    #[inline]
    pub(super) fn privileged(&self) -> bool {
        self.ipsr.get() != 0 || self.control.get() & 1 == 0
    }
    pub fn apsr(&self) -> u32 {
        (self.n.get() << 31)
            | (self.z.get() << 30)
            | (self.c.get() << 29)
            | (self.v.get() << 28)
            | (self.q.get() << 27)
            | (self.ge.get() << 16)
    }
    pub fn xpsr(&self) -> u32 {
        let it = self.it.get();
        self.apsr()
            | self.ipsr.get()
            | (self.tbit.get() << 24)
            | ((it & 3) << 25)
            | ((it >> 2) << 10)
    }
    pub fn set_apsr_nzcvq(&self, v: u32) {
        self.n.set((v >> 31) & 1);
        self.z.set((v >> 30) & 1);
        self.c.set((v >> 29) & 1);
        self.v.set((v >> 28) & 1);
        self.q.set((v >> 27) & 1);
    }
    pub fn get_msp(&self) -> u32 {
        if self.sp_is_psp.get() != 0 {
            self.msp.get()
        } else {
            self.r[13].get() as u32
        }
    }
    pub fn get_psp(&self) -> u32 {
        if self.sp_is_psp.get() != 0 {
            self.r[13].get() as u32
        } else {
            self.psp.get()
        }
    }
    pub fn set_msp(&self, v: u32) {
        let v = v & !3;
        if self.sp_is_psp.get() != 0 {
            self.msp.set(v);
        } else {
            self.r[13].set(v as i32);
        }
    }
    pub fn set_psp(&self, v: u32) {
        let v = v & !3;
        if self.sp_is_psp.get() != 0 {
            self.r[13].set(v as i32);
        } else {
            self.psp.set(v);
        }
    }
    pub(super) fn select_sp(&self, use_psp: bool) {
        if use_psp == (self.sp_is_psp.get() != 0) {
            return;
        }
        if self.sp_is_psp.get() != 0 {
            self.psp.set(self.r[13].get() as u32);
            self.r[13].set(self.msp.get() as i32);
        } else {
            self.msp.set(self.r[13].get() as u32);
            self.r[13].set(self.psp.get() as i32);
        }
        self.sp_is_psp.set(u32::from(use_psp));
    }
    pub fn exec_priority(&self) -> i32 {
        let mut p = self.scs().nvic.active_group.get();
        if self.primask.get() != 0 && p > 0 {
            p = 0;
        }
        self.masked(p)
    }
    fn exec_priority_no_primask(&self) -> i32 {
        self.masked(self.scs().nvic.active_group.get())
    }
    fn masked(&self, mut p: i32) -> i32 {
        if self.basepri.get() != 0 {
            let b = self.scs().nvic.group_pri(self.basepri.get() as i32);
            if b < p {
                p = b;
            }
        }
        if self.faultmask.get() != 0 && p > -1 {
            p = -1;
        }
        p
    }
    fn take_stop(&self) -> Option<i32> {
        let s = self.stop.get();
        (s != 0).then(|| {
            self.stop.set(0);
            s
        })
    }

    // ---- the run loop ----
    /// Runs until `end_cycles`; answers a stop code.
    /// The slices of `machine.run` while nothing but the cycle budget ends them: a slice of the core, then the devices
    /// are brought to its end (the core's own timers; the chip's timed events that are due). It goes back to the
    /// JavaScript side when a slice ends otherwise (sleep, a breakpoint, a reset …), at `target`, and at `limit` (the
    /// next event the machine itself has scheduled there).
    pub fn run_slices(&self, target: f64, slice: f64, limit: f64, ignore_bp_once: bool) -> i32 {
        let mut first = ignore_bp_once;
        self.yield_slices.set(0);
        loop {
            let now = self.cycles.get();
            if now >= target || limit <= now {
                return stop::CYCLES;
            }
            let mut end = (now + slice).min(target);
            if limit < end {
                end = limit.max(now + 1.0);
            }
            let code = self.run(end, first);
            first = false;
            self.scs().sync_to(self.cycles.get());
            self.bus().tick();
            if code != stop::CYCLES || self.yield_slices.get() != 0 {
                return code;
            }
        }
    }
    pub fn run(&self, end_cycles: f64, ignore_bp_once: bool) -> i32 {
        let use_bp = !self.breakpoints.borrow().is_empty();
        let mut skip = ignore_bp_once;
        if self.locked_up.get() != 0 {
            return stop::LOCKUP;
        }
        loop {
            match self.run_until(end_cycles, use_bp, &mut skip) {
                Ok(code) => return code,
                Err(fault) => {
                    skip = false;
                    self.handle_signal(fault);
                    if self.locked_up.get() != 0 {
                        return stop::LOCKUP;
                    }
                    if let Some(s) = self.take_stop() {
                        return s;
                    }
                }
            }
        }
    }
    fn run_until(&self, end_cycles: f64, use_bp: bool, skip: &mut bool) -> R<i32> {
        let nv = &self.scs().nvic;
        if self.sleeping.get() != 0 && nv.dirty.get() == 0 {
            // A stop asked for while the core sleeps (a watchdog's reset request from a timed event, a halt) is not
            // lost.
            return Ok(self.take_stop().unwrap_or(stop::SLEEP));
        }
        while self.cycles.get() < end_cycles {
            // sleeping / lockedUp always change together with nv.dirty (WFI/WFE, a return, a fault).
            if nv.dirty.get() != 0 {
                self.check_exceptions();
                if self.sleeping.get() != 0 {
                    return Ok(stop::SLEEP);
                }
                if self.locked_up.get() != 0 {
                    return Ok(stop::LOCKUP);
                }
            }
            if use_bp {
                if !*skip && self.breakpoints.borrow().contains(&self.pc.get()) {
                    return Ok(stop::BREAK);
                }
                *skip = false;
            }
            self.step()?;
            if let Some(s) = self.take_stop() {
                return Ok(s);
            }
        }
        Ok(stop::CYCLES)
    }
    /// One instruction (or one pending exception entry). Answers a stop code, or -1 when all went on.
    pub fn step_one(&self) -> i32 {
        let went = (|| -> R<Option<i32>> {
            if self.scs().nvic.dirty.get() != 0 && self.check_exceptions() {
                return Ok(Some(-1));
            }
            if self.sleeping.get() != 0 {
                return Ok(Some(stop::SLEEP));
            }
            if self.locked_up.get() != 0 {
                return Ok(Some(stop::LOCKUP));
            }
            self.step()?;
            Ok(None)
        })();
        match went {
            Ok(Some(code)) => return code,
            Ok(None) => {}
            Err(fault) => self.handle_signal(fault),
        }
        if self.locked_up.get() != 0 {
            return stop::LOCKUP;
        }
        self.take_stop().unwrap_or(-1)
    }
    pub fn step(&self) -> R<()> {
        let pc = self.pc.get();
        if self.tbit.get() == 0 {
            return Err(Fault::Core {
                exc: EXC_USAGEFAULT as u32,
                bits: cfsr::INVSTATE,
                addr: None,
            });
        }
        let hi = pc >> 19;
        let in_flash = hi == 0x100 || hi == 0;
        let bus = self.bus();
        let hw = if in_flash {
            bus.flash16(pc)
        } else {
            bus.fetch16(pc)?
        };
        self.last_pc.set(pc);
        self.r[15].set(pc.wrapping_add(4) as i32);
        let itb = self.it.get();
        self.cycles.set(self.cycles.get() + 1.0);
        self.instructions.set(self.instructions.get() + 1.0);
        if hw >= 0xe800 {
            let pc2 = pc.wrapping_add(2);
            let hw2 = if in_flash && (pc2 & 0x7ffff) != 0 {
                bus.flash16(pc2)
            } else {
                bus.fetch16(pc2)?
            };
            self.npc.set(pc.wrapping_add(4));
            if itb == 0 || self.cond(itb >> 4) {
                self.exec32(hw, hw2)?;
            }
        } else {
            self.npc.set(pc.wrapping_add(2));
            if itb == 0 || self.cond(itb >> 4) {
                self.exec16(hw)?;
            }
        }
        self.pc.set(self.npc.get());
        if itb != 0 {
            self.it.set(if itb & 7 == 0 {
                0
            } else {
                (itb & 0xe0) | ((itb << 1) & 0x1f)
            });
        }
        if self.exc_ret.get() != 0 {
            let v = self.exc_ret.get();
            self.exc_ret.set(0);
            self.exception_return(v as u32)?;
        }
        Ok(())
    }

    // ---- exceptions ----
    pub fn handle_signal(&self, fault: Fault) {
        match fault {
            Fault::Core { exc, bits, addr } => self.raise_fault(exc, bits, addr),
            Fault::Bus { addr, ifetch: true } => {
                let xn = (addr >> 29) == 2 || addr >= 0xa000_0000;
                if xn {
                    self.raise_fault(EXC_MEMMANAGE as u32, cfsr::IACCVIOL, Some(addr));
                } else {
                    self.raise_fault(EXC_BUSFAULT as u32, cfsr::IBUSERR, Some(addr));
                }
            }
            Fault::Bus {
                addr,
                ifetch: false,
            } => {
                self.raise_fault(
                    EXC_BUSFAULT as u32,
                    cfsr::PRECISERR | cfsr::BFARVALID,
                    Some(addr),
                );
            }
        }
    }
    /// A synchronous exception (SVC, a fault): escalated to HardFault when the current priority cannot take it.
    pub fn raise_fault(&self, exc: u32, bits: u32, addr: Option<u32>) {
        let (scs, nv) = (self.scs(), &self.scs().nvic);
        if bits != 0 {
            scs.cfsr.set(scs.cfsr.get() | bits);
            if bits & cfsr::BFARVALID != 0 {
                scs.bfar.set(addr.unwrap_or(0));
            }
            if bits & cfsr::MMARVALID != 0 {
                scs.mmfar.set(addr.unwrap_or(0));
            }
        }
        self.sleeping.set(0);
        let ep = self.exec_priority();
        let mut target = exc;
        if exc as usize != EXC_HARDFAULT
            && exc as usize != EXC_NMI
            && (nv.enabled[exc as usize].get() == 0 || nv.group_pri(nv.prio(exc as usize)) >= ep)
        {
            target = EXC_HARDFAULT as u32;
            scs.hfsr.set(scs.hfsr.get() | 0x4000_0000); // FORCED
        }
        for (cell, value) in self.last_fault.iter().zip([
            1,
            exc,
            target,
            bits,
            u32::from(addr.is_some()),
            addr.unwrap_or(0),
            self.pc.get(),
        ]) {
            cell.set(value);
        }
        if target as usize == EXC_HARDFAULT && ep <= -1 {
            self.enter_lockup(0, exc);
            return;
        }
        nv.set_pending_exc(target as usize);
    }
    pub(super) fn enter_lockup(&self, message: u32, exc: u32) {
        self.locked_up.set(1);
        for (cell, value) in
            self.lockup
                .iter()
                .zip([1, message, exc, self.pc.get(), self.ipsr.get()])
        {
            cell.set(value);
        }
        self.pc.set(0xffff_fffe);
    }
    /// Looks for a pending exception and enters it; whether one was entered.
    pub fn check_exceptions(&self) -> bool {
        let nv = &self.scs().nvic;
        nv.dirty.set(0);
        if self.locked_up.get() != 0 {
            return false;
        }
        let n = nv.best_pending(false);
        let p = if n != 0 {
            nv.group_pri(nv.prio(n))
        } else {
            1000
        };
        if self.sleeping.get() != 0 {
            if n != 0 && p < self.exec_priority_no_primask() {
                self.sleeping.set(0);
            } else if self.sleep_wfe.get() != 0 && self.event_reg.get() != 0 {
                self.sleeping.set(0);
                self.event_reg.set(0);
            } else {
                return false;
            }
            // The core leaves WFI / WFE: a SoC with low power modes restarts what the mode had stopped (RA6E1
            // lpm.js).
            host::wake(n as u32);
        }
        if n != 0 && p < self.exec_priority() {
            self.take_exception(n as u32);
            return true;
        }
        false
    }
    fn take_exception(&self, n: u32) {
        let tail = self.ret_cycles.get() == self.cycles.get();
        let stack_err = self.push_stack(self.pc.get()).is_err();
        self.exception_taken(n);
        self.add_cycles(if tail { 6 } else { 12 });
        if stack_err {
            self.raise_fault(EXC_BUSFAULT as u32, cfsr::STKERR, None);
        }
    }
    fn push_stack(&self, ret_addr: u32) -> R<()> {
        let fp = self.control.get() & 4 != 0;
        let frame_size: i32 = if fp { 0x68 } else { 0x20 };
        let thread = self.ipsr.get() == 0;
        let use_psp = self.sp_is_psp.get() != 0;
        let sp0 = self.r[13].get();
        let align = ((sp0 as u32) >> 2) & 1;
        let frame = (sp0.wrapping_sub(frame_size) & !4) as u32;
        self.r[13].set(frame as i32);
        let xpsr = (self.xpsr() & !0x200) | (align << 9);
        let bus = self.bus();
        let written = (|| -> R<()> {
            for (offset, value) in [
                (0, self.r[0].get()),
                (4, self.r[1].get()),
                (8, self.r[2].get()),
                (12, self.r[3].get()),
                (16, self.r[12].get()),
                (20, self.r[14].get()),
                (24, (ret_addr & !1) as i32),
                (28, xpsr as i32),
            ] {
                bus.write32(frame.wrapping_add(offset), value)?;
            }
            if fp {
                for i in 0..16 {
                    bus.write32(
                        frame.wrapping_add(0x20 + 4 * i),
                        self.s[i as usize].get() as i32,
                    )?;
                }
                bus.write32(frame.wrapping_add(0x60), self.fpscr.get() as i32)?;
                self.scs().fpcar.set(frame.wrapping_add(0x20));
            }
            Ok(())
        })();
        let mut lr: u32 = if fp { 0xffff_ffe1 } else { 0xffff_fff1 };
        if thread {
            lr |= 8;
        }
        if use_psp {
            lr |= 4;
        }
        self.r[14].set(lr as i32);
        written
    }
    fn exception_taken(&self, n: u32) {
        let scs = self.scs();
        let vec = match self.bus().read32(scs.vtor.get().wrapping_add(4 * n)) {
            Ok(vec) => vec as u32,
            Err(_) => {
                scs.hfsr.set(scs.hfsr.get() | 2); // VECTTBL
                if n as usize == EXC_HARDFAULT || self.exec_priority() <= -1 {
                    self.enter_lockup(2, n);
                    return;
                }
                scs.nvic.activate(n as usize);
                self.ipsr.set(n);
                scs.nvic.set_pending_exc(EXC_HARDFAULT);
                return;
            }
        };
        self.select_sp(false);
        self.ipsr.set(n);
        self.it.set(0);
        self.tbit.set(vec & 1);
        self.pc.set(vec & !1);
        self.control.set(self.control.get() & !6); // SPSEL = 0, FPCA = 0
        scs.nvic.activate(n as usize);
        self.ex_addr.set(-1);
        self.event_reg.set(1);
    }
    pub(super) fn exception_return(&self, exc_ret: u32) -> R<()> {
        let (scs, nv) = (self.scs(), &self.scs().nvic);
        let n = self.ipsr.get() as usize;
        let low = exc_ret & 0xf;
        // The return failed: UsageFault at the returning instruction.
        let invpc = || -> R<()> {
            self.pc.set(self.last_pc.get());
            Err(Fault::Core {
                exc: EXC_USAGEFAULT as u32,
                bits: cfsr::INVPC,
                addr: None,
            })
        };
        if (exc_ret >> 5) & 0x7ff_ffff != 0x7ff_ffff {
            return invpc();
        }
        if nv.active[n].get() == 0 {
            return invpc();
        }
        let nested = nv.active_count.get();
        let non_base = scs.ccr.get() & 1 != 0;
        let (to_thread, use_psp) = match low {
            1 => {
                if nested == 1 && !non_base {
                    return invpc();
                }
                (false, false)
            }
            9 | 0xd => {
                if nested != 1 && !non_base {
                    return invpc();
                }
                (true, low == 0xd)
            }
            _ => return invpc(),
        };
        nv.deactivate(n);
        if n != EXC_NMI {
            self.faultmask.set(0);
        }
        // Which stack
        if self.sp_is_psp.get() != 0 {
            self.psp.set(self.r[13].get() as u32);
        } else {
            self.msp.set(self.r[13].get() as u32);
        }
        let frame = if use_psp {
            self.psp.get()
        } else {
            self.msp.get()
        };
        let ext = exc_ret & 0x10 == 0;
        let bus = self.bus();
        let read = (|| -> R<(u32, u32)> {
            for (reg, offset) in [(0, 0), (1, 4), (2, 8), (3, 12), (12, 16), (14, 20)] {
                self.r[reg].set(bus.read32(frame.wrapping_add(offset))?);
            }
            let pc = bus.read32(frame.wrapping_add(24))? as u32;
            let psr = bus.read32(frame.wrapping_add(28))? as u32;
            if ext {
                for i in 0..16 {
                    self.s[i as usize].set(bus.read32(frame.wrapping_add(0x20 + 4 * i))? as u32);
                }
                self.fpscr.set(bus.read32(frame.wrapping_add(0x60))? as u32);
            }
            Ok((pc, psr))
        })();
        let Ok((pc, psr)) = read else {
            if to_thread {
                self.ipsr.set(0);
            }
            self.raise_fault(EXC_BUSFAULT as u32, cfsr::UNSTKERR, None);
            return Ok(());
        };
        let new_sp = frame.wrapping_add(if ext { 0x68 } else { 0x20 }) | (((psr >> 9) & 1) << 2);
        if use_psp {
            self.psp.set(new_sp);
        } else {
            self.msp.set(new_sp);
        }
        self.control
            .set((self.control.get() & !4) | if ext { 4 } else { 0 });
        if to_thread {
            self.control
                .set((self.control.get() & !2) | if use_psp { 2 } else { 0 });
        }
        self.sp_is_psp.set(u32::from(to_thread && use_psp));
        self.r[13].set(if self.sp_is_psp.get() != 0 {
            self.psp.get()
        } else {
            self.msp.get()
        } as i32);

        self.set_apsr_nzcvq(psr);
        self.ge.set((psr >> 16) & 15);
        self.ipsr.set(psr & 0x1ff);
        self.it.set(((psr >> 25) & 3) | (((psr >> 10) & 0x3f) << 2));
        self.tbit.set((psr >> 24) & 1);
        self.pc.set(pc & !1);
        self.ex_addr.set(-1);
        self.event_reg.set(1);
        self.add_cycles(10);
        self.ret_cycles.set(self.cycles.get());

        if to_thread && self.ipsr.get() != 0 {
            self.ipsr.set(0);
            return invpc();
        }
        if !to_thread && self.ipsr.get() == 0 {
            return Err(Fault::Core {
                exc: EXC_USAGEFAULT as u32,
                bits: cfsr::INVPC,
                addr: None,
            });
        }
        if to_thread && scs.sleep_on_exit() {
            self.sleeping.set(1);
            self.sleep_wfe.set(0);
        }
        nv.dirty.set(1);
        Ok(())
    }
}

/// Where the fields of `Cpu` are, by the names cpu.js has for them.
pub fn layout() -> Value {
    macro_rules! at {
        ($field:ident, $kind:literal) => {
            json!([offset_of!(Cpu, $field), $kind, 1])
        };
        ($field:ident, $kind:literal, $count:expr) => {
            json!([offset_of!(Cpu, $field), $kind, $count])
        };
    }
    json!({
        "cycles": at!(cycles, "f64"), "instructions": at!(instructions, "f64"), "retCycles": at!(ret_cycles, "f64"),
        "r": at!(r, "i32", 16), "s": at!(s, "u32", 32),
        "n": at!(n, "u32"), "z": at!(z, "u32"), "c": at!(c, "u32"), "v": at!(v, "u32"), "q": at!(q, "u32"),
        "ge": at!(ge, "u32"), "sc": at!(sc, "u32"), "it": at!(it, "u32"), "ipsr": at!(ipsr, "u32"),
        "tbit": at!(tbit, "u32"), "primask": at!(primask, "u32"), "faultmask": at!(faultmask, "u32"),
        "basepri": at!(basepri, "u32"), "control": at!(control, "u32"), "spIsPsp": at!(sp_is_psp, "bool"),
        "msp": at!(msp, "u32"), "psp": at!(psp, "u32"), "msplim": at!(msplim, "u32"), "psplim": at!(psplim, "u32"),
        "fpscr": at!(fpscr, "u32"), "eventReg": at!(event_reg, "u32"), "sleeping": at!(sleeping, "bool"),
        "sleepWfe": at!(sleep_wfe, "bool"), "lockedUp": at!(locked_up, "bool"), "excRet": at!(exc_ret, "i32"),
        "stop": at!(stop, "i32"), "pc": at!(pc, "u32"), "npc": at!(npc, "u32"), "lastPc": at!(last_pc, "u32"),
        "branchPenalty": at!(branch_penalty, "u32"), "_lastFault": at!(last_fault, "u32", 7),
        "_lockup": at!(lockup, "u32", 5), "yieldSlices": at!(yield_slices, "u32"),
    })
}
