//! RA6E1 GPT (General PWM Timer): `src/emu/ra6e1/gpt.js` before the move. GPT1/2 (32-bit) and GPT4-7 (16-bit) in
//! saw-wave up-count mode, as FSP r_gpt drives them.
//!
//! The counter is kept as a start time and a start count (GTCNT is computed when read). An overflow (cycle end) is
//! scheduled only when something depends on it: the channel's overflow event is taken, a buffer register (GTCCRC →
//! A, GTCCRE → B, GTPBR → GTPR) waits for its transfer, or the timer runs one-shot. GTIOCnA/B drive their pins with
//! the averaged PWM level and its duty / frequency.

use crate::emu::periph::{soc, Model, Regs};
use std::cell::Cell;

const GTWP: u32 = 0x00;
const GTSTR: u32 = 0x04;
const GTSTP: u32 = 0x08;
const GTCLR: u32 = 0x0c;
const GTCR: u32 = 0x2c;
const GTUDDTYC: u32 = 0x30;
const GTIOR: u32 = 0x34;
const GTST: u32 = 0x3c;
const GTBER: u32 = 0x40;
const GTCNT: u32 = 0x48;
const GTCCR: u32 = 0x4c;
const GTPR: u32 = 0x64;
const GTPBR: u32 = 0x68;
const CCRA: u32 = 0;
const CCRB: u32 = 1;
const CCRC: u32 = 2;
const CCRE: u32 = 3;

/// What the JavaScript class does for the model (`_face`).
const FACE_PCLKD: u32 = 0;
/// Whether something takes the event `a` (`soc.listens`).
const FACE_LISTENS: u32 = 1;
/// The event `a` is raised (`soc.raiseEvent`).
const FACE_RAISE: u32 = 2;
/// The outputs may have changed (`soc.peripheralChanged`).
const FACE_CHANGED: u32 = 3;
/// The channels that run, one bit each (`soc.gptRunning`).
const FACE_RUNNING: u32 = 4;
/// GTSTR / GTSTP / GTCLR of the channels of the mask `a` (`soc.gptControl`; `b`: 0 start, 1 stop, 2 clear).
const FACE_CONTROL: u32 = 5;

/// What a pin carries: nothing, a level, or a PWM (its duty and frequency; `half` is the toggling output, half the
/// frequency at 50 %).
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Output {
    None,
    Level(u32),
    Pwm {
        duty: f64,
        frequency: f64,
        half: bool,
    },
}
impl Output {
    /// The same when the objects the JavaScript class makes of them are the same text (a number that is not finite
    /// is `null` there).
    fn same(self, other: Output) -> bool {
        let key = |v: f64| if v.is_finite() { v.to_bits() } else { 0 };
        match (self, other) {
            (
                Output::Pwm {
                    duty: d1,
                    frequency: f1,
                    half: h1,
                },
                Output::Pwm {
                    duty: d2,
                    frequency: f2,
                    half: h2,
                },
            ) => h1 == h2 && key(f1) == key(f2) && (h1 || key(d1) == key(d2)),
            (a, b) => a == b,
        }
    }
}

pub struct Gpt {
    regs: Regs,
    channel: Cell<u32>,
    max: Cell<u32>,
    running: Cell<bool>,
    t0: Cell<f64>,
    c0: Cell<f64>,
    overflows: Cell<f64>,
    /// The cycle end that is planned: its handle (0: none) and its time.
    ev: Cell<f64>,
    at: Cell<f64>,
}
impl Default for Gpt {
    fn default() -> Self {
        Self::new()
    }
}
impl Gpt {
    pub fn new() -> Gpt {
        Gpt {
            regs: Regs::new(0x100),
            channel: Cell::new(0),
            max: Cell::new(0xffff),
            running: Cell::new(false),
            t0: Cell::new(0.0),
            c0: Cell::new(0.0),
            overflows: Cell::new(0.0),
            ev: Cell::new(0.0),
            at: Cell::new(0.0),
        }
    }
    fn reg(&self, off: u32) -> u32 {
        self.regs.get(off)
    }
    fn ccr(&self, i: u32) -> u32 {
        self.regs.get(GTCCR + i * 4)
    }
    /// The channel's overflow event: capture/compare A of the channel (bsp_elc.h) + 6.
    fn overflow_event(&self) -> f64 {
        let base = match self.channel.get() {
            1 => 0xc9,
            2 => 0xd2,
            4 => 0xe4,
            5 => 0xed,
            6 => 0xf6,
            7 => 0xff,
            // A channel the chip does not have: no event (the JavaScript model added 6 to nothing).
            _ => return f64::NAN,
        };
        f64::from(base + 6)
    }
    fn hz(&self) -> f64 {
        soc::face(FACE_PCLKD, 0.0, 0.0) / f64::from(1u32 << ((self.reg(GTCR) >> 23) & 0xf))
    }
    fn period(&self) -> f64 {
        f64::from(self.reg(GTPR)) + 1.0
    }
    fn one_shot(&self) -> bool {
        (self.reg(GTCR) >> 16) & 7 == 1
    }
    fn count(&self) -> f64 {
        if !self.running.get() {
            return f64::from(self.reg(GTCNT));
        }
        let n = ((soc::now_us() - self.t0.get()) * self.hz() / 1e6 + 1e-6).floor();
        (self.c0.get() + n) % self.period()
    }
    /// A count as the 32 bits a register keeps of it.
    fn bits(v: f64) -> u32 {
        if v.is_finite() {
            v.rem_euclid(4_294_967_296.0) as u32
        } else {
            0
        }
    }
    fn set_count(&self, v: u32) {
        let running = self.running.get();
        if running {
            self.halt();
        }
        self.regs.set(GTCNT, v & self.max.get());
        if running {
            self.start();
        }
    }
    fn changed(&self) {
        soc::face(FACE_CHANGED, 0.0, 0.0);
    }
    fn start(&self) {
        if self.running.get() {
            return;
        }
        self.running.set(true);
        self.regs.set_bits(GTCR, 1);
        self.t0.set(soc::now_us());
        self.c0.set(f64::from(self.reg(GTCNT)) % self.period());
        self.plan();
        self.changed();
    }
    fn stop(&self) {
        if !self.running.get() {
            return;
        }
        self.halt();
        self.changed();
    }
    fn halt(&self) {
        self.regs.set(GTCNT, Self::bits(self.count()));
        self.running.set(false);
        self.regs.clear_bits(GTCR, 1);
        soc::cancel(self.ev.take());
    }
    fn buffered(&self) -> bool {
        let ber = self.reg(GTBER);
        ((ber >> 16) & 3 != 0 && self.ccr(CCRC) != self.ccr(CCRA))
            || ((ber >> 18) & 3 != 0 && self.ccr(CCRE) != self.ccr(CCRB))
            || ((ber >> 20) & 3 != 0 && self.reg(GTPBR) != self.reg(GTPR))
    }
    fn needs_cycle(&self) -> bool {
        self.one_shot()
            || self.buffered()
            || soc::face(FACE_LISTENS, self.overflow_event(), 0.0) != 0.0
    }
    /// Schedule the next cycle end while the timer runs and something waits for it.
    fn plan(&self) {
        if !self.running.get() || self.ev.get() != 0.0 || !self.needs_cycle() {
            return;
        }
        let (c, now) = (self.count(), soc::now_us());
        self.t0.set(now - c * 1e6 / self.hz() + 1e-9);
        self.c0.set(0.0);
        let at = self.t0.get() + self.period() * 1e6 / self.hz();
        self.at.set(at);
        self.ev.set(soc::at_us(at, 0));
    }
    /// Buffer operation (GTBER CCRA/CCRB/PR single buffer): at the cycle end, or at once for CCRSWT (compare
    /// registers only).
    fn transfer(&self, force: bool) {
        let ber = self.reg(GTBER);
        if (ber >> 16) & 3 != 0 {
            self.regs.set(GTCCR + CCRA * 4, self.ccr(CCRC));
        }
        if (ber >> 18) & 3 != 0 {
            self.regs.set(GTCCR + CCRB * 4, self.ccr(CCRE));
        }
        if !force && (ber >> 20) & 3 != 0 {
            self.regs.set(GTPR, self.reg(GTPBR));
        }
    }
    /// Level of GTIOCnA/B: the cycle-end and compare-match settings of GTIOA/GTIOB (01 low, 10 high, 11 toggle),
    /// the 0 % / 100 % duty modes of GTUDDTYC, and the stop level (xDFLT) while the count is stopped.
    fn output(&self, b: bool) -> Output {
        let (gtior, sh) = (self.reg(GTIOR), if b { 16 } else { 0 });
        if (gtior >> (sh + 8)) & 1 == 0 {
            return Output::None; // OAE / OBE
        }
        if !self.running.get() {
            return Output::Level((gtior >> (sh + 6)) & 1);
        }
        let gtio = (gtior >> sh) & 0x1f;
        let (end, matched) = ((gtio >> 2) & 3, gtio & 3);
        let frequency = self.hz() / self.period();
        let lv = |s: u32| u32::from(s == 2);
        let forced = (self.reg(GTUDDTYC) >> if b { 24 } else { 16 }) & 3;
        if forced == 2 {
            return Output::Level(lv(matched));
        }
        if forced == 3 {
            return Output::Level(lv(end));
        }
        if matched == 3 && (end == 0 || end == 3) {
            return Output::Pwm {
                duty: 0.5,
                frequency: frequency / 2.0,
                half: true,
            };
        }
        if end == matched || end == 0 || matched == 0 {
            let s = if end != 0 {
                end
            } else if matched != 0 {
                matched
            } else if (gtio >> 4) & 1 != 0 {
                2
            } else {
                1
            };
            return Output::Level(lv(s));
        }
        let first =
            ((f64::from(self.ccr(if b { CCRB } else { CCRA })) + 1.0) / self.period()).min(1.0);
        let duty = if lv(end) != 0 { first } else { 1.0 - first };
        if duty <= 0.0 || duty >= 1.0 {
            return Output::Level(u32::from(duty >= 1.0));
        }
        Output::Pwm {
            duty,
            frequency,
            half: false,
        }
    }
    fn read(&self, off: u32, size: u32) -> u32 {
        let word = off & !3;
        let v = match word {
            GTCNT => Self::bits(self.count()),
            GTSTR | GTSTP => soc::face(FACE_RUNNING, 0.0, 0.0) as u32,
            GTST => self.reg(GTST) | (1 << 15), // TUCF: up-counting
            GTCR => (self.reg(GTCR) & !1) | u32::from(self.running.get()),
            _ => self.reg(word),
        };
        let sh = (off & 3) * 8;
        match size {
            4 => v,
            2 => (v >> sh) & 0xffff,
            _ => (v >> sh) & 0xff,
        }
    }
    fn write(&self, off: u32, value: u32, size: u32) {
        let (word, sh) = (off & !3, (off & 3) * 8);
        let mask = match size {
            4 => 0xffff_ffff,
            2 => 0xffff << sh,
            _ => 0xff << sh,
        };
        let old = if word == GTCNT {
            Self::bits(self.count())
        } else {
            self.reg(word)
        };
        let v = if size == 4 {
            value
        } else {
            (old & !mask) | ((value << sh) & mask)
        };
        let r = &self.regs;
        match word {
            GTSTR => {
                soc::face(FACE_CONTROL, f64::from(v), 0.0);
                return;
            }
            GTSTP => {
                soc::face(FACE_CONTROL, f64::from(v), 1.0);
                return;
            }
            GTCLR => {
                soc::face(FACE_CONTROL, f64::from(v), 2.0);
                return;
            }
            GTCNT => {
                self.set_count(v);
                return;
            }
            GTST => {
                r.set(GTST, old & v); // flags clear by writing 0
                return;
            }
            GTCR => {
                let (was, tpcs) = (self.running.get(), (old >> 23) & 0xf);
                if was && (v >> 23) & 0xf != tpcs {
                    self.halt();
                }
                r.set(GTCR, v & !1);
                if v & 1 != 0 {
                    if !self.running.get() {
                        self.start();
                    } else {
                        r.set_bits(GTCR, 1);
                    }
                } else if self.running.get() || was {
                    self.stop();
                }
                return;
            }
            GTBER => {
                r.set(GTBER, v & !(1 << 22));
                if v & (1 << 22) != 0 {
                    self.transfer(true);
                }
            }
            GTWP => {
                r.set(GTWP, v & 0xffff);
                return;
            }
            _ => {
                if (GTCCR..GTCCR + 24).contains(&word) || word == GTPR || word == GTPBR {
                    if word == GTPR && self.running.get() {
                        let c = self.count();
                        r.set(GTPR, v & self.max.get());
                        soc::cancel(self.ev.take());
                        self.t0.set(soc::now_us());
                        self.c0.set(c % self.period());
                        self.plan();
                        self.changed();
                        return;
                    }
                    r.set(word, v & self.max.get());
                } else {
                    r.set(word, v);
                }
            }
        }
        if self.running.get() {
            self.plan();
        }
        self.changed();
    }
}
impl Model for Gpt {
    fn regs(&self) -> &Regs {
        &self.regs
    }
    fn reset(&self) {
        soc::cancel(self.ev.take());
        let r = &self.regs;
        r.clear();
        r.set(GTUDDTYC, 1);
        r.set(GTPR, self.max.get());
        r.set(GTPBR, self.max.get());
        for i in 0..6 {
            r.set(GTCCR + i * 4, self.max.get());
        }
        self.running.set(false);
        self.t0.set(0.0);
        self.c0.set(0.0);
        self.overflows.set(0.0);
    }
    /// The offset and size are those of the access.
    fn read_reg(&self, off: u32, size: u32, _shift: u32) -> u32 {
        self.read(off, size)
    }
    fn write_reg(&self, off: u32, value: u32, _mask: u32, size: u32) {
        self.write(off, value, size);
    }
    /// The planned cycle end.
    fn event(&self, _n: u32) {
        self.ev.set(0.0);
        self.overflows.set(self.overflows.get() + 1.0);
        self.t0.set(self.at.get());
        self.c0.set(0.0);
        self.regs.set_bits(GTST, 1 << 6); // TCFPO
        let before = (self.output(false), self.output(true));
        self.transfer(false);
        soc::face(FACE_RAISE, self.overflow_event(), 0.0);
        if self.one_shot() {
            self.regs.set(GTCNT, 0);
            self.running.set(false);
            self.regs.clear_bits(GTCR, 1);
            self.changed();
            return;
        }
        if !self.output(false).same(before.0) || !self.output(true).same(before.1) {
            self.changed();
        }
        self.plan();
    }
    /// 0 the channel is `a` and its counter has 32 bits when `b` is not 0; 1 `hz()`; 2 `period()`; 3 `count()`;
    /// 4 `plan()`; 5 `start()`; 6 `stop()`; 7 `halt()`; 8 `setCount(a)`; 9 `transfer(a)`; 10 the kind of output of
    /// GTIOCA (`a` 0) or GTIOCB (-1 none, 0 / 1 a level, 2 the toggling PWM, 3 a PWM), 11 its duty, 12 its
    /// frequency; 13 whether it runs; 14 the overflows; 15 16 the start time and count; 17 whether a cycle end is
    /// planned; 18 `oneShot()`; 19 `buffered()`; 20 `needsCycle()`; 21 the greatest count.
    fn call(&self, method: u32, a: f64, b: f64, _c: f64) -> f64 {
        let flag = |v: bool| f64::from(u8::from(v));
        match method {
            0 => {
                self.channel.set(a as u32);
                self.max.set(if b != 0.0 { 0xffff_ffff } else { 0xffff });
            }
            1 => return self.hz(),
            2 => return self.period(),
            3 => return self.count(),
            4 => self.plan(),
            5 => self.start(),
            6 => self.stop(),
            7 => self.halt(),
            8 => self.set_count(Self::bits(a)),
            9 => self.transfer(a != 0.0),
            10..=12 => {
                return match (self.output(a != 0.0), method) {
                    (Output::None, 10) => -1.0,
                    (Output::Level(l), 10) => f64::from(l),
                    (Output::Pwm { half, .. }, 10) => {
                        if half {
                            2.0
                        } else {
                            3.0
                        }
                    }
                    (Output::Pwm { duty, .. }, 11) => duty,
                    (Output::Pwm { frequency, .. }, 12) => frequency,
                    _ => 0.0,
                }
            }
            13 => return flag(self.running.get()),
            14 => return self.overflows.get(),
            15 => return self.t0.get(),
            16 => return self.c0.get(),
            17 => return flag(self.ev.get() != 0.0),
            18 => return flag(self.one_shot()),
            19 => return flag(self.buffered()),
            20 => return flag(self.needs_cycle()),
            _ => return f64::from(self.max.get()),
        }
        0.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn timer() -> Gpt {
        let t = Gpt::new();
        t.call(0, 6.0, 0.0, 0.0);
        t.reset();
        t
    }

    #[test]
    fn the_reset_values_are_those_of_a_16_bit_channel() {
        let t = timer();
        assert_eq!(
            (t.reg(GTPR), t.reg(GTPBR), t.ccr(5), t.reg(GTUDDTYC)),
            (0xffff, 0xffff, 0xffff, 1)
        );
        assert_eq!(t.read(GTST, 4), 1 << 15, "up-counting");
        assert_eq!(t.read(GTPR + 1, 1), 0xff);
    }

    #[test]
    fn a_stopped_output_shows_its_stop_level_and_an_off_one_nothing() {
        let t = timer();
        assert_eq!(t.output(false), Output::None);
        t.write(GTIOR, (1 << 8) | (1 << 6), 4); // OAE, OADFLT high
        assert_eq!(t.output(false), Output::Level(1));
        assert_eq!(t.output(true), Output::None);
    }

    #[test]
    fn a_forced_transfer_copies_the_compare_buffers_only() {
        let t = timer();
        t.write(GTCCR + CCRC * 4, 100, 4);
        t.write(GTPBR, 999, 4);
        t.write(GTBER, 0x15_0000 | (1 << 22), 4);
        assert_eq!((t.ccr(CCRA), t.reg(GTPR)), (100, 0xffff));
        assert_eq!(t.reg(GTBER), 0x15_0000, "CCRSWT reads back 0");
        assert!(t.buffered(), "the period buffer still waits");
    }
}
