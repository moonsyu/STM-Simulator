//! R_RTC_* (rtc_api_t of FSP 6.6) of an FSP project, as r_rtc.c does them on the RA6E1 (no alarm 1, RCR1.PES 6-15).
//!
//! The calendar is the emulator's model, kept on the JavaScript side and reached through its registers (it goes on
//! across a reset); it has no scheduler of its own there: the alarm and periodic interrupts are timed here.

use super::*;

/// RTC periodic rates the RA6E1 has (RCR1.PES 6-15), in seconds: FSP's enum also lists 1 minute … 1 month for other RA
/// parts, which would make R_RTC_PeriodicIrqRateSet wait forever on this one.
const PERIODS: [f64; 10] = [
    1.0 / 256.0,
    1.0 / 128.0,
    1.0 / 64.0,
    1.0 / 32.0,
    1.0 / 16.0,
    1.0 / 8.0,
    1.0 / 4.0,
    1.0 / 2.0,
    1.0,
    2.0,
];
const LONG_PERIODS: [&str; 4] = ["1_MINUTE", "1_HOUR", "1_DAY", "1_MONTH"];
const DAYS: [f64; 12] = [
    31.0, 28.0, 31.0, 30.0, 31.0, 30.0, 31.0, 31.0, 30.0, 31.0, 30.0, 31.0,
];
#[derive(Default)]
pub struct Rtc {
    pub open: Cell<bool>,
    callback: RefCell<Rc<str>>,
    context: RefCell<Option<Value>>,
    pub clock_source: Cell<f64>,
    /// The priority and the interrupt number of the alarm, the periodic and the carry request.
    alarm: Cell<(f64, f64)>,
    periodic: Cell<(f64, f64)>,
    carry: Cell<f64>,
    /// The alarm and the periodic request are on, and the rate (RCR1.PES).
    pub alarm_on: Cell<bool>,
    pub periodic_on: Cell<bool>,
    rate: Cell<usize>,
    turn: Cell<u32>,
}
impl Rtc {
    pub fn turn(&self) -> u32 {
        let n = self.turn.get().wrapping_add(1);
        self.turn.set(n);
        n
    }
    fn off(&self) {
        self.alarm_on.set(false);
        self.periodic_on.set(false);
        self.turn();
    }
}
fn read(m: &Machine, off: u32) -> R<u32> {
    let args = [num(f64::from(off)), num(1.0)];
    abi::host_fn(m, "rtc.read", &args).map(|v| u32_of(&v))
}
fn write(m: &Machine, off: u32, value: u32, size: u32) -> R<()> {
    let args = [off, value, size].map(|v| num(f64::from(v)));
    abi::host_fn(m, "rtc.write", &args).map(|_| ())
}
/// `running`, `anchor`, `matched`, `alarmMatch` of the model (it is made when it is first asked).
fn ask(m: &Machine, what: &str) -> R<f64> {
    abi::host_fn(m, "rtc.ask", &[text(what)]).map(|v| number(&v))
}
/// Whether a calendar the program has used counts.
pub fn counts(m: &Machine) -> R<bool> {
    abi::host_fn(m, "rtc.running", &[]).map(|v| v.truthy())
}
fn bcd(n: f64) -> u32 {
    let n = n as u32;
    ((n / 10) << 4) | (n % 10)
}
fn from_bcd(v: u32) -> f64 {
    f64::from((v >> 4 & 15) * 10 + (v & 15))
}
/// r_rtc_set_clock_source: stop, software reset (the alarm registers), interrupts off, 24-hour mode.
fn initialize(m: &Machine) -> R<()> {
    write(m, 0x24, 0, 1)?;
    write(m, 0x24, 2, 1)?;
    write(m, 0x22, 0, 1)?;
    write(m, 0x24, 0x40, 1)
}
fn time_at(m: &Machine, ptr: &Value, function: &str) -> R<Rc<StructObj>> {
    let found = m
        .pointer_cell(ptr.clone(), &num(0.0))
        .and_then(|c| m.get(&c));
    match found {
        Ok(Value::Struct(s)) if matches!(&*s.ty, "rtc_time_t" | "tm") => Ok(s),
        Ok(Value::Struct(_)) => fail(format!(
            "{function}: rtc_time_t(struct tm) 구조체의 주소가 필요합니다."
        )),
        _ => fail(format!("{function}: 구조체의 주소가 필요합니다.")),
    }
}
fn get(s: &StructObj, key: &str) -> f64 {
    number(&member(s, key))
}
/// r_rtc_date_validate: the date of a 2000-2099 calendar (every fourth year a leap year), and tm_wday by Zeller.
fn check_date(m: &Machine, t: &StructObj) -> R<bool> {
    let (month, year, day) = (get(t, "tm_mon"), get(t, "tm_year"), get(t, "tm_mday"));
    if !(100.0..=199.0).contains(&year) || !(0.0..=11.0).contains(&month) {
        return Ok(false);
    }
    let days = if month == 1.0 && (year + 1900.0) % 4.0 == 0.0 {
        29.0
    } else {
        DAYS[month as usize]
    };
    if day < 1.0 || day > days {
        return Ok(false);
    }
    let (mut mon, mut y) = (month + 1.0, year + 1900.0);
    if mon < 3.0 {
        mon += 12.0;
        y -= 1.0;
    }
    let h = (day + (13.0 * (mon + 1.0) / 5.0).floor() + y + (y / 4.0).floor() - 15.0) % 7.0;
    set_field(m, t, "tm_wday", (h + 6.0) % 7.0)?;
    Ok(true)
}
fn within(v: f64, low: f64, high: f64) -> bool {
    !(v < low || v > high)
}
type Step = Rc<dyn Fn(&Rc<Machine>) -> R<()>>;
impl Fsp {
    /// Runs `step` every `us` from the calendar's anchor while this plan is the last one.
    fn rtc_every(
        self: &Rc<Self>,
        m: &Rc<Machine>,
        turn: u32,
        (anchor, us, k): (f64, f64, f64),
        step: Step,
    ) -> R<()> {
        let fsp = self.clone();
        let run = move |m: &Rc<Machine>| {
            if fsp.rtc.turn.get() != turn {
                return Ok(());
            }
            step(m)?;
            let anchor = ask(m, "anchor")?;
            fsp.rtc_every(m, turn, (anchor, us, k + 1.0), step.clone())
        };
        m.native_event((anchor + k * us) / 1000.0, Rc::new(run))
    }
    fn rtc_plan(self: &Rc<Self>, m: &Rc<Machine>) -> R<()> {
        let st = &self.rtc;
        let turn = st.turn();
        if ask(m, "running")? == 0.0 {
            return Ok(());
        }
        let plan = |us: f64, step: Step| -> R<()> {
            let anchor = ask(m, "anchor")?;
            let first = ((m.micro_time.get() - anchor) / us + 1e-9).floor() + 1.0;
            self.rtc_every(m, turn, (anchor, us, first), step)
        };
        // The alarm is planned first: at the same instant and priority its request comes before the periodic one's, as
        // the lower vector number (RTC_ALARM before RTC_PERIOD) is taken first.
        if st.alarm_on.get() {
            let fsp = self.clone();
            plan(
                1e6,
                Rc::new(move |m| {
                    let now = ask(m, "alarmMatch")? != 0.0;
                    if now && ask(m, "matched")? == 0.0 {
                        fsp.rtc_request(m, "RTC_ALARM", 0.0, fsp.rtc.alarm.get().0)?;
                    }
                    abi::host_fn(m, "rtc.matched", &[Value::Bool(now)]).map(|_| ())
                }),
            )?;
        }
        if st.periodic_on.get() {
            let fsp = self.clone();
            plan(
                PERIODS[st.rate.get()] * 1e6,
                Rc::new(move |m| fsp.rtc_request(m, "RTC_PERIOD", 2.0, fsp.rtc.periodic.get().0)),
            )?;
        }
        Ok(())
    }
    fn rtc_request(
        self: &Rc<Self>,
        m: &Rc<Machine>,
        irq: &str,
        event: f64,
        priority: f64,
    ) -> R<()> {
        let st = &self.rtc;
        self.lpm_request(irq);
        let name = st.callback.borrow().clone();
        if !st.open.get() || name.is_empty() {
            return Ok(());
        }
        let mut fields = vec![("event", num(event))];
        if let Some(context) = st.context.borrow().clone() {
            fields.push(("p_context", context));
        }
        self.queue_callback(
            m,
            irq,
            priority,
            "rtc_alarm_periodic_isr",
            &format!("RTC:{irq}"),
            name,
            "rtc_callback_args_t",
            fields,
        )
    }
    fn rtc_open(&self, m: &Machine, cfg: &Value, function: &str) -> R<f64> {
        let st = &self.rtc;
        if st.open.get() {
            return Ok(ALREADY_OPEN);
        }
        let cfg = struct_at(m, cfg, "rtc_cfg_t", function)?;
        let f = |key: &str| get(&cfg, key);
        let compare = f("freq_compare_value");
        if f("clock_source") == 1.0 && (compare <= 7.0 || compare >= 511.0) {
            return Ok(INVALID_ARGUMENT);
        }
        let p = &self.config["peripherals"]["RTC"];
        ask(m, "running")?;
        // RTC_CFG_OPEN_SET_CLOCK_SOURCE 1 (start time "simulation"): Open stops the counter and the program sets the
        // time.
        if p["start"] == "SIMULATION" {
            initialize(m)?;
        }
        st.open.set(true);
        *st.callback.borrow_mut() = Rc::from(p["callback"].as_str().unwrap_or(""));
        *st.context.borrow_mut() = None;
        st.clock_source.set(f("clock_source"));
        st.alarm.set((f("alarm_ipl"), f("alarm_irq")));
        st.periodic.set((f("periodic_ipl"), f("periodic_irq")));
        st.carry.set(f("carry_irq"));
        st.off();
        Ok(SUCCESS)
    }
    fn rtc_set_time(self: &Rc<Self>, m: &Rc<Machine>, t: &StructObj) -> R<f64> {
        let g = |key: &str| get(t, key);
        let (sec, min, hour) = (g("tm_sec"), g("tm_min"), g("tm_hour"));
        if !within(sec, 0.0, 59.0)
            || !within(min, 0.0, 59.0)
            || !within(hour, 0.0, 23.0)
            || !check_date(m, t)?
        {
            return Ok(INVALID_ARGUMENT);
        }
        // START 0, the counters (BCD), START 1: the second starts now.
        write(m, 0x24, read(m, 0x24)? & !1, 1)?;
        write(m, 0x02, bcd(sec), 1)?;
        write(m, 0x04, bcd(min), 1)?;
        write(m, 0x06, bcd(hour), 1)?;
        write(m, 0x08, g("tm_wday") as u32, 1)?;
        write(m, 0x0a, bcd(g("tm_mday")), 1)?;
        write(m, 0x0c, bcd(g("tm_mon") + 1.0), 1)?;
        write(m, 0x0e, bcd(g("tm_year") - 100.0), 2)?;
        write(m, 0x24, read(m, 0x24)? | 1, 1)?;
        if self.rtc.alarm_on.get() || self.rtc.periodic_on.get() {
            self.rtc_plan(m)?;
        }
        Ok(SUCCESS)
    }
    fn rtc_set_alarm(self: &Rc<Self>, m: &Rc<Machine>, ptr: &Value, function: &str) -> R<f64> {
        if self.rtc.alarm.get().1 < 0.0 {
            return Ok(IRQ_BSP_DISABLED);
        }
        let a = struct_at(m, ptr, "rtc_alarm_time_t", function)?;
        let Value::Struct(t) = member(&a, "time") else {
            return fail("구조체가 필요합니다.");
        };
        let on = |key: &str| get(&a, &format!("{key}_match")) != 0.0;
        let g = |key: &str| get(&t, &format!("tm_{key}"));
        let bad = |key: &str, low: f64, high: f64| on(key) && !within(g(key), low, high);
        if bad("sec", 0.0, 59.0) || bad("min", 0.0, 59.0) || bad("hour", 0.0, 23.0) {
            return Ok(INVALID_ARGUMENT);
        }
        if on("year") && on("mon") && on("mday") {
            if !check_date(m, &t)? {
                return Ok(INVALID_ARGUMENT);
            }
        } else {
            if bad("mon", 0.0, 11.0) || bad("year", 100.0, 199.0) {
                return Ok(INVALID_ARGUMENT);
            }
            let days = match (on("mon"), g("mon")) {
                (false, _) => 31.0,
                (true, 1.0) => 29.0,
                (true, month) => DAYS[month as usize],
            };
            let weekday = on("dayofweek") && !within(g("wday"), 0.0, 6.0);
            if bad("mday", 1.0, days) || weekday {
                return Ok(INVALID_ARGUMENT);
            }
        }
        // The alarm registers as r_rtc.c writes them (ENB b7 with the BCD value; RDAYAR 1 when off).
        let value = |key: &str, v: u32| if on(key) { v | 0x80 } else { 0 };
        write(m, 0x10, value("sec", bcd(g("sec"))), 1)?;
        write(m, 0x12, value("min", bcd(g("min"))), 1)?;
        write(m, 0x14, value("hour", bcd(g("hour"))), 1)?;
        write(m, 0x16, value("dayofweek", g("wday") as u32), 1)?;
        let day = if on("mday") { bcd(g("mday")) | 0x80 } else { 1 };
        write(m, 0x18, day, 1)?;
        write(m, 0x1a, value("mon", bcd(g("mon") + 1.0)), 1)?;
        let year = if on("year") {
            bcd(g("year") - 100.0)
        } else {
            0
        };
        write(m, 0x1c, year, 2)?;
        write(m, 0x1e, if on("year") { 0x80 } else { 0 }, 1)?;
        let now = Value::Bool(ask(m, "alarmMatch")? != 0.0);
        abi::host_fn(m, "rtc.matched", &[now])?;
        self.rtc.alarm_on.set(true);
        self.rtc_plan(m)?;
        Ok(SUCCESS)
    }
    fn rtc_get_alarm(&self, m: &Machine, ptr: &Value, function: &str) -> R<()> {
        let a = struct_at(m, ptr, "rtc_alarm_time_t", function)?;
        let Value::Struct(t) = member(&a, "time") else {
            return fail("구조체가 필요합니다.");
        };
        for (key, off, bits, add) in [
            ("tm_sec", 0x10, 0x7f, 0.0),
            ("tm_min", 0x12, 0x7f, 0.0),
            ("tm_hour", 0x14, 0x3f, 0.0),
            ("tm_mday", 0x18, 0x3f, 0.0),
            ("tm_wday", 0x16, 0x07, 0.0),
            ("tm_mon", 0x1a, 0x1f, -1.0),
            ("tm_year", 0x1c, 0xff, 100.0),
        ] {
            set_field(m, &t, key, from_bcd(read(m, off)? & bits) + add)?;
        }
        for (key, off) in [
            ("sec_match", 0x10),
            ("min_match", 0x12),
            ("hour_match", 0x14),
            ("dayofweek_match", 0x16),
            ("mday_match", 0x18),
            ("mon_match", 0x1a),
            ("year_match", 0x1e),
        ] {
            set_field(m, &a, key, f64::from(read(m, off)? >> 7 & 1))?;
        }
        Ok(())
    }
    pub fn rtc_call(
        self: &Rc<Self>,
        m: &Rc<Machine>,
        name: &str,
        args: &[Value],
    ) -> R<Option<Value>> {
        let action = name.strip_prefix("R_RTC_").unwrap_or("");
        let known = [
            "Open",
            "Close",
            "ClockSourceSet",
            "CalendarTimeSet",
            "CalendarTimeGet",
            "CalendarAlarmSet",
            "CalendarAlarmGet",
            "PeriodicIrqRateSet",
            "ErrorAdjustmentSet",
            "CallbackSet",
            "InfoGet",
        ];
        if action == "TimeCaptureSet" || action == "TimeCaptureGet" {
            return fail(format!("{name}: 내장 해석기는 RTC 시간 캡처를 실행하지 않습니다. ARM GCC 빌드로 실행하세요."));
        }
        if !known.contains(&action) {
            return Ok(None);
        }
        let a = |i: usize| arg(args, i);
        self.instance(m, &a(0), name, &RTC)?;
        if !self.enabled("RTC") {
            return fail(format!("{name}: Stacks에서 g_rtc0 (r_rtc)을 추가하세요."));
        }
        let st = &self.rtc;
        let given = a(1);
        if action == "Open" {
            return self.rtc_open(m, &given, name).map(|v| Some(num(v)));
        }
        if action == "CallbackSet" && !given.truthy() {
            return Ok(Some(num(ASSERTION)));
        }
        if !st.open.get() {
            return Ok(Some(num(NOT_OPEN)));
        }
        let answer = match action {
            "Close" => {
                write(m, 0x22, 0, 1)?;
                write(m, 0x24, read(m, 0x24)? & !1, 1)?;
                st.open.set(false);
                st.off();
                self.irq.drop_jobs("RTC:");
                SUCCESS
            }
            "ClockSourceSet" => {
                initialize(m)?;
                st.off();
                SUCCESS
            }
            "CalendarTimeSet" => self.rtc_set_time(m, &*time_at(m, &given, name)?)?,
            "CalendarTimeGet" => {
                if st.carry.get() < 0.0 {
                    return Ok(Some(num(IRQ_BSP_DISABLED)));
                }
                let t = time_at(m, &given, name)?;
                if let Value::Init(list) = abi::host_fn(m, "rtc.fields", &[])? {
                    let keys = [
                        "tm_sec", "tm_min", "tm_hour", "tm_wday", "tm_mday", "tm_mon", "tm_year",
                    ];
                    for (key, v) in keys.iter().zip(list.iter()) {
                        set_field(m, &t, key, number(v))?;
                    }
                }
                SUCCESS
            }
            "CalendarAlarmSet" => self.rtc_set_alarm(m, &given, name)?,
            "CalendarAlarmGet" => {
                self.rtc_get_alarm(m, &given, name)?;
                SUCCESS
            }
            "PeriodicIrqRateSet" => {
                if st.periodic.get().1 < 0.0 {
                    return Ok(Some(num(IRQ_BSP_DISABLED)));
                }
                let rate = number(&given);
                let Some(at) = (0..PERIODS.len()).find(|i| *i as f64 + 6.0 == rate) else {
                    let long = (0..4).find(|i| *i as f64 + 16.0 == rate);
                    let shown = long.map_or_else(
                        || crate::jsval::js_number(rate),
                        |i| format!("RTC_PERIODIC_IRQ_SELECT_{}", LONG_PERIODS[i]),
                    );
                    return fail(format!("{name}: {shown}: RA6E1의 RTC는 주기 인터럽트를 1/256초~2초만 냅니다(RCR1.PES 6~15). 실제 FSP는 이 값에서 끝없이 기다립니다. 1분 간격은 1초 주기를 세거나 알람으로 만드세요."));
                };
                let control = read(m, 0x22)? & 0x0f | (at as u32 + 6) << 4 | 4;
                write(m, 0x22, control, 1)?;
                st.periodic_on.set(true);
                st.rate.set(at);
                self.rtc_plan(m)?;
                SUCCESS
            }
            // r_rtc.c: only with the sub-clock; the value up to 0x3F, and automatic adjustment needs a period.
            "ErrorAdjustmentSet" => {
                if st.clock_source.get() != 0.0 {
                    return Ok(Some(num(UNSUPPORTED)));
                }
                let c = struct_at(m, &given, "rtc_error_adjustment_cfg_t", name)?;
                let no_period =
                    get(&c, "adjustment_mode") == 1.0 && get(&c, "adjustment_period") == 2.0;
                if no_period || get(&c, "adjustment_value") > 63.0 {
                    INVALID_ARGUMENT
                } else {
                    SUCCESS
                }
            }
            "InfoGet" => {
                let v = struct_at(m, &given, "rtc_info_t", name)?;
                set_field(m, &v, "clock_source", st.clock_source.get())?;
                set_field(m, &v, "status", ask(m, "running")?)?;
                SUCCESS
            }
            _ => {
                *st.callback.borrow_mut() = callback_name(m, &given)?;
                *st.context.borrow_mut() = Some(a(2)).filter(Value::is_pointer);
                SUCCESS
            }
        };
        Ok(Some(num(answer)))
    }
}
