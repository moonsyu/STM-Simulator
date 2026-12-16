//! R_IOPORT_*, R_BSP_Pin* and R_ICU_ExternalIrq* of an FSP project: the pins of the program as the port registers set
//! them, and the external interrupts on the IRQn pins.

use super::*;
use crate::raconfig;

/// What the program set while the pins were held (IOKEEP after Deep Software Standby).
#[derive(Clone, Default)]
pub struct Held {
    word: Option<u32>,
    level: Option<f64>,
    function: String,
}
#[derive(Default)]
pub struct Ports {
    open: Cell<bool>,
    /// The pins a peripheral drives.
    peripheral: RefCell<HashSet<String>>,
    /// The external interrupts, in the order the program first named them.
    icu: RefCell<Vec<Rc<Icu>>>,
    /// The pins r_icu has opened: the channel of each.
    opened: RefCell<HashMap<String, u32>>,
    pub hold: Cell<bool>,
    held: RefCell<Vec<(String, Held)>>,
}
#[derive(Default)]
pub struct Icu {
    pub channel: u32,
    pub open: Cell<bool>,
    pub enabled: Cell<bool>,
    pin: RefCell<String>,
    ipl: Cell<f64>,
    callback: RefCell<Rc<str>>,
}
fn irq_of(pin: &str) -> Option<u32> {
    let mut pins = raconfig::IRQ_PINS.iter();
    pins.find(|(p, _)| *p == pin).map(|(_, n)| *n)
}
/// A pin from a bsp_io_port_pin_t value.
pub fn pin_of(value: &Value, function: &str) -> R<String> {
    let v = number(value);
    let whole = v.is_finite() && v.fract() == 0.0;
    if whole && (0.0..65536.0).contains(&v) && v as u32 & 0xff <= 15 {
        let name = format!("P{}{:02}", v as u32 >> 8, v as u32 & 0xff);
        if raconfig::PORTS.contains(&&*name) {
            return Ok(name);
        }
    }
    let shown = if whole {
        format!("0x{:04X}", to_int32(v) as u32)
    } else {
        value.text()
    };
    fail(format!("{function}: R7FA6E10F2CFP에 없는 핀입니다 ({shown}). BSP_IO_PORT_04_PIN_08 같은 핀 이름이나 Pins의 핀 이름(심볼)을 쓰세요."))
}
pub fn pin_mode(m: &Machine, pin: &str, mode: &str) -> R<()> {
    abi::host_fn(m, "pin.mode", &[text(pin), text(mode)]).map(|_| ())
}
pub fn pin_write(m: &Machine, pin: &str, level: f64) -> R<()> {
    abi::host_fn(m, "pin.write", &[text(pin), num(level)]).map(|_| ())
}
pub fn is_output(m: &Machine, pin: &str) -> R<bool> {
    abi::host_fn(m, "pin.isOutput", &[text(pin)]).map(|v| v.truthy())
}
fn read(m: &Machine, pin: &str) -> R<f64> {
    abi::host_fn(m, "pin.read", &[text(pin)]).map(|v| number(&v))
}
impl Fsp {
    /// The pin a peripheral signal is on.
    pub fn pin_for(&self, signal: &str) -> Option<String> {
        let pins = self.config["pins"].as_object()?;
        let found = pins.iter().find(|(_, p)| p["signal"] == signal)?;
        Some(found.0.clone())
    }
    /// A bsp_io_port_pin_cfg word of a pin.
    fn configure(&self, m: &Machine, pin: &str, word: u32, function: &str) -> R<()> {
        let ports = &self.ports;
        // I/O hold (IOKEEP after Deep Software Standby): the port registers take the setting, the pin follows at
        // IoKeepClear.
        if ports.hold.get() {
            let held = Held {
                word: Some(word),
                level: None,
                function: function.into(),
            };
            let mut list = ports.held.borrow_mut();
            match list.iter_mut().find(|(p, _)| p == pin) {
                Some(slot) => slot.1 = held,
                None => list.push((pin.into(), held)),
            }
            return Ok(());
        }
        let settings = &self.config["pins"][pin];
        ports.peripheral.borrow_mut().remove(pin);
        abi::host_fn(m, "pin.pwmOff", &[text(pin)])?;
        if word & 0x1_0000 != 0 {
            ports.peripheral.borrow_mut().insert(pin.into());
            let signal = settings["signal"].as_str().unwrap_or("").as_bytes();
            // A GPT output pin drives its stop level (low) until the timer starts; SCI and IIC pins are set up by their
            // Open.
            if signal.len() == 11
                && signal.starts_with(b"GPT")
                && signal[3].is_ascii_digit()
                && &signal[4..10] == b"_GTIOC"
            {
                pin_mode(m, pin, "OUTPUT")?;
                pin_write(m, pin, 0.0)?;
            } else if settings.is_null() {
                warn_once(m, &format!("periph:{pin}"), &format!("{function}: {pin}을 주변장치 핀으로 정했지만 Pins에 그 신호가 없어 내장 해석기는 이 핀을 움직이지 않습니다."))?;
            }
        } else if word & 0x8000 != 0 {
            abi::host_fn(m, "pin.analog", &[text(pin)])?;
        } else if word & 0x4 != 0 {
            let (drain, level) = (word & 0x40 != 0, f64::from(word & 1));
            abi::host_fn(
                m,
                "pin.output",
                &[text(pin), Value::Bool(drain), num(level)],
            )?;
        } else {
            let pull = word & 0x10 != 0;
            pin_mode(m, pin, if pull { "INPUT_PULLUP" } else { "INPUT" })?;
        }
        // An IRQ pin (ISEL) detects edges before R_ICU_ExternalIrqOpen too: IRQCR's reset value is the falling edge,
        // and the ICU_IRQn event reaches the DTC, DMAC and ELC (as in the emulator); the interrupt and callback come
        // after Open.
        if word & 0x4000 != 0 && irq_of(pin).is_some() {
            abi::host_fn(
                m,
                "pin.watch",
                &[text(pin), text("FALLING"), Value::Bool(true)],
            )?;
        }
        Ok(())
    }
    fn configure_all(&self, m: &Machine, cfg: &Value, function: &str) -> R<()> {
        let cfg = struct_at(m, cfg, "ioport_cfg_t", function)?;
        let count = number(&member(&cfg, "number_of_pins"));
        let data = member(&cfg, "p_pin_cfg_data");
        let mut i = 0.0;
        while i < count {
            let entry = element(m, &data, i)?;
            let pin = pin_of(&member(&entry, "pin"), function)?;
            self.configure(m, &pin, u32_of(&member(&entry, "pin_cfg")), function)?;
            i += 1.0;
        }
        Ok(())
    }
    fn write_pin(&self, m: &Machine, pin: &str, level: f64, function: &str) -> R<()> {
        let ports = &self.ports;
        if ports.hold.get() {
            let mut list = ports.held.borrow_mut();
            if let Some(slot) = list.iter_mut().find(|(p, _)| p == pin) {
                slot.1.level = Some(level);
            } else {
                let held = Held {
                    word: None,
                    level: Some(level),
                    function: function.into(),
                };
                list.push((pin.into(), held));
            }
            return Ok(());
        }
        let driven = ports.peripheral.borrow().contains(pin);
        if is_output(m, pin)? && !driven {
            return pin_write(m, pin, if level != 0.0 { 1.0 } else { 0.0 });
        }
        // The port's output latch takes the level, but a pin that is not an output does not show it (as on the board).
        if !driven {
            warn_once(m, &format!("w:{pin}"), &format!("{function}: {pin}이 출력이 아니라 핀에 나타나지 않습니다. Pins에서 GPIO 출력(Output)으로 정하고 R_IOPORT_Open을 먼저 호출하세요(보통 R_BSP_WarmStart의 BSP_WARM_START_POST_C에서)."))?;
        }
        Ok(())
    }
    /// DPSBYCR.IOKEEP cleared: the pins take what the program set since the restart; a pin it did not set is in its
    /// reset state.
    pub fn release_pins(self: &Rc<Self>, m: &Rc<Machine>) -> R<()> {
        if !self.ports.hold.replace(false) {
            return Ok(());
        }
        let writes = std::mem::take(&mut *self.ports.held.borrow_mut());
        let written: Vec<Value> = writes.iter().map(|(pin, _)| text(pin)).collect();
        abi::host_fn(m, "pins.release", &written)?;
        for (pin, held) in writes {
            if let Some(word) = held.word {
                self.configure(m, &pin, word, &held.function)?;
            }
            if let Some(level) = held.level {
                if is_output(m, &pin)? {
                    self.write_pin(m, &pin, level, &held.function)?;
                }
            }
        }
        // A GPT started meanwhile drives its pins from now on (the pin settings above put them at the stop level).
        self.drive_timers(m)?;
        abi::host_fn(m, "pins.changed", &[]).map(|_| ())
    }
    // ---- r_icu
    /// An edge on an IRQn pin.
    pub fn pin_edge(self: &Rc<Self>, m: &Rc<Machine>, pin: &str) -> R<()> {
        let opened = self.ports.opened.borrow().get(pin).copied();
        let Some(channel) = opened else {
            if let Some(channel) = irq_of(pin) {
                self.event(m, &format!("ICU_IRQ{channel}"), None)?;
            }
            return Ok(());
        };
        let icu = self.icu(channel);
        if !icu.open.get() {
            return Ok(());
        }
        let irq = format!("ICU_IRQ{channel}");
        self.event(
            m,
            &irq,
            Some(&|cpu| {
                if !cpu || !icu.enabled.get() {
                    return Ok(());
                }
                let fields = vec![("channel", num(f64::from(channel)))];
                self.queue_callback(
                    m,
                    &irq,
                    icu.ipl.get(),
                    "r_icu_isr",
                    &irq,
                    icu.callback.borrow().clone(),
                    "external_irq_callback_args_t",
                    fields,
                )
            }),
        )
    }
    pub fn icu(&self, channel: u32) -> Rc<Icu> {
        let mut list = self.ports.icu.borrow_mut();
        if let Some(icu) = list.iter().find(|i| i.channel == channel) {
            return icu.clone();
        }
        let icu = Rc::new(Icu {
            channel,
            ..Icu::default()
        });
        list.push(icu.clone());
        icu
    }
    pub fn any_icu_on(&self) -> bool {
        let list = self.ports.icu.borrow();
        list.iter().any(|i| i.open.get() && i.enabled.get())
    }
    fn icu_open(&self, m: &Machine, icu: &Icu, cfg: &Value, function: &str) -> R<f64> {
        if icu.open.get() {
            return Ok(ALREADY_OPEN);
        }
        let cfg = struct_at(m, cfg, "external_irq_cfg_t", function)?;
        let channel = icu.channel;
        let pins = self.config["pins"].as_object().into_iter().flatten();
        let pin = pins
            .filter(|(pin, p)| p["function"] == "IRQ" && irq_of(pin) == Some(channel))
            .map(|(pin, _)| pin.clone())
            .next();
        let Some(pin) = pin else {
            return fail(format!("{function}: IRQ{channel} 핀이 Pins에 없습니다."));
        };
        let trigger = number(&member(&cfg, "trigger"));
        let mode = match trigger {
            1.0 | 4.0 => "RISING",
            2.0 => "CHANGE",
            _ => "FALLING",
        };
        if trigger >= 3.0 {
            warn_once(
                m,
                &format!("level:{pin}"),
                &format!(
                    "{function}: 내장 해석기는 레벨 트리거(LOW/HIGH)를 같은 쪽 엣지로 처리합니다."
                ),
            )?;
        }
        icu.open.set(true);
        icu.enabled.set(false);
        icu.ipl.set(number(&member(&cfg, "ipl")));
        *icu.callback.borrow_mut() = self.callback_of("irqs", channel);
        *icu.pin.borrow_mut() = pin.clone();
        self.ports.opened.borrow_mut().insert(pin.clone(), channel);
        abi::host_fn(
            m,
            "pin.watch",
            &[text(&pin), text(mode), Value::Bool(false)],
        )?;
        Ok(SUCCESS)
    }
    /// R_ICU_ExternalIrq*.
    pub fn icu_call(&self, m: &Machine, name: &str, args: &[Value]) -> R<Option<Value>> {
        let action = name.strip_prefix("R_ICU_ExternalIrq").unwrap_or("");
        if !["Open", "Enable", "Disable", "Close"].contains(&action) {
            return Ok(None);
        }
        let channel = self.instance(m, &arg(args, 0), name, &EXTERNAL_IRQ)?;
        let icu = self.icu(channel);
        if action == "Open" {
            return self
                .icu_open(m, &icu, &arg(args, 1), name)
                .map(|v| Some(num(v)));
        }
        if !icu.open.get() {
            return Ok(Some(num(NOT_OPEN)));
        }
        icu.enabled.set(action == "Enable");
        if action == "Close" {
            icu.open.set(false);
            let pin = icu.pin.borrow().clone();
            self.ports.opened.borrow_mut().remove(&pin);
            abi::host_fn(m, "pin.unwatch", &[text(&pin)])?;
        }
        Ok(Some(num(SUCCESS)))
    }
    // ---- R_IOPORT_* and R_BSP_Pin*
    pub fn port_call(&self, m: &Machine, name: &str, args: &[Value]) -> R<Option<Value>> {
        let a = |i: usize| arg(args, i);
        let bsp = |action: &str| -> R<Option<Value>> {
            Ok(Some(num(match action {
                "PinAccessEnable" | "PinAccessDisable" => 0.0,
                // The register write protection (PRCR) around a write of RSTSR0 or DPSIFR: nothing to do here.
                "RegisterProtectEnable" | "RegisterProtectDisable" | "IrqStatusClear" => 0.0,
                "PinWrite" => {
                    let pin = pin_of(&a(0), name)?;
                    let level = f64::from(u8::from(a(1).truthy()));
                    self.write_pin(m, &pin, level, name)?;
                    0.0
                }
                "PinRead" => read(m, &pin_of(&a(0), name)?)?,
                "PinCfg" => {
                    self.configure(m, &pin_of(&a(0), name)?, u32_of(&a(1)), name)?;
                    0.0
                }
                _ => return Ok(None),
            })))
        };
        if let Some(action) = name.strip_prefix("R_BSP_") {
            return bsp(action);
        }
        let action = name.strip_prefix("R_IOPORT_").unwrap_or("");
        let known = [
            "Open",
            "Close",
            "PinsCfg",
            "PinCfg",
            "PinWrite",
            "PinRead",
            "PortRead",
            "PortWrite",
        ];
        if !known.contains(&action) {
            return Ok(None);
        }
        self.instance(m, &a(0), name, &IOPORT)?;
        let open = &self.ports.open;
        if action == "Open" {
            if open.get() {
                return Ok(Some(num(ALREADY_OPEN)));
            }
            self.configure_all(m, &a(1), name)?;
            open.set(true);
            return Ok(Some(num(SUCCESS)));
        }
        if !open.get() {
            if action != "Close" {
                warn_once(m, "ioport-open", &format!("{name}: g_ioport_ctrl이 열리지 않아 FSP_ERR_NOT_OPEN을 돌려줍니다. R_IOPORT_Open(&g_ioport_ctrl, &g_bsp_pin_cfg)을 먼저 호출하세요(보통 R_BSP_WarmStart의 BSP_WARM_START_POST_C에서)."))?;
            }
            return Ok(Some(num(NOT_OPEN)));
        }
        match action {
            "Close" => open.set(false),
            "PinsCfg" => self.configure_all(m, &a(1), name)?,
            "PinCfg" => self.configure(m, &pin_of(&a(1), name)?, u32_of(&a(2)), name)?,
            "PinWrite" => {
                let label = format!("{name} 레벨(BSP_IO_LEVEL_LOW/HIGH)");
                let level = int(&a(2), 0.0, 1.0, &label)?;
                self.write_pin(m, &pin_of(&a(1), name)?, level, name)?;
            }
            "PinRead" => {
                let level = read(m, &pin_of(&a(1), name)?)?;
                out(m, &a(2), level, name)?;
            }
            _ => {
                let port = num(f64::from(to_int32(number(&a(1))) >> 8));
                let port = int(&port, 0.0, 9.0, &format!("{name} 포트"))?;
                let pins = (0..16u32)
                    .map(|bit| (bit, format!("P{port}{bit:02}")))
                    .filter(|(_, pin)| raconfig::PORTS.contains(&&**pin));
                if action == "PortRead" {
                    let mut value = 0u32;
                    for (bit, pin) in pins {
                        if read(m, &pin)? != 0.0 {
                            value |= 1 << bit;
                        }
                    }
                    out(m, &a(2), f64::from(value), name)?;
                } else {
                    let (value, mask) = (to_int32(number(&a(2))), to_int32(number(&a(3))));
                    for (bit, pin) in pins {
                        if mask & 1 << bit != 0 {
                            self.write_pin(m, &pin, f64::from(value >> bit & 1), name)?;
                        }
                    }
                }
            }
        }
        Ok(Some(num(SUCCESS)))
    }
}
