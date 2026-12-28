//! R_WDT_* and R_IWDT_* of an FSP project (WDT: PCLKB / divider; IWDT: 15 kHz / divider).
//!
//! The settings are the Stacks' (they are OFS0 for an auto-started one; R_WDT_Open checks the cfg against them). The
//! counter runs down from timeout - 1; an underflow or a refresh outside the window resets the program (RSTSR1 WDTRF /
//! IWDTRF) or, with NMI, calls the callback from the NMI.

use super::*;
use crate::interp::exec::stop;
use crate::interp::Request;
use crate::raconfig;

const UNDERFLOW: u32 = 0x4000;
const REFRESH_ERROR: u32 = 0x8000;
#[derive(Clone, Copy, PartialEq)]
pub enum Dog {
    Wdt,
    Iwdt,
}
pub struct Wdt {
    pub dog: Dog,
    pub open: Cell<bool>,
    pub running: Cell<bool>,
    flags: Cell<u32>,
    turn: Cell<u32>,
    count: Cell<f64>,
    /// When the counter was at `count` (µs).
    since: Cell<f64>,
    timeout: Cell<f64>,
    divider: Cell<f64>,
    window: Cell<(f64, f64)>,
    resets: Cell<bool>,
    /// It does not count in Sleep.
    pub stops: Cell<bool>,
    /// It starts by itself (OFS0), or with the first refresh.
    auto: bool,
    callback: RefCell<Rc<str>>,
    context: RefCell<Option<Value>>,
}
impl Wdt {
    pub fn new(dog: Dog, config: &Json) -> Rc<Wdt> {
        let id = Wdt::name_of(dog);
        let p = &config["peripherals"][id];
        let (_, _, timeout, divider) = raconfig::wdt_info(id).unwrap_or_default();
        let n = |key: &str, other: f64| p[key].as_f64().unwrap_or(other);
        Rc::new(Wdt {
            dog,
            open: Cell::new(false),
            running: Cell::new(false),
            flags: Cell::new(0),
            turn: Cell::new(0),
            count: Cell::new(0.0),
            since: Cell::new(0.0),
            timeout: Cell::new(n("timeout", timeout)),
            divider: Cell::new(n("clockDiv", divider)),
            window: Cell::new((n("windowStart", 100.0), n("windowEnd", 0.0))),
            resets: Cell::new(p["reset"].as_str().is_none_or(|r| r == "RESET")),
            stops: Cell::new(p["stopInSleep"] == true),
            auto: dog == Dog::Iwdt || p["startMode"] == "AUTO",
            callback: RefCell::new(Rc::from(p["callback"].as_str().unwrap_or(""))),
            context: RefCell::default(),
        })
    }
    fn name_of(dog: Dog) -> &'static str {
        match dog {
            Dog::Wdt => "WDT",
            Dog::Iwdt => "IWDT",
        }
    }
    fn id(&self) -> &'static str {
        Wdt::name_of(self.dog)
    }
    fn turn(&self) -> u32 {
        let n = self.turn.get().wrapping_add(1);
        self.turn.set(n);
        n
    }
}
impl Fsp {
    pub fn dog(&self, dog: Dog) -> &Rc<Wdt> {
        &self.dogs[dog as usize]
    }
    fn dog_hz(&self, st: &Wdt) -> f64 {
        let source = match st.dog {
            Dog::Wdt => self.hz("pclkb"),
            Dog::Iwdt => raconfig::IWDT_HZ,
        };
        source / st.divider.get()
    }
    fn dog_counter(&self, m: &Machine, st: &Wdt) -> f64 {
        if !st.running.get() {
            return st.count.get();
        }
        let gone = (m.micro_time.get() - st.since.get()) * self.dog_hz(st) / 1e6;
        (st.count.get() - (gone + 1e-6).floor()).max(0.0)
    }
    /// The counter runs down from `count` from now on (a start, or the end of a low power mode that had stopped it).
    pub fn dog_count(self: &Rc<Self>, m: &Rc<Machine>, st: &Rc<Wdt>) -> R<()> {
        st.running.set(true);
        st.since.set(m.micro_time.get());
        let turn = st.turn();
        let end = st.since.get() + (st.count.get() + 1.0) / self.dog_hz(st) * 1e6;
        let (fsp, dog) = (self.clone(), st.clone());
        let run = move |m: &Rc<Machine>| {
            if dog.turn.get() != turn || !dog.running.get() {
                return Ok(());
            }
            let ms = dog.timeout.get() / fsp.dog_hz(&dog) * 1000.0;
            let why = format!(
                "{} ms 안에 R_{}_Refresh가 없었습니다",
                crate::interp::stdio::js_fixed(ms, 1),
                dog.id()
            );
            fsp.dog_expire(m, &dog, UNDERFLOW, &why)
        };
        m.native_event(end / 1000.0, Rc::new(run))
    }
    fn dog_start(self: &Rc<Self>, m: &Rc<Machine>, st: &Rc<Wdt>) -> R<()> {
        st.count.set(st.timeout.get() - 1.0);
        self.dog_count(m, st)
    }
    /// The watchdogs that start by themselves count from the program's start.
    pub fn start_dogs(self: &Rc<Self>, m: &Rc<Machine>) -> R<()> {
        for dog in [Dog::Iwdt, Dog::Wdt] {
            let p = &self.config["peripherals"][Wdt::name_of(dog)];
            if p["enabled"] == true && p["startMode"] == "AUTO" {
                self.dog_start(m, &self.dog(dog).clone())?;
            }
        }
        Ok(())
    }
    /// A low power mode stops the count clock: the counter keeps its value. Whether it was counting.
    pub fn dog_freeze(&self, m: &Machine, st: &Wdt) -> bool {
        if !st.running.get() {
            return false;
        }
        st.count.set(self.dog_counter(m, st));
        st.running.set(false);
        st.turn();
        true
    }
    /// The NMI (RSTIRQS 0): the BSP's NMI_Handler calls the driver's group callback, which calls the user's; above every
    /// interrupt priority, also with interrupts disabled.
    fn dog_nmi(self: &Rc<Self>, m: &Rc<Machine>, st: &Wdt) -> R<()> {
        let name = st.callback.borrow().clone();
        if name.is_empty() {
            return Ok(());
        }
        let context = st.context.borrow().clone();
        let fields = context.map(|c| ("p_context", c)).into_iter().collect();
        let key = format!("NMI:{}", st.id());
        let ty = "wdt_callback_args_t";
        self.queue_callback(m, "NMI", -2.0, "NMI_Handler", &key, name, ty, fields)
    }
    /// What a failed watchdog does: it stops with its flag set. With Reset output the reset is prepared here (the cause,
    /// the log entry, the guard against a reset loop) and done by the caller. Returns whether the program is to be reset.
    fn dog_fail(self: &Rc<Self>, m: &Rc<Machine>, st: &Wdt, flag: u32, why: &str) -> R<bool> {
        st.running.set(false);
        st.count.set(0.0);
        st.flags.set(st.flags.get() | flag);
        st.turn();
        if !st.resets.get() {
            if st.open.get() {
                self.dog_nmi(m, st)?;
            }
            return Ok(false);
        }
        // A watchdog that resets again and again within a few milliseconds would restart the program forever.
        let id = st.id();
        {
            let mut recent = self.dog_resets.borrow_mut();
            recent.push(m.micro_time.get());
            if recent.len() > 10 {
                recent.remove(0);
            }
            if recent.len() == 10 && recent[9] - recent[0] < 20000.0 {
                return fail(format!("[{id}] 워치독 리셋이 계속 반복됩니다({why}). Stacks의 g_{}0에서 Timeout·클록 분주를 키우거나 제때 R_{id}_Refresh를 부르세요.", id.to_lowercase()));
            }
        }
        self.reset_by(m, id)?;
        let text_ = format!(
            "[{id}] {why} — 워치독 리셋: 프로그램을 처음부터 다시 실행합니다(RSTSR1.{id}RF)."
        );
        abi::host_fn(m, "warn", &[text(&text_)])?;
        Ok(true)
    }
    fn dog_expire(self: &Rc<Self>, m: &Rc<Machine>, st: &Wdt, flag: u32, why: &str) -> R<()> {
        if self.dog_fail(m, st, flag, why)? {
            abi::host_fn(m, "restart", &[])?;
        }
        Ok(())
    }
    /// Why a refresh now is outside the refresh-permitted window.
    fn dog_outside(&self, m: &Machine, st: &Wdt) -> Option<String> {
        if !st.running.get() {
            return None;
        }
        let left = (self.dog_counter(m, st) + 1.0) / st.timeout.get() * 100.0;
        let (start, end) = st.window.get();
        // The end position itself is inside the window (1024 clocks, end 75 %: the counter value 0x2FF may still
        // refresh), as in the emulator model.
        let outside = left > start + 1e-9 || end > 0.0 && left < end - 1e-9;
        outside.then(|| {
            format!(
                "허용 창(남은 카운트 {}~{} %) 밖에서 R_{}_Refresh를 불렀습니다(남은 {} %)",
                crate::jsval::js_number(end),
                crate::jsval::js_number(start),
                st.id(),
                crate::interp::stdio::js_fixed(left, 1)
            )
        })
    }
    /// The watchdog a control pointer names, when the project has it.
    fn dog_of(&self, m: &Machine, name: &str, ptr: &Value) -> R<Rc<Wdt>> {
        let dog = if name.starts_with("R_WDT_") {
            Dog::Wdt
        } else {
            Dog::Iwdt
        };
        let (kind, driver) = match dog {
            Dog::Wdt => (&WDT, "r_wdt"),
            Dog::Iwdt => (&IWDT, "r_iwdt"),
        };
        let (channel, id) = (self.instance(m, ptr, name, kind)?, Wdt::name_of(dog));
        let lower = id.to_lowercase();
        if channel != 0 {
            return fail(format!(
                "{name}: Stacks의 g_{lower}0 제어 구조체 주소(&g_{lower}0_ctrl)를 넘기세요."
            ));
        }
        if !self.enabled(id) {
            return fail(format!(
                "{name}: Stacks에서 g_{lower}0 ({driver})을 추가하세요."
            ));
        }
        Ok(self.dog(dog).clone())
    }
    /// R_WDT_Refresh / R_IWDT_Refresh outside the window with Reset output: the program does not run past the call.
    pub fn bad_refresh(
        self: &Rc<Self>,
        m: &Rc<Machine>,
        name: &str,
        args: &[Value],
    ) -> R<Option<Run<Value>>> {
        let id = if name == "R_WDT_Refresh" {
            "WDT"
        } else {
            "IWDT"
        };
        if !self.enabled(id) {
            return Ok(None);
        }
        let st = self.dog_of(m, name, &arg(args, 0))?;
        if !st.open.get() || !st.resets.get() {
            return Ok(None);
        }
        let Some(why) = self.dog_outside(m, &st) else {
            return Ok(None);
        };
        let (fsp, m) = (self.clone(), m.clone());
        Ok(Some(Box::pin(async move {
            if fsp.dog_fail(&m, &st, REFRESH_ERROR, &why)? {
                stop(&m, Request::Reset).await;
            }
            Ok(Value::Undefined)
        })))
    }
    fn dog_refresh(self: &Rc<Self>, m: &Rc<Machine>, st: &Rc<Wdt>) -> R<()> {
        // With Reset output a refresh outside the window does not get here (bad_refresh); this is the NMI.
        match self.dog_outside(m, st) {
            Some(why) => self.dog_expire(m, st, REFRESH_ERROR, &why),
            None => self.dog_start(m, st),
        }
    }
    fn dog_open(self: &Rc<Self>, m: &Rc<Machine>, st: &Wdt, cfg: &Value, function: &str) -> R<f64> {
        if st.open.get() {
            return Ok(ALREADY_OPEN);
        }
        let id = st.id();
        let cfg = struct_at(m, cfg, "wdt_cfg_t", function)?;
        let f = |key: &str| number(&member(&cfg, key));
        let of = |list: &[f64], key: &str| list.get(f(key) as usize).copied();
        let (timeouts, dividers, ..) = raconfig::wdt_info(id).unwrap_or_default();
        let timeout = of(
            &[128.0, 512.0, 1024.0, 2048.0, 4096.0, 8192.0, 16384.0],
            "timeout",
        );
        let Some(timeout) = timeout.filter(|t| timeouts.contains(t)) else {
            return Ok(ASSERTION);
        };
        // Register-start mode takes the cfg (written to WDTCR at Open); auto-start keeps what OFS0 set at reset.
        // r_wdt.c parameter checking in register-start mode, with the cfg hal_data.c has (p_callback is the Stacks
        // callback, NULL with Reset output; WDT_CFG_REGISTER_START_NMI_SUPPORTED follows the Stacks setting): the NMI
        // needs the callback and the NMI support, a reset needs p_callback NULL.
        if !st.auto {
            let resets = f("reset_control") != 0.0;
            let wanted = if resets { "RESET" } else { "NMI" };
            if self.config["peripherals"][id]["reset"] != wanted {
                return Ok(ASSERTION);
            }
            let code = f("clock_division");
            let mut divisions = raconfig::WDT_DIVISION_CODE.iter();
            let divider = divisions
                .find(|(_, c)| f64::from(*c) == code)
                .and_then(|(d, _)| d.parse::<f64>().ok());
            let Some(divider) = divider.filter(|d| dividers.contains(d)) else {
                let list: Vec<String> = dividers
                    .iter()
                    .filter(|d| **d != 0.0)
                    .map(|d| format!("/{}", crate::jsval::js_number(*d)))
                    .collect();
                return fail(format!(
                    "{function}: {id}의 클록 분주는 {}입니다.",
                    list.join(" · ")
                ));
            };
            let start = of(&[25.0, 50.0, 75.0, 100.0], "window_start");
            let end = of(&[75.0, 50.0, 25.0, 0.0], "window_end");
            st.timeout.set(timeout);
            st.divider.set(divider);
            st.window
                .set((start.unwrap_or(f64::NAN), end.unwrap_or(f64::NAN)));
            st.resets.set(resets);
            st.stops.set(f("stop_control") != 0.0);
            if start.is_none() || end.is_none() {
                return Ok(ASSERTION);
            }
        }
        st.open.set(true);
        // An underflow before Open (auto-start, NMI): the status is set, and enabling the NMI in Open (NMIER) raises it.
        if !st.resets.get() && st.flags.get() != 0 {
            self.dog_nmi(m, st)?;
        }
        Ok(SUCCESS)
    }
    pub fn dog_call(
        self: &Rc<Self>,
        m: &Rc<Machine>,
        name: &str,
        args: &[Value],
    ) -> R<Option<Value>> {
        let action = name.rsplit('_').next().unwrap_or("");
        let known = [
            "Open",
            "Refresh",
            "StatusGet",
            "StatusClear",
            "CounterGet",
            "TimeoutGet",
            "CallbackSet",
        ];
        if !known.contains(&action) {
            return Ok(None);
        }
        let a = |i: usize| arg(args, i);
        let st = self.dog_of(m, name, &a(0))?;
        if action == "Open" {
            return self.dog_open(m, &st, &a(1), name).map(|v| Some(num(v)));
        }
        // CallbackSet: a NULL callback is an assertion (before the open state is looked at); the context is handed to
        // the callback.
        if action == "CallbackSet" && !a(1).truthy() {
            return Ok(Some(num(ASSERTION)));
        }
        if !st.open.get() {
            return Ok(Some(num(NOT_OPEN)));
        }
        // r_wdt.c: StatusGet and StatusClear need the NMI output.
        if action.starts_with("Status") && self.config["peripherals"][st.id()]["reset"] != "NMI" {
            return Ok(Some(num(UNSUPPORTED)));
        }
        match action {
            "Refresh" => self.dog_refresh(m, &st)?,
            "StatusGet" => out(m, &a(1), f64::from(st.flags.get() >> 14), name)?,
            "StatusClear" => {
                let cleared = (u32_of(&a(1)) & 3) << 14;
                st.flags.set(st.flags.get() & !cleared);
            }
            "CounterGet" => out(m, &a(1), self.dog_counter(m, &st), name)?,
            "TimeoutGet" => {
                let v = struct_at(m, &a(1), "wdt_timeout_values_t", name)?;
                set_field(m, &v, "clock_frequency_hz", self.dog_hz(&st).floor())?;
                set_field(m, &v, "timeout_clocks", st.timeout.get())?;
            }
            _ => {
                *st.callback.borrow_mut() = callback_name(m, &a(1))?;
                *st.context.borrow_mut() = Some(a(2)).filter(Value::is_pointer);
            }
        }
        Ok(Some(num(SUCCESS)))
    }
}
