//! RTC on the built-in interpreter, HAL level (`src/hal-rtc.js` before the move; feature 62 stage 6): the calendar
//! as seconds since 2000-01-01 00:00:00 that advance with the simulated time, HAL_RTC_Set/GetTime and Set/GetDate in
//! BIN or BCD, alarm A (and B on the F4) with the F4 masks, the F4 wakeup timer, the F1 second interrupt and the
//! backup registers. Interrupts go through the NVIC lines the generated code uses: RTC_Alarm_IRQn (EXTI 17),
//! RTC_WKUP_IRQn (F4, EXTI 22) and RTC_IRQn (F1 second / overflow).
//!
//! The calendar state is an object that HAL_RTC_Init replaces; the timed checks keep the state they were set for,
//! as the closures of the JavaScript adapter did (its alarms and its wakeup timer are shared with the next state).

use super::exec::invoke;
use super::halwdg::field;
use super::{abi, fail, Machine, NativeEvent, Value, R};
use crate::cparse::to_int32;
use serde_json::{json, Value as Json};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

const DAY: f64 = 86400.0;
/// The constants a HAL program has for the RTC: `{constants, f1}` (F1: the values that differ).
pub fn tables() -> Json {
    let mut c: Vec<(String, Json)> = vec![("RTC".into(), json!("RTC"))];
    let mut put = |name: &str, value: f64| c.push((name.to_string(), json!(value)));
    for (name, value) in [
        ("RTC_FORMAT_BIN", 0.0),
        ("RTC_FORMAT_BCD", 1.0),
        ("RTC_HOURFORMAT_24", 0.0),
        ("RTC_HOURFORMAT_12", 64.0),
        ("RTC_HOURFORMAT12_AM", 0.0),
        ("RTC_HOURFORMAT12_PM", 64.0),
        ("RTC_OUTPUT_DISABLE", 0.0),
        ("RTC_OUTPUT_POLARITY_HIGH", 0.0),
        ("RTC_OUTPUT_POLARITY_LOW", 1_048_576.0),
        ("RTC_OUTPUT_TYPE_OPENDRAIN", 0.0),
        ("RTC_OUTPUT_TYPE_PUSHPULL", 262_144.0),
        ("RTC_DAYLIGHTSAVING_NONE", 0.0),
        ("RTC_STOREOPERATION_RESET", 0.0),
        ("RTC_STOREOPERATION_SET", 262_144.0),
        ("RTC_ALARM_A", 256.0),
        ("RTC_ALARM_B", 512.0),
        ("RTC_ALARMMASK_NONE", 0.0),
        ("RTC_ALARMMASK_DATEWEEKDAY", 2_147_483_648.0),
        ("RTC_ALARMMASK_HOURS", 8_388_608.0),
        ("RTC_ALARMMASK_MINUTES", 32768.0),
        ("RTC_ALARMMASK_SECONDS", 128.0),
        ("RTC_ALARMMASK_ALL", 2_155_905_152.0),
        ("RTC_ALARMSUBSECONDMASK_ALL", 0.0),
        ("RTC_ALARMDATEWEEKDAYSEL_DATE", 0.0),
        ("RTC_ALARMDATEWEEKDAYSEL_WEEKDAY", 1_073_741_824.0),
        ("RTC_WAKEUPCLOCK_RTCCLK_DIV16", 0.0),
        ("RTC_WAKEUPCLOCK_RTCCLK_DIV8", 1.0),
        ("RTC_WAKEUPCLOCK_RTCCLK_DIV4", 2.0),
        ("RTC_WAKEUPCLOCK_RTCCLK_DIV2", 3.0),
        ("RTC_WAKEUPCLOCK_CK_SPRE_16BITS", 4.0),
        ("RTC_WAKEUPCLOCK_CK_SPRE_17BITS", 6.0),
        ("HAL_RTC_STATE_RESET", 0.0),
        ("HAL_RTC_STATE_READY", 1.0),
        ("HAL_RTC_STATE_BUSY", 2.0),
        ("HAL_RTC_STATE_TIMEOUT", 3.0),
        ("HAL_RTC_STATE_ERROR", 4.0),
        ("RCC_PERIPHCLK_RTC", 32.0),
        ("RCC_RTCCLKSOURCE_LSE", 256.0),
        ("RCC_RTCCLKSOURCE_LSI", 512.0),
    ] {
        put(name, value);
    }
    for (i, d) in [
        "MONDAY",
        "TUESDAY",
        "WEDNESDAY",
        "THURSDAY",
        "FRIDAY",
        "SATURDAY",
        "SUNDAY",
    ]
    .iter()
    .enumerate()
    {
        put(&format!("RTC_WEEKDAY_{d}"), i as f64 + 1.0);
    }
    let months = [
        "JANUARY",
        "FEBRUARY",
        "MARCH",
        "APRIL",
        "MAY",
        "JUNE",
        "JULY",
        "AUGUST",
        "SEPTEMBER",
        "OCTOBER",
        "NOVEMBER",
        "DECEMBER",
    ];
    // The months as the HAL has them: BCD (October is 0x10).
    for (i, m) in months.iter().enumerate() {
        put(
            &format!("RTC_MONTH_{m}"),
            if i < 9 {
                i as f64 + 1.0
            } else {
                i as f64 + 7.0
            },
        );
    }
    for i in 0..20 {
        put(&format!("RTC_BKP_DR{i}"), f64::from(i));
    }
    // STM32F1 HAL values that differ (stm32f1xx_hal_rtc.h / _ex.h): no hour format, output select, one alarm,
    // DR1-DR10. The F1 HAL numbers Sunday 0 (F4: 7) and works the weekday out from the date itself.
    let mut f1: Vec<(String, Json)> = Vec::new();
    for (name, value) in [
        ("RTC_WEEKDAY_SUNDAY", 0.0),
        ("RTC_AUTO_1_SECOND", 4_294_967_295.0),
        ("RTC_OUTPUTSOURCE_NONE", 0.0),
        ("RTC_OUTPUTSOURCE_CALIBCLOCK", 128.0),
        ("RTC_OUTPUTSOURCE_ALARM", 256.0),
        ("RTC_OUTPUTSOURCE_SECOND", 768.0),
        ("RTC_ALARM_A", 0.0),
        ("RCC_PERIPHCLK_RTC", 1.0),
    ] {
        f1.push((name.to_string(), json!(value)));
    }
    for i in 1..=10 {
        f1.push((format!("RTC_BKP_DR{i}"), json!(i)));
    }
    json!({"constants": Json::Object(c.into_iter().collect()), "f1": Json::Object(f1.into_iter().collect())})
}

/// Days from 2000-01-01 to a date of the proleptic Gregorian calendar (the month may run past 12: Date.UTC's way).
pub fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let (year, month) = (
        year + (month - 1).div_euclid(12),
        (month - 1).rem_euclid(12) + 1,
    );
    let y = if month <= 2 { year - 1 } else { year };
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let mp = (month + 9) % 12;
    let doy = (153 * mp + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468 - 10957
}
/// The year, month and day of a day number counted from 2000-01-01.
pub fn civil_from_days(days: f64) -> (i64, i64, i64) {
    let z = days.floor() as i64 + 10957 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + i64::from(month <= 2), month, day)
}
fn from_bcd(v: f64) -> f64 {
    let v = to_int32(v);
    f64::from((v >> 4) * 10 + (v & 15))
}
fn to_bcd(n: f64) -> f64 {
    f64::from((to_int32((n / 10.0).floor()) << 4) | to_int32(n % 10.0))
}
fn raw(v: &Value) -> f64 {
    v.num().unwrap_or(f64::NAN)
}
/// `v >>> 0` of a field.
fn unsigned(v: &Value) -> f64 {
    f64::from(to_int32(raw(v)) as u32)
}
#[derive(Clone)]
struct Alarm {
    hh: f64,
    mm: f64,
    ss: f64,
    it: bool,
    mask: u32,
    weekday: bool,
    day: f64,
}
struct Wake {
    ms: f64,
    it: bool,
    gen: Cell<f64>,
}
/// The calendar between two HAL_RTC_Init calls.
struct St {
    base: Cell<f64>,
    at: Cell<f64>,
    rate: f64,
    twelve: bool,
    week_day: Cell<f64>,
    week_day_at: Cell<f64>,
    /// Alarm A and B in the order they were first set.
    alarms: Rc<RefCell<Vec<(char, Alarm)>>>,
    wakeup: RefCell<Option<Rc<Wake>>>,
    second: Cell<bool>,
    gen: Cell<f64>,
    handle: Value,
}
pub struct Rtc {
    f1: bool,
    enabled: bool,
    clock_hz: f64,
    clock_source: String,
    s: RefCell<Option<Rc<St>>>,
    bkp: RefCell<HashMap<i64, f64>>,
    synch: Cell<f64>,
    warned: Cell<bool>,
}
fn text(s: &str) -> Value {
    Value::Str(Rc::from(s))
}
impl Rtc {
    pub fn new(f1: bool, enabled: bool, clock_hz: f64, clock_source: &str) -> Rc<Rtc> {
        Rc::new(Rtc {
            f1,
            enabled,
            clock_hz,
            clock_source: clock_source.to_string(),
            s: RefCell::new(None),
            bkp: RefCell::new(HashMap::new()),
            synch: Cell::new(f64::NAN),
            warned: Cell::new(false),
        })
    }
    fn handle(&self, m: &Machine, ptr: &Value) -> R<Value> {
        let h = m.get(&m.pointer_cell(ptr.clone(), &Value::Num(0.0))?)?;
        if !matches!(&h, Value::Struct(s) if &*s.ty == "RTC_HandleTypeDef") {
            return fail("RTC_HandleTypeDef 포인터가 필요합니다.");
        }
        if !matches!(field(&h, "Instance")?, Value::Str(s) if &*s == "RTC") || !self.enabled {
            return fail("RTC: Pinout & Configuration에서 RTC를 활성화하세요.");
        }
        Ok(h)
    }
    fn state(&self) -> R<Rc<St>> {
        match self.s.borrow().as_ref() {
            Some(s) => Ok(s.clone()),
            None => fail("RTC: HAL_RTC_Init이 필요합니다."),
        }
    }
    /// Calendar seconds now; the rate is the 1 Hz tick of the programmed prescalers against the selected clock.
    fn seconds(&self, m: &Machine) -> R<f64> {
        let s = self.state()?;
        Ok(s.base.get() + ((m.micro_time.get() - s.at.get()) * s.rate / 1e6).floor())
    }
    fn phase(&self, m: &Machine) -> R<f64> {
        let s = self.state()?;
        Ok((m.micro_time.get() - s.at.get()) * s.rate / 1e6 % 1.0)
    }
    fn set_seconds(self: &Rc<Self>, m: &Rc<Machine>, secs: f64) -> R<()> {
        let s = self.state()?;
        let frac = self.phase(m)?;
        s.base.set(secs);
        s.at.set(m.micro_time.get() - frac * 1e6 / s.rate);
        self.schedule(m)
    }
    fn weekday(&self, day: f64) -> f64 {
        if self.f1 {
            // 2000-01-01 was a Saturday; Sunday is 0.
            return (6.0 + day).rem_euclid(7.0);
        }
        match self.s.borrow().as_ref() {
            Some(s) => {
                ((s.week_day.get() - 1.0 + (day - s.week_day_at.get())) % 7.0 + 7.0) % 7.0 + 1.0
            }
            None => f64::NAN,
        }
    }
    /// A calendar number in BIN or BCD within its range.
    fn num(&self, v: &Value, fmt: &Value, label: &str, min: f64, max: f64) -> R<f64> {
        let bcd = matches!(fmt, Value::Num(f) if *f == 1.0);
        let n = if bcd { from_bcd(raw(v)) } else { raw(v) };
        let whole = n.is_finite() && n.fract() == 0.0 && (bcd || matches!(v, Value::Num(_)));
        if !whole || n < min || n > max || (bcd && (to_int32(raw(v)) & 15) > 9) {
            return fail(format!(
                "RTC {label}: {}{}~{} 범위를 확인하세요.",
                if bcd { "BCD " } else { "" },
                crate::mcu::js_number(min),
                crate::mcu::js_number(max)
            ));
        }
        Ok(n)
    }
    fn init(self: &Rc<Self>, m: &Rc<Machine>, a: &Value) -> R<Value> {
        let h = self.handle(m, a)?;
        let init = field(&h, "Init")?;
        let get = |key: &str| field(&init, key);
        let clock = self.clock_hz;
        abi::host_fn(m, "rtc.callback", &[text("HAL_RTC_MspInit"), a.clone()])?;
        let rate;
        let mut hour_format = Value::Undefined;
        if self.f1 {
            let pre = unsigned(&get("AsynchPrediv")?);
            rate = if pre == 4_294_967_295.0 {
                1.0
            } else {
                clock / (pre + 1.0)
            };
        } else {
            let (av, sv) = (get("AsynchPrediv")?, get("SynchPrediv")?);
            let whole = |v: &Value, max: f64| {
                v.num()
                    .filter(|n| n.fract() == 0.0 && *n >= 0.0 && *n <= max)
            };
            let (Some(a_pre), Some(s_pre)) = (whole(&av, 127.0), whole(&sv, 32767.0)) else {
                return fail("RTC: AsynchPrediv 0~127, SynchPrediv 0~32767입니다.");
            };
            rate = clock / ((a_pre + 1.0) * (s_pre + 1.0));
            self.synch.set(s_pre);
            hour_format = get("HourFormat")?;
            if !matches!(hour_format, Value::Num(v) if v == 0.0 || v == 64.0) {
                return fail("RTC: HourFormat은 RTC_HOURFORMAT_24 또는 RTC_HOURFORMAT_12입니다.");
            }
        }
        if (rate - 1.0).abs() > 1e-6 && !self.warned.get() {
            self.warned.set(true);
            abi::host_fn(
                m,
                "warn",
                &[text(&format!(
                    "[RTC] 프리스케일러가 {} {} Hz에서 1 Hz를 만들지 않아 달력이 {}배 빠르기로 갑니다.",
                    self.clock_source,
                    crate::mcu::js_number(clock),
                    super::stdio::js_fixed(rate, 4)
                ))],
            )?;
        }
        // A calendar that was already running keeps its time (the RTC is in the backup domain); the first init starts
        // at the reset values, 2000-01-01 (Monday on the F4 RTC_DR, the F1 HAL's DateToUpdate) 00:00:00.
        let old = self.s.borrow().clone();
        let base = match &old {
            Some(_) => self.seconds(m)?,
            None => 0.0,
        };
        let next = St {
            base: Cell::new(base),
            at: Cell::new(m.micro_time.get()),
            rate,
            twelve: !self.f1 && matches!(hour_format, Value::Num(v) if v == 64.0),
            week_day: Cell::new(old.as_ref().map_or(1.0, |o| o.week_day.get())),
            week_day_at: Cell::new(old.as_ref().map_or(0.0, |o| o.week_day_at.get())),
            alarms: old
                .as_ref()
                .map_or_else(|| Rc::new(RefCell::new(Vec::new())), |o| o.alarms.clone()),
            wakeup: RefCell::new(old.as_ref().and_then(|o| o.wakeup.borrow().clone())),
            second: Cell::new(old.as_ref().is_some_and(|o| o.second.get())),
            gen: Cell::new(old.as_ref().map_or(0.0, |o| o.gen.get()) + 1.0),
            handle: a.clone(),
        };
        *self.s.borrow_mut() = Some(Rc::new(next));
        if let Value::Struct(hs) = &h {
            if let Some(state) = hs.field("State") {
                *state.value.borrow_mut() = Value::Num(1.0);
            }
        }
        self.schedule(m)?;
        Ok(Value::Num(0.0))
    }
    fn pointed(&self, m: &Machine, ptr: &Value) -> R<Value> {
        m.get(&m.pointer_cell(ptr.clone(), &Value::Num(0.0))?)
    }
    fn set_time(self: &Rc<Self>, m: &Rc<Machine>, a: &Value, b: &Value, fmt: &Value) -> R<Value> {
        self.handle(m, a)?;
        let s = self.state()?;
        let t = self.pointed(m, b)?;
        let get = |key: &str| field(&t, key);
        let (low, high) = if s.twelve { (1.0, 12.0) } else { (0.0, 23.0) };
        let mut hh = self.num(&get("Hours")?, fmt, "Hours", low, high)?;
        let mm = self.num(&get("Minutes")?, fmt, "Minutes", 0.0, 59.0)?;
        let ss = self.num(&get("Seconds")?, fmt, "Seconds", 0.0, 59.0)?;
        if s.twelve {
            hh = hh % 12.0
                + if matches!(get("TimeFormat")?, Value::Num(v) if v == 64.0) {
                    12.0
                } else {
                    0.0
                };
        }
        let day = (self.seconds(m)? / DAY).floor();
        self.set_seconds(m, day * DAY + hh * 3600.0 + mm * 60.0 + ss)?;
        Ok(Value::Num(0.0))
    }
    fn put(target: &Value, key: &str, value: f64) {
        if let Value::Struct(s) = target {
            if let Some(cell) = s.field(key) {
                *cell.value.borrow_mut() = Value::Num(value);
            }
        }
    }
    fn get_time(self: &Rc<Self>, m: &Rc<Machine>, a: &Value, b: &Value, fmt: &Value) -> R<Value> {
        self.handle(m, a)?;
        let s = self.state()?;
        let t = self.pointed(m, b)?;
        let secs = self.seconds(m)? % DAY;
        let bcd = matches!(fmt, Value::Num(f) if *f == 1.0);
        let enc = |v: f64| if bcd { to_bcd(v) } else { v };
        let mut hh = (secs / 3600.0).floor();
        if s.twelve {
            Self::put(&t, "TimeFormat", if hh >= 12.0 { 64.0 } else { 0.0 });
            hh %= 12.0;
            if hh == 0.0 {
                hh = 12.0;
            }
        }
        Self::put(&t, "Hours", enc(hh));
        Self::put(&t, "Minutes", enc((secs / 60.0).floor() % 60.0));
        Self::put(&t, "Seconds", enc(secs % 60.0));
        if !self.f1 {
            let synch = self.synch.get();
            Self::put(
                &t,
                "SubSeconds",
                synch - (self.phase(m)? * (synch + 1.0)).floor(),
            );
            Self::put(&t, "SecondFraction", synch);
        }
        Ok(Value::Num(0.0))
    }
    fn set_date(self: &Rc<Self>, m: &Rc<Machine>, a: &Value, b: &Value, fmt: &Value) -> R<Value> {
        self.handle(m, a)?;
        let s = self.state()?;
        let d = self.pointed(m, b)?;
        let get = |key: &str| field(&d, key);
        let mut month = get("Month")?;
        if matches!(fmt, Value::Num(f) if *f == 0.0) && to_int32(raw(&month)) & 0x10 != 0 {
            if self.f1 {
                return fail("RTC: STM32F1 HAL은 RTC_FORMAT_BIN에서 RTC_MONTH_OCTOBER~DECEMBER(0x10~0x12)를 10~12로 바꾸지 않아 날짜가 멈춥니다. RTC_FORMAT_BCD를 쓰거나 10~12를 쓰세요.");
            }
            month = Value::Num(f64::from((to_int32(raw(&month)) & !0x10) + 10));
        }
        let month = self.num(&month, fmt, "Month", 1.0, 12.0)?;
        let date = self.num(&get("Date")?, fmt, "Date", 1.0, 31.0)?;
        let year = self.num(&get("Year")?, fmt, "Year", 0.0, 99.0)?;
        let bin = Value::Num(0.0);
        let week_day = self.num(
            &get("WeekDay")?,
            &bin,
            "WeekDay",
            if self.f1 { 0.0 } else { 1.0 },
            7.0,
        )?;
        let day = days_from_civil(2000 + year as i64, month as i64, date as i64) as f64;
        if civil_from_days(day).2 != date as i64 {
            return fail(format!(
                "RTC Date: 20{:02}년 {}월에는 {}일이 없습니다.",
                year as i64, month as i64, date as i64
            ));
        }
        s.week_day.set(week_day);
        s.week_day_at.set(day);
        let tod = self.seconds(m)? % DAY;
        self.set_seconds(m, day * DAY + tod)?;
        Ok(Value::Num(0.0))
    }
    fn get_date(self: &Rc<Self>, m: &Rc<Machine>, a: &Value, b: &Value, fmt: &Value) -> R<Value> {
        self.handle(m, a)?;
        let d = self.pointed(m, b)?;
        let day = (self.seconds(m)? / DAY).floor();
        let (year, month, date) = civil_from_days(day);
        let bcd = matches!(fmt, Value::Num(f) if *f == 1.0);
        let enc = |v: f64| if bcd { to_bcd(v) } else { v };
        Self::put(&d, "WeekDay", self.weekday(day));
        Self::put(&d, "Month", enc(month as f64));
        Self::put(&d, "Date", enc(date as f64));
        Self::put(&d, "Year", enc((year - 2000) as f64));
        Ok(Value::Num(0.0))
    }
    fn set_alarm(
        self: &Rc<Self>,
        m: &Rc<Machine>,
        a: &Value,
        b: &Value,
        fmt: &Value,
        it: bool,
    ) -> R<Value> {
        self.handle(m, a)?;
        let s = self.state()?;
        let al = self.pointed(m, b)?;
        let get = |key: &str| field(&al, key);
        let t = get("AlarmTime")?;
        let tt = |key: &str| field(&t, key);
        let selector = if self.f1 {
            Value::Undefined
        } else {
            get("Alarm")?
        };
        let which = if !self.f1 && matches!(selector, Value::Num(v) if v == 512.0) {
            'B'
        } else {
            'A'
        };
        if !self.f1 && !matches!(selector, Value::Num(v) if v == 256.0 || v == 512.0) {
            return fail("RTC: Alarm은 RTC_ALARM_A 또는 RTC_ALARM_B입니다.");
        }
        let (low, high) = if s.twelve { (1.0, 12.0) } else { (0.0, 23.0) };
        let mut hh = self.num(&tt("Hours")?, fmt, "Alarm Hours", low, high)?;
        if s.twelve {
            hh = hh % 12.0
                + if matches!(tt("TimeFormat")?, Value::Num(v) if v == 64.0) {
                    12.0
                } else {
                    0.0
                };
        }
        let mm = self.num(&tt("Minutes")?, fmt, "Alarm Minutes", 0.0, 59.0)?;
        let ss = self.num(&tt("Seconds")?, fmt, "Alarm Seconds", 0.0, 59.0)?;
        let mut alarm = Alarm {
            hh,
            mm,
            ss,
            it,
            mask: 0,
            weekday: false,
            day: 0.0,
        };
        if !self.f1 {
            alarm.mask = unsigned(&get("AlarmMask")?) as u32;
            alarm.weekday = unsigned(&get("AlarmDateWeekDaySel")?) == 1_073_741_824.0;
            let day = get("AlarmDateWeekDay")?;
            alarm.day = if alarm.weekday {
                self.num(&day, &Value::Num(0.0), "Alarm WeekDay", 1.0, 7.0)?
            } else {
                self.num(&day, fmt, "Alarm Date", 1.0, 31.0)?
            };
        }
        if it {
            abi::host_fn(m, "rtc.notice", &[text("RTC_Alarm_IRQn")])?;
        }
        {
            let mut alarms = s.alarms.borrow_mut();
            match alarms.iter_mut().find(|(k, _)| *k == which) {
                Some(slot) => slot.1 = alarm,
                None => alarms.push((which, alarm)),
            }
        }
        self.schedule(m)?;
        Ok(Value::Num(0.0))
    }
    fn matches(&self, al: &Alarm, secs: f64) -> bool {
        let (tod, day) = (secs % DAY, (secs / DAY).floor());
        let (hh, mm, ss) = (
            (tod / 3600.0).floor(),
            (tod / 60.0).floor() % 60.0,
            tod % 60.0,
        );
        if self.f1 {
            return hh == al.hh && mm == al.mm && ss == al.ss;
        }
        let mask = al.mask;
        if mask & 0x80 == 0 && ss != al.ss {
            return false;
        }
        if mask & 0x8000 == 0 && mm != al.mm {
            return false;
        }
        if mask & 0x80_0000 == 0 && hh != al.hh {
            return false;
        }
        if mask & 0x8000_0000 == 0 {
            return if al.weekday {
                self.weekday(day) == al.day
            } else {
                civil_from_days(day).2 as f64 == al.day
            };
        }
        true
    }
    fn queue_callback(
        m: &Rc<Machine>,
        irq: &str,
        key: &str,
        callback: &'static str,
        handle: &Value,
    ) -> R<()> {
        let handle = handle.clone();
        m.native_job(
            "rtc.queue",
            irq,
            key,
            Rc::new(move |m| {
                let (m, handle) = (m.clone(), handle.clone());
                Box::pin(async move {
                    let name: Rc<str> = Rc::from(callback);
                    if m.program.functions.contains_key(&name) {
                        return invoke(&m, name, vec![handle]).await;
                    }
                    Ok(Value::Num(0.0))
                })
            }),
        )
    }
    /// One check per calendar second while an alarm or the F1 second interrupt is on; the wakeup timer has its own
    /// period.
    fn schedule(self: &Rc<Self>, m: &Rc<Machine>) -> R<()> {
        let Some(s) = self.s.borrow().clone() else {
            return Ok(());
        };
        s.gen.set(s.gen.get() + 1.0);
        let gen = s.gen.get();
        if !s.alarms.borrow().is_empty() || s.second.get() {
            let first =
                m.micro_time.get() / 1000.0 + (1.0 - self.phase(m)?) * 1000.0 / s.rate + 0.001;
            m.native_event(first, self.tick(s.clone(), gen))?;
        }
        let wake = s.wakeup.borrow().clone();
        if let Some(w) = wake {
            w.gen.set(w.gen.get() + 1.0);
            let at = m.micro_time.get() / 1000.0 + w.ms;
            m.native_event(at, Self::fire(s.clone(), w.clone(), w.gen.get()))?;
        }
        Ok(())
    }
    fn tick(self: &Rc<Self>, s: Rc<St>, gen: f64) -> NativeEvent {
        let rtc = self.clone();
        Rc::new(move |m| {
            if gen != s.gen.get() {
                return Ok(());
            }
            let secs = rtc.seconds(m)?;
            let alarms = s.alarms.borrow().clone();
            for (which, al) in &alarms {
                if al.it && rtc.matches(al, secs) {
                    let (key, callback) = if *which == 'A' {
                        ("rtc:alarmA", "HAL_RTC_AlarmAEventCallback")
                    } else {
                        ("rtc:alarmB", "HAL_RTCEx_AlarmBEventCallback")
                    };
                    Self::queue_callback(m, "RTC_Alarm_IRQn", key, callback, &s.handle)?;
                }
            }
            if s.second.get() {
                Self::queue_callback(
                    m,
                    "RTC_IRQn",
                    "rtc:second",
                    "HAL_RTCEx_RTCEventCallback",
                    &s.handle,
                )?;
            }
            m.native_event(
                m.micro_time.get() / 1000.0 + 1000.0 / s.rate,
                rtc.tick(s.clone(), gen),
            )
        })
    }
    fn fire(s: Rc<St>, w: Rc<Wake>, gen: f64) -> NativeEvent {
        Rc::new(move |m| {
            let current = s
                .wakeup
                .borrow()
                .as_ref()
                .is_some_and(|now| Rc::ptr_eq(now, &w));
            if gen != w.gen.get() || !current {
                return Ok(());
            }
            if w.it {
                Self::queue_callback(
                    m,
                    "RTC_WKUP_IRQn",
                    "rtc:wakeup",
                    "HAL_RTCEx_WakeUpTimerEventCallback",
                    &s.handle,
                )?;
            }
            m.native_event(
                m.micro_time.get() / 1000.0 + w.ms,
                Self::fire(s.clone(), w.clone(), gen),
            )
        })
    }
    /// What `invoke` of the JavaScript adapter did: None, or the interrupt line whose pending jobs are to run.
    pub fn invoke(
        self: &Rc<Self>,
        m: &Rc<Machine>,
        name: &str,
        args: &[Value],
    ) -> R<Option<&'static str>> {
        let irq = match name {
            "HAL_RTC_AlarmIRQHandler" => "RTC_Alarm_IRQn",
            "HAL_RTCEx_WakeUpTimerIRQHandler" => "RTC_WKUP_IRQn",
            "HAL_RTCEx_RTCIRQHandler" => "RTC_IRQn",
            _ => return Ok(None),
        };
        self.handle(m, args.first().unwrap_or(&Value::Undefined))?;
        Ok(Some(irq))
    }
    /// What `call` of the JavaScript adapter did: None for a name that is not the RTC's.
    pub fn call(self: &Rc<Self>, m: &Rc<Machine>, name: &str, args: &[Value]) -> R<Option<Value>> {
        let zero = Ok(Some(Value::Num(0.0)));
        if matches!(
            name,
            "__HAL_RCC_RTC_ENABLE"
                | "__HAL_RCC_RTC_DISABLE"
                | "__HAL_RCC_BKP_CLK_ENABLE"
                | "HAL_PWR_EnableBkUpAccess"
                | "HAL_PWR_DisableBkUpAccess"
        ) {
            if name == "__HAL_RCC_BKP_CLK_ENABLE" && !self.f1 {
                return fail("__HAL_RCC_BKP_CLK_ENABLE: STM32F4에는 BKP가 없습니다(백업 레지스터는 RTC 안에 있습니다).");
            }
            return zero;
        }
        if !(name.starts_with("HAL_RTC_") || name.starts_with("HAL_RTCEx_")) {
            return Ok(None);
        }
        let arg = |i: usize| args.get(i).cloned().unwrap_or(Value::Undefined);
        let (a, b, c) = (arg(0), arg(1), arg(2));
        match name {
            "HAL_RTC_Init" => self.init(m, &a).map(Some),
            "HAL_RTC_WaitForSynchro" => {
                self.handle(m, &a)?;
                zero
            }
            "HAL_RTC_SetTime" => self.set_time(m, &a, &b, &c).map(Some),
            "HAL_RTC_GetTime" => self.get_time(m, &a, &b, &c).map(Some),
            "HAL_RTC_SetDate" => self.set_date(m, &a, &b, &c).map(Some),
            "HAL_RTC_GetDate" => self.get_date(m, &a, &b, &c).map(Some),
            "HAL_RTC_SetAlarm" | "HAL_RTC_SetAlarm_IT" => {
                self.set_alarm(m, &a, &b, &c, name.ends_with("_IT")).map(Some)
            }
            "HAL_RTC_DeactivateAlarm" => {
                self.handle(m, &a)?;
                let s = self.state()?;
                let which = if self.f1 || !matches!(b, Value::Num(v) if v == 512.0) { 'A' } else { 'B' };
                s.alarms.borrow_mut().retain(|(k, _)| *k != which);
                self.schedule(m)?;
                zero
            }
            "HAL_RTCEx_SetWakeUpTimer" | "HAL_RTCEx_SetWakeUpTimer_IT" => {
                if self.f1 {
                    return fail("RTC: STM32F103에는 WakeUp 타이머가 없습니다(초 인터럽트 HAL_RTCEx_SetSecond_IT를 쓰세요).");
                }
                self.handle(m, &a)?;
                let s = self.state()?;
                let counter = b.num().filter(|n| n.fract() == 0.0 && (0.0..=65535.0).contains(n));
                let clock = c.num().filter(|n| [0.0, 1.0, 2.0, 3.0, 4.0, 6.0].contains(n));
                let (Some(counter), Some(clock)) = (counter, clock) else {
                    return fail("RTC WakeUp: 카운터 0~65535와 RTC_WAKEUPCLOCK_*를 쓰세요.");
                };
                let ms = match clock as usize {
                    i @ 0..=3 => (counter + 1.0) * [16.0, 8.0, 4.0, 2.0][i] / self.clock_hz * 1000.0,
                    _ => (counter + 1.0 + if clock == 6.0 { 65536.0 } else { 0.0 }) * 1000.0 / s.rate,
                };
                if ms < 0.1 {
                    return fail("RTC WakeUp: 주기가 0.1 ms보다 짧습니다.");
                }
                let it = name.ends_with("_IT");
                if it {
                    abi::host_fn(m, "rtc.notice", &[text("RTC_WKUP_IRQn")])?;
                }
                *s.wakeup.borrow_mut() = Some(Rc::new(Wake {
                    ms,
                    it,
                    gen: Cell::new(0.0),
                }));
                self.schedule(m)?;
                zero
            }
            "HAL_RTCEx_DeactivateWakeUpTimer" => {
                self.handle(m, &a)?;
                *self.state()?.wakeup.borrow_mut() = None;
                self.schedule(m)?;
                zero
            }
            "HAL_RTCEx_SetSecond_IT" | "HAL_RTCEx_DeactivateSecond" => {
                if !self.f1 {
                    return fail(format!("{name}: STM32F1 HAL 함수입니다(F4는 WakeUp 타이머를 쓰세요)."));
                }
                self.handle(m, &a)?;
                let s = self.state()?;
                s.second.set(name == "HAL_RTCEx_SetSecond_IT");
                if s.second.get() {
                    abi::host_fn(m, "rtc.notice", &[text("RTC_IRQn")])?;
                }
                self.schedule(m)?;
                zero
            }
            "HAL_RTCEx_BKUPWrite" | "HAL_RTCEx_BKUPRead" => {
                self.handle(m, &a)?;
                let (min, max) = if self.f1 { (1.0, 10.0) } else { (0.0, 19.0) };
                let Some(index) = b.num().filter(|n| n.fract() == 0.0 && (min..=max).contains(n)) else {
                    return fail(format!("RTC 백업 레지스터 번호는 RTC_BKP_DR{min}~DR{max}입니다."));
                };
                if name == "HAL_RTCEx_BKUPRead" {
                    return Ok(Some(Value::Num(self.bkp.borrow().get(&(index as i64)).copied().unwrap_or(0.0))));
                }
                let raw = to_int32(raw(&c));
                let kept = if self.f1 { f64::from(raw & 0xffff) } else { f64::from(raw as u32) };
                self.bkp.borrow_mut().insert(index as i64, kept);
                zero
            }
            "HAL_RTC_MspInit" | "HAL_RTC_MspDeInit" => zero,
            _ => fail(format!(
                "{name}: 내장 해석기에서 지원하지 않는 RTC 함수입니다. ARM GCC 시뮬레이터로 실행하세요."
            )),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn days_and_dates_agree() {
        assert_eq!(days_from_civil(2000, 1, 1), 0);
        assert_eq!(days_from_civil(2000, 3, 1), 60);
        assert_eq!(days_from_civil(2027, 1, 1), 9862);
        assert_eq!(civil_from_days(0.0), (2000, 1, 1));
        assert_eq!(civil_from_days(59.0), (2000, 2, 29));
        assert_eq!(civil_from_days(9861.0), (2026, 12, 31));
        // April has no 31st: the date runs on into May, as Date.UTC has it.
        assert_eq!(
            civil_from_days(days_from_civil(2026, 4, 31) as f64),
            (2026, 5, 1)
        );
        for day in [0.0, 365.0, 366.0, 1460.0, 36524.0, 36525.0] {
            let (y, mo, d) = civil_from_days(day);
            assert_eq!(days_from_civil(y, mo, d) as f64, day);
        }
        assert_eq!(to_bcd(59.0), 89.0);
        assert_eq!(from_bcd(89.0), 59.0);
    }
}
