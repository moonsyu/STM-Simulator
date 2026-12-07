//! The real-time clocks (`Rtc` of `src/emu/stm32f446/system.js` and `src/emu/stm32f103/rtc.js` before the move).
//!
//! F446, RTC calendar (RM0390 22): time/date counters with init mode, shadow registers, wakeup timer and alarms A/B.
//! F103, RTC (RM0008 18): a 32-bit seconds counter clocked by RTCCLK / (PRL + 1), with an alarm compare and the
//! second / overflow / alarm flags, and the backup registers (RM0008 5).

use crate::emu::periph::{bit, soc, Model, Regs};
use std::cell::{Cell, RefCell};

/// JavaScript's ToUint32.
fn to_uint32(v: f64) -> u32 {
    if !v.is_finite() {
        return 0;
    }
    v.trunc().rem_euclid(4_294_967_296.0) as u32
}
/// The days from 1970-01-01 to a civil date (month 1..12).
fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let y = if month <= 2 { year - 1 } else { year };
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let doy = (153 * (month + if month > 2 { -3 } else { 9 }) + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}
/// The civil date of a day count: (year, month 1..12, day).
fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + i64::from(month <= 2), month, day)
}
/// `Date.UTC(year, month, day, hours, minutes, seconds) / 1000`: the fields may be out of their ranges, as there.
fn date_utc(year: i64, month: i64, day: i64, hours: i64, minutes: i64, seconds: i64) -> f64 {
    let (y, m) = (year + month.div_euclid(12), month.rem_euclid(12));
    let days = days_from_civil(y, m + 1, 1) + day - 1;
    (days * 86_400 + hours * 3600 + minutes * 60 + seconds) as f64
}
fn bcd(n: i64) -> u32 {
    (((n / 10) << 4) | (n % 10)) as u32
}
fn unbcd(n: u32) -> i64 {
    i64::from((n >> 4) * 10 + (n & 15))
}

/// The sources the EXTI log names (`soc::exti_input`).
const SRC_NONE: u32 = 0;
const SRC_ALARM_A: u32 = 1;
const SRC_ALARM_B: u32 = 2;
const SRC_ALARM: u32 = 3;

// ---------------------------------------------------------------------------------------------------- STM32F446

const EV_RSF: u32 = 1;
const EV_ALARMS: u32 = 2;
const EV_WAKEUP: u32 = 3;

pub struct Rtc {
    regs: Regs,
    /// The calendar at a time: seconds since 1970 at `epoch_us` of the chip's time.
    epoch_seconds: Cell<f64>,
    epoch_us: Cell<f64>,
    /// The calendar written in init mode, taken when it is left.
    pending: Cell<Option<f64>>,
    unlock: Cell<u32>,
    wakeup: Cell<f64>,
    alarm_timer: Cell<f64>,
}
impl Default for Rtc {
    fn default() -> Self {
        Self::new()
    }
}
impl Rtc {
    pub fn new() -> Rtc {
        Rtc {
            regs: Regs::new(0x400),
            epoch_seconds: Cell::new(946_684_800.0),
            epoch_us: Cell::new(0.0),
            pending: Cell::new(None),
            unlock: Cell::new(0),
            wakeup: Cell::new(0.0),
            alarm_timer: Cell::new(0.0),
        }
    }
    fn get(&self, off: u32) -> u32 {
        self.regs.get(off)
    }
    fn running(&self) -> bool {
        bit(soc::rcc_get(0x70), 15) != 0 && bit(self.get(0x0c), 7) == 0
    }
    fn seconds(&self) -> f64 {
        self.epoch_seconds.get()
            + if self.running() {
                ((soc::now_us() - self.epoch_us.get()) / 1e6).floor()
            } else {
                0.0
            }
    }
    /// RTC_TR and RTC_DR of now.
    fn calendar(&self) -> (u32, u32) {
        let seconds = self.seconds();
        if !seconds.is_finite() {
            // An invalid Date: every field is NaN, and the registers read 0 but for the weekday (`NaN || 7`).
            return (0, 7 << 13);
        }
        let s = seconds.floor() as i64;
        let (days, of_day) = (s.div_euclid(86_400), s.rem_euclid(86_400));
        let (year, month, day) = civil_from_days(days);
        let tr = (bcd(of_day / 3600) << 16) | (bcd(of_day / 60 % 60) << 8) | bcd(of_day % 60);
        let weekday = match (days + 4).rem_euclid(7) {
            0 => 7,
            d => d as u32,
        };
        let dr = (bcd(year.rem_euclid(100)) << 16) | (weekday << 13) | (bcd(month) << 8) | bcd(day);
        (tr, dr)
    }
    fn locked(&self) -> bool {
        self.unlock.get() < 2
    }
    fn write_rtc(&self, off: u32, value: u32, mask: u32) {
        let r = &self.regs;
        let v = r.merge(off, value, mask);
        if off == 0x24 {
            let k = v & 0xff;
            self.unlock.set(if k == 0xca {
                1
            } else if k == 0x53 && self.unlock.get() == 1 {
                2
            } else {
                0
            });
            return;
        }
        if (0x50..0xa0).contains(&off) {
            r.set(off, v); // backup registers
            return;
        }
        // RTC_ISR[13:8] (ALRAF, ALRBF, WUTF, TSF, TSOVF, TAMP1F) is not write protected (RM0390 22.6.4): the HAL
        // interrupt handlers clear these flags without unlocking.
        if self.locked() && off == 0x0c {
            r.clear_bits(0x0c, !v & 0x3f00);
            if r.get(0x0c) & 0x0300 == 0 {
                soc::exti_input(17, 0.0, SRC_NONE);
            }
            if r.get(0x0c) & 0x0400 == 0 {
                soc::exti_input(22, 0.0, SRC_NONE);
            }
            return;
        }
        if self.locked() {
            return;
        }
        match off {
            0x0c => {
                let mut isr = r.get(0x0c);
                isr = (isr & !0x80) | (v & 0x80); // INIT
                if bit(v, 7) != 0 {
                    isr |= 0x40; // INITF
                } else {
                    isr &= !0x40;
                }
                isr &= !(!v & 0x3f20); // flags: write 0 to clear (RSF, ALRAF, ALRBF, WUTF, TSF...)
                if bit(v, 5) == 0 {
                    soc::after(30.0, EV_RSF, false); // RSF after shadow sync
                }
                r.set(0x0c, isr);
                if bit(v, 7) == 0 {
                    // `this.pending` counts when it is a number other than 0.
                    if let Some(pending) = self.pending.get().filter(|p| *p != 0.0 && !p.is_nan()) {
                        self.epoch_seconds.set(pending);
                        self.epoch_us.set(soc::now_us());
                        self.pending.set(None);
                    }
                }
                if isr & 0x0100 == 0 {
                    soc::exti_input(17, 0.0, SRC_NONE);
                }
                if isr & 0x0400 == 0 {
                    soc::exti_input(22, 0.0, SRC_NONE);
                }
            }
            0x00 | 0x04 => {
                if bit(r.get(0x0c), 6) == 0 {
                    return;
                }
                let (cal_tr, cal_dr) = self.calendar();
                let tr = if off == 0 { v } else { cal_tr };
                let dr = if off == 4 { v } else { cal_dr };
                let year = 2000 + unbcd((dr >> 16) & 0xff);
                let month = unbcd((dr >> 8) & 0x1f) - 1;
                let day = unbcd(dr & 0x3f);
                let mut hours = unbcd((tr >> 16) & 0x3f);
                if bit(r.get(0x08), 6) != 0 {
                    hours = hours % 12 + if bit(tr, 22) != 0 { 12 } else { 0 }; // 12-hour format
                }
                let seconds = date_utc(
                    year,
                    month,
                    day,
                    hours,
                    unbcd((tr >> 8) & 0x7f),
                    unbcd(tr & 0x7f),
                );
                self.pending.set(Some(seconds));
                self.epoch_seconds.set(seconds);
                self.epoch_us.set(soc::now_us());
            }
            0x08 => {
                let old = r.get(0x08);
                r.set(0x08, v);
                if bit(v, 10) == 0 {
                    r.set_bits(0x0c, 0x04); // WUTWF
                } else {
                    r.clear_bits(0x0c, 0x04);
                }
                if bit(v, 10) != bit(old, 10) {
                    self.schedule_wakeup();
                }
            }
            _ => r.set(off, v),
        }
    }
    /// Alarms are compared at each 1 Hz calendar update (RM0390 22.3.7): a field is ignored when its MSKx bit is
    /// set; the date field is the day of the month, or with WDSEL the day of the week (computed from the date here).
    fn schedule_alarms(&self) {
        soc::cancel(self.alarm_timer.take());
        if self.get(0x08) & 0x300 == 0 || !self.running() {
            return;
        }
        let into = (soc::now_us() - self.epoch_us.get()) % 1e6;
        self.alarm_timer
            .set(soc::after(1e6 - into + 1.0, EV_ALARMS, true));
    }
    fn alarm_matches(&self, alr: u32) -> bool {
        let (tr, dr) = self.calendar();
        let weekday = (dr >> 13) & 7;
        if bit(alr, 7) == 0 && (alr & 0x7f) != (tr & 0x7f) {
            return false;
        }
        if bit(alr, 15) == 0 && ((alr >> 8) & 0x7f) != ((tr >> 8) & 0x7f) {
            return false;
        }
        if bit(alr, 23) == 0 && ((alr >> 16) & 0x7f) != ((tr >> 16) & 0x7f) {
            return false;
        }
        if bit(alr, 31) == 0 {
            let differs = if bit(alr, 30) != 0 {
                ((alr >> 24) & 0xf) != weekday
            } else {
                ((alr >> 24) & 0x3f) != (dr & 0x3f)
            };
            if differs {
                return false;
            }
        }
        true
    }
    fn check_alarms(&self) {
        let cr = self.get(0x08);
        for n in 0..2 {
            if bit(cr, 8 + n) == 0 || !self.alarm_matches(self.get(0x1c + 4 * n)) {
                continue;
            }
            self.regs.set_bits(0x0c, 0x100 << n);
            if bit(cr, 12 + n) != 0 {
                soc::exti_input(17, 1.0, if n != 0 { SRC_ALARM_B } else { SRC_ALARM_A });
            }
        }
    }
    fn schedule_wakeup(&self) {
        soc::cancel(self.wakeup.take());
        if bit(self.get(0x08), 10) == 0 {
            return;
        }
        let sel = self.get(0x08) & 7;
        let reload = f64::from((self.get(0x14) & 0xffff) + 1);
        let hz = if sel < 4 {
            32768.0 / f64::from(16u32 >> sel)
        } else {
            1.0
        };
        let period = reload / hz * 1e6;
        self.wakeup.set(soc::after(period, EV_WAKEUP, true));
    }
}
impl Model for Rtc {
    fn regs(&self) -> &Regs {
        &self.regs
    }
    fn reset(&self) {
        let r = &self.regs;
        r.clear();
        r.set(0x04, 0x0000_2101);
        r.set(0x0c, 0x0000_0007);
        r.set(0x10, 0x007f_00ff);
        r.set(0x14, 0xffff);
        self.epoch_seconds.set(946_684_800.0); // 2000-01-01
        self.epoch_us.set(0.0);
        self.unlock.set(0);
        soc::cancel(self.wakeup.take());
        soc::cancel(self.alarm_timer.take());
    }
    fn read_reg(&self, off: u32, _size: u32, _shift: u32) -> u32 {
        match off {
            0x00 => self.calendar().0,
            0x04 => self.calendar().1,
            0x28 => {
                let prediv = f64::from(self.get(0x10) & 0x7fff);
                let frac = if self.running() {
                    ((soc::now_us() - self.epoch_us.get()) % 1e6) / 1e6
                } else {
                    0.0
                };
                to_uint32((prediv - frac * (prediv + 1.0)).floor()) & 0xffff
            }
            _ => self.get(off),
        }
    }
    /// Every write may change the calendar, the alarm registers or their enables: the alarm check is armed again.
    fn write_reg(&self, off: u32, value: u32, mask: u32, _size: u32) {
        self.write_rtc(off, value, mask);
        self.schedule_alarms();
    }
    fn event(&self, n: u32) {
        match n {
            EV_RSF => self.regs.set_bits(0x0c, 0x20),
            EV_ALARMS => {
                self.alarm_timer.set(0.0);
                self.check_alarms();
                self.schedule_alarms();
            }
            _ => {
                self.regs.set_bits(0x0c, 0x400);
                if bit(self.get(0x08), 14) != 0 {
                    soc::exti_input(22, 1.0, SRC_NONE);
                }
                self.schedule_wakeup();
            }
        }
    }
    /// 0: `seconds()`; 1: `running()`.
    fn call(&self, method: u32, _a: f64, _b: f64, _c: f64) -> f64 {
        if method == 0 {
            self.seconds()
        } else {
            f64::from(u8::from(self.running()))
        }
    }
}

// ---------------------------------------------------------------------------------------------------- STM32F103

const LSE_HZ: f64 = 32768.0;
const F1_LSI_HZ: f64 = 40000.0;
const EV_F1_RSF: u32 = 1;
const EV_F1_SECOND: u32 = 2;
const EV_F1_ALARM: u32 = 3;

/// Registers are 16 bits wide on a 4-byte pitch: CRH 00, CRL 04, PRLH/L 08/0C, DIVH/L 10/14, CNTH/L 18/1C,
/// ALRH/L 20/24. CRL: SECF 0, ALRF 1, OWF 2 (cleared by writing 0), RSF 3, CNF 4 (configuration mode), RTOFF 5
/// (always done here). The RTC sits in the backup domain: writes need PWR_CR.DBP, and it counts only with
/// RCC_BDCR.RTCEN and a ready clock.
pub struct RtcF1 {
    regs: Regs,
    prl: Cell<u32>,
    /// The base count at a time, and the tick length it counts with.
    anchor_count: Cell<u32>,
    anchor_us: Cell<f64>,
    anchor_t: Cell<f64>,
    alr: Cell<u32>,
    timers: RefCell<Vec<f64>>,
}
impl Default for RtcF1 {
    fn default() -> Self {
        Self::new()
    }
}
impl RtcF1 {
    pub fn new() -> RtcF1 {
        RtcF1 {
            regs: Regs::new(0x400),
            prl: Cell::new(0x8000),
            anchor_count: Cell::new(0),
            anchor_us: Cell::new(0.0),
            anchor_t: Cell::new(0.0),
            alr: Cell::new(0xffff_ffff),
            timers: RefCell::new(Vec::new()),
        }
    }
    fn get(&self, off: u32) -> u32 {
        self.regs.get(off)
    }
    /// RTCCLK from RTCSEL (01 LSE, 10 LSI, 11 HSE/128) when that oscillator is ready; 0 = stopped.
    fn clock_hz(&self) -> f64 {
        let bd = soc::rcc_get(0x20);
        if bit(bd, 15) == 0 {
            return 0.0;
        }
        match (bd >> 8) & 3 {
            1 if bit(bd, 1) != 0 => LSE_HZ,
            2 if bit(soc::rcc_get(0x24), 1) != 0 => F1_LSI_HZ,
            3 => 8e6 / 128.0,
            _ => 0.0,
        }
    }
    fn tick_us(&self) -> f64 {
        let hz = self.clock_hz();
        if hz != 0.0 {
            f64::from(self.prl.get() + 1) / hz * 1e6
        } else {
            0.0
        }
    }
    fn configuring(&self) -> bool {
        bit(self.get(0x04), 4) != 0
    }
    /// Counter value at a time: the base count plus whole ticks since it was set (frozen in configuration mode).
    fn count(&self, us: f64) -> u32 {
        let t = self.anchor_t.get();
        let base = f64::from(self.anchor_count.get());
        to_uint32(if t != 0.0 && !self.configuring() {
            base + ((us - self.anchor_us.get()) / t).floor()
        } else {
            base
        })
    }
    fn anchor(&self, count: u32, t: f64) {
        self.anchor_count.set(count);
        self.anchor_us.set(soc::now_us());
        self.anchor_t.set(t);
    }
    /// A clock that starts, stops or changes starts a new base at the current count, so no time jumps in.
    fn rebase(&self) {
        let t = self.tick_us();
        if t != self.anchor_t.get() {
            self.anchor(self.count(soc::now_us()), t);
        }
    }
    fn freeze(&self) {
        let count = self.count(soc::now_us());
        self.anchor(count, self.tick_us());
    }
    /// RTC global interrupt (vector 3, RTC_IRQn): SECF & SECIE, ALRF & ALRIE, OWF & OWIE.
    fn update_irq(&self) {
        soc::irq("RTC_WKUP", "rtc", self.get(0) & self.get(0x04) & 7 != 0);
    }
    fn cancel_timers(&self) {
        let list = std::mem::take(&mut *self.timers.borrow_mut());
        for handle in list {
            soc::cancel(handle);
        }
    }
    /// Next events: the second tick (when SECIE asks for it) and the tick where CNT reaches ALR (alarm, EXTI 17).
    fn schedule(&self) {
        self.cancel_timers();
        self.rebase();
        let t = self.anchor_t.get();
        if t == 0.0 || self.configuring() {
            return;
        }
        let now = soc::now_us();
        let cnt = self.count(now);
        let into = (now - self.anchor_us.get()) % t;
        let to_next = t - into + 1.0;
        if bit(self.get(0), 0) != 0 {
            let handle = soc::after(to_next, EV_F1_SECOND, true);
            self.timers.borrow_mut().push(handle);
        }
        let ahead = self.alr.get().wrapping_sub(cnt);
        if (1..400 * 86400).contains(&ahead) {
            let handle = soc::after(to_next + f64::from(ahead - 1) * t, EV_F1_ALARM, true);
            self.timers.borrow_mut().push(handle);
        }
    }
}
impl Model for RtcF1 {
    fn regs(&self) -> &Regs {
        &self.regs
    }
    fn reset(&self) {
        self.regs.clear();
        self.regs.set(0x04, 0x0020); // RTOFF
        self.regs.set(0x0c, 0x8000); // PRL = 0x8000
        self.prl.set(0x8000);
        self.anchor(0, 0.0);
        self.alr.set(0xffff_ffff);
        self.cancel_timers();
    }
    fn read_reg(&self, off: u32, _size: u32, _shift: u32) -> u32 {
        self.rebase();
        let cnt = self.count(soc::now_us());
        match off {
            0x18 => cnt >> 16,
            0x1c => cnt & 0xffff,
            0x10 | 0x14 => {
                let t = self.anchor_t.get();
                let prl = f64::from(self.prl.get());
                let frac = if t != 0.0 {
                    ((soc::now_us() - self.anchor_us.get()) % t) / t
                } else {
                    0.0
                };
                let div = to_uint32((prl - frac * (prl + 1.0)).floor());
                if off == 0x10 {
                    (div >> 16) & 0xf
                } else {
                    div & 0xffff
                }
            }
            0x20 => (self.alr.get() >> 16) & 0xffff,
            0x24 => self.alr.get() & 0xffff,
            _ => self.get(off),
        }
    }
    fn write_reg(&self, off: u32, value: u32, mask: u32, _size: u32) {
        if !soc::backup_access() {
            return; // backup domain write protection (PWR_CR.DBP)
        }
        self.rebase();
        let r = &self.regs;
        let v = r.merge(off, value, mask) & 0xffff;
        if off == 0x00 {
            r.set(0, v & 7);
            self.update_irq();
            self.schedule();
            return;
        }
        if off == 0x04 {
            let old = r.get(0x04);
            let flags = old & v & 0x7;
            let enter = bit(v, 4) != 0 && bit(old, 4) == 0;
            let leave = bit(v, 4) == 0 && bit(old, 4) != 0;
            if enter {
                self.freeze();
            }
            let mut next = (old & !0x1f) | flags | (v & 0x10) | 0x20;
            if bit(v, 3) == 0 {
                next &= !0x8;
                soc::after(30.0, EV_F1_RSF, false); // RSF set again at the next APB1 sync
            } else {
                next |= old & 0x8;
            }
            r.set(0x04, next);
            if leave {
                self.anchor(self.anchor_count.get(), self.tick_us());
            }
            if bit(next, 1) == 0 {
                soc::exti_input(17, 0.0, SRC_NONE);
            }
            self.update_irq();
            self.schedule();
            return;
        }
        // PRL, CNT and ALR are written in configuration mode (CNF = 1).
        if !self.configuring() {
            return;
        }
        match off {
            0x08 => {
                self.prl.set(((v & 0xf) << 16) | (self.prl.get() & 0xffff));
                r.set(off, v & 0xf);
            }
            0x0c => {
                self.prl.set((self.prl.get() & 0xf0000) | v);
                r.set(off, v);
            }
            0x18 => self
                .anchor_count
                .set((v << 16) | (self.anchor_count.get() & 0xffff)),
            0x1c => self
                .anchor_count
                .set((self.anchor_count.get() & 0xffff_0000) | v),
            0x20 => self.alr.set((v << 16) | (self.alr.get() & 0xffff)),
            0x24 => self.alr.set((self.alr.get() & 0xffff_0000) | v),
            _ => {}
        }
    }
    fn event(&self, n: u32) {
        match n {
            EV_F1_RSF => self.regs.set_bits(0x04, 0x8),
            EV_F1_SECOND => {
                self.regs.set_bits(0x04, 1);
                self.update_irq();
                self.schedule();
            }
            _ => {
                self.regs.set_bits(0x04, 2);
                soc::exti_input(17, 1.0, SRC_ALARM);
                self.update_irq();
                self.schedule();
            }
        }
    }
    /// 0: `count()`; 1: `tickUs()`; 2: `prl`; 3: `alr`.
    fn call(&self, method: u32, _a: f64, _b: f64, _c: f64) -> f64 {
        match method {
            0 => f64::from(self.count(soc::now_us())),
            1 => self.tick_us(),
            2 => f64::from(self.prl.get()),
            _ => f64::from(self.alr.get()),
        }
    }
}

/// Backup registers (RM0008 5): DR1-DR10 (16 bits) at 04-28, RTCCR 2C, CR 30, CSR 34; writable with PWR_CR.DBP.
pub struct BkpF1 {
    regs: Regs,
}
impl Default for BkpF1 {
    fn default() -> Self {
        Self::new()
    }
}
impl BkpF1 {
    pub fn new() -> BkpF1 {
        BkpF1 {
            regs: Regs::new(0x400),
        }
    }
}
impl Model for BkpF1 {
    fn regs(&self) -> &Regs {
        &self.regs
    }
    fn reset(&self) {
        self.regs.clear();
    }
    fn write_reg(&self, off: u32, value: u32, mask: u32, _size: u32) {
        if !soc::backup_access() {
            return;
        }
        let v = self.regs.merge(off, value, mask);
        match off {
            0x04..=0x28 => self.regs.set(off, v & 0xffff),
            0x2c => self.regs.set(off, v & 0x3ff),
            0x30 => self.regs.set(off, v & 3),
            0x34 => self.regs.set(off, v & 0x4),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_are_javascripts() {
        assert_eq!(date_utc(2000, 0, 1, 0, 0, 0), 946_684_800.0);
        assert_eq!(date_utc(2024, 1, 29, 12, 30, 15), 1_709_209_815.0);
        // Out of range fields carry over: month 12 is January of the next year, day 0 the last of the month before.
        assert_eq!(
            date_utc(2023, 12, 1, 0, 0, 0),
            date_utc(2024, 0, 1, 0, 0, 0)
        );
        assert_eq!(
            date_utc(2024, 2, 0, 0, 0, 0),
            date_utc(2024, 1, 29, 0, 0, 0)
        );
        assert_eq!(
            date_utc(2000, -1, 1, 0, 0, 0),
            date_utc(1999, 11, 1, 0, 0, 0)
        );
        assert_eq!(civil_from_days(days_from_civil(2024, 2, 29)), (2024, 2, 29));
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!((bcd(59), unbcd(0x59)), (0x59, 59));
    }
    #[test]
    fn the_calendar_starts_on_a_saturday_in_2000() {
        let rtc = Rtc::new();
        rtc.reset();
        // 2000-01-01 was a Saturday (weekday 6).
        assert_eq!(rtc.calendar(), (0, (6 << 13) | (1 << 8) | 1));
    }
}
