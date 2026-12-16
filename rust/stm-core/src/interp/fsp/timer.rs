//! R_GPT_* (saw-wave PWM, periodic) and R_AGT_* (periodic) of an FSP project: a cycle end every period while counting.

use super::*;

#[derive(Default)]
pub struct Timer {
    pub gpt: bool,
    pub channel: u32,
    pub open: Cell<bool>,
    pub running: Cell<bool>,
    /// An AGT that counts LOCO: it goes on in the low power modes.
    pub low_speed: Cell<bool>,
    mode: Cell<f64>,
    period: Cell<f64>,
    duty: Cell<[f64; 2]>,
    hz: Cell<f64>,
    ipl: Cell<f64>,
    pub callback: RefCell<Rc<str>>,
    /// The counter of a stopped timer; when the running cycle ends (µs).
    counter: Cell<f64>,
    next: Cell<f64>,
    /// A period set while counting, for the next overflow.
    new_period: Cell<Option<f64>>,
    generation: Cell<u32>,
    pins: RefCell<[Option<String>; 2]>,
}
impl Timer {
    fn period_us(&self) -> f64 {
        self.period.get() / self.hz.get() * 1e6
    }
    fn count(&self, m: &Machine) -> f64 {
        if !self.running.get() {
            return self.counter.get();
        }
        let start = self.next.get() - self.period_us();
        let c = ((m.micro_time.get() - start) * self.hz.get() / 1e6).floor();
        c.min(self.period.get() - 1.0).max(0.0)
    }
    fn turn(&self) -> u32 {
        let n = self.generation.get().wrapping_add(1);
        self.generation.set(n);
        n
    }
}
impl Fsp {
    pub fn timer(&self, gpt: bool, channel: u32) -> Rc<Timer> {
        let mut list = self.timers.borrow_mut();
        if let Some(t) = list.iter().find(|t| t.gpt == gpt && t.channel == channel) {
            return t.clone();
        }
        let timer = Rc::new(Timer {
            gpt,
            channel,
            ..Timer::default()
        });
        list.push(timer.clone());
        timer
    }
    fn timer_open(&self, m: &Machine, st: &Timer, cfg: &Value, function: &str) -> R<f64> {
        if st.open.get() {
            return Ok(ALREADY_OPEN);
        }
        let cfg = struct_at(m, cfg, "timer_cfg_t", function)?;
        let f = |key: &str| number(&member(&cfg, key));
        let stacks = if st.gpt { "gpts" } else { "agts" };
        let loco = !st.gpt && self.stack(stacks, st.channel)["counts"]["source"] == "LOCO";
        let source = if st.gpt {
            self.hz("pclkd")
        } else if loco {
            32768.0
        } else {
            self.hz("pclkb")
        };
        let unsigned = |key: &str| f64::from(u32_of(&member(&cfg, key)));
        st.open.set(true);
        st.low_speed.set(loco);
        st.running.set(false);
        st.mode.set(f("mode"));
        st.period.set(unsigned("period_counts"));
        st.duty.set([unsigned("duty_cycle_counts"); 2]);
        st.hz.set(source / 2f64.powf(f("source_div")));
        st.ipl.set(f("cycle_end_ipl"));
        *st.callback.borrow_mut() = if f("cycle_end_ipl") == 255.0 {
            Rc::from("")
        } else {
            self.callback_of(stacks, st.channel)
        };
        st.counter.set(0.0);
        st.turn();
        if st.gpt {
            *st.pins.borrow_mut() =
                ["A", "B"].map(|k| self.pin_for(&format!("GPT{}_GTIOC{k}", st.channel)));
        }
        if st.period.get() <= 0.0 {
            return fail(format!("{function}: period_counts는 1 이상입니다."));
        }
        Ok(SUCCESS)
    }
    pub fn timer_start(self: &Rc<Self>, m: &Rc<Machine>, st: &Rc<Timer>) -> R<()> {
        st.running.set(true);
        let turn = st.turn();
        let left = 1.0 - st.counter.get() / st.period.get();
        st.next.set(m.micro_time.get() + st.period_us() * left);
        st.counter.set(0.0);
        self.timer_plan(m, st, turn)?;
        self.drive(m, st)
    }
    fn timer_plan(self: &Rc<Self>, m: &Rc<Machine>, st: &Rc<Timer>, turn: u32) -> R<()> {
        let (fsp, timer) = (self.clone(), st.clone());
        let run = move |m: &Rc<Machine>| fsp.timer_end(m, &timer, turn);
        m.native_event(st.next.get() / 1000.0, Rc::new(run))
    }
    /// The end of a cycle.
    fn timer_end(self: &Rc<Self>, m: &Rc<Machine>, st: &Rc<Timer>, turn: u32) -> R<()> {
        if st.generation.get() != turn || !st.running.get() {
            return Ok(());
        }
        let (event, isr) = if st.gpt {
            (
                format!("GPT{}_COUNTER_OVERFLOW", st.channel),
                "gpt_counter_overflow_isr",
            )
        } else {
            (format!("AGT{}_INT", st.channel), "agt_int_isr")
        };
        if !st.gpt {
            self.lpm_request(&event);
        }
        self.event(
            m,
            &event,
            Some(&|cpu| {
                let name = st.callback.borrow().clone();
                if !cpu || name.is_empty() {
                    return Ok(());
                }
                let fields = vec![("event", num(0.0))];
                self.queue_callback(
                    m,
                    &event,
                    st.ipl.get(),
                    isr,
                    &event,
                    name,
                    "timer_callback_args_t",
                    fields,
                )
            }),
        )?;
        if st.mode.get() == 1.0 {
            st.running.set(false);
            return self.drive(m, st);
        }
        // A period set while counting (buffered, GTPBR / AGT reload) takes over at this overflow.
        if let Some(period) = st.new_period.take() {
            st.period.set(period);
            st.duty.set(st.duty.get().map(|d| d.min(period)));
            self.drive(m, st)?;
        }
        st.next.set(st.next.get() + st.period_us());
        self.timer_plan(m, st, turn)
    }
    pub fn timer_stop(&self, m: &Machine, st: &Timer) -> R<()> {
        if st.running.get() {
            st.counter.set(st.count(m));
        }
        st.running.set(false);
        st.turn();
        self.drive(m, st)
    }
    /// Saw-wave PWM on the GTIOC pins: high from the cycle start for duty counts (0 % low, 100 % high), the stop level
    /// (low) while stopped.
    fn drive(&self, m: &Machine, st: &Timer) -> R<()> {
        // I/O hold (IOKEEP): the pins stay as they are; release_pins applies the outputs of the timers when the hold
        // ends.
        if !st.gpt || st.mode.get() != 2.0 || self.ports.hold.get() {
            return Ok(());
        }
        for (pin, duty) in st.pins.borrow().iter().zip(st.duty.get()) {
            let Some(pin) = pin else {
                continue;
            };
            if !ports::is_output(m, pin)? {
                warn_once(m, &format!("gtioc:{pin}"), &format!("{pin}: GPT{} 출력 핀이 아직 설정되지 않았습니다. R_IOPORT_Open으로 Pins 설정을 먼저 적용하세요.", st.channel))?;
                continue;
            }
            let part = if st.running.get() {
                (duty / st.period.get()).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let hz = st.hz.get() / st.period.get();
            abi::host_fn(m, "pin.pwm", &[text(pin), num(part), num(hz)])?;
        }
        Ok(())
    }
    pub fn drive_timers(&self, m: &Machine) -> R<()> {
        let list = self.timers.borrow().clone();
        for st in list.iter().filter(|st| st.gpt && st.open.get()) {
            self.drive(m, st)?;
        }
        Ok(())
    }
    /// Starts a counter over from what `counter` holds, when it counts.
    fn timer_again(self: &Rc<Self>, m: &Rc<Machine>, st: &Rc<Timer>, counter: f64) -> R<()> {
        st.counter.set(counter);
        if st.running.replace(false) {
            self.timer_start(m, st)?;
        }
        Ok(())
    }
    pub fn timer_call(
        self: &Rc<Self>,
        m: &Rc<Machine>,
        name: &str,
        args: &[Value],
    ) -> R<Option<Value>> {
        let gpt = name.starts_with("R_GPT_");
        let action = &name["R_GPT_".len()..];
        let both = [
            "Open",
            "Start",
            "Stop",
            "Reset",
            "PeriodSet",
            "InfoGet",
            "StatusGet",
            "Close",
        ];
        if !both.contains(&action) && !(gpt && ["CounterSet", "DutyCycleSet"].contains(&action)) {
            return Ok(None);
        }
        let a = |i: usize| arg(args, i);
        let kind = if gpt { &GPT } else { &AGT };
        let channel = self.instance(m, &a(0), name, kind)?;
        let st = self.timer(gpt, channel);
        if action == "Open" {
            return self.timer_open(m, &st, &a(1), name).map(|v| Some(num(v)));
        }
        if !st.open.get() {
            return Ok(Some(num(NOT_OPEN)));
        }
        let unsigned = || num(f64::from(u32_of(&a(1))));
        match action {
            "Start" => {
                if !st.running.get() {
                    self.timer_start(m, &st)?;
                }
            }
            "Stop" => self.timer_stop(m, &st)?,
            "Reset" => self.timer_again(m, &st, 0.0)?,
            "CounterSet" => {
                let most = st.period.get() - 1.0;
                let counter = int(&unsigned(), 0.0, most, &format!("{name} 카운터"))?;
                self.timer_again(m, &st, counter)?;
            }
            // A stopped timer gets the period at once and its counter cleared (GTCLR); a counting one keeps the current
            // cycle and the counter until the next overflow.
            "PeriodSet" => {
                let most = if gpt { 4_294_967_295.0 } else { 65536.0 };
                let period = int(&unsigned(), 1.0, most, &format!("{name} 주기"))?;
                if st.running.get() {
                    st.new_period.set(Some(period));
                } else {
                    st.period.set(period);
                    st.new_period.set(None);
                    st.counter.set(0.0);
                    self.drive(m, &st)?;
                }
            }
            "DutyCycleSet" => {
                let value = f64::from(u32_of(&a(1)));
                if value > st.period.get() {
                    return Ok(Some(num(INVALID_ARGUMENT)));
                }
                let label = format!("{name} 핀(GPT_IO_PIN_GTIOCA/B)");
                let which = int(&a(2), 0.0, 2.0, &label)?;
                let [first, second] = st.duty.get();
                st.duty.set([
                    if which == 1.0 { first } else { value },
                    if which == 0.0 { second } else { value },
                ]);
                self.drive(m, &st)?;
            }
            "InfoGet" => {
                let v = struct_at(m, &a(1), "timer_info_t", name)?;
                set_field(m, &v, "count_direction", if gpt { 1.0 } else { 0.0 })?;
                set_field(m, &v, "clock_frequency", js_round(st.hz.get()))?;
                set_field(m, &v, "period_counts", st.period.get())?;
            }
            "StatusGet" => {
                let v = struct_at(m, &a(1), "timer_status_t", name)?;
                let count = st.count(m);
                let shown = if gpt {
                    count
                } else {
                    st.period.get() - 1.0 - count
                };
                set_field(m, &v, "counter", shown)?;
                set_field(m, &v, "state", f64::from(u8::from(st.running.get())))?;
            }
            _ => {
                self.timer_stop(m, &st)?;
                st.open.set(false);
            }
        }
        Ok(Some(num(SUCCESS)))
    }
}
