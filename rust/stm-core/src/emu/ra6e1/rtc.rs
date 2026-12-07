//! RA6E1 RTC in calendar count mode: `src/emu/ra6e1/rtc.js` before the move, as FSP r_rtc and the BSP drive it:
//!   0x00 R64CNT, 0x02 RSECCNT, 0x04 RMINCNT, 0x06 RHRCNT, 0x08 RWKCNT, 0x0A RDAYCNT, 0x0C RMONCNT (BCD), 0x0E RYRCNT
//!   0x10-0x1E the alarm registers (ENB b7), 0x22 RCR1 (AIE b0, CIE b1, PIE b2, PES b7:4),
//!   0x24 RCR2 (START b0, RESET b1, ADJ30 b2, HR24 b6, CNTMD b7); the others are kept as written.
//! The calendar is a count of seconds since START was last set (the 1 Hz prescaler starts again there), so the
//! seconds carry, the periodic interrupt (PES 6 = 1/256 s … 15 = 2 s) and the alarm come at the same instants as on
//! the chip. The events: RTC_ALARM 0x54, RTC_PERIOD 0x55, RTC_CARRY 0x56, raised only while something takes them.
//! The RTC is in its own power domain: an MCU reset keeps the calendar and the registers.

use crate::emu::periph::{soc, Model, Regs};
use std::cell::Cell;

const RCR1: u32 = 0x22;
const RCR2: u32 = 0x24;
const ALARM: f64 = 84.0; // 0x54
const PERIOD: f64 = 85.0;
const CARRY: f64 = 86.0;
/// 2000-01-01 in seconds since 1970, and the seconds of the hundred years the two-digit year counts through.
const CENTURY_0: i64 = 946_684_800;
const CENTURY_S: i64 = 36525 * 86400;

/// What the JavaScript class does for the model (`_face`).
/// Whether something takes the event `a` (`soc.listens`).
const FACE_LISTENS: u32 = 0;
/// The event `a` is raised (`soc.raiseEvent`).
const FACE_RAISE: u32 = 1;

const EV_TICK: u32 = 0;
const EV_PERIODIC: u32 = 1;

/// The counters as written, valid at the anchor; while counting the calendar runs on from them. Kept as fields, not
/// seconds: FSP writes them one by one, and a day of 31 set before the month must stay.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Fields {
    y: i64,
    mon: i64,
    day: i64,
    h: i64,
    m: i64,
    s: i64,
    wd: i64,
}

/// Days since 1970-01-01 of a date of the proleptic Gregorian calendar.
fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}
/// The date of a count of days since 1970-01-01.
fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + i64::from(m <= 2), m, d)
}
/// Calendar seconds of a date and time, as `Date.UTC` counts them: a field past its range carries into the next.
fn seconds_of(f: &Fields) -> i64 {
    let month0 = f.mon - 1;
    let (y, m) = (f.y + month0.div_euclid(12), month0.rem_euclid(12) + 1);
    (days_from_civil(y, m, 1) + f.day - 1) * 86400 + f.h * 3600 + f.m * 60 + f.s
}
/// The date and time of calendar seconds (the day of the week is not set).
fn fields_of(seconds: i64) -> Fields {
    let (days, rest) = (seconds.div_euclid(86400), seconds.rem_euclid(86400));
    let (y, mon, day) = civil_from_days(days);
    Fields {
        y,
        mon,
        day,
        h: rest / 3600,
        m: rest / 60 % 60,
        s: rest % 60,
        wd: 0,
    }
}
fn bcd(n: i64) -> u32 {
    ((n.div_euclid(10) << 4) | n.rem_euclid(10)) as u32
}
fn unbcd(n: u32) -> i64 {
    i64::from(((n >> 4) & 15) * 10 + (n & 15))
}

pub struct Rtc {
    /// The bytes of the block as they were written (the JavaScript class shows them as `b`).
    regs: Regs,
    f: Cell<Fields>,
    anchor: Cell<f64>,
    running: Cell<bool>,
    matched: Cell<bool>,
    tick: Cell<f64>,
    periodic: Cell<f64>,
}
impl Default for Rtc {
    fn default() -> Self {
        Self::new()
    }
}
impl Rtc {
    pub fn new() -> Rtc {
        let rtc = Rtc {
            regs: Regs::new(0x100),
            f: Cell::new(Fields::default()),
            anchor: Cell::new(0.0),
            running: Cell::new(true),
            matched: Cell::new(false),
            tick: Cell::new(0.0),
            periodic: Cell::new(0.0),
        };
        rtc.set_b(RCR2, 0x41);
        rtc
    }
    fn b(&self, off: u32) -> u32 {
        if off >= 0x100 {
            return 0;
        }
        (self.regs.get(off & !3) >> ((off & 3) * 8)) & 0xff
    }
    fn set_b(&self, off: u32, v: u32) {
        if off >= 0x100 {
            return;
        }
        let (word, sh) = (off & !3, (off & 3) * 8);
        self.regs.set(
            word,
            (self.regs.get(word) & !(0xff << sh)) | ((v & 0xff) << sh),
        );
    }
    /// The whole seconds counted since the anchor.
    fn counted(&self) -> f64 {
        ((soc::now_us() - self.anchor.get()) / 1e6 + 1e-9).floor()
    }
    /// The calendar now: the written fields, plus the whole seconds counted since START (the day of week counts
    /// with the days).
    fn fields(&self) -> Fields {
        let f = self.f.get();
        if !self.running.get() {
            return f;
        }
        let n = self.counted();
        if n == 0.0 || n.is_nan() {
            return f;
        }
        // The year counter is two BCD digits and every fourth year is a leap year: after 99 comes 00, a leap year
        // again, so the calendar is the one of 2000-2099 repeated (36525 days), not the Gregorian 2100.
        let (base, n) = (seconds_of(&f), n as i64);
        let days = (base + n).div_euclid(86400) - base.div_euclid(86400);
        let mut now = fields_of(CENTURY_0 + (base + n - CENTURY_0).rem_euclid(CENTURY_S));
        now.wd = (f.wd + days) % 7;
        now
    }
    fn start(&self) {
        if self.running.get() {
            return;
        }
        self.running.set(true);
        self.anchor.set(soc::now_us());
        self.matched.set(self.alarm_match());
        self.plan();
    }
    fn stop(&self) {
        if !self.running.get() {
            return;
        }
        self.f.set(self.fields());
        self.running.set(false);
        self.plan();
    }
    /// A counter written: the field takes the value (while counting, the prescaler starts the second again).
    fn set_field(&self, off: u32, v: u32) {
        if self.running.get() {
            self.f.set(self.fields());
            self.anchor.set(soc::now_us());
        }
        let mut f = self.f.get();
        match off {
            0x02 => f.s = unbcd(v & 0x7f),
            0x04 => f.m = unbcd(v & 0x7f),
            0x06 => f.h = unbcd(v & 0x3f),
            0x08 => f.wd = i64::from(v & 7),
            0x0a => f.day = unbcd(v & 0x3f),
            0x0c => f.mon = unbcd(v & 0x1f),
            0x0e => f.y = 2000 + unbcd(v & 0xff),
            _ => {}
        }
        self.f.set(f);
    }
    fn counter(&self, off: u32) -> u32 {
        let f = self.fields();
        match off {
            0x00 => {
                if self.running.get() {
                    let part = (soc::now_us() - self.anchor.get()) % 1e6 / 1e6 * 128.0;
                    // `Math.floor(x) & 0x7f`.
                    (part.floor() as i64 & 0x7f) as u32
                } else {
                    0
                }
            }
            0x02 => bcd(f.s),
            0x04 => bcd(f.m),
            0x06 => bcd(f.h),
            0x08 => f.wd as u32,
            0x0a => bcd(f.day),
            0x0c => bcd(f.mon),
            0x0e => bcd(f.y.rem_euclid(100)),
            _ => 0,
        }
    }
    /// Alarm: every field with ENB set must match (24-hour mode, as FSP sets HR24).
    fn alarm_match(&self) -> bool {
        let f = self.fields();
        let on = |off: u32| self.b(off) & 0x80 != 0;
        if ![0x10, 0x12, 0x14, 0x16, 0x18, 0x1a, 0x1e]
            .into_iter()
            .any(on)
        {
            return false;
        }
        !((on(0x10) && unbcd(self.b(0x10) & 0x7f) != f.s)
            || (on(0x12) && unbcd(self.b(0x12) & 0x7f) != f.m)
            || (on(0x14) && unbcd(self.b(0x14) & 0x3f) != f.h)
            || (on(0x16) && i64::from(self.b(0x16) & 7) != f.wd)
            || (on(0x18) && unbcd(self.b(0x18) & 0x3f) != f.day)
            || (on(0x1a) && unbcd(self.b(0x1a) & 0x1f) != f.mon)
            || (on(0x1e) && unbcd(self.b(0x1c)) != f.y.rem_euclid(100)))
    }
    fn listens(event: f64) -> bool {
        soc::face(FACE_LISTENS, event, 0.0) != 0.0
    }
    /// The 1 Hz work (carry, alarm) and the periodic interrupt, scheduled only while someone listens. Each chain
    /// plans only itself, so one firing does not drop the other's event due at the same instant.
    fn plan(&self) {
        self.plan_tick();
        self.plan_periodic();
    }
    fn plan_tick(&self) {
        soc::cancel(self.tick.take());
        let rcr1 = self.b(RCR1);
        if !self.running.get()
            || !((rcr1 & 1 != 0 && Self::listens(ALARM)) || (rcr1 & 2 != 0 && Self::listens(CARRY)))
        {
            return;
        }
        let k = self.counted() + 1.0;
        self.tick
            .set(soc::at_us(self.anchor.get() + k * 1e6, EV_TICK));
    }
    fn plan_periodic(&self) {
        soc::cancel(self.periodic.take());
        let rcr1 = self.b(RCR1);
        // PES 6 = 1/256 s … 15 = 2 s; below 6 there is no period.
        let pes = rcr1 >> 4;
        if !self.running.get() || rcr1 & 4 == 0 || pes < 6 || !Self::listens(PERIOD) {
            return;
        }
        let us = 2f64.powi(pes as i32 - 14) * 1e6;
        let k = ((soc::now_us() - self.anchor.get()) / us + 1e-9).floor() + 1.0;
        self.periodic
            .set(soc::at_us(self.anchor.get() + k * us, EV_PERIODIC));
    }
    fn second(&self) {
        let rcr1 = self.b(RCR1);
        if rcr1 & 2 != 0 {
            soc::face(FACE_RAISE, CARRY, 0.0);
        }
        let matched = self.alarm_match();
        if rcr1 & 1 != 0 && matched && !self.matched.get() {
            soc::face(FACE_RAISE, ALARM, 0.0);
        }
        self.matched.set(matched);
    }
    fn read_byte(&self, off: u32) -> u32 {
        if off <= 0x0f {
            // the counters are bytes (RYRCNT's high byte reads 0)
            return if off & 1 != 0 {
                0
            } else {
                self.counter(off) & 0xff
            };
        }
        if off == RCR2 {
            return (self.b(RCR2) & !0x07) | u32::from(self.running.get());
        }
        self.b(off)
    }
    fn write(&self, off: u32, value: u32, size: u32) {
        if off == 0x0e && size >= 2 {
            self.set_field(0x0e, value & 0xff);
            return;
        }
        if size != 1 {
            for i in 0..size {
                self.write(off + i, (value >> (8 * i)) & 0xff, 1);
            }
            return;
        }
        let v = value & 0xff;
        if (0x02..=0x0e).contains(&off) && off & 1 == 0 {
            self.set_field(off, v);
            self.matched.set(self.alarm_match());
            self.plan();
            return;
        }
        if off == RCR2 {
            // RESET: the prescaler and the alarm registers. The calendar keeps what it has counted (the second
            // starts again).
            if v & 2 != 0 {
                if self.running.get() {
                    self.f.set(self.fields());
                }
                for at in 0x10..0x20 {
                    self.set_b(at, 0);
                }
                self.anchor.set(soc::now_us());
                self.matched.set(false);
            }
            self.set_b(RCR2, v & !0x07);
            if v & 1 != 0 {
                self.start();
            } else {
                self.stop();
            }
            self.plan();
            return;
        }
        self.set_b(off, v);
        if off == RCR1 || (0x10..0x20).contains(&off) {
            if off != RCR1 {
                self.matched.set(self.alarm_match());
            }
            self.plan();
        }
    }
}
impl Model for Rtc {
    fn regs(&self) -> &Regs {
        &self.regs
    }
    /// An MCU reset: the RTC keeps its time and settings; only the scheduled events (cleared with the scheduler)
    /// start again.
    fn reset(&self) {
        self.tick.set(0.0);
        self.periodic.set(0.0);
        self.plan();
    }
    /// The offset and size are those of the access.
    fn read_reg(&self, off: u32, size: u32, _shift: u32) -> u32 {
        (0..size).fold(0, |v, i| v | self.read_byte(off + i) << (8 * i))
    }
    fn write_reg(&self, off: u32, value: u32, _mask: u32, size: u32) {
        self.write(off, value, size);
    }
    fn event(&self, n: u32) {
        if n == EV_TICK {
            self.tick.set(0.0);
            self.second();
            self.plan_tick();
        } else {
            self.periodic.set(0.0);
            soc::face(FACE_RAISE, PERIOD, 0.0);
            self.plan_periodic();
        }
    }
    /// 0 the calendar at power-on is `a` (calendar seconds); 1 a field of the calendar now (`a`: 0 year, 1 month,
    /// 2 day, 3 hour, 4 minute, 5 second, 6 day of the week), 2 the same of the fields as written; 3 `counter(a)`;
    /// 4 `alarmMatch()`; 5 `plan()`; 6 `start()`; 7 `stop()`; 8 whether it counts; 9 the anchor; 10 whether the
    /// alarm matched; 11 12 whether the 1 Hz work / the periodic interrupt is planned; 13 `setField(a, b)`; 14 the alarm
    /// matched (or not) when it was last looked at: `a`.
    fn call(&self, method: u32, a: f64, b: f64, _c: f64) -> f64 {
        let flag = |v: bool| f64::from(u8::from(v));
        let field =
            |f: Fields| [f.y, f.mon, f.day, f.h, f.m, f.s, f.wd][(a as usize).min(6)] as f64;
        match method {
            0 => {
                let seconds = a as i64;
                let mut f = fields_of(seconds);
                // `getUTCDay`: 1970-01-01 was a Thursday.
                f.wd = (seconds.div_euclid(86400) + 4).rem_euclid(7);
                self.f.set(f);
                0.0
            }
            1 => field(self.fields()),
            2 => field(self.f.get()),
            3 => f64::from(self.counter(a as u32)),
            4 => flag(self.alarm_match()),
            5 => {
                self.plan();
                0.0
            }
            6 => {
                self.start();
                0.0
            }
            7 => {
                self.stop();
                0.0
            }
            8 => flag(self.running.get()),
            9 => self.anchor.get(),
            10 => flag(self.matched.get()),
            11 => flag(self.tick.get() != 0.0),
            12 => flag(self.periodic.get() != 0.0),
            13 => {
                self.set_field(a as u32, b as u32);
                0.0
            }
            _ => {
                self.matched.set(a != 0.0);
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
    fn dates_and_seconds_turn_into_each_other() {
        assert_eq!(days_from_civil(1970, 1, 1), 0);
        assert_eq!(days_from_civil(2000, 1, 1) * 86400, CENTURY_0);
        assert_eq!(civil_from_days(days_from_civil(2024, 2, 29)), (2024, 2, 29));
        let f = Fields {
            y: 2026,
            mon: 12,
            day: 7,
            h: 23,
            m: 59,
            s: 58,
            wd: 1,
        };
        let back = fields_of(seconds_of(&f));
        assert_eq!(
            (back.y, back.mon, back.day, back.h, back.m, back.s),
            (2026, 12, 7, 23, 59, 58)
        );
        // A field past its range carries, as `Date.UTC` does: the 31st of February is the 3rd of March.
        let odd = Fields {
            y: 2025,
            mon: 2,
            day: 31,
            ..Fields::default()
        };
        assert_eq!(civil_from_days(seconds_of(&odd) / 86400), (2025, 3, 3));
        let late = Fields {
            y: 2025,
            mon: 14,
            day: 1,
            ..Fields::default()
        };
        assert_eq!(civil_from_days(seconds_of(&late) / 86400), (2026, 2, 1));
    }

    #[test]
    fn the_calendar_counts_seconds_and_wraps_after_the_year_99() {
        let r = Rtc::new();
        r.call(0, (CENTURY_0 + CENTURY_S - 2) as f64, 0.0, 0.0); // 2099-12-31 23:59:58, a Thursday
        assert_eq!(r.f.get().wd, 4);
        assert_eq!(
            (r.counter(0x0e), r.counter(0x0c), r.counter(0x02)),
            (0x99, 0x12, 0x58)
        );
        NOW_US.with(|n| n.set(3e6));
        let f = r.fields();
        assert_eq!(
            (f.y, f.mon, f.day, f.h, f.m, f.s, f.wd),
            (2000, 1, 1, 0, 0, 1, 5)
        );
        assert_eq!(r.read_reg(0x02, 2, 0), 0x01, "the odd byte reads 0");
        NOW_US.with(|n| n.set(0.0));
    }

    #[test]
    fn the_alarm_matches_the_enabled_fields_only() {
        let r = Rtc::new();
        r.call(0, CENTURY_0 as f64, 0.0, 0.0);
        assert!(!r.alarm_match(), "no field is enabled");
        r.write(0x10, 0x80, 1);
        assert!(r.alarm_match(), "second 00");
        r.write(0x12, 0x80 | 0x05, 1);
        assert!(!r.alarm_match(), "minute 05 is not now");
        r.write(RCR2, 0x43, 1);
        assert_eq!(r.b(0x12), 0, "RESET clears the alarm registers");
        assert_eq!(r.read_byte(RCR2), 0x41);
    }
}
