//! The low power modes of an FSP project (r_lpm): what the emulator does with the registers r_lpm.c writes
//! (`emu/ra6e1/lpm.rs`), here on the adapter's own state. The run log entries are worded on the JavaScript side
//! (`src/ra-lpm.js`, which the emulator uses too): it is given the names of the sources and the reasons.

use super::irq::Job;
use super::timer::Timer;
use super::wdt::{Dog, Wdt};
use super::*;
use crate::interp::exec::stop;
use crate::interp::Request;
use crate::raconfig;

const INVALID_MODE: f64 = 5.0;
const WUPEN_MASK: u64 = 0x7_fb0d_ffff;
const DPSIER_MASK: u32 = 0x0d1f_dff3;
const DPSIEGR_MASK: u32 = 0x0013_dff3;

#[derive(Clone, Copy, PartialEq)]
pub enum Mode {
    Sleep,
    Standby,
    Deep,
}
impl Mode {
    fn name(self) -> &'static str {
        match self {
            Mode::Sleep => "SLEEP",
            Mode::Standby => "STANDBY",
            Mode::Deep => "DEEP",
        }
    }
}
enum Frozen {
    Dog(Rc<Wdt>),
    Timer(Rc<Timer>),
}
/// The mode the program is in now.
struct Low {
    id: u32,
    mode: Mode,
    priority: f64,
    since: f64,
    frozen: Vec<Frozen>,
    deferred: Vec<Job>,
    /// The cancel source that ended Deep Software Standby.
    cancel: Option<&'static str>,
    rtc_stopped: bool,
}
/// What r_lpm leaves in the registers (SBYCR.SSBY, WUPEN, DPSBYCR, DPSIER, DPSIEGR; `set` once a mode was configured
/// since the program started).
#[derive(Clone, Copy)]
struct Registers {
    set: bool,
    ssby: bool,
    wupen: u64,
    dpsby: bool,
    deepcut: u32,
    iokeep: bool,
    dpsier: u32,
    dpsiegr: u32,
}
pub struct Lpm {
    open: Cell<bool>,
    regs: Cell<Registers>,
    low: RefCell<Option<Low>>,
    entered: Cell<u32>,
}
impl Default for Lpm {
    fn default() -> Lpm {
        Lpm {
            open: Cell::new(false),
            regs: Cell::new(Registers {
                set: false,
                ssby: false,
                wupen: 0,
                dpsby: false,
                deepcut: 1,
                iokeep: false,
                dpsier: 0,
                dpsiegr: 0,
            }),
            low: RefCell::default(),
            entered: Cell::new(0),
        }
    }
}
/// The Software Standby wake source (a WUPEN name) an interrupt belongs to: none cannot end Software Standby.
fn wake_source(irq: &str, key: &str) -> Option<String> {
    if let Some(n) = irq.strip_prefix("ICU_IRQ") {
        return Some(format!("IRQ{n}"));
    }
    let name = match irq {
        "RTC_ALARM" => "RTCALM",
        "RTC_PERIOD" => "RTCPRD",
        "AGT1_INT" => "AGT1UD",
        "AGT3_INT" => "AGT3UD",
        "NMI" if key == "NMI:IWDT" => "IWDT",
        _ => return None,
    };
    Some(name.into())
}
/// The sources whose bits are set, in bit order.
fn names(bits: &'static [(String, u32)], mask: u64) -> Vec<&'static str> {
    let mut on: Vec<&(String, u32)> = bits.iter().filter(|(_, b)| mask >> b & 1 != 0).collect();
    on.sort_by_key(|(_, b)| *b);
    on.into_iter().map(|(name, _)| name.as_str()).collect()
}
fn cancel_bit(name: &str) -> Option<(&'static str, u32)> {
    let mut bits = raconfig::LPM_CANCEL_BITS.iter();
    bits.find(|(n, _)| n == name).map(|(n, b)| (n.as_str(), *b))
}
/// The configured sources of a mode, whether one of them can end it now, and why the others cannot.
#[derive(Default)]
struct Sources {
    labels: Vec<&'static str>,
    reasons: Vec<(&'static str, &'static str)>,
    ok: bool,
}
impl Sources {
    fn say(&mut self, name: &'static str, why: &'static str) {
        self.labels.push(name);
        if why.is_empty() {
            self.ok = true;
        } else {
            self.reasons.push((name, why));
        }
    }
}
fn unless(ok: bool, why: &'static str) -> &'static str {
    if ok {
        ""
    } else {
        why
    }
}
impl Lpm {
    /// The mode the program is in, and the priority that ran when it was entered.
    pub fn now(&self) -> Option<(Mode, f64)> {
        self.low.borrow().as_ref().map(|l| (l.mode, l.priority))
    }
    /// Whether a mode was configured: a bare __WFI() enters it as well (LPM_CFG_STANDBY_LIMIT 0: SBYCR.SSBY stays set
    /// after Open).
    pub fn configured(&self) -> bool {
        self.regs.get().set
    }
    /// Whether an interrupt request ends Software Standby: its source's bit in WUPEN / WUPEN1.
    pub fn wakes(&self, irq: &str, key: &str) -> bool {
        let Some(name) = wake_source(irq, key) else {
            return false;
        };
        let mut bits = raconfig::LPM_WAKE_BITS.iter();
        bits.find(|(n, _)| *n == name)
            .is_some_and(|(_, b)| self.regs.get().wupen >> b & 1 != 0)
    }
    /// A request of a stopped module is kept for the wake-up (once).
    pub fn defer(&self, job: Job) {
        if let Some(low) = &mut *self.low.borrow_mut() {
            if !low.deferred.iter().any(|j| j.key == job.key) {
                low.deferred.push(job);
            }
        }
    }
    fn frozen(&self, timer: &Rc<Timer>) -> bool {
        let low = self.low.borrow();
        low.as_ref().is_some_and(|l| {
            let mut all = l.frozen.iter();
            all.any(|f| matches!(f, Frozen::Timer(t) if Rc::ptr_eq(t, timer)))
        })
    }
    fn is_in(&self, id: u32) -> bool {
        self.low.borrow().as_ref().is_some_and(|l| l.id == id)
    }
    /// After a reset other than the pin's: what keeps its value.
    pub fn inherit(&self, old: &Lpm) -> bool {
        let (was, mut regs) = (old.regs.get(), self.regs.get());
        regs.dpsby = was.dpsby;
        regs.deepcut = was.deepcut;
        regs.iokeep = was.iokeep;
        regs.dpsier = was.dpsier;
        regs.dpsiegr = was.dpsiegr;
        self.regs.set(regs);
        // Whether the RTC was stopped for the mode (LOCO without its supply).
        old.rtc_stopped()
    }
    pub fn rtc_stopped(&self) -> bool {
        self.low.borrow().as_ref().is_some_and(|l| l.rtc_stopped)
    }
}
impl Fsp {
    /// r_lpm_configure: the checks of r_lpm_mcu_specific_low_power_check in their order, then SBYCR, WUPEN / WUPEN1,
    /// DPSIER, DPSIEGR and DPSBYCR (which every configure writes: a mode other than Deep Software Standby clears IOKEEP).
    fn lpm_configure(self: &Rc<Self>, m: &Rc<Machine>, cfg: &Value, function: &str) -> R<f64> {
        if !cfg.truthy() {
            return Ok(ASSERTION);
        }
        let cfg = struct_at(m, cfg, "lpm_cfg_t", function)?;
        let f = |key: &str| u32_of(&member(&cfg, key));
        let mode = f("low_power_mode");
        if mode == 1 {
            return Ok(UNSUPPORTED); // LPM_MODE_DEEP_SLEEP: BSP_FEATURE_LPM_HAS_DEEP_SLEEP 0
        }
        let (source, edge) = (
            f("deep_standby_cancel_source"),
            f("deep_standby_cancel_edge"),
        );
        let high = f("fsp_interp_wake_sources_high");
        let wupen = u64::from(high) << 32 | u64::from(f("standby_wake_sources"));
        let mut regs = self.lpm.regs.get();
        let deep = mode == 4;
        if mode != 0 {
            if mode == 3 {
                return fail(format!("{function}: 내장 해석기는 Snooze 모드(LPM_MODE_STANDBY_SNOOZE)를 실행하지 않습니다. Sleep · Software Standby · Deep Software Standby를 쓰거나 ARM GCC 빌드로 실행하세요."));
            }
            let wrong = source & !DPSIER_MASK | edge & !DPSIEGR_MASK | edge & !source;
            if deep && wrong != 0 || wupen & !WUPEN_MASK != 0 {
                return Ok(INVALID_MODE);
            }
            if deep {
                regs.dpsier = source;
                regs.dpsiegr = edge;
            }
            regs.wupen = wupen;
        }
        regs.set = true;
        regs.ssby = mode != 0;
        regs.dpsby = deep;
        regs.deepcut = if deep { f("power_supply_state") & 3 } else { 0 };
        regs.iokeep = deep && f("io_port_state") & 1 != 0;
        self.lpm.regs.set(regs);
        if !regs.iokeep {
            self.release_pins(m)?;
        }
        Ok(SUCCESS)
    }
    /// An RTC or AGT request at its instant, whether or not an interrupt is set up for it: an enabled cancel source ends
    /// Deep Software Standby.
    pub fn lpm_request(&self, irq: &str) {
        let name = match irq {
            "RTC_ALARM" => "RTC_ALARM",
            "RTC_PERIOD" => "RTC_INTERVAL",
            "AGT1_INT" => "AGT1",
            "AGT3_INT" => "AGT3",
            _ => return,
        };
        if let Some(low) = &mut *self.lpm.low.borrow_mut() {
            if low.mode == Mode::Deep && low.cancel.is_none() {
                let on = |b: u32| self.lpm.regs.get().dpsier >> b & 1 != 0;
                low.cancel = cancel_bit(name).filter(|(_, b)| on(*b)).map(|(n, _)| n);
            }
        }
    }
    /// What stops in a mode (as the emulator's freeze): a watchdog with its stop control in Sleep; in Software Standby
    /// the WDT, the GPT timers and an AGT counting PCLKB; in Deep Software Standby also the IWDT, an AGT unless it counts
    /// LOCO with DEEPCUT 0, and an RTC on LOCO without the LOCO supply (DEEPCUT 1 or 3).
    fn lpm_freeze(&self, m: &Machine, mode: Mode) -> R<(Vec<Frozen>, bool)> {
        let regs = self.lpm.regs.get();
        let mut frozen = Vec::new();
        for dog in [Dog::Wdt, Dog::Iwdt] {
            let st = self.dog(dog);
            let stops =
                st.stops.get() || mode == Mode::Deep || dog == Dog::Wdt && mode != Mode::Sleep;
            if stops && self.dog_freeze(m, st) {
                frozen.push(Frozen::Dog(st.clone()));
            }
        }
        if mode == Mode::Sleep {
            return Ok((frozen, false));
        }
        let timers = self.timers.borrow().clone();
        for st in timers {
            let on = st.low_speed.get() && (mode == Mode::Standby || regs.deepcut == 0);
            if st.open.get() && st.running.get() && !on {
                self.timer_stop(m, &st)?;
                frozen.push(Frozen::Timer(st));
            }
        }
        let loco = if self.rtc.open.get() {
            self.rtc.clock_source.get() == 1.0
        } else {
            self.config["peripherals"]["RTC"]["clockSource"] != "SUBCLOCK"
        };
        let stopped = mode == Mode::Deep
            && regs.deepcut != 0
            && self.enabled("RTC")
            && rtc::counts(m)?
            && loco;
        if stopped {
            self.rtc.turn();
            abi::host_fn(m, "rtc.stop", &[])?;
        }
        Ok((frozen, stopped))
    }
    fn lpm_thaw(self: &Rc<Self>, m: &Rc<Machine>, frozen: Vec<Frozen>) -> R<()> {
        for what in frozen {
            match what {
                Frozen::Dog(st) => self.dog_count(m, &st)?,
                Frozen::Timer(st) => self.timer_start(m, &st)?,
            }
        }
        Ok(())
    }
    /// The configured sources of a mode, and whether one of them can end it now (else why not).
    fn lpm_sources(&self, m: &Machine, mode: Mode) -> R<Sources> {
        let regs = self.lpm.regs.get();
        let mut all = Sources::default();
        let counts = rtc::counts(m)?;
        let rtc_on = |on: &Cell<bool>| self.rtc.open.get() && on.get() && counts;
        let (alarm, interval) = (rtc_on(&self.rtc.alarm_on), rtc_on(&self.rtc.periodic_on));
        let agt = |name: &str, needs_irq: bool| {
            let channel = name[3..4].parse().unwrap_or(0);
            let timers = self.timers.borrow();
            let st = timers.iter().find(|t| !t.gpt && t.channel == channel);
            match st {
                Some(st) if self.lpm.frozen(st) => "STOPPED",
                Some(st) if st.open.get() && st.running.get() => {
                    unless(!needs_irq || !st.callback.borrow().is_empty(), "OFF")
                }
                _ => "IDLE",
            }
        };
        let counting = |dog: Dog| self.dog(dog).running.get();
        if mode == Mode::Sleep {
            // An interrupt enabled in the NVIC: r_icu enables its interrupt at ExternalIrqEnable, r_rtc when the alarm
            // or the periodic request is set up (Open alone enables none), the other drivers at Open.
            let timers = self.timers.borrow();
            let timed = timers
                .iter()
                .any(|t| t.open.get() && !t.callback.borrow().is_empty());
            let rtc = &self.rtc;
            all.ok = timed
                || self.any_icu_on()
                || rtc.open.get() && (rtc.alarm_on.get() || rtc.periodic_on.get())
                || self.uarts.borrow().iter().any(|u| u.open.get())
                || self.adc.open.get() && !self.adc.callback.borrow().is_empty()
                || self.any_master_open()
                || self.any_spi_open()
                || counting(Dog::Wdt)
                || counting(Dog::Iwdt);
            if !all.ok {
                all.reasons.push(("", "켜진 인터럽트가 없습니다"));
            }
            return Ok(all);
        }
        if mode == Mode::Standby {
            for name in names(&raconfig::LPM_WAKE_BITS, regs.wupen) {
                let channel = name.strip_prefix("IRQ").and_then(|n| n.parse().ok());
                let why = match (name, channel) {
                    (_, Some(channel)) => {
                        let icu = self.icu(channel);
                        unless(icu.open.get() && icu.enabled.get(), "OFF")
                    }
                    ("RTCALM", _) => unless(alarm, "OFF"),
                    ("RTCPRD", _) => unless(interval, "OFF"),
                    ("AGT1UD" | "AGT3UD", _) => agt(name, true),
                    ("IWDT", _) => unless(counting(Dog::Iwdt), "IDLE"),
                    _ => "UNMODELLED",
                };
                all.say(name, why);
            }
            all.ok |= counting(Dog::Iwdt);
        } else {
            let stopped = self.lpm.rtc_stopped();
            let rtc = |on: bool| {
                if stopped {
                    "STOPPED"
                } else {
                    unless(on, "OFF")
                }
            };
            for name in names(&raconfig::LPM_CANCEL_BITS, u64::from(regs.dpsier)) {
                let channel = name.strip_prefix("IRQ").and_then(|n| n.parse().ok());
                let why = match (name, channel) {
                    (_, Some(channel)) => unless(raconfig::ds_pin(channel).is_some(), "NO_PIN"),
                    ("RTC_ALARM", _) => rtc(alarm),
                    ("RTC_INTERVAL", _) => rtc(interval),
                    ("AGT1" | "AGT3", _) => agt(name, false),
                    _ => "UNMODELLED",
                };
                all.say(name, why);
            }
        }
        if all.labels.is_empty() {
            all.reasons.push(("", "설정된 소스가 없습니다"));
        }
        Ok(all)
    }
    /// Sleep or Software Standby ends with interrupt request `irq`: the stopped modules go on, and their requests
    /// follow.
    pub fn lpm_wake(self: &Rc<Self>, m: &Rc<Machine>, irq: &str) -> R<Vec<Job>> {
        let Some(low) = self.lpm.low.borrow_mut().take() else {
            return Ok(Vec::new());
        };
        self.lpm_thaw(m, low.frozen)?;
        let us = m.micro_time.get() - low.since;
        let args = [
            text(low.mode.name()),
            text(irq),
            num(us),
            Value::Bool(false),
        ];
        abi::host_fn(m, "lpm.wake", &args)?;
        Ok(low.deferred)
    }
    /// The program executes WFI (R_LPM_LowPowerModeEnter, or a bare __WFI() once a mode is set): the CPU stops,
    /// simulated time goes on. Sleep and Software Standby end in `queue` with the first request that reaches the core;
    /// Deep Software Standby ends with a cancel request — an IRQn-DS pin edge seen here, the RTC or AGT request
    /// (lpm_request) — and resets the program: RSTSR0.DPSRSTF, and with IOKEEP the pins as they are.
    pub async fn low_power(self: &Rc<Self>, m: &Rc<Machine>, function: &str) -> R<()> {
        if m.atomic.get() != 0.0 {
            return fail(format!("{function}: 이 위치에서는 기다릴 수 없습니다."));
        }
        let regs = self.lpm.regs.get();
        let mode = match (regs.ssby, regs.dpsby) {
            (false, _) => Mode::Sleep,
            (true, false) => Mode::Standby,
            (true, true) => Mode::Deep,
        };
        // The core's WFI rule, in thread mode and in an interrupt callback (handler mode) alike: only a request above
        // the priority that is running wakes it (interrupts disabled or not), and one that is already waiting keeps the
        // core from stopping at all — in every mode, Deep Software Standby too.
        let priority = self.irq.level();
        // (an IRQ pin edge seen while interrupts are disabled is still with the runtime: it is a request too)
        abi::host_fn(m, "pins.flush", &[])?;
        if self.irq.waits_above(priority) {
            return Ok(());
        }
        let id = self.lpm.entered.get().wrapping_add(1);
        self.lpm.entered.set(id);
        let since = m.micro_time.get();
        *self.lpm.low.borrow_mut() = Some(Low {
            id,
            mode,
            priority,
            since,
            frozen: Vec::new(),
            deferred: Vec::new(),
            cancel: None,
            rtc_stopped: false,
        });
        let (frozen, stopped) = self.lpm_freeze(m, mode)?;
        if let Some(low) = &mut *self.lpm.low.borrow_mut() {
            low.frozen = frozen;
            low.rtc_stopped = stopped;
        }
        let all = self.lpm_sources(m, mode)?;
        let labels = all.labels.iter().map(|name| text(name)).collect();
        let args = [
            text(mode.name()),
            num(since),
            Value::Init(Rc::new(labels)),
            num(f64::from(regs.deepcut)),
            Value::Bool(regs.iokeep),
        ];
        abi::host_fn(m, "lpm.enter", &args)?;
        if !all.ok {
            let mut args = vec![text(mode.name())];
            for (name, why) in &all.reasons {
                args.push(text(name));
                args.push(text(why));
            }
            abi::host_fn(m, "lpm.stuck", &args)?;
        }
        if mode != Mode::Deep {
            while self.lpm.is_in(id) {
                stop(m, Request::Wait(0.1)).await;
            }
            return Ok(());
        }
        // The IRQn-DS pins that can end the mode: the name, the pin, the edge, the level now.
        let mut pins = Vec::new();
        for name in names(&raconfig::LPM_CANCEL_BITS, u64::from(regs.dpsier)) {
            let channel: Option<u32> = name.strip_prefix("IRQ").and_then(|n| n.parse().ok());
            if let Some((channel, pin)) = channel.and_then(|ch| Some((ch, raconfig::ds_pin(ch)?))) {
                let rising = regs.dpsiegr >> channel & 1 != 0;
                pins.push((name, pin, rising, level(m, pin)?));
            }
        }
        let cancel = loop {
            let found = self.lpm.low.borrow().as_ref().and_then(|l| l.cancel);
            if let Some(name) = found {
                break name;
            }
            stop(m, Request::Wait(0.1)).await;
            for (name, pin, rising, was) in &mut pins {
                let now = level(m, pin)?;
                if now == std::mem::replace(was, now) || now != *rising {
                    continue;
                }
                if let Some(low) = &mut *self.lpm.low.borrow_mut() {
                    low.cancel = Some(name);
                }
                break;
            }
        };
        // DPSIFR: the flag of what cancelled the mode (r_lpm cleared the flags before the WFI).
        self.dpsifr
            .set(cancel_bit(cancel).map_or(0, |(_, bit)| 1 << bit));
        self.ports.hold.set(regs.iokeep);
        abi::host_fn(m, "pins.hold", &[Value::Bool(regs.iokeep)])?;
        let args = [
            text(mode.name()),
            text(cancel),
            num(m.micro_time.get() - since),
            Value::Bool(regs.iokeep),
        ];
        abi::host_fn(m, "lpm.wake", &args)?;
        self.reset_by(m, "DEEP_STANDBY")?;
        stop(m, Request::Reset).await;
        Ok(())
    }
    /// R_LPM_* (lpm_api_t), with the checks of r_lpm.c in their order (LPM_CFG_PARAM_CHECKING_ENABLE 1). Open and
    /// LowPowerReconfigure save p_cfg and then configure: a refused configuration leaves the registers as they were.
    pub fn lpm_call(
        self: &Rc<Self>,
        m: &Rc<Machine>,
        name: &str,
        args: &[Value],
    ) -> R<Option<Value>> {
        let action = name.strip_prefix("R_LPM_").unwrap_or("");
        let a = |i: usize| arg(args, i);
        if action == "IoKeepClear" {
            // The control structure is not used (FSP_PARAMETER_NOT_USED): NULL is fine, as in the FSP examples.
            let mut regs = self.lpm.regs.get();
            regs.iokeep = false;
            self.lpm.regs.set(regs);
            self.release_pins(m)?;
            return Ok(Some(num(SUCCESS)));
        }
        if !["Open", "LowPowerReconfigure", "Close"].contains(&action) {
            return Ok(None);
        }
        if !a(0).truthy() {
            return Ok(Some(num(ASSERTION)));
        }
        self.instance(m, &a(0), name, &LPM)?;
        let open = &self.lpm.open;
        let answer = match action {
            "Open" if open.get() => ALREADY_OPEN,
            "Open" => {
                let err = self.lpm_configure(m, &a(1), name)?;
                open.set(err == SUCCESS);
                err
            }
            _ if !open.get() => NOT_OPEN,
            "Close" => {
                open.set(false);
                SUCCESS
            }
            _ => self.lpm_configure(m, &a(1), name)?,
        };
        Ok(Some(num(answer)))
    }
    pub fn lpm_is_open(&self) -> bool {
        self.lpm.open.get()
    }
}
fn level(m: &Machine, pin: &str) -> R<bool> {
    abi::host_fn(m, "pin.level", &[text(pin)]).map(|v| v.truthy())
}
