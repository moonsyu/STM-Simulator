//! The FSP adapter of the built-in interpreter on this side (`src/fsp-*.js`; feature 62 stage 6): the drivers of a
//! Renesas FSP project (FPB-RA6E1), function by function as r_*.c of FSP 6.x have them.
//!
//! This file: the project's settings, the instances behind the control structures, reading and writing the program's
//! structures, the callbacks, which driver answers a call, the C library's functions and the reset causes. The models of
//! the hardware, the circuit's buses and the pins are on the JavaScript side (the host functions `src/fsp-interp.js`
//! registers).

mod adc;
mod can;
mod flash;
mod iic;
mod irq;
mod lpm;
mod ports;
mod rtc;
mod spi;
mod timer;
mod transfer;
mod uart;
mod usb;
mod wdt;

use super::exec::{invoke, stop, Run};
use super::{
    abi, fail, new_cell, Fault, Machine, NativeJob, Pointer, Request, StructObj, Value, R,
};
use crate::cparse::to_int32;
use crate::jsval::js_number;
use serde_json::Value as Json;
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

// fsp_err_t (fsp_common_api.h).
pub const SUCCESS: f64 = 0.0;
pub const ASSERTION: f64 = 1.0;
pub const INVALID_ARGUMENT: f64 = 3.0;
pub const UNSUPPORTED: f64 = 6.0;
pub const NOT_OPEN: f64 = 7.0;
pub const IN_USE: f64 = 8.0;
pub const IRQ_BSP_DISABLED: f64 = 11.0;
pub const ALREADY_OPEN: f64 = 14.0;

pub struct Fsp {
    /// The project's settings (checked), the instances of its stacks, its interrupt vectors (event, number).
    config: Json,
    instances: Json,
    vectors: Vec<(String, f64)>,
    /// The names of the globals, by where their cells are (made when a driver first asks).
    names: RefCell<HashMap<*const super::CellData, Rc<str>>>,
    pub irq: irq::Irq,
    ports: ports::Ports,
    lpm: lpm::Lpm,
    flash: Rc<flash::Flash>,
    can: Rc<can::Can>,
    usb: Rc<usb::Usb>,
    // The drivers of a channel, in the order the program first named them.
    uarts: RefCell<Vec<Rc<uart::Uart>>>,
    timers: RefCell<Vec<Rc<timer::Timer>>>,
    masters: RefCell<Vec<Rc<iic::Master>>>,
    spis: RefCell<Vec<Rc<spi::Spi>>>,
    transfers: RefCell<Vec<Rc<transfer::Transfer>>>,
    pub slaves: iic::Slaves,
    pub adc: adc::Adc,
    rtc: rtc::Rtc,
    dogs: [Rc<wdt::Wdt>; 2],
    elc: transfer::Elc,
    /// The channel the circuit's one I²C and one SPI engine play now.
    active_master: Cell<Option<u32>>,
    active_spi: Cell<Option<(bool, u32)>>,
    /// The resets of the watchdogs a moment ago (µs).
    dog_resets: RefCell<Vec<f64>>,
    /// RSTSR1, RSTSR0 and DPSIFR: why the program started.
    rstsr1: Cell<u32>,
    rstsr0: Cell<u32>,
    dpsifr: Cell<u32>,
    /// The short delays in a row that passed in place (ms).
    short_wait: Cell<f64>,
    random: Cell<u32>,
    /// What putchar has gathered of a line.
    line: RefCell<String>,
}
/// A control structure: the names of its globals (`g_timer`N`_ctrl`) and one to show.
pub struct Kind {
    before: &'static str,
    example: &'static str,
}
const fn kind(before: &'static str, example: &'static str) -> Kind {
    Kind { before, example }
}
pub const IOPORT: Kind = kind("g_ioport", "g_ioport_ctrl");
pub const EXTERNAL_IRQ: Kind = kind("g_external_irq", "g_external_irq1_ctrl");
pub const UART: Kind = kind("g_uart", "g_uart9_ctrl");
pub const GPT: Kind = kind("g_timer", "g_timer1_ctrl");
pub const AGT: Kind = kind("g_agt", "g_agt0_ctrl");
pub const ADC: Kind = kind("g_adc", "g_adc0_ctrl");
pub const IIC_MASTER: Kind = kind("g_i2c_master", "g_i2c_master0_ctrl");
pub const IIC_SLAVE: Kind = kind("g_i2c_slave", "g_i2c_slave0_ctrl");
pub const SPI: Kind = kind("g_spi", "g_spi1_ctrl");
pub const SCI_SPI: Kind = kind("g_sci_spi", "g_sci_spi9_ctrl");
pub const WDT: Kind = kind("g_wdt", "g_wdt0_ctrl");
pub const IWDT: Kind = kind("g_iwdt", "g_iwdt0_ctrl");
pub const RTC: Kind = kind("g_rtc", "g_rtc0_ctrl");
pub const LPM: Kind = kind("g_lpm", "g_lpm0_ctrl");
pub const ELC: Kind = kind("g_elc", "g_elc_ctrl");
pub const TRANSFER: Kind = kind("g_transfer", "g_transfer0_ctrl");
/// Delays shorter than this pass in place (ms).
const SHORT_WAIT: f64 = 0.05;
const SUPPORTED: &str = "R_IOPORT_*, R_BSP_SoftwareDelay · R_BSP_Pin*, R_ICU_ExternalIrq*, R_SCI_UART_*, R_GPT_*, R_AGT_*, R_ADC_*, R_IIC_MASTER_*, R_IIC_SLAVE_*, R_SPI_*, R_SCI_SPI_*, R_WDT_*, R_IWDT_*, R_RTC_*, R_LPM_*, R_FLASH_HP_*(데이터 플래시), R_ELC_*, R_DTC_*, R_DMAC_*, R_USB_*, R_CAN_*";

pub fn num(n: f64) -> Value {
    Value::Num(n)
}
pub fn text(s: &str) -> Value {
    Value::Str(Rc::from(s))
}
pub fn arg(args: &[Value], i: usize) -> Value {
    args.get(i).cloned().unwrap_or(Value::Undefined)
}
/// `Number(value)` of what a cell holds.
pub fn number(v: &Value) -> f64 {
    match v {
        Value::Num(n) => *n,
        Value::Bool(b) => f64::from(u8::from(*b)),
        Value::Null => 0.0,
        _ => f64::NAN,
    }
}
/// `Number(value) >>> 0`
pub fn u32_of(v: &Value) -> u32 {
    to_int32(number(v)) as u32
}
/// `value === 0`
pub fn is_zero(v: &Value) -> bool {
    matches!(v, Value::Num(n) if *n == 0.0)
}
pub fn is_null(v: &Value) -> bool {
    matches!(v, Value::Null | Value::Undefined) || is_zero(v)
}
/// The message of an error on this side (None: an error of the JavaScript side, which goes on as it is).
pub fn message(fault: &Fault) -> Option<&str> {
    match fault {
        Fault::Error(message) => Some(message),
        Fault::Host => None,
    }
}
pub fn warn_once(m: &Machine, key: &str, message: &str) -> R<()> {
    abi::host_fn(m, "fsp.warn", &[text(key), text(message)]).map(|_| ())
}
/// A structure of the program, with the type `ty`, behind a pointer.
pub fn struct_at(m: &Machine, ptr: &Value, ty: &str, function: &str) -> R<Rc<StructObj>> {
    let found = m
        .pointer_cell(ptr.clone(), &num(0.0))
        .and_then(|c| m.get(&c));
    match found {
        Ok(Value::Struct(s)) if &*s.ty == ty => Ok(s),
        _ => fail(format!("{function}: {ty} 구조체의 주소가 필요합니다.")),
    }
}
/// The structure element `index` of a pointer, whatever its type.
pub fn element(m: &Machine, ptr: &Value, index: f64) -> R<Rc<StructObj>> {
    match m.get(&m.pointer_cell(ptr.clone(), &num(index))?)? {
        Value::Struct(s) => Ok(s),
        _ => fail("구조체가 필요합니다."),
    }
}
/// What a member holds (`fields[key].value`).
pub fn member(s: &StructObj, key: &str) -> Value {
    s.field(key)
        .map_or(Value::Undefined, |c| c.value.borrow().clone())
}
/// Puts a value in a member as it is (`fields[key].value = …`).
pub fn put(s: &StructObj, key: &str, value: Value) {
    if let Some(cell) = s.field(key) {
        *cell.value.borrow_mut() = value;
    }
}
/// Writes a member as the program would; a member that is not there is left out.
pub fn set_field(m: &Machine, s: &StructObj, key: &str, value: f64) -> R<()> {
    match s.field(key) {
        Some(cell) => m.set(&cell, num(value)).map(|_| ()),
        None => Ok(()),
    }
}
/// A result through a pointer the program gave.
pub fn out(m: &Machine, ptr: &Value, value: f64, function: &str) -> R<()> {
    let wrote = m
        .pointer_cell(ptr.clone(), &num(0.0))
        .and_then(|c| m.set(&c, num(value)));
    match wrote {
        Ok(_) => Ok(()),
        Err(fault) => match message(&fault) {
            Some(text) => fail(format!(
                "{function}: 결과를 받을 변수의 주소를 넘기세요 ({text})"
            )),
            None => Err(fault),
        },
    }
}
/// A pointer to a value of its own (the argument structure of a callback).
pub fn pointer_to(m: &Machine, value: Value, ty: &str) -> Value {
    let cell = new_cell(value, false, Some(&m.global_scope()));
    cell.set_ty(&Rc::from(ty));
    Value::Pointer(Pointer {
        array: None,
        index: 0.0,
        cell: Some(cell),
    })
}
/// The name of a function the program gives as a callback.
pub fn callback_name(m: &Machine, value: &Value) -> R<Rc<str>> {
    match value {
        Value::Func(name) if m.program.functions.contains_key(name) => Ok(name.clone()),
        _ => fail("사용자 함수 이름을 콜백으로 지정하세요."),
    }
}
/// A callback the code does not define does nothing: the ARM GCC build stops at the link instead.
pub fn defined(m: &Machine, name: &str) -> R<bool> {
    if m.program.functions.contains_key(name) {
        return Ok(true);
    }
    let message = format!("[FSP] 콜백 {name}()이 hal_entry.c에 없어 인터럽트에서 부르지 않습니다. ARM GCC 빌드에서는 링크 오류(undefined reference)가 납니다.");
    warn_once(m, &format!("cb:{name}"), &message)?;
    Ok(false)
}
/// A user callback with its argument structure, as the driver's ISR calls it.
pub async fn callback(m: &Rc<Machine>, name: &str, ty: &str, fields: Vec<(&str, Value)>) -> R<()> {
    if name.is_empty() || !defined(m, name)? {
        return Ok(());
    }
    let value = m.default_value(ty, Some(&m.global_scope()), 0)?;
    if let Value::Struct(s) = &value {
        for (key, v) in fields {
            put(s, key, v);
        }
    }
    let given = pointer_to(m, value, ty);
    invoke(m, Rc::from(name), vec![given]).await.map(|_| ())
}
/// Puts an interrupt into the queue (`Fsp::queue`), for the drivers that keep no adapter.
pub fn queue(
    m: &Rc<Machine>,
    irq: &str,
    priority: f64,
    isr: &str,
    key: &str,
    run: NativeJob,
) -> R<()> {
    let fsp = m.fsp.borrow().clone();
    fsp.map_or(Ok(()), |fsp| fsp.queue(m, irq, priority, isr, key, run))
}
/// Takes the jobs that wait out of the queue whose key begins with `prefix`.
pub fn drop_jobs(m: &Machine, prefix: &str) -> R<()> {
    if let Some(fsp) = &*m.fsp.borrow() {
        fsp.irq.drop_jobs(prefix);
    }
    Ok(())
}
/// A whole number within a range.
pub fn int(v: &Value, min: f64, max: f64, label: &str) -> R<f64> {
    match v {
        Value::Num(n) if n.is_finite() && n.fract() == 0.0 && *n >= min && *n <= max => Ok(*n),
        _ => fail(format!(
            "{label}: {}~{} 범위의 정수가 필요합니다.",
            js_number(min),
            js_number(max)
        )),
    }
}
/// The bytes of a buffer the program gives to send.
pub fn bytes_of(m: &Machine, buffer: &Value, count: f64, most: f64, function: &str) -> R<Vec<f64>> {
    let count = int(&num(count), 0.0, most, &format!("{function} 길이"))? as usize;
    if let Value::Str(s) = buffer {
        let mut units = s.encode_utf16();
        let byte = |_| units.next().map_or(0.0, |u| f64::from(u & 255));
        return Ok((0..count).map(byte).collect());
    }
    (0..count)
        .map(|i| {
            let cell = m.pointer_cell(buffer.clone(), &num(i as f64))?;
            m.get(&cell).map(|v| f64::from(u32_of(&v) & 255))
        })
        .collect()
}
/// `Math.round`.
pub fn js_round(v: f64) -> f64 {
    (v + 0.5).floor()
}
impl Fsp {
    /// `old`: the adapter before a reset, `cause` the reset's (PIN, WDT, IWDT, SYSRESETREQ, DEEP_STANDBY).
    pub fn new(config: Json, old: Option<&Fsp>, cause: &str) -> Rc<Fsp> {
        let instances = crate::ragen::instances(&config).unwrap_or_default();
        let vectors = crate::ragen::vectors(&config).unwrap_or_default();
        let hz = |key: &str| crate::raconfig::clock_hz(&config, Some(&key.into())).unwrap_or(0.0);
        let callback = instances["flash"]["callback"].as_str().unwrap_or("");
        let fsp = Rc::new(Fsp {
            vectors: vectors
                .iter()
                .map(|v| {
                    let event = v["event"].as_str().unwrap_or("").to_string();
                    (event, v["index"].as_f64().unwrap_or(-1.0))
                })
                .collect(),
            names: RefCell::default(),
            irq: irq::Irq::default(),
            ports: ports::Ports::default(),
            lpm: lpm::Lpm::default(),
            flash: flash::Flash::new(callback, hz("fclk")),
            can: can::Can::new(hz("pclkb")),
            usb: Rc::default(),
            uarts: RefCell::default(),
            timers: RefCell::default(),
            masters: RefCell::default(),
            spis: RefCell::default(),
            transfers: RefCell::default(),
            slaves: iic::Slaves::default(),
            adc: adc::Adc::default(),
            rtc: rtc::Rtc::default(),
            dogs: [wdt::Dog::Wdt, wdt::Dog::Iwdt].map(|dog| wdt::Wdt::new(dog, &config)),
            elc: transfer::Elc::default(),
            active_master: Cell::new(None),
            active_spi: Cell::new(None),
            dog_resets: RefCell::default(),
            rstsr1: Cell::new(0),
            // PORF: the program starts with the power.
            rstsr0: Cell::new(1),
            dpsifr: Cell::new(0),
            short_wait: Cell::new(0.0),
            random: Cell::new(1),
            line: RefCell::default(),
            instances,
            config,
        });
        if let Some(old) = old {
            fsp.inherit(old, cause);
        }
        fsp
    }
    /// What stays across a reset: the reset causes (RSTSR1 and RSTSR0), the power control registers of Deep Software
    /// Standby and the pins it holds. The pin reset starts them over.
    fn inherit(&self, old: &Fsp, cause: &str) {
        *self.dog_resets.borrow_mut() = old.dog_resets.borrow().clone();
        if cause == "PIN" {
            self.rstsr0.set(0);
            return;
        }
        let flag = match cause {
            "IWDT" => 1,
            "WDT" => 2,
            "SYSRESETREQ" => 4,
            _ => 0,
        };
        self.rstsr1.set(old.rstsr1.get() | flag);
        let standby = if cause == "DEEP_STANDBY" { 0x80 } else { 0 };
        self.rstsr0.set(old.rstsr0.get() | standby);
        self.lpm.inherit(&old.lpm);
        self.ports.hold.set(old.ports.hold.get());
        self.dpsifr.set(old.dpsifr.get());
    }
    /// The cause of the reset that follows.
    fn reset_by(&self, m: &Machine, cause: &str) -> R<()> {
        let stopped = Value::Bool(self.lpm.rtc_stopped());
        abi::host_fn(m, "fsp.cause", &[text(cause), stopped]).map(|_| ())
    }
    /// Program start (power-on or after a reset): an auto-start watchdog (OFS0) counts from here.
    pub fn power_on(self: &Rc<Self>, m: &Rc<Machine>) -> R<()> {
        self.start_dogs(m)
    }
    /// RSTSR1 (0), RSTSR0 (1) and DPSIFR3..0 (2): why the program started, and what ended Deep Software Standby.
    pub fn status(&self, which: u32) -> f64 {
        f64::from(match which {
            0 => self.rstsr1.get(),
            1 => self.rstsr0.get(),
            _ => self.dpsifr.get(),
        })
    }
    pub fn set_status(&self, which: u32, value: f64) {
        let value = to_int32(value) as u32;
        match which {
            0 => self.rstsr1.set(value),
            1 => self.rstsr0.set(value),
            _ => self.dpsifr.set(value),
        }
    }
    pub fn enabled(&self, id: &str) -> bool {
        self.config["peripherals"][id]["enabled"] == true
    }
    /// A clock of the configuration in Hz.
    pub fn hz(&self, key: &str) -> f64 {
        crate::raconfig::clock_hz(&self.config, Some(&key.into())).unwrap_or(f64::NAN)
    }
    /// The instance of a stack that plays a channel.
    pub fn stack(&self, list: &str, channel: u32) -> &Json {
        static NONE: Json = Json::Null;
        let all = self.instances[list].as_array();
        all.and_then(|all| all.iter().find(|t| t["channel"] == channel))
            .unwrap_or(&NONE)
    }
    pub fn callback_of(&self, list: &str, channel: u32) -> Rc<str> {
        Rc::from(self.stack(list, channel)["callback"].as_str().unwrap_or(""))
    }
    /// The IRQ number of an event, when the project has a vector for it; and the event of a number.
    pub fn vector(&self, event: &str) -> Option<f64> {
        let mut all = self.vectors.iter();
        all.find(|(e, _)| e == event).map(|(_, irq)| *irq)
    }
    pub fn vector_event(&self, irq: f64) -> Option<String> {
        let mut all = self.vectors.iter();
        all.find(|(_, n)| *n == irq).map(|(e, _)| e.clone())
    }
    /// The global a control-structure pointer names (&g_uart9_ctrl, g_uart9.p_ctrl).
    pub fn global_name(&self, m: &Machine, ptr: &Value) -> Option<Rc<str>> {
        let cell = m.pointer_cell(ptr.clone(), &num(0.0)).ok()?;
        let at = Rc::as_ptr(&cell);
        if let Some(name) = self.names.borrow().get(&at) {
            return Some(name.clone());
        }
        let globals = m.global_scope();
        let names: HashMap<_, _> = globals
            .cells
            .borrow()
            .iter()
            .map(|(name, c)| (Rc::as_ptr(c), name.clone()))
            .collect();
        let name = names.get(&at).cloned();
        *self.names.borrow_mut() = names;
        name
    }
    /// The channel of the instance a control-structure pointer names (0 for one without a number).
    pub fn instance(&self, m: &Machine, ptr: &Value, function: &str, kind: &Kind) -> R<u32> {
        let name = self.global_name(m, ptr);
        let between = name.as_deref().and_then(|name| {
            let rest = name.strip_prefix(kind.before)?;
            rest.strip_suffix("_ctrl")
        });
        let channel = match between {
            Some("") if kind.example.len() == kind.before.len() + "_ctrl".len() => Some(0),
            Some(n) if !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()) => n.parse().ok(),
            _ => None,
        };
        match channel {
            Some(channel) => Ok(channel),
            None => fail(format!(
                "{function}: 첫 인수로 인스턴스의 제어 구조체 주소(&{} 등)를 넘기세요.",
                kind.example
            )),
        }
    }
    /// An event of a model the JavaScript side keeps.
    pub fn model_event(&self, m: &Rc<Machine>, event: u32) -> R<()> {
        match event {
            flash::FIFERR | flash::FRDYI => self.flash.event(m, event),
            usb::INTERRUPT => self.usb.raise(m),
            _ => self.can.raise(self, m, event),
        }
    }
    // ---- the calls of the program
    /// A call of the program: what it runs, or None for a name that is not an FSP driver's (the program's own function,
    /// a function of the C library or the runtime).
    pub fn start(
        self: &Rc<Self>,
        m: &Rc<Machine>,
        name: &Rc<str>,
        args: &[Value],
    ) -> R<Option<Run<Value>>> {
        let driver = name.starts_with("R_") || name.starts_with("__");
        let stdio = matches!(
            &**name,
            "fflush" | "setvbuf" | "scanf" | "getchar" | "printf" | "puts" | "putchar"
        );
        // The project's own function of that name comes first (as the linker takes it over FSP's weak one).
        if !driver && !stdio && &**name != "NVIC_SystemReset"
            || m.program.functions.contains_key(name)
        {
            return Ok(None);
        }
        if stdio {
            // <stdio.h> through the project's own newlib hooks.
            let newlib = m.newlib.borrow().clone();
            let prints = matches!(&**name, "printf" | "puts" | "putchar");
            if prints && (!newlib.hooked() || newlib.in_hook()) {
                return Ok(None);
            }
            return Ok(Some(newlib.start(m, name, args.to_vec())));
        }
        let (fsp, machine) = (self.clone(), m.clone());
        match &**name {
            "R_BSP_SoftwareDelay" => {
                let given = args.to_vec();
                return Ok(Some(Box::pin(
                    async move { fsp.delay(&machine, &given).await },
                )));
            }
            "__WFI" | "R_LPM_LowPowerModeEnter" if self.lpm.configured() || &**name != "__WFI" => {
                let enter = &**name != "__WFI";
                if enter {
                    let ctrl = arg(args, 0);
                    if !ctrl.truthy() {
                        return Ok(Some(Box::pin(async { Ok(num(ASSERTION)) })));
                    }
                    self.instance(m, &ctrl, name, &LPM)?;
                    if !self.lpm_is_open() {
                        return Ok(Some(Box::pin(async { Ok(num(NOT_OPEN)) })));
                    }
                }
                let name = name.clone();
                return Ok(Some(Box::pin(async move {
                    fsp.low_power(&machine, &name).await?;
                    Ok(if enter {
                        num(SUCCESS)
                    } else {
                        Value::Undefined
                    })
                })));
            }
            "__WFI" | "__WFE" => {
                let sleeps = &**name == "__WFI";
                // __WFE: the core's event register, set by every exception taken, lets one WFE through without waiting
                // (as on the core).
                if !sleeps && self.irq.event.replace(false) {
                    return Ok(Some(Box::pin(async { Ok(num(0.0)) })));
                }
                return Ok(Some(Box::pin(
                    async move { fsp.wait(&machine, sleeps).await },
                )));
            }
            "NVIC_SystemReset" => {
                return Ok(Some(Box::pin(async move {
                    fsp.reset_by(&machine, "SYSRESETREQ")?;
                    let said = "[NVIC] 시스템 리셋: 프로그램을 처음부터 다시 실행합니다.";
                    abi::host_fn(&machine, "warn", &[text(said)])?;
                    stop(&machine, Request::Reset).await;
                    Ok(Value::Undefined)
                })));
            }
            "R_WDT_Refresh" | "R_IWDT_Refresh" => {
                if let Some(run) = self.bad_refresh(m, name, args)? {
                    return Ok(Some(run));
                }
            }
            _ => {}
        }
        // A read of a status is polling (the interpreter's rule for loops).
        let polls = |m: &Machine| m.polls.set(m.polls.get() + 1.0);
        let waits = if name.starts_with("R_FLASH_HP_") {
            flash::start(self, m, name, args.to_vec())
        } else if name.starts_with("R_CAN_") && self.enabled("CAN0") {
            can::start(self, m, name, args.to_vec())
        } else if name.starts_with("R_USB_") && self.enabled("USB") {
            usb::start(self, m, name, args.to_vec())
        } else {
            None
        };
        if let Some(run) = waits {
            if ["R_FLASH_HP_StatusGet", "R_CAN_InfoGet", "R_USB_EventGet"].contains(&&**name) {
                polls(m);
            }
            return Ok(Some(run));
        }
        if name.starts_with("R_") && (name.contains("Read") || name.contains("StatusGet")) {
            polls(m);
        }
        let answer = match name.split('_').nth(1).unwrap_or("") {
            "IOPORT" | "BSP" => self.port_call(m, name, args)?,
            "ICU" => self.icu_call(m, name, args)?,
            "SCI" if name.starts_with("R_SCI_UART_") => self.uart_call(m, name, args)?,
            "SCI" | "SPI" => self.spi_call(m, name, args)?,
            "GPT" | "AGT" => self.timer_call(m, name, args)?,
            "ADC" => self.adc_call(m, name, args)?,
            "IIC" if name.starts_with("R_IIC_MASTER_") => self.master_call(m, name, args)?,
            "IIC" => self.slave_call(m, name, args)?,
            "WDT" | "IWDT" => self.dog_call(m, name, args)?,
            "RTC" => self.rtc_call(m, name, args)?,
            "LPM" => self.lpm_call(m, name, args)?,
            "ELC" | "DTC" | "DMAC" => self.transfer_call(m, name, args)?,
            _ => None,
        };
        Ok(answer.map(|v| -> Run<Value> { Box::pin(async move { Ok(v) }) }))
    }
    /// The functions the runtime does not have itself: those of the core and of the C library. None: no such function.
    pub fn call(&self, m: &Machine, name: &str, args: &[Value]) -> R<Option<Value>> {
        let a = arg(args, 0);
        let answer = match name {
            "UNUSED"
            | "assert_param"
            | "__NOP"
            | "__DSB"
            | "__ISB"
            | "__DMB"
            | "g_hal_init"
            | "g_common_init"
            | "BSP_PinConfigSecurityInit"
            | "R_BSP_PinCfgSecurityInit" => 0.0,
            "assert" => {
                if !a.truthy() {
                    return fail("assert 실패: 조건이 거짓입니다.");
                }
                0.0
            }
            "__disable_irq" | "__enable_irq" => {
                m.interrupts_enabled.set(name == "__enable_irq");
                0.0
            }
            "__set_PRIMASK" => {
                m.interrupts_enabled.set(u32_of(&a) & 1 == 0);
                0.0
            }
            "__get_PRIMASK" => f64::from(u8::from(!m.interrupts_enabled.get())),
            "strlen" => m.c_text(&a)?.len() as f64,
            "atoi" | "atol" => {
                let s = String::from_utf16_lossy(&m.c_text(&a)?);
                let s = s.trim_start_matches(|c: char| c.is_whitespace() || c == '\u{feff}');
                let (sign, digits) = match s.strip_prefix('-') {
                    Some(rest) => (-1.0, rest),
                    None => (1.0, s.strip_prefix('+').unwrap_or(s)),
                };
                let end = digits.bytes().take_while(u8::is_ascii_digit).count();
                f64::from(to_int32(sign * digits[..end].parse::<f64>().unwrap_or(0.0)))
            }
            "srand" => {
                self.random.set(u32_of(&a));
                0.0
            }
            "rand" => {
                let next = self
                    .random
                    .get()
                    .wrapping_mul(1_103_515_245)
                    .wrapping_add(12345);
                self.random.set(next);
                f64::from(next >> 16 & 0x7fff)
            }
            // Without a _write of its own, printf output goes to the console (as the STM32 interpreter does).
            "printf" => {
                let out = m.format_printf(args)?;
                if !out.is_empty() {
                    let line = String::from_utf16_lossy(&out);
                    let line = line
                        .strip_suffix('\n')
                        .map_or(&*line, |l| l.strip_suffix('\r').unwrap_or(l));
                    print(m, line)?;
                }
                out.len() as f64
            }
            "puts" => {
                let line = m.c_text(&a)?;
                print(m, &String::from_utf16_lossy(&line))?;
                line.len() as f64 + 1.0
            }
            "putchar" => {
                let code = u32_of(&a) as u8;
                if code == b'\n' {
                    let line = std::mem::take(&mut *self.line.borrow_mut());
                    print(m, line.strip_suffix('\r').unwrap_or(&line))?;
                } else {
                    self.line.borrow_mut().push(char::from(code));
                }
                f64::from(code)
            }
            _ => {
                if let Some(v) = m.string_call(name, args)? {
                    return Ok(Some(v));
                }
                let unknown = name
                    .strip_prefix("R_")
                    .is_some_and(|rest| rest.starts_with(|c: char| c.is_ascii_uppercase()));
                if unknown {
                    return fail(format!("지원하지 않는 FSP API: {name} — 내장 해석기는 {SUPPORTED}를 실행합니다. 다른 FSP 기능은 시뮬레이터 실행 방식을 ARM GCC 빌드로 바꿔 실행하세요."));
                }
                return Ok(None);
            }
        };
        Ok(Some(num(answer)))
    }
    /// R_BSP_SoftwareDelay counts CPU cycles: the program waits there (interrupts still run).
    async fn delay(&self, m: &Rc<Machine>, args: &[Value]) -> R<Value> {
        let (delay, units) = (arg(args, 0), arg(args, 1));
        let delay = match delay {
            Value::Num(n) if n.is_finite() && n.fract() == 0.0 && n >= 0.0 => n,
            _ => return fail("R_BSP_SoftwareDelay: 지연 값은 0 이상의 정수입니다."),
        };
        let units = number(&units);
        if ![1.0, 1000.0, 1_000_000.0].contains(&units) {
            return fail("R_BSP_SoftwareDelay: 단위는 BSP_DELAY_UNITS_MICROSECONDS · MILLISECONDS · SECONDS입니다.");
        }
        let ms = delay * units / 1000.0;
        if ms > 3_600_000.0 {
            return fail("R_BSP_SoftwareDelay: 한 번에 1시간까지 기다릴 수 있습니다.");
        }
        if m.atomic.get() != 0.0 {
            return fail("R_BSP_SoftwareDelay: 이 위치에서는 기다릴 수 없습니다.");
        }
        // Waits of a few microseconds (bit-banging, a pin toggled every 2 µs) pass in place as delayMicroseconds does, up
        // to SHORT_WAIT in a row; then one is a real wait, so a 20 ms tick takes a few hundred waits and interrupts still
        // run.
        let gathered = self.short_wait.get() + ms;
        if ms < SHORT_WAIT && !m.in_isr() && gathered < SHORT_WAIT {
            self.short_wait.set(gathered);
            m.micro_time.set(m.micro_time.get() + ms * 1000.0);
            return Ok(num(0.0));
        }
        self.short_wait.set(0.0);
        stop(m, Request::Wait(ms.max(0.001))).await;
        Ok(num(0.0))
    }
    /// __WFI: the core sleeps until an interrupt is taken (WFI is Sleep: a watchdog with its stop control does not count
    /// meanwhile). WFE is the core's own wait: no low power mode.
    async fn wait(self: &Rc<Self>, m: &Rc<Machine>, sleeps: bool) -> R<Value> {
        if m.in_isr() {
            return Ok(num(0.0));
        }
        let seen = self.irq.taken.get();
        let mut frozen = Vec::new();
        if sleeps {
            for st in &self.dogs {
                if st.stops.get() && self.dog_freeze(m, st) {
                    frozen.push(st.clone());
                }
            }
        }
        while self.irq.taken.get() == seen {
            stop(m, Request::Wait(0.1)).await;
        }
        for st in frozen {
            self.dog_count(m, &st)?;
        }
        Ok(num(0.0))
    }
}
fn print(m: &Machine, line: &str) -> R<()> {
    abi::host_fn(m, "fsp.print", &[text(line)]).map(|_| ())
}
