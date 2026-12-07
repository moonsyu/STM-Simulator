//! The instructions of the core: Thumb and Thumb-2 with the DSP extension (`exec16` … `longMul` of cpu.js). The
//! FPv4-SP instructions are in `fp.rs`.

use super::cpu::{stop, Cpu};
use super::scs::{cfsr, EXC_SVCALL, EXC_USAGEFAULT};
use super::{host, Fault, R};

fn usage<T>(bits: u32) -> R<T> {
    Err(Fault::Core {
        exc: EXC_USAGEFAULT as u32,
        bits,
        addr: None,
    })
}
pub(super) fn udf<T>() -> R<T> {
    usage(cfsr::UNDEFINSTR)
}
fn unaligned<T>() -> R<T> {
    usage(cfsr::UNALIGNED)
}
fn rev(v: u32) -> u32 {
    v.swap_bytes()
}
fn rev16(v: u32) -> u32 {
    ((v >> 8) & 0x00ff_00ff) | ((v & 0x00ff_00ff) << 8)
}
fn revsh(v: u32) -> u32 {
    ((((v & 0xff) << 24) as i32 >> 16) as u32) | ((v >> 8) & 0xff)
}
/// Sign-extends the low `bits` bits.
fn sx(v: u32, bits: u32) -> i32 {
    ((v << (32 - bits)) as i32) >> (32 - bits)
}

impl Cpu {
    pub(super) fn cond(&self, c: u32) -> bool {
        let (n, z, c_, v) = (self.n.get(), self.z.get(), self.c.get(), self.v.get());
        match c {
            0 => z == 1,
            1 => z == 0,
            2 => c_ == 1,
            3 => c_ == 0,
            4 => n == 1,
            5 => n == 0,
            6 => v == 1,
            7 => v == 0,
            8 => c_ == 1 && z == 0,
            9 => c_ == 0 || z == 1,
            10 => n == v,
            11 => n != v,
            12 => z == 0 && n == v,
            13 => z == 1 || n != v,
            _ => true,
        }
    }

    // ---- ALU helpers ----
    fn add(&self, a: i32, b: i32, s: bool) -> i32 {
        let r = a.wrapping_add(b);
        if s {
            self.nz(r);
            self.c
                .set(u32::from((a as u32).checked_add(b as u32).is_none()));
            self.v.set((((a ^ r) & (b ^ r)) as u32) >> 31);
        }
        r
    }
    fn sub(&self, a: i32, b: i32, s: bool) -> i32 {
        let r = a.wrapping_sub(b);
        if s {
            self.nz(r);
            self.c.set(u32::from(a as u32 >= b as u32));
            self.v.set((((a ^ b) & (a ^ r)) as u32) >> 31);
        }
        r
    }
    fn adc(&self, a: i32, b: i32, s: bool) -> i32 {
        let sum = u64::from(a as u32) + u64::from(b as u32) + u64::from(self.c.get());
        let r = sum as u32 as i32;
        if s {
            self.nz(r);
            self.c.set(u32::from(sum > 0xffff_ffff));
            self.v.set((((a ^ r) & (b ^ r)) as u32) >> 31);
        }
        r
    }
    fn nz(&self, r: i32) {
        self.n.set((r as u32) >> 31);
        self.z.set(u32::from(r == 0));
    }
    /// A shift by `amt` (0–255) of a type (0 LSL, 1 LSR, 2 ASR, 3 ROR); the carry out is left in `sc`.
    fn shift_c(&self, v: i32, kind: u32, amt: u32) -> i32 {
        let u = v as u32;
        if amt == 0 {
            self.sc.set(self.c.get());
            return v;
        }
        match kind {
            0 => {
                if amt < 32 {
                    self.sc.set((u >> (32 - amt)) & 1);
                    return (u << amt) as i32;
                }
                self.sc.set(if amt == 32 { u & 1 } else { 0 });
                0
            }
            1 => {
                if amt < 32 {
                    self.sc.set((u >> (amt - 1)) & 1);
                    return (u >> amt) as i32;
                }
                self.sc.set(if amt == 32 { u >> 31 } else { 0 });
                0
            }
            2 => {
                if amt < 32 {
                    self.sc.set(((v >> (amt - 1)) & 1) as u32);
                    return v >> amt;
                }
                self.sc.set(u >> 31);
                v >> 31
            }
            _ => {
                let k = amt & 31;
                if k == 0 {
                    self.sc.set(u >> 31);
                    return v;
                }
                let r = u.rotate_right(k);
                self.sc.set(r >> 31);
                r as i32
            }
        }
    }
    fn shift_imm(&self, v: i32, kind: u32, imm5: u32) -> i32 {
        match kind {
            0 => self.shift_c(v, 0, imm5),
            1 => self.shift_c(v, 1, if imm5 == 0 { 32 } else { imm5 }),
            2 => self.shift_c(v, 2, if imm5 == 0 { 32 } else { imm5 }),
            _ => {
                if imm5 == 0 {
                    self.sc.set((v & 1) as u32);
                    return ((self.c.get() << 31) | ((v as u32) >> 1)) as i32;
                }
                self.shift_c(v, 3, imm5)
            }
        }
    }

    // ---- memory helpers ----
    fn unalign_trp(&self) -> bool {
        self.scs().unalign_trp.get() != 0
    }
    fn ld32(&self, a: i32) -> R<i32> {
        if a & 3 != 0 && self.unalign_trp() {
            return unaligned();
        }
        self.bus().read32(a as u32)
    }
    fn ld16(&self, a: i32) -> R<i32> {
        if a & 1 != 0 && self.unalign_trp() {
            return unaligned();
        }
        self.bus().read16(a as u32).map(|v| v as i32)
    }
    fn ld8(&self, a: i32) -> R<i32> {
        self.bus().read8(a as u32).map(|v| v as i32)
    }
    fn st32(&self, a: i32, v: i32) -> R<()> {
        if a & 3 != 0 && self.unalign_trp() {
            return unaligned();
        }
        self.bus().write32(a as u32, v)
    }
    fn st16(&self, a: i32, v: i32) -> R<()> {
        if a & 1 != 0 && self.unalign_trp() {
            return unaligned();
        }
        self.bus().write16(a as u32, v)
    }
    fn st8(&self, a: i32, v: i32) -> R<()> {
        self.bus().write8(a as u32, v)
    }
    fn ld32a(&self, a: i32) -> R<i32> {
        if a & 3 != 0 {
            return unaligned();
        }
        self.bus().read32(a as u32)
    }
    fn st32a(&self, a: i32, v: i32) -> R<()> {
        if a & 3 != 0 {
            return unaligned();
        }
        self.bus().write32(a as u32, v)
    }

    // ---- writing the PC ----
    fn branch(&self) {
        self.add_cycles(self.branch_penalty.get());
    }
    fn branch_to(&self, v: i32) {
        self.npc.set((v & !1) as u32);
        self.branch();
    }
    /// A branch relative to the instruction's PC + 4.
    fn branch_by(&self, offset: i32) {
        self.npc
            .set(self.pc.get().wrapping_add(4).wrapping_add(offset as u32));
        self.branch();
    }
    fn bx_write_pc(&self, v: i32) {
        if self.ipsr.get() != 0 && ((v as u32) >> 28) == 0xf {
            self.exc_ret.set(v);
            self.npc.set((v & !1) as u32);
            return;
        }
        if v & 1 == 0 {
            self.tbit.set(0);
        }
        self.npc.set((v & !1) as u32);
        self.branch();
    }
    fn set_sp(&self, v: i32) {
        self.r[13].set(v & !3);
    }
    /// The PC a literal is counted from: `(pc + 4) & ~3`.
    fn pc_base(&self) -> i32 {
        (self.pc.get().wrapping_add(4) & !3) as i32
    }

    // =================================================================
    // 16-bit instructions
    // =================================================================
    pub(super) fn exec16(&self, hw: u32) -> R<()> {
        let r = |i: u32| self.reg(i);
        let set = |i: u32, v: i32| self.set_reg(i, v);
        let s = self.it.get() == 0;
        match hw >> 11 {
            0 => {
                // LSL imm
                let (imm, m, d) = ((hw >> 6) & 31, (hw >> 3) & 7, hw & 7);
                let v = r(m) as u32;
                let res = if imm == 0 {
                    v
                } else {
                    if s {
                        self.c.set((v >> (32 - imm)) & 1);
                    }
                    v << imm
                } as i32;
                set(d, res);
                if s {
                    self.nz(res);
                }
            }
            1 => {
                // LSR imm
                let (imm, m, d) = ((hw >> 6) & 31, (hw >> 3) & 7, hw & 7);
                let v = r(m) as u32;
                let res = if imm == 0 {
                    if s {
                        self.c.set(v >> 31);
                    }
                    0
                } else {
                    if s {
                        self.c.set((v >> (imm - 1)) & 1);
                    }
                    v >> imm
                } as i32;
                set(d, res);
                if s {
                    self.nz(res);
                }
            }
            2 => {
                // ASR imm
                let (imm, m, d) = ((hw >> 6) & 31, (hw >> 3) & 7, hw & 7);
                let v = r(m);
                let res = if imm == 0 {
                    if s {
                        self.c.set((v as u32) >> 31);
                    }
                    v >> 31
                } else {
                    if s {
                        self.c.set(((v >> (imm - 1)) & 1) as u32);
                    }
                    v >> imm
                };
                set(d, res);
                if s {
                    self.nz(res);
                }
            }
            3 => {
                // ADD/SUB reg/imm3
                let (op, x, n, d) = ((hw >> 9) & 3, (hw >> 6) & 7, (hw >> 3) & 7, hw & 7);
                let b = if op & 2 != 0 { x as i32 } else { r(x) };
                set(
                    d,
                    if op & 1 != 0 {
                        self.sub(r(n), b, s)
                    } else {
                        self.add(r(n), b, s)
                    },
                );
            }
            4 => {
                // MOV imm8
                let (d, imm) = ((hw >> 8) & 7, hw & 0xff);
                set(d, imm as i32);
                if s {
                    self.n.set(0);
                    self.z.set(u32::from(imm == 0));
                }
            }
            5 => {
                self.sub(r((hw >> 8) & 7), (hw & 0xff) as i32, true); // CMP imm8
            }
            6 => {
                let d = (hw >> 8) & 7;
                set(d, self.add(r(d), (hw & 0xff) as i32, s));
            }
            7 => {
                let d = (hw >> 8) & 7;
                set(d, self.sub(r(d), (hw & 0xff) as i32, s));
            }
            8 => {
                if hw & 0x400 == 0 {
                    self.dp16(hw);
                } else {
                    self.special16(hw);
                }
            }
            9 => {
                // LDR literal
                let t = (hw >> 8) & 7;
                set(
                    t,
                    self.ld32(self.pc_base().wrapping_add(((hw & 0xff) << 2) as i32))?,
                );
                self.add_cycles(1);
            }
            10 | 11 => {
                // load/store register offset
                let (op, m, n, t) = ((hw >> 9) & 7, (hw >> 6) & 7, (hw >> 3) & 7, hw & 7);
                let a = r(n).wrapping_add(r(m));
                match op {
                    0 => self.st32(a, r(t))?,
                    1 => self.st16(a, r(t))?,
                    2 => self.st8(a, r(t))?,
                    _ => {
                        let v = match op {
                            3 => (self.ld8(a)? << 24) >> 24,
                            4 => self.ld32(a)?,
                            5 => self.ld16(a)?,
                            6 => self.ld8(a)?,
                            _ => (self.ld16(a)? << 16) >> 16,
                        };
                        set(t, v);
                        self.add_cycles(1);
                    }
                }
            }
            12..=17 => {
                let (imm, n, t) = (((hw >> 6) & 31) as i32, (hw >> 3) & 7, hw & 7);
                match hw >> 11 {
                    12 => self.st32(r(n).wrapping_add(imm << 2), r(t))?,
                    13 => set(t, self.ld32(r(n).wrapping_add(imm << 2))?),
                    14 => self.st8(r(n).wrapping_add(imm), r(t))?,
                    15 => set(t, self.ld8(r(n).wrapping_add(imm))?),
                    16 => self.st16(r(n).wrapping_add(imm << 1), r(t))?,
                    _ => set(t, self.ld16(r(n).wrapping_add(imm << 1))?),
                }
                if (hw >> 11) & 1 != 0 {
                    self.add_cycles(1);
                }
            }
            18 => self.st32(
                r(13).wrapping_add(((hw & 0xff) << 2) as i32),
                r((hw >> 8) & 7),
            )?,
            19 => {
                set(
                    (hw >> 8) & 7,
                    self.ld32(r(13).wrapping_add(((hw & 0xff) << 2) as i32))?,
                );
                self.add_cycles(1);
            }
            20 => set(
                (hw >> 8) & 7,
                self.pc_base().wrapping_add(((hw & 0xff) << 2) as i32),
            ), // ADR
            21 => set((hw >> 8) & 7, r(13).wrapping_add(((hw & 0xff) << 2) as i32)), // ADD Rd, SP, imm
            22 | 23 => self.misc16(hw)?,
            24 => {
                // STM
                let (n, list) = ((hw >> 8) & 7, hw & 0xff);
                let mut a = r(n);
                if a & 3 != 0 {
                    return unaligned();
                }
                for i in 0..8 {
                    if list & (1 << i) != 0 {
                        self.bus().write32(a as u32, r(i))?;
                        a = a.wrapping_add(4);
                        self.add_cycles(1);
                    }
                }
                set(n, a);
            }
            25 => {
                // LDM
                let (n, list) = ((hw >> 8) & 7, hw & 0xff);
                let mut a = r(n);
                if a & 3 != 0 {
                    return unaligned();
                }
                let mut vals = [0i32; 8];
                for i in 0..8 {
                    if list & (1 << i) != 0 {
                        vals[i as usize] = self.bus().read32(a as u32)?;
                        a = a.wrapping_add(4);
                        self.add_cycles(1);
                    }
                }
                if list & (1 << n) == 0 {
                    set(n, a);
                }
                for i in 0..8 {
                    if list & (1 << i) != 0 {
                        set(i, vals[i as usize]);
                    }
                }
            }
            26 | 27 => {
                // B<c> / UDF / SVC
                let c = (hw >> 8) & 15;
                if c == 14 {
                    return udf();
                }
                if c == 15 {
                    self.raise_fault(EXC_SVCALL as u32, 0, None);
                    return Ok(());
                }
                if self.cond(c) {
                    self.branch_by(sx(hw, 8) << 1);
                }
            }
            28 => self.branch_by(sx(hw, 11) << 1), // B
            _ => return udf(),
        }
        Ok(())
    }

    fn dp16(&self, hw: u32) {
        let (op, m, d, s) = ((hw >> 6) & 15, (hw >> 3) & 7, hw & 7, self.it.get() == 0);
        let (rd, rm) = (self.reg(d), self.reg(m));
        let logic = |res: i32| {
            self.set_reg(d, res);
            if s {
                self.nz(res);
            }
        };
        match op {
            0 => logic(rd & rm),
            1 => logic(rd ^ rm),
            2 | 3 | 4 | 7 => {
                let kind = match op {
                    2 => 0,
                    3 => 1,
                    4 => 2,
                    _ => 3,
                };
                let res = self.shift_c(rd, kind, (rm & 0xff) as u32);
                self.set_reg(d, res);
                if s {
                    self.nz(res);
                    self.c.set(self.sc.get());
                }
            }
            5 => self.set_reg(d, self.adc(rd, rm, s)),
            6 => self.set_reg(d, self.adc(rd, !rm, s)),
            8 => self.nz(rd & rm),
            9 => self.set_reg(d, self.sub(0, rm, s)),
            10 => {
                self.sub(rd, rm, true);
            }
            11 => {
                self.add(rd, rm, true);
            }
            12 => logic(rd | rm),
            13 => logic(rd.wrapping_mul(rm)),
            14 => logic(rd & !rm),
            _ => logic(!rm),
        }
    }

    fn special16(&self, hw: u32) {
        let (op, m) = ((hw >> 8) & 3, (hw >> 3) & 15);
        let d = ((hw >> 4) & 8) | (hw & 7);
        let (rd, rm) = (self.reg(d), self.reg(m));
        let put = |v: i32| match d {
            15 => self.branch_to(v),
            13 => self.set_sp(v),
            _ => self.set_reg(d, v),
        };
        match op {
            0 => put(rd.wrapping_add(rm)), // ADD (high)
            1 => {
                self.sub(rd, rm, true);
            }
            2 => put(rm), // MOV (high)
            _ => {
                // BX / BLX
                if hw & 0x80 != 0 {
                    self.r[14].set((self.pc.get().wrapping_add(2) | 1) as i32);
                }
                self.bx_write_pc(rm);
            }
        }
    }

    fn misc16(&self, hw: u32) -> R<()> {
        match (hw >> 8) & 15 {
            0 => {
                let imm = ((hw & 0x7f) << 2) as i32;
                let sp = self.reg(13);
                self.set_reg(
                    13,
                    if hw & 0x80 != 0 {
                        sp.wrapping_sub(imm)
                    } else {
                        sp.wrapping_add(imm)
                    },
                );
            }
            1 | 3 | 9 | 11 => {
                // CBZ / CBNZ
                let imm = (((hw >> 3) & 0x1f) << 1) | ((hw & 0x200) >> 3);
                let nonzero = hw & 0x800 != 0;
                if (self.reg(hw & 7) != 0) == nonzero {
                    self.branch_by(imm as i32);
                }
            }
            2 => {
                let (m, d) = ((hw >> 3) & 7, hw & 7);
                let v = self.reg(m);
                self.set_reg(
                    d,
                    match (hw >> 6) & 3 {
                        0 => (v << 16) >> 16,
                        1 => (v << 24) >> 24,
                        2 => v & 0xffff,
                        _ => v & 0xff,
                    },
                );
            }
            4 | 5 => self.push_list((hw & 0xff) | if hw & 0x100 != 0 { 0x4000 } else { 0 })?, // PUSH
            6 => {
                // CPS
                if hw & 0xffe8 != 0xb660 {
                    return udf();
                }
                if !self.privileged() {
                    return Ok(());
                }
                let im = (hw >> 4) & 1;
                if hw & 2 != 0 {
                    self.primask.set(im);
                }
                if hw & 1 != 0 {
                    if im != 0 {
                        if self.exec_priority() > -1 {
                            self.faultmask.set(1);
                        }
                    } else {
                        self.faultmask.set(0);
                    }
                }
                self.scs().nvic.dirty.set(1);
            }
            10 => {
                let (m, d) = ((hw >> 3) & 7, hw & 7);
                let v = self.reg(m) as u32;
                self.set_reg(
                    d,
                    match (hw >> 6) & 3 {
                        0 => rev(v),
                        1 => rev16(v),
                        3 => revsh(v),
                        _ => return udf(),
                    } as i32,
                );
            }
            12 | 13 => self.pop_list((hw & 0xff) | if hw & 0x100 != 0 { 0x8000 } else { 0 })?, // POP
            14 => self.bkpt(hw & 0xff), // BKPT
            15 => {
                if hw & 15 != 0 {
                    self.it.set(hw & 0xff); // IT
                } else {
                    self.hint((hw >> 4) & 15);
                }
            }
            _ => return udf(),
        }
        Ok(())
    }

    fn push_list(&self, list: u32) -> R<()> {
        let cnt = list.count_ones();
        let start = self.reg(13).wrapping_sub(4 * cnt as i32);
        let mut a = start;
        if a & 3 != 0 {
            return unaligned();
        }
        for i in 0..16 {
            if list & (1 << i) != 0 {
                self.bus().write32(a as u32, self.reg(i))?;
                a = a.wrapping_add(4);
            }
        }
        self.set_reg(13, start);
        self.add_cycles(cnt);
        Ok(())
    }
    fn pop_list(&self, list: u32) -> R<()> {
        let mut a = self.reg(13);
        if a & 3 != 0 {
            return unaligned();
        }
        let mut vals = [0i32; 16];
        for i in 0..16 {
            if list & (1 << i) != 0 {
                vals[i as usize] = self.bus().read32(a as u32)?;
                a = a.wrapping_add(4);
            }
        }
        self.set_reg(13, a);
        for i in 0..15 {
            if list & (1 << i) != 0 {
                self.set_reg(i, vals[i as usize]);
            }
        }
        self.add_cycles(list.count_ones());
        if list & 0x8000 != 0 {
            self.bx_write_pc(vals[15]);
        }
        Ok(())
    }
    fn hint(&self, h: u32) {
        match h {
            2 => {
                // WFE
                if self.event_reg.get() != 0 {
                    self.event_reg.set(0);
                } else {
                    self.sleeping.set(1);
                    self.sleep_wfe.set(1);
                    self.scs().nvic.dirty.set(1);
                }
            }
            3 => {
                // WFI
                self.sleeping.set(1);
                self.sleep_wfe.set(0);
                self.scs().nvic.dirty.set(1);
            }
            4 => self.event_reg.set(1), // SEV
            _ => {}                     // NOP, YIELD
        }
    }
    fn bkpt(&self, imm: u32) {
        if host::bkpt(imm) {
            return;
        }
        // Stopped: the PC stays on the BKPT instruction.
        self.npc.set(self.pc.get());
        self.stop.set(stop::BKPT);
    }

    // =================================================================
    // 32-bit instructions
    // =================================================================
    pub(super) fn exec32(&self, hw1: u32, hw2: u32) -> R<()> {
        let op1 = (hw1 >> 11) & 3;
        if op1 == 1 {
            if hw1 & 0x400 != 0 {
                return self.coproc(hw1, hw2);
            }
            if hw1 & 0x200 != 0 {
                return self.dp_shift_reg(hw1, hw2);
            }
            if hw1 & 0x40 != 0 {
                return self.ls_dual_ex(hw1, hw2);
            }
            return self.ls_multiple(hw1, hw2);
        }
        if op1 == 2 {
            if hw2 & 0x8000 != 0 {
                return self.branch_misc(hw1, hw2);
            }
            if hw1 & 0x200 != 0 {
                return self.dp_plain_imm(hw1, hw2);
            }
            return self.dp_mod_imm(hw1, hw2);
        }
        // op1 == 3
        if hw1 & 0x400 != 0 {
            return self.coproc(hw1, hw2);
        }
        let top = hw1 & 0xff00;
        if hw1 & 0xfe00 == 0xf800 {
            return self.ls_single(hw1, hw2);
        }
        if top == 0xfa00 {
            return self.dp_reg(hw1, hw2);
        }
        if top == 0xfb00 {
            if hw1 & 0x80 != 0 {
                return self.long_mul(hw1, hw2);
            }
            return self.mul32(hw1, hw2);
        }
        udf()
    }

    fn ls_multiple(&self, hw1: u32, hw2: u32) -> R<()> {
        let (n, load, wback, op) = (hw1 & 15, hw1 & 0x10 != 0, hw1 & 0x20 != 0, (hw1 >> 7) & 3);
        if op == 0 || op == 3 {
            return udf();
        }
        let list = hw2 & if load { 0xdfff } else { 0x5fff };
        let cnt = list.count_ones() as i32;
        let rn = self.reg(n);
        let mut a = if op == 1 {
            rn
        } else {
            rn.wrapping_sub(4 * cnt)
        };
        let wb = if op == 1 { rn.wrapping_add(4 * cnt) } else { a };
        if a & 3 != 0 {
            return unaligned();
        }
        self.add_cycles(cnt as u32);
        if load {
            let mut vals = [0i32; 16];
            for i in 0..16 {
                if list & (1 << i) != 0 {
                    vals[i as usize] = self.bus().read32(a as u32)?;
                    a = a.wrapping_add(4);
                }
            }
            if wback && list & (1 << n) == 0 {
                self.set_reg(n, wb);
            }
            for i in 0..15 {
                if list & (1 << i) != 0 {
                    if i == 13 {
                        self.set_sp(vals[13]);
                    } else {
                        self.set_reg(i, vals[i as usize]);
                    }
                }
            }
            if list & 0x8000 != 0 {
                self.bx_write_pc(vals[15]);
            }
        } else {
            for i in 0..16 {
                if list & (1 << i) != 0 {
                    self.bus().write32(a as u32, self.reg(i))?;
                    a = a.wrapping_add(4);
                }
            }
            if wback {
                self.set_reg(n, wb);
            }
        }
        Ok(())
    }

    fn ls_dual_ex(&self, hw1: u32, hw2: u32) -> R<()> {
        let (op1, op2, n, t) = ((hw1 >> 7) & 3, (hw1 >> 4) & 3, hw1 & 15, hw2 >> 12);
        let r = |i: u32| self.reg(i);
        if op1 & 2 != 0 || op2 & 2 != 0 {
            // LDRD / STRD
            let (pre, up, wback, load) = (
                hw1 & 0x100 != 0,
                hw1 & 0x80 != 0,
                hw1 & 0x20 != 0,
                hw1 & 0x10 != 0,
            );
            let (t2, imm) = ((hw2 >> 8) & 15, ((hw2 & 0xff) << 2) as i32);
            let base = if n == 15 { self.pc_base() } else { r(n) };
            let off = if up {
                base.wrapping_add(imm)
            } else {
                base.wrapping_sub(imm)
            };
            let a = if pre { off } else { base };
            self.add_cycles(2);
            if load {
                let v1 = self.ld32a(a)?;
                let v2 = self.ld32a(a.wrapping_add(4))?;
                if wback {
                    self.set_reg(n, off);
                }
                self.set_reg(t, v1);
                self.set_reg(t2, v2);
            } else {
                self.st32a(a, r(t))?;
                self.st32a(a.wrapping_add(4), r(t2))?;
                if wback {
                    self.set_reg(n, off);
                }
            }
            return Ok(());
        }
        let exclusive = |a: i32| self.ex_addr.get() == i64::from(a as u32);
        if op1 == 0 {
            let a = r(n).wrapping_add(((hw2 & 0xff) << 2) as i32);
            if op2 == 0 {
                // STREX
                let d = (hw2 >> 8) & 15;
                if a & 3 != 0 {
                    return unaligned();
                }
                if exclusive(a) {
                    self.bus().write32(a as u32, r(t))?;
                    self.set_reg(d, 0);
                } else {
                    self.set_reg(d, 1);
                }
                self.ex_addr.set(-1);
            } else {
                // LDREX
                let v = self.ld32a(a)?;
                self.ex_addr.set(i64::from(a as u32));
                self.set_reg(t, v);
                self.add_cycles(1);
            }
            return Ok(());
        }
        // op1 == 1
        let op3 = (hw2 >> 4) & 15;
        if op2 == 0 {
            // STREXB / STREXH
            let (d, a) = (hw2 & 15, r(n));
            match op3 {
                4 => {
                    if exclusive(a) {
                        self.st8(a, r(t))?;
                        self.set_reg(d, 0);
                    } else {
                        self.set_reg(d, 1);
                    }
                }
                5 => {
                    if a & 1 != 0 {
                        return unaligned();
                    }
                    if exclusive(a) {
                        self.bus().write16(a as u32, r(t))?;
                        self.set_reg(d, 0);
                    } else {
                        self.set_reg(d, 1);
                    }
                }
                _ => return udf(),
            }
            self.ex_addr.set(-1);
            return Ok(());
        }
        let m = hw2 & 15;
        match op3 {
            0 => {
                // TBB
                let off = self.ld8(r(n).wrapping_add(r(m)))?;
                self.npc
                    .set(self.pc.get().wrapping_add(4).wrapping_add(off as u32 * 2));
                self.add_cycles(3);
            }
            1 => {
                // TBH
                let off = self.ld16(r(n).wrapping_add(r(m) << 1))?;
                self.npc
                    .set(self.pc.get().wrapping_add(4).wrapping_add(off as u32 * 2));
                self.add_cycles(3);
            }
            4 => {
                let a = r(n);
                let v = self.ld8(a)?;
                self.ex_addr.set(i64::from(a as u32));
                self.set_reg(t, v);
                self.add_cycles(1);
            }
            5 => {
                let a = r(n);
                if a & 1 != 0 {
                    return unaligned();
                }
                let v = self.bus().read16(a as u32)? as i32;
                self.ex_addr.set(i64::from(a as u32));
                self.set_reg(t, v);
                self.add_cycles(1);
            }
            _ => return udf(),
        }
        Ok(())
    }

    /// The data processing both encodings share (op: 0 AND, 1 BIC, 2 ORR, 3 ORN, 4 EOR, 8 ADD, 10 ADC, 11 SBC,
    /// 13 SUB, 14 RSB).
    fn dp_op(&self, op: u32, s: bool, n: u32, d: u32, b: i32, carry: u32) -> R<()> {
        let rn = self.reg(n);
        let res = match op {
            0 => rn & b,
            1 => rn & !b,
            2 => {
                if n == 15 {
                    b
                } else {
                    rn | b
                }
            }
            3 => {
                if n == 15 {
                    !b
                } else {
                    rn | !b
                }
            }
            4 => rn ^ b,
            8 => {
                let res = self.add(rn, b, s);
                return if d != 15 || !s {
                    self.wr(d, res)
                } else {
                    Ok(())
                };
            }
            10 => return self.wr(d, self.adc(rn, b, s)),
            11 => return self.wr(d, self.adc(rn, !b, s)),
            13 => {
                let res = self.sub(rn, b, s);
                return if d != 15 || !s {
                    self.wr(d, res)
                } else {
                    Ok(())
                };
            }
            14 => return self.wr(d, self.sub(b, rn, s)),
            _ => return udf(),
        };
        if s {
            self.nz(res);
            self.c.set(carry);
        }
        if !(d == 15 && s && (op == 0 || op == 4)) {
            self.wr(d, res)?;
        }
        Ok(())
    }
    fn wr(&self, d: u32, v: i32) -> R<()> {
        match d {
            13 => self.r[13].set(v & !3),
            15 => return udf(),
            _ => self.set_reg(d, v),
        }
        Ok(())
    }

    fn dp_shift_reg(&self, hw1: u32, hw2: u32) -> R<()> {
        let (op, s, n, d, m) = (
            (hw1 >> 5) & 15,
            (hw1 >> 4) & 1 != 0,
            hw1 & 15,
            (hw2 >> 8) & 15,
            hw2 & 15,
        );
        let (imm5, kind) = (((hw2 >> 10) & 0x1c) | ((hw2 >> 6) & 3), (hw2 >> 4) & 3);
        if op == 6 {
            // PKHBT / PKHTB
            let tb = (hw2 >> 5) & 1 != 0;
            let sh = self.shift_imm(self.reg(m), if tb { 2 } else { 0 }, imm5) as u32;
            let rn = self.reg(n) as u32;
            self.set_reg(
                d,
                if tb {
                    (rn & 0xffff_0000) | (sh & 0xffff)
                } else {
                    (sh & 0xffff_0000) | (rn & 0xffff)
                } as i32,
            );
            return Ok(());
        }
        let b = self.shift_imm(self.reg(m), kind, imm5);
        self.dp_op(op, s, n, d, b, self.sc.get())
    }

    fn dp_mod_imm(&self, hw1: u32, hw2: u32) -> R<()> {
        let (op, s, n, d) = (
            (hw1 >> 5) & 15,
            (hw1 >> 4) & 1 != 0,
            hw1 & 15,
            (hw2 >> 8) & 15,
        );
        let imm12 = ((hw1 & 0x400) << 1) | ((hw2 >> 4) & 0x700) | (hw2 & 0xff);
        let mut carry = self.c.get();
        let imm = if imm12 & 0xc00 == 0 {
            let b = imm12 & 0xff;
            match (imm12 >> 8) & 3 {
                0 => b,
                1 => (b << 16) | b,
                2 => (b << 24) | (b << 8),
                _ => (b << 24) | (b << 16) | (b << 8) | b,
            }
        } else {
            let imm = (0x80 | (imm12 & 0x7f)).rotate_right((imm12 >> 7) & 31);
            carry = imm >> 31;
            imm
        };
        self.dp_op(op, s, n, d, imm as i32, carry)
    }

    fn dp_plain_imm(&self, hw1: u32, hw2: u32) -> R<()> {
        let (op, n, d) = ((hw1 >> 4) & 0x1f, hw1 & 15, (hw2 >> 8) & 15);
        let imm12 = ((hw1 & 0x400) << 1) | ((hw2 >> 4) & 0x700) | (hw2 & 0xff);
        let imm5 = ((hw2 >> 10) & 0x1c) | ((hw2 >> 6) & 3);
        let rn = self.reg(n);
        let imm16 = ((hw1 & 15) << 12) | imm12;
        match op {
            0x00 | 0x0a => {
                let base = if n == 15 { self.pc_base() } else { rn };
                let imm = imm12 as i32;
                return self.wr(
                    d,
                    if op == 0 {
                        base.wrapping_add(imm)
                    } else {
                        base.wrapping_sub(imm)
                    },
                );
            }
            0x04 => self.set_reg(d, imm16 as i32),
            0x0c => self.set_reg(d, ((self.reg(d) as u32 & 0xffff) | (imm16 << 16)) as i32),
            0x10 | 0x12 => {
                // SSAT / SSAT16
                let sat = (hw2 & 31) + 1;
                if op == 0x12 && imm5 == 0 {
                    let (lo, hi) = (self.ssat((rn << 16) >> 16, sat), self.ssat(rn >> 16, sat));
                    self.set_reg(d, (lo & 0xffff) | (hi << 16));
                    return Ok(());
                }
                let v = if op == 0x12 { rn >> imm5 } else { rn << imm5 };
                self.set_reg(d, self.ssat(v, sat));
            }
            0x18 | 0x1a => {
                // USAT / USAT16
                let sat = hw2 & 31;
                if op == 0x1a && imm5 == 0 {
                    let (lo, hi) = (self.usat((rn << 16) >> 16, sat), self.usat(rn >> 16, sat));
                    self.set_reg(d, (lo & 0xffff) | (hi << 16));
                    return Ok(());
                }
                let v = if op == 0x1a { rn >> imm5 } else { rn << imm5 };
                self.set_reg(d, self.usat(v, sat));
            }
            0x14 => {
                // SBFX
                let w = (hw2 & 31) + 1;
                if imm5 + w > 32 {
                    return udf();
                }
                self.set_reg(d, (rn << (32 - imm5 - w)) >> (32 - w));
            }
            0x1c => {
                // UBFX
                let w = (hw2 & 31) + 1;
                if imm5 + w > 32 {
                    return udf();
                }
                self.set_reg(
                    d,
                    if w == 32 {
                        rn
                    } else {
                        ((rn as u32 >> imm5) & ((1 << w) - 1)) as i32
                    },
                );
            }
            0x16 => {
                // BFI / BFC
                let (msb, lsb) = (hw2 & 31, imm5);
                if msb < lsb {
                    return udf();
                }
                let w = msb - lsb + 1;
                let mask: u32 = if w == 32 {
                    u32::MAX
                } else {
                    ((1 << w) - 1) << lsb
                };
                let src = if n == 15 { 0 } else { (rn as u32) << lsb };
                self.set_reg(d, ((self.reg(d) as u32 & !mask) | (src & mask)) as i32);
            }
            _ => return udf(),
        }
        Ok(())
    }

    fn ssat(&self, v: i32, bits: u32) -> i32 {
        let max = (1i64 << (bits - 1)) - 1;
        let min = -(1i64 << (bits - 1));
        if i64::from(v) > max {
            self.q.set(1);
            return max as i32;
        }
        if i64::from(v) < min {
            self.q.set(1);
            return min as i32;
        }
        v
    }
    fn usat(&self, v: i32, bits: u32) -> i32 {
        let max = (1i64 << bits) - 1;
        if v < 0 {
            self.q.set(1);
            return 0;
        }
        if i64::from(v) > max {
            self.q.set(1);
            return max as i32;
        }
        v
    }
    /// An integer of any size saturated to int32.
    fn sat32(&self, v: i64) -> i32 {
        if v > i64::from(i32::MAX) {
            self.q.set(1);
            return i32::MAX;
        }
        if v < i64::from(i32::MIN) {
            self.q.set(1);
            return i32::MIN;
        }
        v as i32
    }

    fn branch_misc(&self, hw1: u32, hw2: u32) -> R<()> {
        let op1 = (hw2 >> 12) & 7;
        let (sign, j1, j2) = ((hw1 >> 10) & 1, (hw2 >> 13) & 1, (hw2 >> 11) & 1);
        if op1 & 1 != 0 {
            // B.W / BL
            let (i1, i2) = (!(j1 ^ sign) & 1, !(j2 ^ sign) & 1);
            let imm = (if sign != 0 { 0xff00_0000 } else { 0 })
                | (i1 << 23)
                | (i2 << 22)
                | ((hw1 & 0x3ff) << 12)
                | ((hw2 & 0x7ff) << 1);
            if op1 & 4 != 0 {
                self.r[14].set((self.pc.get().wrapping_add(4) | 1) as i32);
            }
            self.branch_by(imm as i32);
            return Ok(());
        }
        if op1 & 4 != 0 {
            return udf(); // BLX imm: not in the M profile
        }
        let op = (hw1 >> 4) & 0x7f;
        if op & 0x38 != 0x38 {
            // B<c>.W
            if self.cond((hw1 >> 6) & 15) {
                let imm = (sign << 20)
                    | (j2 << 19)
                    | (j1 << 18)
                    | ((hw1 & 0x3f) << 12)
                    | ((hw2 & 0x7ff) << 1);
                self.branch_by(sx(imm, 21));
            }
            return Ok(());
        }
        match op {
            0x38 | 0x39 => self.msr(hw1 & 15, (hw2 >> 10) & 3, hw2 & 0xff),
            0x3a => {
                if hw2 & 0x700 != 0 {
                    return udf();
                }
                if hw2 & 0xff < 5 {
                    self.hint(hw2 & 0xff);
                }
            }
            0x3b => match (hw2 >> 4) & 15 {
                2 => self.ex_addr.set(-1), // CLREX
                4..=6 => {}                // DSB DMB ISB
                _ => return udf(),
            },
            0x3e | 0x3f => self.set_reg((hw2 >> 8) & 15, self.mrs(hw2 & 0xff) as i32),
            _ => return udf(),
        }
        Ok(())
    }

    fn mrs(&self, sysm: u32) -> u32 {
        match sysm >> 3 {
            0 => {
                let mut v = 0;
                if sysm & 1 != 0 {
                    v |= self.ipsr.get();
                }
                if sysm & 4 == 0 {
                    v |= self.apsr();
                }
                v
            }
            1 => {
                if !self.privileged() {
                    return 0;
                }
                match sysm {
                    8 => self.get_msp(),
                    9 => self.get_psp(),
                    // Cortex-M33 (ARMv8-M Mainline) stack limit registers; the M3/M4 firmware never uses them.
                    10 => self.msplim.get(),
                    11 => self.psplim.get(),
                    _ => 0,
                }
            }
            2 => match sysm & 7 {
                0 => self.primask.get(),
                1 | 2 => self.basepri.get(),
                3 => self.faultmask.get(),
                4 => self.control.get() & 7,
                _ => 0,
            },
            _ => 0,
        }
    }
    fn msr(&self, n: u32, mask: u32, sysm: u32) {
        let v = self.reg(n) as u32;
        match sysm >> 3 {
            0 => {
                if sysm & 4 == 0 {
                    if mask & 2 != 0 {
                        self.set_apsr_nzcvq(v);
                    }
                    if mask & 1 != 0 {
                        self.ge.set((v >> 16) & 15);
                    }
                }
            }
            1 => {
                if !self.privileged() {
                    return;
                }
                match sysm {
                    8 => self.set_msp(v),
                    9 => self.set_psp(v),
                    10 => self.msplim.set(v & !7),
                    11 => self.psplim.set(v & !7),
                    _ => {}
                }
            }
            2 => {
                if !self.privileged() {
                    return;
                }
                match sysm & 7 {
                    0 => self.primask.set(v & 1),
                    1 => self.basepri.set(v & 0xf0),
                    2 => {
                        let b = v & 0xf0;
                        if b != 0 && (b < self.basepri.get() || self.basepri.get() == 0) {
                            self.basepri.set(b);
                        }
                    }
                    3 => {
                        if self.exec_priority() > -1 {
                            self.faultmask.set(v & 1);
                        }
                    }
                    4 => {
                        let mut c = (self.control.get() & !1) | (v & 1);
                        if self.ipsr.get() == 0 {
                            c = (c & !2) | (v & 2);
                            self.select_sp(c & 2 != 0);
                        }
                        self.control.set((c & !4) | (v & 4));
                    }
                    _ => {}
                }
                self.scs().nvic.dirty.set(1);
            }
            _ => {}
        }
    }

    fn ls_single(&self, hw1: u32, hw2: u32) -> R<()> {
        let (load, size, sgn, n, t) = (
            hw1 & 0x10 != 0,
            (hw1 >> 5) & 3,
            hw1 & 0x100 != 0,
            hw1 & 15,
            hw2 >> 12,
        );
        if size == 3 {
            return udf();
        }
        let rn = self.reg(n);
        let mut wb = None;
        let a = if n == 15 {
            if !load {
                return udf();
            }
            let (base, imm) = (self.pc_base(), (hw2 & 0xfff) as i32);
            if hw1 & 0x80 != 0 {
                base.wrapping_add(imm)
            } else {
                base.wrapping_sub(imm)
            }
        } else if hw1 & 0x80 != 0 {
            rn.wrapping_add((hw2 & 0xfff) as i32)
        } else if hw2 & 0x800 != 0 {
            let (imm, pre, up, wback) = (
                (hw2 & 0xff) as i32,
                hw2 & 0x400 != 0,
                hw2 & 0x200 != 0,
                hw2 & 0x100 != 0,
            );
            let off = if up {
                rn.wrapping_add(imm)
            } else {
                rn.wrapping_sub(imm)
            };
            if !pre && !wback {
                return udf();
            }
            if wback && hw2 & 0xf00 != 0xe00 {
                wb = Some(off);
            }
            if pre {
                off
            } else {
                rn
            }
        } else if hw2 & 0xfc0 == 0 {
            rn.wrapping_add(self.reg(hw2 & 15) << ((hw2 >> 4) & 3))
        } else {
            return udf();
        };
        if load {
            if t == 15 && size != 2 {
                return Ok(()); // PLD / PLI / hints
            }
            let v = if size == 2 {
                if sgn {
                    return udf();
                }
                self.ld32(a)?
            } else if size == 1 {
                let v = self.ld16(a)?;
                if sgn {
                    (v << 16) >> 16
                } else {
                    v
                }
            } else {
                let v = self.ld8(a)?;
                if sgn {
                    (v << 24) >> 24
                } else {
                    v
                }
            };
            if let Some(off) = wb {
                self.set_reg(n, off);
            }
            self.add_cycles(1);
            match t {
                15 => self.bx_write_pc(v),
                13 => self.set_sp(v),
                _ => self.set_reg(t, v),
            }
        } else {
            if sgn {
                return udf();
            }
            let v = self.reg(t);
            match size {
                2 => self.st32(a, v)?,
                1 => self.st16(a, v)?,
                _ => self.st8(a, v)?,
            }
            if let Some(off) = wb {
                self.set_reg(n, off);
            }
        }
        Ok(())
    }

    fn dp_reg(&self, hw1: u32, hw2: u32) -> R<()> {
        let (op1, op2, n, d, m) = (
            (hw1 >> 4) & 15,
            (hw2 >> 4) & 15,
            hw1 & 15,
            (hw2 >> 8) & 15,
            hw2 & 15,
        );
        let (rn, rm) = (self.reg(n), self.reg(m));
        if op1 < 8 {
            if op2 == 0 {
                // shift by a register
                let res = self.shift_c(rn, op1 >> 1, (rm & 0xff) as u32);
                self.wr(d, res)?;
                if op1 & 1 != 0 {
                    self.nz(res);
                    self.c.set(self.sc.get());
                }
                return Ok(());
            }
            if op2 & 8 != 0 {
                // extend
                let v = (rm as u32).rotate_right(((hw2 >> 4) & 3) * 8) as i32;
                let base = if n == 15 { 0 } else { rn };
                let halves = |lo: i32, hi: i32| {
                    let (b, low, high) = (base as u32, lo as u32, hi as u32);
                    (((b & 0xffff).wrapping_add(low)) & 0xffff)
                        | ((((b >> 16).wrapping_add(high)) & 0xffff) << 16)
                };
                let res = match op1 {
                    0 => base.wrapping_add((v << 16) >> 16),
                    1 => base.wrapping_add(v & 0xffff),
                    2 => halves((v << 24) >> 24, (v << 8) >> 24) as i32,
                    3 => halves(v & 0xff, (v >> 16) & 0xff) as i32,
                    4 => base.wrapping_add((v << 24) >> 24),
                    5 => base.wrapping_add(v & 0xff),
                    _ => return udf(),
                };
                self.set_reg(d, res);
                return Ok(());
            }
            return udf();
        }
        if op2 & 0xc == 0 || op2 & 0xc == 4 {
            // parallel add / subtract
            let kind = op2 & 3;
            if kind == 3 {
                return udf();
            }
            let res = self.parallel(op1 & 7, kind, op2 & 4 != 0, rn, rm)?;
            self.set_reg(d, res);
            return Ok(());
        }
        if op2 & 0xc == 8 && op1 & 0xc == 8 {
            let (a, b) = (op1 & 3, op2 & 3);
            let (wide_n, wide_m) = (i64::from(rn), i64::from(rm));
            if a == 0 {
                // the QADD family: operands Rm, Rn
                let res = match b {
                    0 => self.sat32(wide_m + wide_n),
                    1 => self.sat32(wide_m + i64::from(self.sat32(2 * wide_n))),
                    2 => self.sat32(wide_m - wide_n),
                    _ => self.sat32(wide_m - i64::from(self.sat32(2 * wide_n))),
                };
                self.set_reg(d, res);
                return Ok(());
            }
            if a == 1 {
                let v = rm as u32;
                self.set_reg(
                    d,
                    match b {
                        0 => rev(v),
                        1 => rev16(v),
                        2 => v.reverse_bits(),
                        _ => revsh(v),
                    } as i32,
                );
                return Ok(());
            }
            if a == 2 && b == 0 {
                // SEL
                let ge = self.ge.get();
                let mut res = 0u32;
                for i in 0..4 {
                    let mask = 0xffu32 << (8 * i);
                    res |= (if (ge >> i) & 1 != 0 { rn } else { rm }) as u32 & mask;
                }
                self.set_reg(d, res as i32);
                return Ok(());
            }
            if a == 3 && b == 0 {
                self.set_reg(d, (rm as u32).leading_zeros() as i32);
                return Ok(());
            }
        }
        udf()
    }

    /// op: 0 ADD8, 1 ADD16, 2 ASX, 4 SUB8, 5 SUB16, 6 SAX; kind: 0 plain (GE), 1 saturating, 2 halving.
    fn parallel(&self, op: u32, kind: u32, uns: bool, a: i32, b: i32) -> R<i32> {
        let (ua, ub) = (a as u32, b as u32);
        if op == 0 || op == 4 {
            let (mut res, mut ge) = (0u32, 0u32);
            for i in 0..4 {
                let (mut x, mut y) = (
                    ((ua >> (8 * i)) & 0xff) as i32,
                    ((ub >> (8 * i)) & 0xff) as i32,
                );
                if !uns {
                    x = (x << 24) >> 24;
                    y = (y << 24) >> 24;
                }
                let v = if op == 0 { x + y } else { x - y };
                let o = match kind {
                    0 => {
                        if if uns && op == 0 { v >= 0x100 } else { v >= 0 } {
                            ge |= 1 << i;
                        }
                        v
                    }
                    1 => {
                        if uns {
                            v.clamp(0, 255)
                        } else {
                            v.clamp(-128, 127)
                        }
                    }
                    _ => v >> 1,
                };
                res |= (o as u32 & 0xff) << (8 * i);
            }
            if kind == 0 {
                self.ge.set(ge);
            }
            return Ok(res as i32);
        }
        if op == 3 || op == 7 {
            return udf();
        }
        let (mut a0, mut a1, mut b0, mut b1) = (
            (ua & 0xffff) as i32,
            (ua >> 16) as i32,
            (ub & 0xffff) as i32,
            (ub >> 16) as i32,
        );
        if !uns {
            a0 = (a0 << 16) >> 16;
            a1 = a >> 16;
            b0 = (b0 << 16) >> 16;
            b1 = b >> 16;
        }
        let (mut r0, mut r1, add0, add1) = match op {
            1 => (a0 + b0, a1 + b1, true, true),
            5 => (a0 - b0, a1 - b1, false, false),
            2 => (a0 - b1, a1 + b0, false, true),
            _ => (a0 + b1, a1 - b0, true, false),
        };
        match kind {
            0 => {
                let mut ge = 0;
                let passes = |r: i32, add: bool| if uns && add { r >= 0x10000 } else { r >= 0 };
                if passes(r0, add0) {
                    ge |= 3;
                }
                if passes(r1, add1) {
                    ge |= 12;
                }
                self.ge.set(ge);
            }
            1 => {
                let (low, high) = if uns { (0, 0xffff) } else { (-32768, 32767) };
                r0 = r0.clamp(low, high);
                r1 = r1.clamp(low, high);
            }
            _ => {
                r0 >>= 1;
                r1 >>= 1;
            }
        }
        Ok(((r0 as u32 & 0xffff) | ((r1 as u32) << 16)) as i32)
    }

    fn mul32(&self, hw1: u32, hw2: u32) -> R<()> {
        let (op1, op2, n, a, d, m) = (
            (hw1 >> 4) & 7,
            (hw2 >> 4) & 3,
            hw1 & 15,
            hw2 >> 12,
            (hw2 >> 8) & 15,
            hw2 & 15,
        );
        let (rn, rm, ra) = (self.reg(n), self.reg(m), self.reg(a));
        let has_a = a != 15;
        let lo16 = |v: i32| i64::from((v << 16) >> 16);
        let hi16 = |v: i32| i64::from(v >> 16);
        // A sum that sets Q when it does not fit an int32.
        let acc = |p: i64| {
            let res = p + i64::from(ra);
            if res != i64::from(res as i32) {
                self.q.set(1);
            }
            res as i32
        };
        match op1 {
            0 => {
                let p = rn.wrapping_mul(rm);
                match op2 {
                    0 => self.set_reg(d, if has_a { p.wrapping_add(ra) } else { p }),
                    1 => self.set_reg(d, ra.wrapping_sub(p)),
                    _ => return udf(),
                }
                if has_a {
                    self.add_cycles(1);
                }
            }
            1 => {
                // SMLAxy / SMULxy
                let (x, y) = ((hw2 >> 5) & 1 != 0, (hw2 >> 4) & 1 != 0);
                let p =
                    (if x { hi16(rn) } else { lo16(rn) }) * (if y { hi16(rm) } else { lo16(rm) });
                self.set_reg(d, if has_a { acc(p) } else { p as i32 });
            }
            2 | 4 => {
                // SMLAD / SMUAD, SMLSD / SMUSD
                if op2 & 2 != 0 {
                    return udf();
                }
                let rm = if op2 & 1 != 0 {
                    (rm as u32).rotate_right(16) as i32
                } else {
                    rm
                };
                let (p1, p2) = (lo16(rn) * lo16(rm), hi16(rn) * hi16(rm));
                let mut res = if op1 == 2 { p1 + p2 } else { p1 - p2 };
                if has_a {
                    res += i64::from(ra);
                }
                if res != i64::from(res as i32) {
                    self.q.set(1);
                }
                self.set_reg(d, res as i32);
            }
            3 => {
                // SMLAWy / SMULWy
                if op2 & 2 != 0 {
                    return udf();
                }
                let om = if op2 & 1 != 0 { hi16(rm) } else { lo16(rm) };
                let p = (i64::from(rn) * om) >> 16;
                self.set_reg(d, if has_a { acc(p) } else { p as i32 });
            }
            5 | 6 => {
                // SMMLA / SMMUL, SMMLS
                if op2 & 2 != 0 {
                    return udf();
                }
                let mut sum = i64::from(rn).wrapping_mul(i64::from(rm));
                if op1 == 6 {
                    // Ra:0 - P
                    sum = (i64::from(ra) << 32).wrapping_sub(sum);
                } else if has_a {
                    sum = sum.wrapping_add(i64::from(ra) << 32);
                }
                if op2 & 1 != 0 {
                    sum = sum.wrapping_add(0x8000_0000);
                }
                self.set_reg(d, (sum >> 32) as i32);
            }
            7 => {
                // USAD8 / USADA8
                if op2 != 0 {
                    return udf();
                }
                let mut sum = 0i32;
                for i in (0..32).step_by(8) {
                    sum += ((((rn as u32) >> i) & 0xff) as i32
                        - (((rm as u32) >> i) & 0xff) as i32)
                        .abs();
                }
                self.set_reg(d, if has_a { sum.wrapping_add(ra) } else { sum });
            }
            _ => return udf(),
        }
        Ok(())
    }

    fn long_mul(&self, hw1: u32, hw2: u32) -> R<()> {
        let (op1, op2, n, m, lo, hi) = (
            (hw1 >> 4) & 7,
            (hw2 >> 4) & 15,
            hw1 & 15,
            hw2 & 15,
            hw2 >> 12,
            (hw2 >> 8) & 15,
        );
        let (rn, rm) = (self.reg(n), self.reg(m));
        let lo16 = |v: i32| i64::from((v << 16) >> 16);
        let hi16 = |v: i32| i64::from(v >> 16);
        let signed = i64::from(rn).wrapping_mul(i64::from(rm)) as u64;
        let unsigned = u64::from(rn as u32) * u64::from(rm as u32);
        // RdHi:RdLo as they are before the instruction.
        let held = (u64::from(self.reg(hi) as u32) << 32) | u64::from(self.reg(lo) as u32);
        let swapped = if op2 & 1 != 0 {
            (rm as u32).rotate_right(16) as i32
        } else {
            rm
        };
        let wide = match op1 {
            0 => {
                if op2 != 0 {
                    return udf();
                }
                signed
            }
            2 => {
                if op2 != 0 {
                    return udf();
                }
                unsigned
            }
            1 | 3 => {
                // SDIV / UDIV
                if op2 != 15 {
                    return udf();
                }
                let res = if rm == 0 {
                    if self.scs().div0_trp.get() != 0 {
                        return usage(cfsr::DIVBYZERO);
                    }
                    0
                } else if op1 == 1 {
                    rn.wrapping_div(rm)
                } else {
                    ((rn as u32) / (rm as u32)) as i32
                };
                let lz = (rm as u32).leading_zeros() as i32 - (rn as u32).leading_zeros() as i32;
                self.add_cycles((1 + (lz >> 2).max(0)).min(11) as u32);
                self.set_reg(hi, res);
                return Ok(());
            }
            4 => {
                if op2 == 0 {
                    signed.wrapping_add(held)
                } else if op2 & 0xc == 8 {
                    let p = (if op2 & 2 != 0 { hi16(rn) } else { lo16(rn) })
                        * (if op2 & 1 != 0 { hi16(rm) } else { lo16(rm) });
                    held.wrapping_add(p as u64)
                } else if op2 & 0xe == 0xc {
                    let p = lo16(rn) * lo16(swapped) + hi16(rn) * hi16(swapped);
                    // add64(p < 0 ? -1 : floor(p / 2^32), p | 0)
                    let high = if p < 0 { -1 } else { p >> 32 };
                    held.wrapping_add(((high as u64) << 32) | u64::from(p as u32))
                } else {
                    return udf();
                }
            }
            5 => {
                if op2 & 0xe != 0xc {
                    return udf();
                }
                let p = lo16(rn) * lo16(swapped) - hi16(rn) * hi16(swapped);
                held.wrapping_add(p as u64)
            }
            6 => {
                if op2 == 0 {
                    unsigned.wrapping_add(held)
                } else if op2 == 6 {
                    unsigned
                        .wrapping_add(u64::from(self.reg(hi) as u32))
                        .wrapping_add(u64::from(self.reg(lo) as u32))
                } else {
                    return udf();
                }
            }
            _ => return udf(),
        };
        self.set_reg(lo, wide as u32 as i32);
        self.set_reg(hi, (wide >> 32) as u32 as i32);
        Ok(())
    }
}
