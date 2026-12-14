//! Watchdogs on the built-in interpreter (`src/hal-wdg.js` before the move; feature 62 stage 6).
//!
//! HAL_IWDG_Init starts the independent watchdog: unless HAL_IWDG_Refresh comes within (Reload + 1) × Prescaler / LSI
//! the program restarts from the top, as after a reset. HAL_WWDG_Init starts the window watchdog counting down from
//! Counter at PCLK1 / 4096 / Prescaler: HAL_WWDG_Refresh while the counter is still above Window resets at once, the
//! counter passing 0x40 → 0x3F resets, and with EWIMode the early wakeup interrupt (WWDG_IRQn →
//! HAL_WWDG_EarlyWakeupCallback) comes at 0x40.
//!
//! This is the first adapter that runs on the Rust side: it reads the program's values directly, sets its timed
//! events and its interrupt job through `Machine::native_event` / `native_job`, and asks the JavaScript adapter
//! (hal.js) only for what that one still keeps — the reset flags, the interrupt queue, the callbacks.

use super::exec::invoke;
use super::{abi, fail, Machine, Value, R};
use serde_json::{json, Value as Json};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

/// The constants a HAL program has for the watchdogs, RCC_CSR reset bits, and the flags after power-on:
/// `{constants, resetBits, powerOn: {f1, f4}}`.
pub fn tables() -> Json {
    let mut constants: Vec<(String, Json)> = vec![
        ("IWDG".into(), json!("IWDG")),
        ("WWDG".into(), json!("WWDG")),
    ];
    for (i, d) in [4, 8, 16, 32, 64, 128, 256].iter().enumerate() {
        constants.push((format!("IWDG_PRESCALER_{d}"), json!(i)));
    }
    for (name, value) in [
        ("WWDG_PRESCALER_1", 0),
        ("WWDG_PRESCALER_2", 0x80),
        ("WWDG_PRESCALER_4", 0x100),
        ("WWDG_PRESCALER_8", 0x180),
        ("WWDG_EWI_DISABLE", 0),
        ("WWDG_EWI_ENABLE", 0x200),
        ("IWDG_KEY_RELOAD", 0xAAAA),
        ("IWDG_KEY_ENABLE", 0xCCCC),
        ("HAL_IWDG_DEFAULT_TIMEOUT", 48),
        ("RCC_FLAG_BORRST", 0x79),
        ("RCC_FLAG_PINRST", 0x7A),
        ("RCC_FLAG_PORRST", 0x7B),
        ("RCC_FLAG_SFTRST", 0x7C),
        ("RCC_FLAG_IWDGRST", 0x7D),
        ("RCC_FLAG_WWDGRST", 0x7E),
        ("RCC_FLAG_LPWRRST", 0x7F),
    ] {
        constants.push((name.into(), json!(value)));
    }
    json!({
        "constants": Json::Object(constants.into_iter().collect()),
        // RCC_CSR bits: 25 BOR (F4), 26 PIN, 27 POR, 28 SFT, 29 IWDG, 30 WWDG.
        "resetBits": {"SFT": 28, "IWDG": 29, "WWDG": 30},
        "powerOn": {"f1": [26, 27], "f4": [25, 26, 27]},
    })
}
struct Iwdg {
    us: f64,
    gen: f64,
    /// Which HAL_IWDG_Init this is: an event of an earlier one does nothing.
    serial: f64,
}
struct Wwdg {
    handle: Value,
    window: f64,
    tick_us: f64,
    ewi: bool,
    gen: f64,
    serial: f64,
    value: f64,
    at: f64,
}
pub struct Wdg {
    lsi: f64,
    pclk1: f64,
    iwdg_on: bool,
    wwdg_on: bool,
    serial: Cell<f64>,
    iwdg: RefCell<Option<Iwdg>>,
    wwdg: RefCell<Option<Wwdg>>,
}
fn whole(v: &Value) -> Option<f64> {
    v.num().filter(|n| n.fract() == 0.0 && n.is_finite())
}
fn hex(n: f64) -> String {
    let digits = format!("{:X}", n.abs() as u64);
    if n < 0.0 {
        format!("-{digits}")
    } else {
        digits
    }
}
/// `hal.field(object, key)`: the value of a field of a HAL structure.
pub fn field(object: &Value, key: &str) -> R<Value> {
    match object {
        Value::Struct(s) => match s.field(key) {
            Some(cell) => Ok(cell.value.borrow().clone()),
            None => fail(format!("HAL 구조체 필드 오류: {key}")),
        },
        _ => fail(format!("HAL 구조체 필드 오류: {key}")),
    }
}
impl Wdg {
    pub fn new(lsi: f64, pclk1: f64, iwdg_on: bool, wwdg_on: bool) -> Rc<Wdg> {
        Rc::new(Wdg {
            lsi,
            pclk1,
            iwdg_on,
            wwdg_on,
            serial: Cell::new(0.0),
            iwdg: RefCell::new(None),
            wwdg: RefCell::new(None),
        })
    }
    fn next_serial(&self) -> f64 {
        self.serial.set(self.serial.get() + 1.0);
        self.serial.get()
    }
    fn handle(&self, m: &Machine, ptr: &Value, t: &str, id: &str) -> R<Value> {
        let h = m.get(&m.pointer_cell(ptr.clone(), &Value::Num(0.0))?)?;
        if !matches!(&h, Value::Struct(s) if &*s.ty == t) {
            return fail(format!("{t} 포인터가 필요합니다."));
        }
        let instance = field(&h, "Instance")?;
        let on = if id == "IWDG" {
            self.iwdg_on
        } else {
            self.wwdg_on
        };
        if !matches!(&instance, Value::Str(s) if &**s == id) || !on {
            return fail(format!(
                "{id}: Pinout & Configuration › System Core에서 {id}를 활성화하세요."
            ));
        }
        Ok(h)
    }
    /// A watchdog reset from a timed event: the program restarts (the JavaScript side makes a new adapter that
    /// inherits the flags).
    fn expire(&self, m: &Rc<Machine>, id: &str, why: &str) -> R<()> {
        // A watchdog that resets again and again within a few milliseconds (a timeout shorter than the start-up
        // code) would restart the program forever: after 10 resets inside 20 ms the run stops and says so.
        let storm = {
            let mut recent = m.wdg_resets.borrow_mut();
            recent.push(m.micro_time.get());
            while recent.len() > 10 {
                recent.remove(0);
            }
            recent.len() == 10 && recent[9] - recent[0] < 20000.0
        };
        if storm {
            let knobs = if id == "IWDG" {
                "Prescaler·Reload"
            } else {
                "Prescaler·Counter"
            };
            return fail(format!("[{id}] 워치독 리셋이 계속 반복됩니다({why}). 타임아웃이 초기화 코드보다 짧습니다: Pinout의 {id}에서 {knobs}를 키우거나 제때 HAL_{id}_Refresh를 부르세요."));
        }
        abi::host_fn(
            m,
            "wdg.resetCause",
            &[Value::Num(if id == "IWDG" { 29.0 } else { 30.0 })],
        )?;
        abi::host_fn(
            m,
            "warn",
            &[Value::Str(Rc::from(format!(
                "[{id}] {why} — 워치독 리셋: 프로그램을 처음부터 다시 실행합니다."
            )))],
        )?;
        abi::host_fn(m, "restart", &[])?;
        Ok(())
    }
    // ---- IWDG
    fn iwdg_reload(self: &Rc<Self>, m: &Rc<Machine>) -> R<()> {
        let (us, gen, serial) = {
            let mut slot = self.iwdg.borrow_mut();
            let Some(w) = slot.as_mut() else {
                return Ok(());
            };
            w.gen += 1.0;
            (w.us, w.gen, w.serial)
        };
        let wdg = self.clone();
        m.native_event(
            (m.micro_time.get() + us) / 1000.0,
            Rc::new(move |m| {
                let current = wdg
                    .iwdg
                    .borrow()
                    .as_ref()
                    .is_some_and(|w| w.gen == gen && w.serial == serial);
                if !current {
                    return Ok(());
                }
                let why = format!(
                    "{} ms 안에 HAL_IWDG_Refresh가 없었습니다",
                    super::stdio::js_fixed(us / 1000.0, 1)
                );
                wdg.expire(m, "IWDG", &why)
            }),
        )
    }
    fn iwdg_init(self: &Rc<Self>, m: &Rc<Machine>, a: &Value) -> R<Value> {
        let h = self.handle(m, a, "IWDG_HandleTypeDef", "IWDG")?;
        let init = field(&h, "Init")?;
        let (pr, reload) = (field(&init, "Prescaler")?, field(&init, "Reload")?);
        let Some(pr) = whole(&pr).filter(|v| (0.0..=6.0).contains(v)) else {
            return fail("IWDG Prescaler는 IWDG_PRESCALER_4~256입니다.");
        };
        let Some(reload) = whole(&reload).filter(|v| (0.0..=4095.0).contains(v)) else {
            return fail("IWDG Reload는 0~4095입니다.");
        };
        let us = (reload + 1.0) * f64::from(4u32 << (pr as u32)) / self.lsi * 1e6;
        let gen = self.iwdg.borrow().as_ref().map_or(0.0, |w| w.gen);
        *self.iwdg.borrow_mut() = Some(Iwdg {
            us,
            gen,
            serial: self.next_serial(),
        });
        self.iwdg_reload(m)?;
        Ok(Value::Num(0.0))
    }
    // ---- WWDG
    fn counter(&self, m: &Machine) -> Option<f64> {
        let slot = self.wwdg.borrow();
        let w = slot.as_ref()?;
        Some(w.value - ((m.micro_time.get() - w.at) / w.tick_us + 1e-9).floor())
    }
    fn wwdg_load(self: &Rc<Self>, m: &Rc<Machine>, value: f64) -> R<()> {
        let (gen, serial, at, tick_us, ewi, handle) = {
            let mut slot = self.wwdg.borrow_mut();
            let Some(w) = slot.as_mut() else {
                return Ok(());
            };
            w.gen += 1.0;
            w.value = value;
            w.at = m.micro_time.get();
            (w.gen, w.serial, w.at, w.tick_us, w.ewi, w.handle.clone())
        };
        let current = move |wdg: &Wdg| {
            wdg.wwdg
                .borrow()
                .as_ref()
                .is_some_and(|w| w.gen == gen && w.serial == serial)
        };
        if ewi && value >= 64.0 {
            let wdg = self.clone();
            m.native_event(
                (at + (value - 64.0) * tick_us) / 1000.0,
                Rc::new(move |m| {
                    if !current(&wdg) {
                        return Ok(());
                    }
                    let handle = handle.clone();
                    m.native_job(
                        "wdg.queue",
                        "WWDG_IRQn",
                        "wwdg:ewi",
                        Rc::new(move |m| {
                            let (m, handle) = (m.clone(), handle.clone());
                            Box::pin(async move {
                                let name: Rc<str> = Rc::from("HAL_WWDG_EarlyWakeupCallback");
                                if m.program.functions.contains_key(&name) {
                                    return invoke(&m, name, vec![handle]).await;
                                }
                                Ok(Value::Num(0.0))
                            })
                        }),
                    )
                }),
            )?;
        }
        let wdg = self.clone();
        m.native_event(
            (at + (value - 63.0) * tick_us) / 1000.0,
            Rc::new(move |m| {
                if !current(&wdg) {
                    return Ok(());
                }
                let after = super::stdio::js_fixed((value - 63.0) * tick_us / 1000.0, 2);
                wdg.expire(
                    m,
                    "WWDG",
                    &format!("카운터가 0x40 아래로 내려갔습니다(마지막 Refresh 뒤 {after} ms)"),
                )
            }),
        )
    }
    fn wwdg_init(self: &Rc<Self>, m: &Rc<Machine>, a: &Value) -> R<Value> {
        let h = self.handle(m, a, "WWDG_HandleTypeDef", "WWDG")?;
        let init = field(&h, "Init")?;
        let get = |key: &str| field(&init, key);
        let (pr, win, cnt, ewi) = (
            get("Prescaler")?,
            get("Window")?,
            get("Counter")?,
            get("EWIMode")?,
        );
        let Some(pr) = pr.num().filter(|v| [0.0, 128.0, 256.0, 384.0].contains(v)) else {
            return fail("WWDG Prescaler는 WWDG_PRESCALER_1/2/4/8입니다.");
        };
        let ranged = |v: &Value| whole(v).filter(|n| (64.0..=127.0).contains(n));
        let Some(win) = ranged(&win) else {
            return fail("WWDG Window는 0x40~0x7F(64~127)입니다.");
        };
        let Some(cnt) = ranged(&cnt) else {
            return fail("WWDG Counter는 0x40~0x7F(64~127)입니다.");
        };
        let Some(ewi) = ewi.num().filter(|v| *v == 0.0 || *v == 512.0) else {
            return fail("WWDG EWIMode는 WWDG_EWI_DISABLE 또는 WWDG_EWI_ENABLE입니다.");
        };
        abi::host_fn(
            m,
            "wdg.callback",
            &[Value::Str(Rc::from("HAL_WWDG_MspInit")), a.clone()],
        )?;
        if ewi != 0.0 {
            abi::host_fn(m, "wdg.notice", &[Value::Str(Rc::from("WWDG_IRQn"))])?;
        }
        let gen = self.wwdg.borrow().as_ref().map_or(0.0, |w| w.gen);
        *self.wwdg.borrow_mut() = Some(Wwdg {
            handle: a.clone(),
            window: win,
            tick_us: 4096.0 * f64::from(1u32 << ((pr as u32) >> 7)) / self.pclk1 * 1e6,
            ewi: ewi != 0.0,
            gen,
            serial: self.next_serial(),
            value: cnt,
            at: 0.0,
        });
        self.wwdg_load(m, cnt)?;
        Ok(Value::Num(0.0))
    }
    /// What `invoke` of the JavaScript adapter did: None (not handled here), or what the caller is to do —
    /// "reset" (the program restarts) or "drain" (run the pending jobs of WWDG_IRQn).
    pub fn invoke(
        self: &Rc<Self>,
        m: &Rc<Machine>,
        name: &str,
        args: &[Value],
    ) -> R<Option<&'static str>> {
        let a = args.first().cloned().unwrap_or(Value::Undefined);
        match name {
            // A refresh above the window resets right away: the program must not run past it.
            "HAL_WWDG_Refresh" => {
                self.handle(m, &a, "WWDG_HandleTypeDef", "WWDG")?;
                let Some(now) = self.counter(m) else {
                    return fail("WWDG: HAL_WWDG_Init이 필요합니다.");
                };
                let window = self.wwdg.borrow().as_ref().map_or(0.0, |w| w.window);
                if now <= window {
                    return Ok(None);
                }
                abi::host_fn(m, "wdg.resetCause", &[Value::Num(30.0)])?;
                abi::host_fn(m, "warn", &[Value::Str(Rc::from(format!("[WWDG] 카운터 0x{}가 Window 0x{}보다 클 때 HAL_WWDG_Refresh를 불렀습니다 — 워치독 리셋: 프로그램을 처음부터 다시 실행합니다.", hex(now), hex(window))))])?;
                Ok(Some("reset"))
            }
            "HAL_WWDG_IRQHandler" => {
                self.handle(m, &a, "WWDG_HandleTypeDef", "WWDG")?;
                Ok(Some("drain"))
            }
            _ => Ok(None),
        }
    }
    /// What `call` of the JavaScript adapter did: None for a name that is not a watchdog's.
    pub fn call(self: &Rc<Self>, m: &Rc<Machine>, name: &str, args: &[Value]) -> R<Option<Value>> {
        let a = args.first().cloned().unwrap_or(Value::Undefined);
        let zero = Ok(Some(Value::Num(0.0)));
        match name {
            "__HAL_RCC_GET_FLAG" => {
                let Some(flag) = whole(&a).filter(|v| (121.0..=127.0).contains(v)) else {
                    return fail("__HAL_RCC_GET_FLAG: 리셋 원인은 RCC_FLAG_PINRST/PORRST/SFTRST/IWDGRST/WWDGRST/LPWRRST입니다.");
                };
                abi::host_fn(m, "wdg.flag", &[Value::Num(f64::from((flag as u32) & 0x1f))]).map(Some)
            }
            "__HAL_RCC_CLEAR_RESET_FLAGS" => {
                abi::host_fn(m, "wdg.clearFlags", &[])?;
                zero
            }
            "__HAL_RCC_WWDG_CLK_ENABLE" | "HAL_WWDG_MspInit" => zero,
            "__HAL_RCC_IWDG_CLK_ENABLE" => fail("__HAL_RCC_IWDG_CLK_ENABLE: IWDG는 LSI로 돌아 클록 켜기가 없습니다(HAL_IWDG_Init이 LSI를 켭니다)."),
            "HAL_IWDG_Init" => self.iwdg_init(m, &a).map(Some),
            "HAL_IWDG_Refresh" => {
                self.handle(m, &a, "IWDG_HandleTypeDef", "IWDG")?;
                if self.iwdg.borrow().is_none() {
                    return fail("IWDG: HAL_IWDG_Init이 필요합니다.");
                }
                self.iwdg_reload(m)?;
                zero
            }
            "HAL_WWDG_Init" => self.wwdg_init(m, &a).map(Some),
            // Inside the window (`invoke` resets above it): the counter starts again from hwwdg.Init.Counter.
            "HAL_WWDG_Refresh" => {
                let h = self.handle(m, &a, "WWDG_HandleTypeDef", "WWDG")?;
                if self.wwdg.borrow().is_none() {
                    return fail("WWDG: HAL_WWDG_Init이 필요합니다.");
                }
                let c = field(&field(&h, "Init")?, "Counter")?;
                let Some(c) = whole(&c).filter(|n| (64.0..=127.0).contains(n)) else {
                    return fail("WWDG Counter는 0x40~0x7F(64~127)입니다.");
                };
                self.wwdg_load(m, c)?;
                zero
            }
            _ if name.starts_with("HAL_IWDG_") || name.starts_with("HAL_WWDG_") => fail(format!(
                "{name}: 내장 해석기에서 지원하지 않는 워치독 함수입니다. ARM GCC 시뮬레이터로 실행하세요."
            )),
            _ => Ok(None),
        }
    }
}
