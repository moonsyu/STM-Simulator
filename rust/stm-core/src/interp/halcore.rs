//! The core of the STM32 HAL on the built-in interpreter, first part (`src/hal.js`; feature 62 stage 6): the GPIO, the
//! clocks, the ADC with its interrupt, timer trigger and DMA paths, the small queries, and the C library calls that
//! print or count.
//!
//! A program's HAL_GPIO_Init is checked against the Pinout as the board would show it: a pin set another way than its
//! peripheral needs stops the program with what to set.

use super::board::Watcher;
use super::exec::invoke;
use super::haldma::{Source, Stream, Widths};
use super::halwdg::field;
use super::{abi, fail, Fault, Machine, Value, R};
use crate::cparse::to_int32;
use crate::jsval::js_number;
use crate::mcu;
use crate::periph;
use serde_json::{Map, Value as Json};
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

/// A pin of the Pinout.
struct Pin {
    function: String,
    pull: f64,
    edge: String,
    initial: f64,
    open_drain: bool,
    signal: String,
}
/// The clocks of the Clock Configuration, or the single clock the timers run on.
pub struct Clocks {
    pub timer: f64,
    /// HCLK, SYSCLK, PCLK1 and PCLK2 of the clock tree.
    pub tree: Option<[f64; 4]>,
}
#[derive(Clone, Copy)]
struct Rank {
    channel: f64,
    sampling: usize,
}
struct Adc {
    id: String,
    ranks: RefCell<Vec<Option<Rank>>>,
    /// The channel of rank 1.
    channel: Cell<Option<f64>>,
    count: usize,
    trigger: Option<&'static str>,
    scan: bool,
    continuous: bool,
    prescaler: f64,
    active: Cell<bool>,
    value: Cell<f64>,
    /// The value was read, the end of conversion waits, and what has been told once.
    read: Cell<bool>,
    ended: Cell<bool>,
    told_same: Cell<bool>,
    told_poll: Cell<bool>,
    generation: Cell<u32>,
    stream: RefCell<Option<Rc<Stream>>>,
}
pub struct Core {
    family: String,
    f1: bool,
    clocks: Clocks,
    ports: Vec<String>,
    pins: HashMap<String, Pin>,
    peripherals: Json,
    remaps: Json,
    jtag: Vec<String>,
    /// F1: the AFIO clock is on, and the remap macros called.
    afio: Cell<bool>,
    called: RefCell<HashSet<String>>,
    adc_divider: Cell<f64>,
    ready: RefCell<HashSet<String>>,
    latches: RefCell<HashMap<String, f64>>,
    adcs: RefCell<Vec<Rc<Adc>>>,
    /// The handles that were initialized, by peripheral.
    handles: RefCell<Vec<(String, Value)>>,
    /// The I2C and SPI instances: clock and whether it is a slave; and the one of each the circuit's engine is set to.
    buses: RefCell<Vec<(String, f64, bool)>>,
    using: RefCell<[String; 2]>,
    random: Cell<i32>,
    /// What ITM_SendChar and putchar have gathered of a line.
    itm: RefCell<String>,
    line: RefCell<String>,
}
fn num(n: f64) -> Value {
    Value::Num(n)
}
fn text(s: &str) -> Value {
    Value::Str(Rc::from(s))
}
fn raw(v: &Value) -> f64 {
    v.num().unwrap_or(f64::NAN)
}
fn int(v: &Value, min: f64, max: f64, label: &str) -> R<f64> {
    match v {
        Value::Num(n) if n.is_finite() && n.fract() == 0.0 && *n >= min && *n <= max => Ok(*n),
        _ => fail(format!(
            "{label}: {}~{} 범위의 정수가 필요합니다.",
            js_number(min),
            js_number(max)
        )),
    }
}
fn round(n: f64) -> f64 {
    (n + 0.5).floor()
}
fn at(m: &Machine, ptr: &Value) -> R<Value> {
    m.get(&m.pointer_cell(ptr.clone(), &num(0.0))?)
}
fn runtime(m: &Machine, name: &str, args: &[Value]) -> R<Value> {
    abi::host_call(m, name, args, false)
}
fn string_list(v: &Json) -> Vec<String> {
    v.as_array()
        .map(|l| {
            l.iter()
                .filter_map(Json::as_str)
                .map(String::from)
                .collect()
        })
        .unwrap_or_default()
}
/// The sampling times of an F1 in half cycles, and of an F4 in cycles.
const F1_SAMPLING: [f64; 8] = [1.5, 7.5, 13.5, 28.5, 41.5, 55.5, 71.5, 239.5];
const F4_SAMPLING: [f64; 8] = [3.0, 15.0, 28.0, 56.0, 84.0, 112.0, 144.0, 480.0];
const NO_F1: [&str; 4] = [
    "HAL_PWREx_EnableOverDrive",
    "__HAL_PWR_VOLTAGESCALING_CONFIG",
    "HAL_PWREx_ControlVoltageScaling",
    "__HAL_RCC_SYSCFG_CLK_ENABLE",
];

impl Core {
    /// `config`: the checked MCU settings; `tree`: HCLK, SYSCLK, PCLK1, PCLK2 when there is a clock tree.
    pub fn new(config: &Json, tree: Option<[f64; 4]>) -> R<Rc<Core>> {
        let family = config["family"]
            .as_str()
            .unwrap_or(mcu::DEFAULT_FAMILY)
            .to_string();
        let profile = mcu::profile(&family).map_err(Fault::Error)?;
        let word = |v: &Json, key: &str| v[key].as_str().unwrap_or("").to_string();
        let pins = config["pins"].as_object().cloned().unwrap_or_default();
        let pins = pins
            .into_iter()
            .map(|(name, p)| {
                let pull = ["NOPULL", "PULLUP", "PULLDOWN"]
                    .iter()
                    .position(|x| p["pull"] == **x);
                let pin = Pin {
                    function: word(&p, "function"),
                    pull: pull.map_or(-1.0, |i| i as f64),
                    edge: word(&p, "edge"),
                    initial: p["initial"].as_f64().unwrap_or(0.0),
                    open_drain: p["outputType"] == "OD",
                    signal: word(&p, "signal"),
                };
                (name, pin)
            })
            .collect();
        Ok(Rc::new(Core {
            f1: profile["pinMux"] == "remap",
            clocks: Clocks {
                timer: config["timerClockHz"].as_f64().unwrap_or(f64::NAN),
                tree,
            },
            ports: string_list(&profile["ports"]),
            pins,
            peripherals: config["peripherals"].clone(),
            remaps: profile["remaps"].clone(),
            jtag: string_list(&profile["jtagPins"]),
            afio: Cell::new(false),
            called: RefCell::default(),
            adc_divider: Cell::new(2.0),
            ready: RefCell::default(),
            latches: RefCell::default(),
            adcs: RefCell::default(),
            handles: RefCell::default(),
            buses: RefCell::default(),
            using: RefCell::default(),
            random: Cell::new(1),
            itm: RefCell::default(),
            line: RefCell::default(),
            family,
        }))
    }
    /// The handle a pointer is for, of a peripheral the Pinout has on.
    pub fn handle(&self, m: &Machine, ptr: &Value, kind: &str) -> R<(Value, String)> {
        let h = at(m, ptr)?;
        if !matches!(&h, Value::Struct(s) if s.ty.strip_suffix("_HandleTypeDef") == Some(kind)) {
            return fail(format!("{kind} 핸들 포인터가 필요합니다."));
        }
        let id = field(&h, "Instance")?.text();
        if self
            .peripherals
            .get(&id)
            .is_none_or(|p| p["enabled"].as_bool() != Some(true))
        {
            return fail(format!(
                "{id}: Pinout & Configuration에서 주변장치를 활성화하세요."
            ));
        }
        Ok((h, id))
    }
    /// The peripheral of a handle that was initialized.
    pub fn require(&self, m: &Machine, ptr: &Value, kind: &str) -> R<String> {
        let (h, id) = self.handle(m, ptr, kind)?;
        let there = self.handles.borrow().iter().any(|(k, x)| {
            *k == id && matches!((x, &h), (Value::Struct(a), Value::Struct(b)) if Rc::ptr_eq(a, b))
        });
        if !there {
            return fail(format!("{id}: HAL 초기화가 필요합니다."));
        }
        if kind == "I2C" || kind == "SPI" {
            self.select(m, &id)?;
        }
        Ok(id)
    }
    /// The circuit has one I2C and one SPI engine: a transfer on another instance (hi2c2 after hi2c1) moves it to that
    /// instance's pins and speed first. Transfers are sequential, so each instance sees only its own devices.
    fn select(&self, m: &Machine, id: &str) -> R<()> {
        let slot = usize::from(id.starts_with("SPI"));
        if self.using.borrow()[slot] == id {
            return Ok(());
        }
        let Some((_, clock, slave)) = self.buses.borrow().iter().find(|(k, ..)| k == id).cloned()
        else {
            return Ok(());
        };
        self.using.borrow_mut()[slot] = id.into();
        if slot == 0 {
            abi::host_fn(m, "bus.useI2c", &[text(id), num(clock)])?;
            return Ok(());
        }
        m.buses.borrow().slave_is(None, Some(slave));
        abi::host_fn(m, "bus.useSpi", &[text(id), num(clock), Value::Bool(slave)]).map(|_| ())
    }
    fn open(&self, m: &Machine, id: &str, clock: f64, slave: bool) -> R<()> {
        let mut buses = self.buses.borrow_mut();
        buses.retain(|(k, ..)| k != id);
        buses.push((id.into(), clock, slave));
        drop(buses);
        self.using.borrow_mut()[usize::from(id.starts_with("SPI"))].clear();
        self.select(m, id)
    }
    /// HAL_xxx_Init of a UART, I2C, SPI, ADC or timer: its settings are checked against the Pinout and what the built-in
    /// interpreter supports.
    pub fn init_peripheral(&self, m: &Rc<Machine>, name: &str, args: &[Value]) -> R<()> {
        let arg = |i: usize| args.get(i).cloned().unwrap_or(Value::Undefined);
        let ptr = arg(0);
        let short = name.trim_start_matches("HAL_").trim_end_matches("_Init");
        let (kind, mode) = short.split_once('_').unwrap_or((short, ""));
        let (h, id) = self.handle(m, &ptr, kind)?;
        let init = field(&h, "Init")?;
        abi::host_fn(
            m,
            "hal.callback",
            &[text(&format!("HAL_{short}_MspInit")), ptr.clone()],
        )?;
        let get = |key: &str| field(&init, key);
        let is = |key: &str, value: f64| get(key).map(|v| v.num() == Some(value));
        let any = |keys: &[&str]| -> R<bool> {
            for key in keys {
                if get(key)?.truthy() {
                    return Ok(true);
                }
            }
            Ok(false)
        };
        let config = &self.peripherals[&id];
        match kind {
            "UART" => {
                if config["mode"] == "synchronous" {
                    return fail(format!("{id}: Pinout에서 동기(Synchronous) 모드입니다. HAL_USART_Init을 사용하세요."));
                }
                let mut plain = periph::is_serial(&id) && is("Mode", 12.0)?;
                for key in [
                    "WordLength",
                    "StopBits",
                    "Parity",
                    "HwFlowCtl",
                    "OverSampling",
                ] {
                    plain &= is(key, 0.0)?;
                }
                if !plain {
                    return fail(format!("{id}: 내장 해석기는 비동기 8N1, TX/RX, 흐름제어 없음, oversampling 16만 지원합니다. 다른 설정(9비트·패리티·정지 비트 2·한 방향·oversampling 8)은 ARM GCC 시뮬레이터로 실행하세요."));
                }
                let baud = raw(&get("BaudRate")?);
                if config["baud"].as_f64() != Some(baud) {
                    return fail(format!("{id}: 소스와 Pinout의 baud rate가 다릅니다."));
                }
                abi::host_fn(m, "bus.openUart", &[text(&id), num(baud)])?;
                m.buses.borrow().uart_ready(&id, baud);
            }
            "I2C" => {
                let clock = raw(&get("ClockSpeed")?);
                let known =
                    ["I2C1", "I2C2", "I2C3"].contains(&&*id) && is("AddressingMode", 16384.0)?;
                if !known
                    || config["clock"].as_f64() != Some(clock)
                    || any(&["DualAddressMode", "GeneralCallMode"])?
                {
                    return fail(format!("{id}: 7비트 주소와 Pinout의 속도를 사용하세요."));
                }
                if id == "I2C1" {
                    let own = f64::from(to_int32(get("OwnAddress1")?.num().unwrap_or(0.0)) >> 1);
                    m.buses.borrow().slave_is(Some(own), None);
                    abi::host_fn(m, "bus.ownAddress", &[num(own)])?;
                }
                self.open(m, &id, clock, false)?;
            }
            "SPI" => {
                let slave = is("Mode", 0.0)?;
                let odd = [
                    "CLKPolarity",
                    "CLKPhase",
                    "FirstBit",
                    "CRCCalculation",
                    "TIMode",
                ];
                let plain = (slave || is("Mode", 260.0)?)
                    && is("Direction", 0.0)?
                    && is("DataSize", 0.0)?
                    && is("NSS", 512.0)?;
                if !plain || any(&odd)? {
                    return fail(format!("{id}: 내장 해석기는 master 또는 slave, 8비트, mode 0, MSB first, software NSS만 지원합니다. 다른 설정(CPOL·CPHA·16비트·LSB first)은 ARM GCC 시뮬레이터로 실행하세요."));
                }
                if !["SPI1", "SPI2", "SPI3"].contains(&&*id) {
                    return fail(format!("{id}: SPI 인스턴스가 아닙니다."));
                }
                self.open(m, &id, config["clock"].as_f64().unwrap_or(f64::NAN), slave)?;
            }
            "ADC" => self.adc_init(&id, &init)?,
            _ => {
                let tim = m.tim.borrow().clone();
                if let Some(tim) = tim {
                    tim.init(m, &ptr, mode, &arg(1))?;
                }
            }
        }
        let mut handles = self.handles.borrow_mut();
        handles.retain(|(k, _)| *k != id);
        handles.push((id, h));
        Ok(())
    }
    fn pin_for(&self, function: &str) -> R<String> {
        match self.pins.iter().find(|(_, p)| p.function == function) {
            Some((name, _)) => Ok(name.clone()),
            None => fail(format!("{function}: 핀을 지정하세요.")),
        }
    }
    /// The pins of a port a mask names.
    fn pins_of(&self, port: &Value, mask: &Value) -> R<Vec<String>> {
        let letter = match port {
            Value::Str(s) => s
                .strip_prefix("GPIO")
                .filter(|p| self.ports.iter().any(|x| x == p))
                .map(String::from),
            _ => None,
        };
        let Some(letter) = letter else {
            let known: Vec<String> = self.ports.iter().map(|p| format!("GPIO{p}")).collect();
            return fail(format!("GPIO 포트를 확인하세요 ({}).", known.join(", ")));
        };
        let mask = int(mask, 1.0, 65535.0, "GPIO 핀 마스크")? as u32;
        Ok((0..16)
            .filter(|i| mask & (1 << i) != 0)
            .map(|i| format!("P{letter}{i}"))
            .collect())
    }
    fn configured(&self, pin: &str) -> R<&Pin> {
        match self.pins.get(pin) {
            Some(p) if !["Reset", "Reserved"].contains(&&*p.function) => Ok(p),
            _ => fail(format!("{pin}: Pinout에서 핀을 활성화하세요.")),
        }
    }
    /// Whether the Pinout has a CAN controller on (halcan.rs answers its HAL then).
    pub fn can_enabled(&self) -> bool {
        ["CAN1", "CAN2"]
            .iter()
            .any(|id| self.peripherals[*id]["enabled"].as_bool() == Some(true))
    }
    /// PCLK1 of an F4.
    pub fn pclk1(&self) -> f64 {
        let timer = self.clocks.timer;
        match self.clocks.tree {
            Some(tree) => round(tree[2]),
            None if timer > 42e6 => timer / 2.0,
            None => timer,
        }
    }
    // ---- STM32F1 specifics: AFIO clock and remaps, JTAG release, ADC clock prescaler and calibration.
    fn has_called(&self, name: &str) -> bool {
        self.called.borrow().contains(name)
    }
    /// What only the F1 has (None: the call is of both families).
    pub fn call_f1(&self, m: &Machine, name: &str, a: &Value) -> R<Option<Value>> {
        let some = |n: f64| Ok(Some(num(n)));
        match name {
            "__HAL_RCC_AFIO_CLK_ENABLE" => {
                self.afio.set(true);
                some(0.0)
            }
            "HAL_RCCEx_PeriphCLKConfig" => {
                let config = at(m, a)?;
                if to_int32(raw(&field(&config, "PeriphClockSelection")?)) & 2 != 0 {
                    let choice = to_int32(raw(&field(&config, "AdcClockSelection")?)) >> 14 & 3;
                    self.adc_divider.set(f64::from(choice * 2 + 2));
                }
                some(0.0)
            }
            "HAL_ADCEx_Calibration_Start" => {
                self.adc(m, a)?;
                some(0.0)
            }
            "HAL_RCC_GetPCLK1Freq" => {
                let timer = self.clocks.timer;
                some(match self.clocks.tree {
                    Some(tree) => round(tree[2]),
                    None if timer > 36e6 => timer / 2.0,
                    None => timer,
                })
            }
            _ if NO_F1.contains(&name) => fail(format!("{name}: STM32F103에는 없는 기능입니다.")),
            _ => {
                let remap = name.strip_prefix("__HAL_AFIO_REMAP_").is_some_and(|rest| {
                    !rest.is_empty() && rest.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
                });
                if !remap {
                    return Ok(None);
                }
                if !self.afio.get() {
                    return fail(format!(
                        "{name}: 먼저 __HAL_RCC_AFIO_CLK_ENABLE()로 AFIO 클록을 켜세요."
                    ));
                }
                self.called.borrow_mut().insert(name.into());
                some(0.0)
            }
        }
    }
    /// F1 pins: the JTAG pins need SWJ_NOJTAG, remapped signals their __HAL_AFIO_REMAP_* first, EXTI on B..D the AFIO
    /// clock.
    fn check_f1(&self, pin: &str, p: &Pin) -> R<()> {
        if ["PD0", "PD1"].contains(&pin) && !self.has_called("__HAL_AFIO_REMAP_PD01_ENABLE") {
            return fail(format!("{pin}: 리셋 후 OSC_IN/OSC_OUT 핀입니다. __HAL_AFIO_REMAP_PD01_ENABLE()을 먼저 호출하세요."));
        }
        let released = ["NOJTAG", "DISABLE"]
            .iter()
            .any(|s| self.has_called(&format!("__HAL_AFIO_REMAP_SWJ_{s}")));
        if self.jtag.iter().any(|j| j == pin) && !released {
            return fail(format!("{pin}: 리셋 후 JTAG 핀입니다. __HAL_AFIO_REMAP_SWJ_NOJTAG()를 먼저 호출하세요 (SWD는 유지)."));
        }
        let id = p.function.split('_').next().unwrap_or("");
        if let Some(options) = self.remaps.get(id).and_then(Json::as_array) {
            let mut assigned = Map::new();
            for (name, q) in &self.pins {
                if let Some(signal) = q
                    .function
                    .strip_prefix(id)
                    .and_then(|s| s.strip_prefix('_'))
                {
                    assigned.insert(signal.into(), Json::from(&**name));
                }
            }
            let chosen =
                mcu::remap_for(&self.family, id, &Json::Object(assigned)).map_err(Fault::Error)?;
            let needs = |o: &Json| o["macro"].as_str().map(String::from);
            if let Some(needed) = chosen.and_then(|i| needs(&options[i])) {
                if !self.has_called(&needed) {
                    return fail(format!(
                        "{pin}: {id} 신호가 리맵 핀에 있습니다. {needed}()를 먼저 호출하세요."
                    ));
                }
            }
            let others = options
                .iter()
                .enumerate()
                .filter(|(i, _)| Some(*i) != chosen);
            if let Some(wrong) = others
                .filter_map(|(_, o)| needs(o))
                .find(|name| self.has_called(name))
            {
                return fail(format!("{pin}: {wrong}()가 {id}를 다른 핀으로 옮겼습니다. Pinout의 핀 묶음과 맞추세요."));
            }
        }
        if p.function == "GPIO_EXTI" && !pin.starts_with("PA") && !self.afio.get() {
            let port = &pin[1..2];
            return fail(format!(
                "{pin}: EXTI를 포트 {port}에 연결하려면 __HAL_RCC_AFIO_CLK_ENABLE()가 필요합니다."
            ));
        }
        Ok(())
    }
    // ---- GPIO
    /// F1 alternate function inputs (USART RX, SPI MISO, capture channels) are GPIO_MODE_INPUT as CubeMX writes them by
    /// default, or GPIO_MODE_AF_PP when the .ioc says so: the NUCLEO-F103RB board template sets PA2 and PA3 together,
    /// and that code must run as it is.
    fn is_f1_input(&self, function: &str) -> bool {
        if !self.f1 {
            return false;
        }
        let spi = ["SPI1_MISO", "SPI2_MISO", "SPI3_MISO"].contains(&function);
        let captures = || {
            let (id, channel) = function.split_once('_').unwrap_or(("", ""));
            let timer = id.len() == 4
                && id.starts_with("TIM")
                && channel.len() == 3
                && channel.starts_with("CH");
            timer
                && ["capture", "encoder"]
                    .iter()
                    .any(|m| self.peripherals[id]["mode"] == **m)
        };
        function.ends_with("_RX") || spi || captures()
    }
    fn gpio_init(&self, m: &Machine, port: &Value, config: &Value) -> R<()> {
        let init = at(m, config)?;
        let (mask, mode, pull) = (
            field(&init, "Pin")?,
            field(&init, "Mode")?,
            field(&init, "Pull")?,
        );
        let (mode, pull) = (raw(&mode), raw(&pull));
        for pin in self.pins_of(port, &mask)? {
            let given = self.pins.get(&pin);
            if given.is_some_and(|p| p.function == "Reserved") {
                // The older CAN and I2S examples on Reserved pins.
                let af = if self.f1 {
                    num(0.0)
                } else {
                    field(&init, "Alternate")?
                };
                let remapped = self.f1.then(|| self.has_called("__HAL_AFIO_REMAP_CAN1_2"));
                let routes = m.routes.borrow().clone();
                if routes.configure(remapped, &pin, mode, raw(&af)) {
                    runtime(m, "pinMode", &[text(&pin), text("INPUT")])?;
                    continue;
                }
            }
            // A camera line of the DCMI: a Reserved pin that keeps its signal (DCMI_D0 …). The generated MX_GPIO_Init
            // sets its alternate function; the camera model hands its frame to the DCMI without the lines.
            if given.is_some_and(|p| p.function == "Reserved" && p.signal.starts_with("DCMI_")) {
                if mode != 2.0 || raw(&field(&init, "Alternate")?) != 13.0 {
                    return fail(format!(
                        "{pin}: DCMI 핀은 GPIO_MODE_AF_PP와 GPIO_AF13_DCMI로 설정하세요."
                    ));
                }
                self.ready.borrow_mut().insert(pin);
                continue;
            }
            let p = self.configured(&pin)?;
            self.set_pin(m, &pin, p, mode, pull, &init)?;
        }
        Ok(())
    }
    fn set_pin(
        &self,
        m: &Machine,
        pin: &str,
        p: &Pin,
        mode: f64,
        pull: f64,
        init: &Value,
    ) -> R<()> {
        let function = &*p.function;
        let f1_input = self.is_f1_input(function);
        let analog = function == "Analog" || function.starts_with("ADC1_");
        let i2c = ["I2C1_", "I2C2_", "I2C3_"]
            .iter()
            .any(|s| function.starts_with(s));
        let expected = match function {
            "GPIO_Output" if p.open_drain => 17.0,
            "GPIO_Output" => 1.0,
            "GPIO_Input" => 0.0,
            _ if f1_input => 0.0,
            "GPIO_EXTI" => f64::from(match &*p.edge {
                "RISING" => 0x1011_0000,
                "FALLING" => 0x1021_0000,
                _ => 0x1031_0000,
            }),
            _ if analog || function.starts_with("DAC_") => 3.0,
            _ if i2c => 18.0,
            _ => 2.0,
        };
        // A program may change what a pin of its own does while it runs.
        let again = self.ready.borrow().contains(pin);
        let changes = again
            && (["GPIO_Output", "GPIO_Input"].contains(&function)
                && [0.0, 1.0, 17.0, 3.0].contains(&mode)
                || analog && [0.0, 3.0].contains(&mode));
        let fits = mode == expected || expected == 1.0 && mode == 17.0 || f1_input && mode == 2.0;
        if !changes && (!fits || pull != p.pull) {
            return fail(format!(
                "{pin}: HAL_GPIO_Init 모드/풀 설정과 Pinout이 다릅니다."
            ));
        }
        if self.f1 {
            self.check_f1(pin, p)?;
        } else if mode == 2.0 || mode == 18.0 {
            let serial = periph::serial_function(function)
                .map(String::from)
                .or_else(|| {
                    function
                        .strip_suffix("_CK")
                        .filter(|id| id.len() == 6 && id.starts_with("USART"))
                        .map(String::from)
                });
            let af = match serial {
                Some(id) => periph::serial_af(&id),
                None => periph::bus_af(function, pin).unwrap_or_else(|| {
                    if function.starts_with("SDIO_") {
                        12
                    } else {
                        periph::timer_af(function.split('_').next().unwrap_or(""))
                    }
                }),
            };
            if raw(&field(init, "Alternate")?) != f64::from(af) {
                return fail(format!("{pin}: GPIO Alternate(AF) 설정을 확인하세요."));
            }
        }
        self.ready.borrow_mut().insert(pin.into());
        if mode == 1.0 || mode == 17.0 {
            let level = self.latches.borrow().get(pin).copied().unwrap_or(p.initial);
            let args = [text(pin), Value::Bool(mode == 17.0), num(pull), num(level)];
            abi::host_fn(m, "gpio.output", &args)?;
        } else if mode == 3.0 {
            // RM0390 7.3.12: analog mode disables both weak pulls and the digital input.
            m.set_pin_mode(pin, "ANALOG")?;
        } else {
            let how = if pull == 1.0 {
                "INPUT_PULLUP"
            } else if pull == 2.0 {
                "INPUT_PULLDOWN"
            } else {
                "INPUT"
            };
            runtime(m, "pinMode", &[text(pin), text(how)])?;
        }
        if function == "GPIO_EXTI" {
            let level = f64::from(u8::from(abi::host_fn(m, "read", &[text(pin)])?.truthy()));
            m.watch_pin(pin, &p.edge, level, Watcher::Exti);
        }
        Ok(())
    }
    fn gpio(&self, m: &Machine, name: &str, port: &Value, mask: &Value, state: &Value) -> R<f64> {
        let pins = self.pins_of(port, mask)?;
        if name == "HAL_GPIO_ReadPin" {
            for pin in &pins {
                self.configured(pin)?;
            }
            for pin in &pins {
                if runtime(m, "digitalRead", &[text(pin)])?.truthy() {
                    return Ok(1.0);
                }
            }
            return Ok(0.0);
        }
        for pin in &pins {
            let p = self.configured(pin)?;
            if name == "HAL_GPIO_DeInit" {
                runtime(m, "pinMode", &[text(pin), text("INPUT")])?;
                m.board.unwatch(pin);
                continue;
            }
            if p.function != "GPIO_Output" {
                return fail(format!("{pin}: GPIO_Output으로 설정하세요."));
            }
            // A toggle has the level the pin does not have now.
            let level = if name == "HAL_GPIO_TogglePin" {
                Value::Undefined
            } else {
                num(int(state, 0.0, 1.0, "GPIO 상태")?)
            };
            let level = raw(&abi::host_fn(m, "gpio.write", &[text(pin), level])?);
            self.latches.borrow_mut().insert(pin.clone(), level);
        }
        Ok(0.0)
    }
    /// __HAL_RCC_xxx_CLK_ENABLE of a peripheral the models have: None for another name.
    fn clock_enable(&self, name: &str) -> R<bool> {
        let Some(id) = name
            .strip_prefix("__HAL_RCC_")
            .and_then(|s| s.strip_suffix("_CLK_ENABLE"))
        else {
            return Ok(false);
        };
        let one_of = |prefix: &str, ends: &str| {
            id.strip_prefix(prefix)
                .is_some_and(|s| s.len() == 1 && ends.contains(s))
        };
        let known = ["SYSCFG", "PWR", "ADC1", "SDIO", "DCMI", "DAC"].contains(&id)
            || one_of("GPIO", "ABCDH")
            || one_of("USART", "1236")
            || one_of("UART", "45")
            || one_of("I2C", "123")
            || one_of("SPI", "123")
            || one_of("TIM", "12345678")
            || one_of("DMA", "12");
        if !known || !self.f1 {
            return Ok(known);
        }
        match id {
            "TIM5" | "TIM8" => fail(format!(
                "STM32F103RB에는 {id}가 없습니다(TIM1~TIM4만 있습니다)."
            )),
            "I2C3" | "SPI3" => fail(format!(
                "STM32F103RB에는 {id}가 없습니다(I2C1·I2C2, SPI1·SPI2만 있습니다)."
            )),
            "GPIOH" => fail("STM32F103RB에는 GPIOH가 없습니다."),
            "TIM6" | "TIM7" => fail(format!(
                "STM32F103RB에는 {id}이 없습니다(기본 타이머 TIM6/TIM7은 STM32F446RE에 있습니다)."
            )),
            _ => Ok(true),
        }
    }
    // ---- the ADC
    fn pclk2(&self) -> f64 {
        self.clocks.tree.map_or(self.clocks.timer, |t| t[3])
    }
    /// The state of an ADC handle that was initialized.
    fn adc(&self, m: &Machine, ptr: &Value) -> R<Rc<Adc>> {
        let id = self.require(m, ptr, "ADC")?;
        match self.adcs.borrow().iter().find(|a| a.id == id) {
            Some(a) => Ok(a.clone()),
            None => fail(format!("{id}: HAL 초기화가 필요합니다.")),
        }
    }
    fn chosen(&self, m: &Machine, ptr: &Value) -> R<Rc<Adc>> {
        let adc = self.adc(m, ptr)?;
        if adc.channel.get().is_none() {
            return fail("ADC 채널 설정이 필요합니다.");
        }
        Ok(adc)
    }
    /// The checks of HAL_ADC_Init and the state it makes.
    fn adc_init(&self, id: &str, init: &Value) -> R<()> {
        let get = |key: &str| field(init, key);
        let conversions = get("NbrOfConversion")?;
        let count = if conversions.truthy() {
            raw(&conversions)
        } else {
            1.0
        };
        let wrong_count = count.fract() != 0.0 || !(1.0..=16.0).contains(&count);
        let scans = get("ScanConvMode")?;
        let source = raw(&get("ExternalTrigConv")?);
        let (trigger, scan, prescaler);
        if self.f1 {
            let several = raw(&scans) == 256.0;
            let sources = [917_504.0, 524_288.0];
            if get("DataAlign")?.truthy()
                || !sources.contains(&source)
                || wrong_count
                || count > 1.0 && !several
            {
                return fail("ADC1: 오른쪽 정렬, 소프트웨어 시작(ADC_SOFTWARE_START) 또는 TIM3 TRGO 트리거, 스캔 시 ADC_SCAN_ENABLE과 NbrOfConversion 1~16을 지원합니다.");
            }
            let hz = self.pclk2() / self.adc_divider.get();
            if hz > 14e6 {
                return fail(format!("ADC1: ADC 클록 {} MHz가 14 MHz를 넘습니다. HAL_RCCEx_PeriphCLKConfig로 RCC_ADCPCLK2_DIV6 등을 설정하세요.", js_number(hz / 1e6)));
            }
            trigger = (source == sources[1]).then_some("T3_TRGO");
            scan = several;
            prescaler = self.adc_divider.get();
        } else {
            let edge = raw(&get("ExternalTrigConvEdge")?);
            let timer = match source {
                100_663_296.0 => Some("T2_TRGO"),
                134_217_728.0 => Some("T3_TRGO"),
                234_881_024.0 => Some("T8_TRGO"),
                _ => None,
            };
            let triggered = edge == 268_435_456.0;
            let wrong = get("Resolution")?.truthy()
                || get("DataAlign")?.truthy()
                || !(edge == 0.0 || triggered && timer.is_some())
                || wrong_count
                || count > 1.0 && !scans.truthy();
            if wrong {
                return fail("ADC1: 12비트, 오른쪽 정렬, 소프트웨어 시작 또는 TIM2/TIM3/TIM8 TRGO 상승 엣지 트리거, 스캔 시 NbrOfConversion 1~16을 지원합니다.");
            }
            let clock = raw(&get("ClockPrescaler")?) / 65536.0;
            if ![0.0, 1.0, 2.0, 3.0].contains(&clock) {
                return fail("ADC1: ClockPrescaler를 확인하세요.");
            }
            trigger = timer.filter(|_| triggered);
            scan = scans.truthy();
            prescaler = clock * 2.0 + 2.0;
        }
        let made = Rc::new(Adc {
            id: id.into(),
            ranks: RefCell::default(),
            channel: Cell::new(None),
            count: count as usize,
            trigger,
            scan,
            continuous: get("ContinuousConvMode")?.truthy(),
            prescaler,
            active: Cell::new(false),
            value: Cell::new(0.0),
            read: Cell::new(false),
            ended: Cell::new(false),
            told_same: Cell::new(false),
            told_poll: Cell::new(false),
            generation: Cell::new(0),
            stream: RefCell::new(None),
        });
        let mut adcs = self.adcs.borrow_mut();
        adcs.retain(|a| a.id != id);
        adcs.push(made);
        Ok(())
    }
    /// The time of a conversion (µs): (sampling + 12) ADC clocks, ADCCLK = PCLK2 / prescaler; F1: sampling + 12.5.
    pub fn conversion_us(&self, sampling: usize) -> f64 {
        if self.f1 {
            return (F1_SAMPLING[sampling & 7] + 12.5) * self.adc_divider.get() * 1e6
                / self.pclk2();
        }
        let prescaler = self
            .adcs
            .borrow()
            .iter()
            .find(|a| a.id == "ADC1")
            .map_or(4.0, |a| a.prescaler);
        (F4_SAMPLING[sampling & 7] + 12.0) * prescaler * 1e6 / self.clocks.timer
    }
    /// A channel's value now. The internal ones: 16 temperature sensor (25 °C), 17 VREFINT (1.21 V), 18 VBAT/4 (3.0 V).
    fn sample(&self, m: &Machine, channel: f64) -> R<f64> {
        Ok(match channel {
            16.0 => 943.0,
            17.0 => 1502.0,
            18.0 => 931.0,
            _ => {
                let pin = self.pin_for(&format!("ADC1_IN{}", js_number(channel)))?;
                raw(&runtime(m, "analogRead", &[text(&pin)])?)
            }
        })
    }
    fn irq(&self) -> &'static str {
        if self.f1 {
            "ADC1_2_IRQn"
        } else {
            "ADC_IRQn"
        }
    }
    /// The end of a conversion interrupts.
    fn converted(&self, m: &Rc<Machine>, adc: &Adc, ptr: &Value) -> R<()> {
        let ptr = ptr.clone();
        m.native_job(
            self.irq(),
            &format!("{}:eoc", adc.id),
            Rc::new(move |m| {
                let (m, ptr) = (m.clone(), ptr.clone());
                Box::pin(async move {
                    let name: Rc<str> = Rc::from("HAL_ADC_ConvCpltCallback");
                    if m.program.functions.contains_key(&name) {
                        return invoke(&m, name, vec![ptr]).await;
                    }
                    Ok(Value::Undefined)
                })
            }),
        )
    }
    fn rank(adc: &Adc, i: usize) -> Option<Rank> {
        adc.ranks.borrow().get(i).copied().flatten()
    }
    fn first(adc: &Adc) -> Rank {
        Rank {
            channel: adc.channel.get().unwrap_or(0.0),
            sampling: 0,
        }
    }
    /// HAL_ADC_Start_IT without a trigger: a conversion after another.
    fn convert(
        self: &Rc<Self>,
        m: &Rc<Machine>,
        adc: Rc<Adc>,
        ptr: Value,
        done: usize,
        at_ms: f64,
    ) -> R<()> {
        let (core, gen) = (self.clone(), adc.generation.get());
        m.native_event(
            at_ms,
            Rc::new(move |m| {
                if adc.generation.get() != gen || !adc.active.get() {
                    return Ok(());
                }
                let x = Self::rank(&adc, done % adc.count).unwrap_or_else(|| Self::first(&adc));
                adc.value.set(core.sample(m, x.channel)?);
                core.converted(m, &adc, &ptr)?;
                let done = done + 1;
                if adc.continuous || done < if adc.scan { adc.count } else { 1 } {
                    let next = Self::rank(&adc, done % adc.count).unwrap_or(x);
                    let at = (m.micro_time.get() + core.conversion_us(next.sampling)) / 1000.0;
                    return core.convert(m, adc.clone(), ptr.clone(), done, at);
                }
                adc.active.set(false);
                Ok(())
            }),
        )
    }
    /// External trigger (a timer's TRGO on its update event): each trigger converts the regular group once, one
    /// HAL_ADC_ConvCpltCallback per conversion. The ADC waits until that timer counts with TRGO = Update Event.
    fn triggered(self: &Rc<Self>, m: &Rc<Machine>, adc: Rc<Adc>, ptr: Value) -> R<()> {
        let gen = adc.generation.get();
        let source = adc.trigger.unwrap_or("T3_TRGO");
        let timer = format!("TIM{}", &source[1..2]);
        let tim = m.tim.borrow().clone();
        let get = |which: u32| {
            tim.as_ref()
                .map_or(Ok(Value::Undefined), |t| t.state_value(&timer, which))
        };
        let core = self.clone();
        let alive = move |adc: &Adc| adc.generation.get() == gen && adc.active.get();
        if !get(1)?.truthy() {
            return m.native_event(
                m.micro_time.get() / 1000.0 + 1.0,
                Rc::new(move |m| {
                    if alive(&adc) {
                        core.triggered(m, adc.clone(), ptr.clone())
                    } else {
                        Ok(())
                    }
                }),
            );
        }
        if get(2)?.num() != Some(32.0) {
            return fail(format!("ADC1 External Trigger {source}: {timer}의 TRGO를 Update Event로 설정하세요(Pinout {timer} Trigger Event Selection)."));
        }
        let us = 1e6 * raw(&get(4)?) * (get(3)?.num().unwrap_or(0.0) + 1.0) / raw(&get(5)?);
        if us < 100.0 {
            return fail(format!("ADC1: 내장 해석기는 트리거 변환을 10 kHz까지 따라갑니다(현재 {timer} {} Hz). Prescaler/Period를 키우거나 ARM GCC 시뮬레이터로 실행하세요.", round(1e6 / us)));
        }
        m.native_event(
            (m.micro_time.get() + us) / 1000.0,
            Rc::new(move |m| {
                if !alive(&adc) {
                    return Ok(());
                }
                let mut at = m.micro_time.get();
                for i in 0..if adc.scan { adc.count } else { 1 } {
                    let x = Self::rank(&adc, i).unwrap_or_else(|| Self::first(&adc));
                    at += core.conversion_us(x.sampling);
                    let (core, adc, ptr) = (core.clone(), adc.clone(), ptr.clone());
                    m.native_event(
                        at / 1000.0,
                        Rc::new(move |m| {
                            if !alive(&adc) {
                                return Ok(());
                            }
                            adc.value.set(core.sample(m, x.channel)?);
                            core.converted(m, &adc, &ptr)
                        }),
                    )?;
                }
                core.triggered(m, adc.clone(), ptr.clone())
            }),
        )
    }
    fn adc_call(self: &Rc<Self>, m: &Rc<Machine>, name: &str, args: &[Value]) -> R<f64> {
        let arg = |i: usize| args.get(i).cloned().unwrap_or(Value::Undefined);
        let ptr = arg(0);
        match name {
            "HAL_ADC_ConfigChannel" => {
                let adc = self.adc(m, &ptr)?;
                let config = at(m, &arg(1))?;
                let channel = int(
                    &field(&config, "Channel")?,
                    0.0,
                    if self.f1 { 17.0 } else { 18.0 },
                    "ADC 채널",
                )?;
                let rank = raw(&field(&config, "Rank")?);
                if rank.fract() != 0.0 || rank.is_nan() || rank < 1.0 || rank > adc.count as f64 {
                    return fail(format!(
                        "ADC Rank는 1~{}(NbrOfConversion)입니다.",
                        adc.count
                    ));
                }
                if channel < 16.0 {
                    self.pin_for(&format!("ADC1_IN{}", js_number(channel)))?;
                }
                let sampling = int(
                    &field(&config, "SamplingTime")?,
                    0.0,
                    7.0,
                    "ADC SamplingTime",
                )? as usize;
                let mut ranks = adc.ranks.borrow_mut();
                let at = rank as usize - 1;
                if ranks.len() <= at {
                    ranks.resize(at + 1, None);
                }
                ranks[at] = Some(Rank { channel, sampling });
                if at == 0 {
                    adc.channel.set(Some(channel));
                }
                Ok(0.0)
            }
            "HAL_ADC_Start_IT" | "HAL_ADC_Stop_IT" => {
                let adc = self.chosen(m, &ptr)?;
                adc.generation.set(adc.generation.get() + 1);
                adc.active.set(name == "HAL_ADC_Start_IT");
                if !adc.active.get() {
                    return Ok(0.0);
                }
                m.watch(self.irq())?;
                if adc.trigger.is_some() {
                    return self.triggered(m, adc, ptr).map(|()| 0.0);
                }
                let sampling = Self::rank(&adc, 0).map_or(0, |x| x.sampling);
                let at = (m.micro_time.get() + self.conversion_us(sampling)) / 1000.0;
                self.convert(m, adc, ptr, 0, at).map(|()| 0.0)
            }
            "HAL_ADC_Start_DMA" => self.adc_dma(m, ptr, &arg(1), &arg(2)),
            "HAL_ADC_Stop_DMA" => {
                let adc = self.adc(m, &ptr)?;
                if let Some(st) = adc.stream.borrow_mut().take() {
                    st.stop();
                }
                adc.active.set(false);
                Ok(0.0)
            }
            "HAL_ADC_GetState" => self.adc(m, &ptr).map(|_| 1.0),
            _ => self.adc_poll(m, name, &ptr),
        }
    }
    /// HAL_ADC_Start, _Stop, _PollForConversion and _GetValue.
    fn adc_poll(&self, m: &Machine, name: &str, ptr: &Value) -> R<f64> {
        let s = self.chosen(m, ptr)?;
        let channel = s.channel.get().unwrap_or(0.0);
        let warn = |message: &str| abi::host_fn(m, "warn", &[text(message)]).map(|_| ());
        if name == "HAL_ADC_Stop" {
            s.active.set(false);
            return Ok(0.0);
        }
        if name == "HAL_ADC_Start" {
            if let Some(source) = s.trigger {
                return fail(format!("ADC1: External Trigger {source}로 시작하는 변환은 내장 해석기에서 HAL_ADC_Start_IT(콜백)로 받습니다. 폴링·DMA는 ARM GCC 시뮬레이터로 실행하세요."));
            }
            s.value.set(self.sample(m, channel)?);
            s.active.set(true);
            s.read.set(false);
            s.ended.set(true);
            return Ok(0.0);
        }
        let value = name == "HAL_ADC_GetValue";
        // Continuous Conversion Mode: the ADC keeps converting after one Start, so DR holds the latest input.
        if s.continuous && s.active.get() && !s.scan {
            s.value.set(self.sample(m, channel)?);
        } else if value
            && s.read.get()
            && !s.told_same.get()
            && (self.sample(m, channel)? - s.value.get()).abs() > 40.0
        {
            s.told_same.set(true);
            warn(if s.continuous {
                "ADC1: 변환이 멈춰 있어 HAL_ADC_GetValue가 같은 값을 돌려줍니다(HAL_ADC_Stop을 불렀거나 HAL_ADC_Start를 부르지 않음). Continuous Conversion Mode에서도 HAL_ADC_Start를 한 번 불러야 변환이 이어집니다."
            } else {
                "ADC1: 단일 변환 모드라 HAL_ADC_GetValue가 같은 값을 돌려줍니다. 매번 HAL_ADC_Start · HAL_ADC_PollForConversion을 부르거나 Pinout의 ADC1에서 Continuous Conversion Mode를 켜세요."
            })?;
        }
        if value {
            s.read.set(true);
            return Ok(s.value.get());
        }
        if !s.active.get() {
            return Ok(1.0);
        }
        // HAL_ADC_PollForConversion in single mode: the conversion a Start began has ended and this call takes its end
        // of conversion. Asked again without a new Start, HAL waits for one that never comes and returns HAL_TIMEOUT.
        if !s.continuous && !s.scan && !s.ended.replace(false) {
            if !s.told_poll.replace(true) {
                warn("ADC1: 단일 변환 모드에서 HAL_ADC_Start 없이 HAL_ADC_PollForConversion을 다시 불러 HAL_TIMEOUT이 반환됩니다. 변환마다 HAL_ADC_Start를 부르거나 Continuous Conversion Mode를 켜세요.")?;
            }
            return Ok(3.0);
        }
        Ok(0.0)
    }
    /// HAL_ADC_Start_DMA: the regular group again and again into the buffer.
    fn adc_dma(
        self: &Rc<Self>,
        m: &Rc<Machine>,
        ptr: Value,
        buffer: &Value,
        count: &Value,
    ) -> R<f64> {
        let adc = self.adc(m, &ptr)?;
        if adc.stream.borrow().is_some() {
            return Ok(2.0);
        }
        let count = int(count, 1.0, 65535.0, "ADC DMA 길이")?;
        let group: Option<Vec<Rank>> = (0..adc.count).map(|i| Self::rank(&adc, i)).collect();
        let Some(group) = group else {
            return fail(format!(
                "{}: Rank 1~{} 채널을 모두 설정하세요.",
                adc.id, adc.count
            ));
        };
        let dma = m.dma.borrow().clone();
        let Some(dma) = dma else {
            return fail(format!("{}: DMA를 쓸 수 없습니다.", adc.id));
        };
        let h = at(m, &ptr)?;
        let (handle, stream, link) = dma.linked(m, &h, "DMA_Handle", &adc.id)?;
        dma.check(m, &handle, &stream, "ADC1", 0.0)?;
        let widths = dma.widths(&handle)?;
        m.buffer_check_range(buffer, count * widths.mem, "ADC DMA 버퍼")?;
        let total: f64 = group.iter().map(|x| self.conversion_us(x.sampling)).sum();
        let each = total / group.len() as f64;
        *adc.stream.borrow_mut() = Some(stream.clone());
        adc.active.set(true);
        let source = Rc::new(Group {
            core: self.clone(),
            adc: adc.clone(),
            group,
            made: Cell::new(0),
            buffer: buffer.clone(),
            widths,
            stream: stream.clone(),
            ptr,
        });
        dma.start_native(m, &handle, &stream, &link, count, each, source)
            .map(|v| raw(&v))
    }
    // ---- the C library, and what is asked of the HAL in passing
    fn print(m: &Machine, line: &str) -> R<()> {
        abi::host_fn(m, "hal.print", &[text(line)]).map(|_| ())
    }
    /// A character of a line that goes out when it ends (or is long).
    fn gather(m: &Machine, line: &RefCell<String>, code: i32) -> R<()> {
        let c = char::from(code as u8);
        if c == '\n' {
            let whole = line.take();
            return Self::print(m, whole.strip_suffix('\r').unwrap_or(&whole));
        }
        line.borrow_mut().push(c);
        if line.borrow().chars().count() >= 1024 {
            let whole = line.take();
            return Self::print(m, &whole);
        }
        Ok(())
    }
    fn library(&self, m: &Machine, name: &str, args: &[Value]) -> R<Option<f64>> {
        let a = args.first().cloned().unwrap_or(Value::Undefined);
        let clock = |i: usize| self.clocks.tree.map_or(self.clocks.timer, |t| round(t[i]));
        Ok(Some(match name {
            "strlen" => m.c_text(&a)?.len() as f64,
            // atoi / atol read the leading integer of a text (0 when there is none).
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
            // rand gives 0..32767 from a seed that srand sets (the same seed gives the same numbers, as on the board).
            "srand" => {
                self.random.set(to_int32(raw(&a)));
                0.0
            }
            "rand" => {
                self.random.set(
                    self.random
                        .get()
                        .wrapping_mul(1_103_515_245)
                        .wrapping_add(12345),
                );
                f64::from((self.random.get() as u32 >> 16) & 0x7fff)
            }
            // ITM_SendChar (SWV ITM port 0): characters gather until a line end, then go to the console.
            "ITM_SendChar" => {
                Self::gather(m, &self.itm, to_int32(raw(&a)) & 255)?;
                raw(&a)
            }
            "putchar" => {
                let Value::Num(n) = a else {
                    return fail("putchar: 문자 값이 필요합니다.");
                };
                let code = to_int32(n) & 255;
                Self::gather(m, &self.line, code)?;
                f64::from(code)
            }
            "puts" => {
                if args.len() != 1 {
                    return fail("puts는 문자열 하나가 필요합니다.");
                }
                let line = m.c_text(&a)?;
                if line.len() > 4096 {
                    return fail("puts 출력 한도는 4096자입니다.");
                }
                Self::print(m, &String::from_utf16_lossy(&line))?;
                line.len() as f64 + 1.0
            }
            "printf" => {
                let out = m.format_printf(args)?;
                if !out.is_empty() {
                    let line = String::from_utf16_lossy(&out);
                    let line = line
                        .strip_suffix('\n')
                        .map_or(&*line, |l| l.strip_suffix('\r').unwrap_or(l));
                    Self::print(m, line)?;
                }
                out.len() as f64
            }
            // The clock queries, from the Clock Configuration (without one: the single clock the timers run on).
            "HAL_RCC_GetHCLKFreq" => clock(0),
            "HAL_RCC_GetSysClockFreq" => clock(1),
            "HAL_RCC_GetPCLK2Freq" => clock(3),
            // The tick is 1 kHz, assert_param is compiled out, the device has a fixed identity.
            "HAL_GetTickFreq" => 1.0,
            "assert_param" => 0.0,
            "HAL_GetUIDw0" => 3_473_473.0,
            "HAL_GetUIDw1" => 842_223_883.0,
            "HAL_GetUIDw2" => 909_260_088.0,
            "HAL_GetDEVID" => f64::from(if self.f1 { 0x410 } else { 0x421 }),
            "HAL_GetREVID" => 4096.0,
            "HAL_GetHalVersion" => f64::from(if self.f1 { 0x0101_0900 } else { 0x0108_0100 }),
            _ => return Ok(None),
        }))
    }
    /// A call of the program: None for a name that is not one of these.
    pub fn call(self: &Rc<Self>, m: &Rc<Machine>, name: &str, args: &[Value]) -> R<Option<Value>> {
        let arg = |i: usize| args.get(i).cloned().unwrap_or(Value::Undefined);
        let done = match name {
            "HAL_GPIO_Init" => {
                self.gpio_init(m, &arg(0), &arg(1))?;
                0.0
            }
            "HAL_GPIO_WritePin" | "HAL_GPIO_TogglePin" | "HAL_GPIO_ReadPin" | "HAL_GPIO_DeInit" => {
                self.gpio(m, name, &arg(0), &arg(1), &arg(2))?
            }
            "HAL_RCC_OscConfig"
            | "HAL_RCC_ClockConfig"
            | "HAL_PWREx_ControlVoltageScaling"
            | "HAL_PWREx_EnableOverDrive"
            | "__HAL_PWR_VOLTAGESCALING_CONFIG" => 0.0,
            "HAL_ADC_ConfigChannel"
            | "HAL_ADC_Start_IT"
            | "HAL_ADC_Stop_IT"
            | "HAL_ADC_Start_DMA"
            | "HAL_ADC_Stop_DMA"
            | "HAL_ADC_Start"
            | "HAL_ADC_Stop"
            | "HAL_ADC_PollForConversion"
            | "HAL_ADC_GetValue"
            | "HAL_ADC_GetState" => self.adc_call(m, name, args)?,
            _ if self.clock_enable(name)? => 0.0,
            _ => return Ok(self.library(m, name, args)?.map(num)),
        };
        Ok(Some(num(done)))
    }
}
/// The transfer of HAL_ADC_Start_DMA.
struct Group {
    core: Rc<Core>,
    adc: Rc<Adc>,
    group: Vec<Rank>,
    made: Cell<usize>,
    buffer: Value,
    widths: Widths,
    stream: Rc<Stream>,
    ptr: Value,
}
impl Group {
    /// Without the continuous mode the group is converted once.
    fn over(&self) -> bool {
        !self.adc.continuous && self.made.get() >= self.group.len()
    }
    fn end(&self) {
        self.stream.stop();
        self.adc.stream.borrow_mut().take();
        self.adc.active.set(false);
    }
}
impl Source for Group {
    fn item(&self, m: &Rc<Machine>, i: f64) -> R<()> {
        if self.over() {
            self.end();
            return Ok(());
        }
        let x = self.group[self.made.get() % self.group.len()];
        self.made.set(self.made.get() + 1);
        let v = self.core.sample(m, x.channel)?;
        self.adc.value.set(v);
        let to = if self.widths.minc { i } else { 0.0 };
        m.buffer_write_element(&self.buffer, to, self.widths.mem, &num(v))
    }
    fn done(&self, _: &Rc<Machine>) -> R<()> {
        if !self.stream.circular() || self.over() {
            self.end();
        }
        Ok(())
    }
    fn callback(&self, half: bool) -> (String, Vec<Value>) {
        let half = if half { "Half" } else { "" };
        (
            format!("HAL_ADC_Conv{half}CpltCallback"),
            vec![self.ptr.clone()],
        )
    }
}
