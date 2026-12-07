//! FPv4-SP: the coprocessor instructions and single-precision arithmetic on bit patterns, rounded as FPSCR says
//! (`coproc` … `f32to16` of cpu.js). The arithmetic is done in double precision and rounded once, as the JavaScript
//! did it, so every result and every exception flag is the same.

use super::cpu::Cpu;
use super::exec::udf;
use super::scs::{cfsr, EXC_USAGEFAULT};
use super::{Fault, R};

const DEFAULT_NAN: u32 = 0x7fc0_0000;
const FLT_MIN: f64 = 1.175_494_350_822_287_5e-38;
const IOC: u32 = 1;
const DZC: u32 = 2;
const OFC: u32 = 4;
const UFC: u32 = 8;
const IXC: u32 = 0x10;
const IDC: u32 = 0x80;
const FZ: u32 = 1 << 24;
const DN: u32 = 1 << 25;
const SIGN: u32 = 0x8000_0000;

fn is_nan(b: u32) -> bool {
    (b & 0x7fff_ffff) > 0x7f80_0000
}
fn is_snan(b: u32) -> bool {
    is_nan(b) && b & 0x40_0000 == 0
}
/// The value of a bit pattern, as a double.
fn val(b: u32) -> f64 {
    f64::from(f32::from_bits(b))
}
fn pow2(n: i32) -> f64 {
    2f64.powi(n)
}
fn nocp<T>() -> R<T> {
    Err(Fault::Core {
        exc: EXC_USAGEFAULT as u32,
        bits: cfsr::NOCP,
        addr: None,
    })
}

impl Cpu {
    fn flag(&self, bits: u32) {
        self.fpscr.set(self.fpscr.get() | bits);
    }
    fn rmode(&self) -> u32 {
        (self.fpscr.get() >> 22) & 3
    }
    fn sreg(&self, i: u32) -> u32 {
        self.s[(i & 31) as usize].get()
    }
    fn set_sreg(&self, i: u32, v: u32) {
        self.s[(i & 31) as usize].set(v);
    }

    // =================================================================
    // coprocessor / FPv4-SP
    // =================================================================
    pub(super) fn coproc(&self, hw1: u32, hw2: u32) -> R<()> {
        let cp = (hw2 >> 8) & 15;
        if cp & 0xe != 0xa || hw1 >= 0xf000 {
            return nocp();
        }
        self.fp_check()?;
        if hw1 & 0x0f00 == 0x0e00 {
            if hw2 & 0x10 != 0 {
                return self.fp_xfer(hw1, hw2);
            }
            return self.fp_data(hw1, hw2);
        }
        if hw1 & 0x0e00 == 0x0c00 {
            return self.fp_ld_st(hw1, hw2);
        }
        udf()
    }
    fn fp_check(&self) -> R<()> {
        let scs = self.scs();
        let cp = (scs.cpacr.get() >> 20) & 3;
        if cp == 0 || cp == 2 || (cp == 1 && !self.privileged()) {
            return nocp();
        }
        if self.control.get() & 4 == 0 && scs.fpccr.get() & 0x8000_0000 != 0 {
            self.fpscr.set(scs.fpdscr.get() & 0x07c0_0000);
            self.control.set(self.control.get() | 4);
        }
        Ok(())
    }

    fn fp_xfer(&self, hw1: u32, hw2: u32) -> R<()> {
        let (load, c, a, t) = (hw1 & 0x10 != 0, hw2 & 0x100 != 0, (hw1 >> 5) & 7, hw2 >> 12);
        if !c {
            if a == 0 {
                let n = ((hw1 & 15) << 1) | ((hw2 >> 7) & 1);
                if load {
                    self.set_reg(t, self.sreg(n) as i32);
                } else {
                    self.set_sreg(n, self.reg(t) as u32);
                }
                return Ok(());
            }
            if a == 7 {
                let reg = hw1 & 15;
                if load {
                    let v = match reg {
                        1 => self.fpscr.get(),
                        6 => 0x1011_0021,
                        7 => 0x1100_0011,
                        0 => 0x4104_30f0,
                        _ => 0,
                    };
                    if t == 15 {
                        self.n.set((v >> 31) & 1);
                        self.z.set((v >> 30) & 1);
                        self.c.set((v >> 29) & 1);
                        self.v.set((v >> 28) & 1);
                    } else {
                        self.set_reg(t, v as i32);
                    }
                } else if reg == 1 {
                    self.fpscr.set(self.reg(t) as u32 & 0xf7c0_009f);
                }
                return Ok(());
            }
            return udf();
        }
        // VMOV.32 Dd[x] <-> Rt
        if hw1 & 0x40 != 0 || hw2 & 0x60 != 0 {
            return udf();
        }
        let dd = ((hw2 >> 3) & 0x10) | (hw1 & 15);
        if dd >= 16 {
            return udf();
        }
        let si = dd * 2 + ((hw1 >> 5) & 1);
        if load {
            self.set_reg(t, self.sreg(si) as i32);
        } else {
            self.set_sreg(si, self.reg(t) as u32);
        }
        Ok(())
    }

    fn fp_ld_st(&self, hw1: u32, hw2: u32) -> R<()> {
        let (pre, up, d, wback, load, n) = (
            hw1 & 0x100 != 0,
            hw1 & 0x80 != 0,
            (hw1 >> 6) & 1,
            hw1 & 0x20 != 0,
            hw1 & 0x10 != 0,
            hw1 & 15,
        );
        let (vd, dbl, imm8) = ((hw2 >> 12) & 15, hw2 & 0x100 != 0, hw2 & 0xff);
        if !pre && !up {
            if hw1 & 0x1e0 != 0x40 {
                return udf();
            }
            // A 64-bit transfer: VMOV Rt, Rt2 <-> Sm, Sm+1 / Dm
            let (t2, t, m, vm) = (hw1 & 15, hw2 >> 12, (hw2 >> 5) & 1, hw2 & 15);
            let s0 = if dbl {
                let dm = (m << 4) | vm;
                if dm >= 16 {
                    return udf();
                }
                dm * 2
            } else {
                let s0 = (vm << 1) | m;
                if s0 == 31 {
                    return udf();
                }
                s0
            };
            if load {
                self.set_reg(t, self.sreg(s0) as i32);
                self.set_reg(t2, self.sreg(s0 + 1) as i32);
            } else {
                self.set_sreg(s0, self.reg(t) as u32);
                self.set_sreg(s0 + 1, self.reg(t2) as u32);
            }
            return Ok(());
        }
        let first = if dbl {
            ((d << 4) | vd) * 2
        } else {
            (vd << 1) | d
        };
        let rn = self.reg(n);
        let offset = (imm8 * 4) as i32;
        let mut wb = None;
        let (a, count) = if pre && !wback {
            let base = if n == 15 {
                (self.pc.get().wrapping_add(4) & !3) as i32
            } else {
                rn
            };
            (
                if up {
                    base.wrapping_add(offset)
                } else {
                    base.wrapping_sub(offset)
                },
                if dbl { 2 } else { 1 },
            )
        } else {
            if pre == up {
                return udf();
            }
            if wback {
                wb = Some(if up {
                    rn.wrapping_add(offset)
                } else {
                    rn.wrapping_sub(offset)
                });
            }
            (
                if up { rn } else { rn.wrapping_sub(offset) },
                if dbl { imm8 & !1 } else { imm8 },
            )
        };
        if count == 0 || first + count > 32 {
            return udf();
        }
        if a & 3 != 0 {
            return Err(Fault::Core {
                exc: EXC_USAGEFAULT as u32,
                bits: cfsr::UNALIGNED,
                addr: None,
            });
        }
        let bus = self.bus();
        for i in 0..count {
            let at = a.wrapping_add(4 * i as i32) as u32;
            if load {
                self.set_sreg(first + i, bus.read32(at)? as u32);
            } else {
                bus.write32(at, self.sreg(first + i) as i32)?;
            }
        }
        if let Some(to) = wb {
            self.set_reg(n, to);
        }
        self.add_cycles(count);
        Ok(())
    }

    fn fp_data(&self, hw1: u32, hw2: u32) -> R<()> {
        let (dbit, vn, vd, sz) = ((hw1 >> 6) & 1, hw1 & 15, (hw2 >> 12) & 15, (hw2 >> 8) & 1);
        let (nbit, op, mbit, vm) = (
            (hw2 >> 7) & 1,
            (hw2 >> 6) & 1 != 0,
            (hw2 >> 5) & 1,
            hw2 & 15,
        );
        let opc1 = (hw1 >> 4) & 0xb;
        let (d, n, m) = ((vd << 1) | dbit, (vn << 1) | nbit, (vm << 1) | mbit);
        if sz != 0 {
            return udf();
        }
        let neg = |b: u32, when: bool| if when { b ^ SIGN } else { b };
        let (sd, sn, sm) = (self.sreg(d), self.sreg(n), self.sreg(m));
        match opc1 {
            0 => {
                // VMLA / VMLS
                let p = self.fmul(sn, sm);
                self.set_sreg(d, self.fadd(self.sreg(d), neg(p, op)));
                self.add_cycles(2);
            }
            1 => {
                // VNMLS (op = 0) / VNMLA (op = 1)
                let p = self.fmul(sn, sm);
                self.set_sreg(d, self.fadd(self.sreg(d) ^ SIGN, neg(p, op)));
                self.add_cycles(2);
            }
            2 => {
                let p = self.fmul(sn, sm);
                self.set_sreg(d, neg(p, op));
            }
            3 => self.set_sreg(
                d,
                if op {
                    self.fsub(sn, sm)
                } else {
                    self.fadd(sn, sm)
                },
            ),
            8 => {
                if op {
                    return udf();
                }
                self.set_sreg(d, self.fdiv(sn, sm));
                self.add_cycles(13);
            }
            9 => {
                // VFNMS (op = 0) / VFNMA (op = 1)
                self.set_sreg(d, self.fma(sd ^ SIGN, neg(sn, op), sm));
                self.add_cycles(2);
            }
            10 => {
                // VFMA (op = 0) / VFMS (op = 1)
                self.set_sreg(d, self.fma(sd, neg(sn, op), sm));
                self.add_cycles(2);
            }
            11 => return self.fp_other(hw1, hw2, d, m),
            _ => return udf(),
        }
        Ok(())
    }

    fn fp_other(&self, hw1: u32, hw2: u32, d: u32, m: u32) -> R<()> {
        let (opc2, opc3) = (hw1 & 15, (hw2 >> 6) & 3);
        if opc3 & 1 == 0 {
            // VMOV imm
            let imm8 = ((hw1 & 15) << 4) | (hw2 & 15);
            let b6 = (imm8 >> 6) & 1;
            let exp = ((b6 ^ 1) << 7) | (if b6 != 0 { 0x7c } else { 0 }) | ((imm8 >> 4) & 3);
            self.set_sreg(d, ((imm8 >> 7) << 31) | (exp << 23) | ((imm8 & 15) << 19));
            return Ok(());
        }
        let hi = (hw2 >> 7) & 1 != 0;
        let (sd, sm) = (self.sreg(d), self.sreg(m));
        match opc2 {
            0 => self.set_sreg(d, if hi { sm & 0x7fff_ffff } else { sm }), // VMOV / VABS
            1 => {
                // VNEG / VSQRT
                if hi {
                    self.set_sreg(d, self.fsqrt(sm));
                    self.add_cycles(13);
                } else {
                    self.set_sreg(d, sm ^ SIGN);
                }
            }
            2 => self.set_sreg(d, self.f16to32(if hi { sm >> 16 } else { sm & 0xffff })),
            3 => {
                let h = self.f32to16(sm);
                // the destination as it is after the conversion's flags were set
                let sd = self.sreg(d);
                self.set_sreg(
                    d,
                    if hi {
                        (sd & 0xffff) | (h << 16)
                    } else {
                        (sd & 0xffff_0000) | h
                    },
                );
            }
            4 => self.fcmp(sd, sm, hi),
            5 => self.fcmp(sd, 0, hi),
            8 => self.set_sreg(d, self.int_to_f(sm, hi)),
            10 | 11 | 14 | 15 => {
                // VCVT fixed point
                let size: i32 = if (hw2 >> 7) & 1 != 0 { 32 } else { 16 };
                let frac = size - (((hw2 & 15) << 1) | ((hw2 >> 5) & 1)) as i32;
                if frac < 0 {
                    return udf();
                }
                let uns = opc2 & 1 != 0;
                self.set_sreg(
                    d,
                    if opc2 & 4 != 0 {
                        self.f_to_fixed(sd, size, frac, uns)
                    } else {
                        self.fixed_to_f(sd, size, frac, uns)
                    },
                );
            }
            12 | 13 => self.set_sreg(d, self.f_to_int(sm, opc2 & 1 == 1, hi)),
            _ => return udf(),
        }
        Ok(())
    }

    // ---- FP arithmetic (bit patterns in and out) ----
    fn fp_in(&self, b: u32) -> u32 {
        if self.fpscr.get() & FZ != 0 && b & 0x7f80_0000 == 0 && b & 0x7f_ffff != 0 {
            self.flag(IDC);
            return b & SIGN;
        }
        b
    }
    fn nan2(&self, a: u32, b: u32) -> u32 {
        let (sa, sb) = (is_snan(a), is_snan(b));
        let res = if sa {
            a | 0x40_0000
        } else if sb {
            b | 0x40_0000
        } else if is_nan(a) {
            a
        } else {
            b
        };
        if sa || sb {
            self.flag(IOC);
        }
        if self.fpscr.get() & DN != 0 {
            return DEFAULT_NAN;
        }
        res
    }
    fn nan1(&self, a: u32) -> u32 {
        let mut res = a;
        if is_snan(a) {
            self.flag(IOC);
            res = a | 0x40_0000;
        }
        if self.fpscr.get() & DN != 0 {
            return DEFAULT_NAN;
        }
        res
    }
    fn invalid(&self) -> u32 {
        self.flag(IOC);
        DEFAULT_NAN
    }
    /// The double `x` (the exact value is `x + err`) rounded to single precision as FPSCR says.
    fn round_f(&self, x: f64, err: f64) -> u32 {
        if self.fpscr.get() & 0x01c0_0000 != 0 {
            return self.round_f_slow(x, err);
        }
        // Round to nearest, FZ off: the fast path.
        let mut f = x as f32;
        if f64::from(f) == x {
            if err == 0.0 {
                return f.to_bits();
            }
            self.flag(IXC);
            if x.abs() < FLT_MIN {
                self.flag(UFC);
            }
            return f.to_bits();
        }
        if err != 0.0 && f.is_finite() {
            // When x is exactly half-way between two floats, `err` decides.
            let b = f.to_bits();
            let wide = f64::from(f);
            let g = f32::from_bits(if (x > wide) == (wide > 0.0) {
                b.wrapping_add(1)
            } else {
                b.wrapping_sub(1)
            });
            let other = f64::from(g);
            if x - wide == other - x && (err > 0.0) == (other > x) {
                f = g;
            }
        }
        self.flag(IXC);
        let ax = x.abs();
        if ax >= 3.402_823_567_797_336_6e38 || !f.is_finite() {
            self.flag(OFC);
        } else if ax < FLT_MIN {
            self.flag(UFC);
        }
        f.to_bits()
    }
    fn round_f_slow(&self, x: f64, err: f64) -> u32 {
        let mode = self.rmode();
        // The exact value is x + err: which side of x it is on.
        let err_same = err != 0.0 && (err > 0.0) == (x > 0.0);
        let ax = x.abs();
        let tiny = |ax: f64| ax < FLT_MIN || (ax == FLT_MIN && err != 0.0 && !err_same);
        if self.fpscr.get() & FZ != 0 && x != 0.0 && tiny(ax) {
            self.flag(UFC);
            return if x < 0.0 { SIGN } else { 0 };
        }
        let mut xr = x;
        if err != 0.0 && mode == 0 {
            // Rounded to odd first, then to nearest even.
            let bits = x.to_bits();
            if bits & 1 == 0 {
                xr = f64::from_bits(if err_same {
                    bits.wrapping_add(1)
                } else {
                    bits.wrapping_sub(1)
                });
            }
        }
        let mut f = xr as f32;
        let inexact = f64::from(f) != x || err != 0.0;
        if inexact {
            if mode != 0 {
                let wide = f64::from(f);
                // The sign of (exact value - f).
                let diff = if wide != x { x - wide } else { err };
                let mut b = f.to_bits();
                if mode == 1 {
                    // towards +infinity
                    if diff > 0.0 {
                        b = if wide == 0.0 {
                            1
                        } else if wide > 0.0 {
                            b.wrapping_add(1)
                        } else {
                            b.wrapping_sub(1)
                        };
                    }
                } else if mode == 2 {
                    // towards -infinity
                    if diff < 0.0 {
                        b = if wide == 0.0 {
                            0x8000_0001
                        } else if wide > 0.0 {
                            b.wrapping_sub(1)
                        } else {
                            b.wrapping_add(1)
                        };
                    }
                } else if (diff < 0.0 && wide > 0.0) || (diff > 0.0 && wide < 0.0) {
                    b = b.wrapping_sub(1); // towards zero
                }
                f = f32::from_bits(b);
            }
            self.flag(IXC);
            let (thr, incl) = if mode == 0 {
                (3.402_823_567_797_336_6e38, true)
            } else if (mode == 1 && x > 0.0) || (mode == 2 && x < 0.0) {
                (3.402_823_466_385_288_6e38, false)
            } else {
                (3.402_823_669_209_385e38, true)
            };
            let ovf = ax > thr || (ax == thr && (err_same || (incl && err == 0.0)));
            if ovf {
                self.flag(OFC);
            } else if tiny(ax) {
                self.flag(UFC);
            }
        }
        f.to_bits()
    }
    /// The sign of a sum that is exactly zero.
    fn zero_sign(&self, x: f64, y: f64) -> u32 {
        if x == 0.0 && y == 0.0 {
            let (nx, ny) = (x.is_sign_negative(), y.is_sign_negative());
            if nx && ny {
                return SIGN;
            }
            if !nx && !ny {
                return 0;
            }
        }
        if self.rmode() == 2 {
            SIGN
        } else {
            0
        }
    }
    /// x + p rounded once: the sum and what it lost (TwoSum).
    fn sum(&self, x: f64, p: f64, always_err: bool) -> u32 {
        let s = x + p;
        let bb = s - x;
        let err = (x - (s - bb)) + (p - bb);
        self.round_f(
            s,
            if always_err || s.is_finite() {
                err
            } else {
                0.0
            },
        )
    }
    pub(super) fn fadd(&self, a: u32, b: u32) -> u32 {
        let (a, b) = (self.fp_in(a), self.fp_in(b));
        if is_nan(a) || is_nan(b) {
            return self.nan2(a, b);
        }
        let (x, y) = (val(a), val(b));
        if x.is_infinite() && y.is_infinite() && (x > 0.0) != (y > 0.0) {
            return self.invalid();
        }
        if x + y == 0.0 {
            return self.zero_sign(x, y);
        }
        self.sum(x, y, false)
    }
    fn fsub(&self, a: u32, b: u32) -> u32 {
        let (a, b) = (self.fp_in(a), self.fp_in(b));
        if is_nan(a) || is_nan(b) {
            return self.nan2(a, b);
        }
        self.fadd(a, b ^ SIGN)
    }
    pub(super) fn fmul(&self, a: u32, b: u32) -> u32 {
        let (a, b) = (self.fp_in(a), self.fp_in(b));
        if is_nan(a) || is_nan(b) {
            return self.nan2(a, b);
        }
        let (x, y) = (val(a), val(b));
        if (x == 0.0 && !y.is_finite()) || (y == 0.0 && !x.is_finite()) {
            return self.invalid();
        }
        self.round_f(x * y, 0.0)
    }
    fn fdiv(&self, a: u32, b: u32) -> u32 {
        let (a, b) = (self.fp_in(a), self.fp_in(b));
        if is_nan(a) || is_nan(b) {
            return self.nan2(a, b);
        }
        let (x, y) = (val(a), val(b));
        if (x == 0.0 && y == 0.0) || (!x.is_finite() && !y.is_finite()) {
            return self.invalid();
        }
        if y == 0.0 && x.is_finite() {
            self.flag(DZC);
            return ((a ^ b) & SIGN) | 0x7f80_0000;
        }
        self.round_f(x / y, 0.0)
    }
    fn fsqrt(&self, a: u32) -> u32 {
        let a = self.fp_in(a);
        if is_nan(a) {
            return self.nan1(a);
        }
        let x = val(a);
        if x == 0.0 {
            return a;
        }
        if x < 0.0 {
            return self.invalid();
        }
        self.round_f(x.sqrt(), 0.0)
    }
    /// FPMulAdd(addend, op1, op2).
    fn fma(&self, a: u32, b: u32, c: u32) -> u32 {
        let normal = |v: u32| ((v >> 23) & 0xff).wrapping_sub(1) < 254;
        let zero = || if self.rmode() == 2 { SIGN } else { 0 };
        if normal(a) && normal(b) && normal(c) {
            // All normal and not zero: the exact product and TwoSum.
            let (x, p) = (val(a), val(b) * val(c));
            if x + p == 0.0 {
                return zero();
            }
            return self.sum(x, p, true);
        }
        let (na, nb, nc) = (is_nan(a), is_nan(b), is_nan(c));
        let (a, b, c) = (self.fp_in(a), self.fp_in(b), self.fp_in(c));
        let (y, z) = (val(b), val(c));
        let inf_zero = (y == 0.0 && !nc && !z.is_finite()) || (z == 0.0 && !nb && !y.is_finite());
        if na || nb || nc {
            let (sa, sb, sc) = (na && is_snan(a), nb && is_snan(b), nc && is_snan(c));
            if !sa && !sb && !sc && na && inf_zero && !nb && !nc {
                return self.invalid();
            }
            let res = if sa {
                a | 0x40_0000
            } else if sb {
                b | 0x40_0000
            } else if sc {
                c | 0x40_0000
            } else if na {
                a
            } else if nb {
                b
            } else {
                c
            };
            if sa || sb || sc {
                self.flag(IOC);
            }
            if self.fpscr.get() & DN != 0 {
                return DEFAULT_NAN;
            }
            return res;
        }
        let x = val(a);
        if inf_zero {
            return self.invalid();
        }
        let p = y * z; // exact
        let sign_p = ((b ^ c) >> 31) & 1;
        if !x.is_finite() && !p.is_finite() && (x < 0.0) != (sign_p == 1) {
            return self.invalid();
        }
        if !x.is_finite() {
            return a;
        }
        if !p.is_finite() {
            return if sign_p != 0 {
                0xff80_0000
            } else {
                0x7f80_0000
            };
        }
        if x == 0.0 && p == 0.0 {
            let sign_a = (a >> 31) & 1;
            if sign_a == sign_p {
                return if sign_a != 0 { SIGN } else { 0 };
            }
            return zero();
        }
        if x + p == 0.0 {
            return zero();
        }
        self.sum(x, p, false)
    }
    fn fcmp(&self, a: u32, b: u32, e: bool) {
        let nzcv = if is_nan(a) || is_nan(b) {
            if e || is_snan(a) || is_snan(b) {
                self.flag(IOC);
            }
            3
        } else {
            let (x, y) = (val(self.fp_in(a)), val(self.fp_in(b)));
            if x == y {
                6
            } else if x < y {
                8
            } else {
                2
            }
        };
        self.fpscr
            .set((self.fpscr.get() & 0x0fff_ffff) | (nzcv << 28));
    }
    fn round_int(x: f64, mode: u32) -> f64 {
        match mode {
            0 => {
                let f = x.floor();
                let dd = x - f;
                if dd > 0.5 {
                    f + 1.0
                } else if dd < 0.5 || f % 2.0 == 0.0 {
                    f
                } else {
                    f + 1.0
                }
            }
            1 => x.ceil(),
            2 => x.floor(),
            _ => x.trunc(),
        }
    }
    fn f_to_int(&self, a: u32, signed: bool, rz: bool) -> u32 {
        if is_nan(a) {
            self.flag(IOC);
            return 0;
        }
        let x = val(self.fp_in(a));
        let ri = Self::round_int(x, if rz { 3 } else { self.rmode() });
        let (max, min) = if signed {
            (2_147_483_647.0, -2_147_483_648.0)
        } else {
            (4_294_967_295.0, 0.0)
        };
        if ri > max {
            self.flag(IOC);
            return max as i64 as u32;
        }
        if ri < min {
            self.flag(IOC);
            return min as i64 as u32;
        }
        if ri != x {
            self.flag(IXC);
        }
        ri as i64 as u32
    }
    fn int_to_f(&self, v: u32, signed: bool) -> u32 {
        self.round_f(
            if signed {
                f64::from(v as i32)
            } else {
                f64::from(v)
            },
            0.0,
        )
    }
    fn f_to_fixed(&self, a: u32, size: i32, frac: i32, uns: bool) -> u32 {
        if is_nan(a) {
            self.flag(IOC);
            return 0;
        }
        let x = val(self.fp_in(a)) * pow2(frac);
        let ri = x.trunc();
        let (max, min) = if uns {
            (pow2(size) - 1.0, 0.0)
        } else {
            (pow2(size - 1) - 1.0, -pow2(size - 1))
        };
        let res = if ri > max {
            self.flag(IOC);
            max
        } else if ri < min {
            self.flag(IOC);
            min
        } else {
            if ri != x {
                self.flag(IXC);
            }
            ri
        } as i64 as u32;
        if size == 16 {
            return if uns {
                res & 0xffff
            } else {
                (((res << 16) as i32) >> 16) as u32
            };
        }
        res
    }
    fn fixed_to_f(&self, v: u32, size: i32, frac: i32, uns: bool) -> u32 {
        let x = if size == 16 {
            if uns {
                f64::from(v & 0xffff)
            } else {
                f64::from(((v << 16) as i32) >> 16)
            }
        } else if uns {
            f64::from(v)
        } else {
            f64::from(v as i32)
        };
        // Fixed point to floating point always rounds to nearest (FPSCR.RMode is not used).
        let saved = self.fpscr.get();
        self.fpscr.set(saved & !0x00c0_0000);
        let res = self.round_f(x / pow2(frac), 0.0);
        self.fpscr
            .set((self.fpscr.get() & !0x00c0_0000) | (saved & 0x00c0_0000));
        res
    }
    fn f16to32(&self, h: u32) -> u32 {
        let sign = (h & 0x8000) << 16;
        let (e, m) = ((h >> 10) & 31, h & 0x3ff);
        if e == 31 {
            if m == 0 {
                return sign | 0x7f80_0000;
            }
            if m & 0x200 == 0 {
                self.flag(IOC);
            }
            if self.fpscr.get() & DN != 0 {
                return DEFAULT_NAN;
            }
            return sign | 0x7fc0_0000 | (m << 13);
        }
        if e == 0 {
            if m == 0 {
                return sign;
            }
            return sign | ((f64::from(m) * pow2(-24)) as f32).to_bits();
        }
        sign | ((e + 127 - 15) << 23) | (m << 13)
    }
    fn f32to16(&self, b: u32) -> u32 {
        let sign = (b >> 16) & 0x8000;
        if is_nan(b) {
            if is_snan(b) {
                self.flag(IOC);
            }
            if self.fpscr.get() & DN != 0 {
                return 0x7e00;
            }
            return sign | 0x7e00 | ((b >> 13) & 0x1ff);
        }
        let b = self.fp_in(b);
        let (exp, mant) = ((b >> 23) & 0xff, b & 0x7f_ffff);
        if exp == 255 {
            return sign | 0x7c00;
        }
        if exp == 0 && mant == 0 {
            return sign;
        }
        let mode = self.rmode();
        let m = if exp != 0 { mant | 0x80_0000 } else { mant };
        let e = (if exp != 0 { exp } else { 1 }) as i32 - 127 + 15;
        let shift = if e >= 1 { 13 } else { 13 + (1 - e) };
        // The quotient, and whether the remainder is nothing, below, at or above the half.
        let (mut q, rem, half) = if shift >= 32 {
            (0, f64::from(m), f64::INFINITY)
        } else {
            let q = m >> shift;
            (q, f64::from(m - (q << shift)), pow2(shift - 1))
        };
        if rem != 0.0 {
            let up = match mode {
                0 => rem > half || (rem == half && q & 1 == 1),
                1 => sign == 0,
                2 => sign != 0,
                _ => false,
            };
            if up {
                q += 1;
            }
            self.flag(IXC);
        }
        let mut h = if e >= 1 {
            (((e - 1) as u32) << 10) + q
        } else {
            q
        };
        if h >= 0x7c00 {
            self.flag(OFC | IXC);
            h = if mode == 0 || (mode == 1 && sign == 0) || (mode == 2 && sign != 0) {
                0x7c00
            } else {
                0x7bff
            };
        } else if rem != 0.0 && (e < 1 || h < 0x400) {
            self.flag(UFC);
        }
        sign | h
    }
}
