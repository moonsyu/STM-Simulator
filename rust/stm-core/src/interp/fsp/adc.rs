//! R_ADC_* of an FSP project: ADC12 unit 0.

use super::*;
use crate::raconfig;

const CHANNELS: usize = 29;
pub struct Adc {
    pub open: Cell<bool>,
    continuous: Cell<bool>,
    bits: Cell<i32>,
    ipl: Cell<f64>,
    pub callback: RefCell<Rc<str>>,
    /// The channels of R_ADC_ScanCfg.
    mask: Cell<Option<u32>>,
    running: Cell<bool>,
    values: RefCell<[f64; CHANNELS]>,
    /// An ELC start trigger, and whether R_ADC_ScanStart lets it start a scan.
    by_elc: Cell<bool>,
    armed: Cell<bool>,
    turn: Cell<u32>,
}
impl Default for Adc {
    fn default() -> Adc {
        Adc {
            open: Cell::new(false),
            continuous: Cell::new(false),
            bits: Cell::new(12),
            ipl: Cell::new(0.0),
            callback: RefCell::new(Rc::from("")),
            mask: Cell::new(None),
            running: Cell::new(false),
            values: RefCell::new([0.0; CHANNELS]),
            by_elc: Cell::new(false),
            armed: Cell::new(false),
            turn: Cell::new(0),
        }
    }
}
fn channels(mask: u32) -> impl Iterator<Item = u32> {
    (0..CHANNELS as u32).filter(move |ch| mask & 1 << ch != 0)
}
impl Adc {
    fn halt(&self) {
        self.running.set(false);
        self.armed.set(false);
        self.turn.set(self.turn.get().wrapping_add(1));
    }
    /// ADDRn as R_ADC0->ADDR[n] and the transfers read it.
    pub fn register(&self, channel: usize) -> f64 {
        self.values.borrow().get(channel).copied().unwrap_or(0.0)
    }
}
impl Fsp {
    fn adc_pin(&self, channel: u32, function: &str) -> R<&'static str> {
        let mut pins = raconfig::ADC_CHANNELS.iter();
        let pin = pins.find(|(_, ch)| *ch == channel).map(|(pin, _)| *pin);
        if let Some(pin) = pin.filter(|pin| self.config["pins"][*pin]["function"] == "Analog") {
            return Ok(pin);
        }
        let shown = pin.map_or(String::new(), |pin| format!(" ({pin})"));
        fail(format!("{function}: ADC_CHANNEL_{channel}{shown}을 쓰려면 Pins에서 그 AN 핀을 Analog로 정하세요."))
    }
    fn adc_sample(&self, m: &Machine, channel: u32) -> R<f64> {
        let pin = self.adc_pin(channel, "R_ADC_Read")?;
        let most = f64::from((1 << self.adc.bits.get()) - 1);
        let v = number(&abi::host_fn(m, "board.voltage", &[text(pin)])?);
        let v = if v.is_finite() { v } else { 0.0 };
        Ok(js_round(v.clamp(0.0, 3.3) / 3.3 * most))
    }
    fn adc_take(&self, m: &Machine, mask: u32) -> R<()> {
        for ch in channels(mask) {
            let v = self.adc_sample(m, ch)?;
            self.adc.values.borrow_mut()[ch as usize] = v;
        }
        Ok(())
    }
    /// ELSR8 → ADC0: with an ELC start trigger and R_ADC_ScanStart having armed it, a scan of the channels (1 µs each, as
    /// the emulator), then the scan end event. A trigger during a scan is ignored.
    pub fn adc_trigger(self: &Rc<Self>, m: &Rc<Machine>) -> R<()> {
        let st = &self.adc;
        if !st.open.get() || !st.armed.get() || st.running.get() {
            return Ok(());
        }
        st.running.set(true);
        let mask = st.mask.get().unwrap_or(0);
        let (fsp, turn) = (self.clone(), st.turn.get());
        let scan = move |m: &Rc<Machine>| {
            let st = &fsp.adc;
            if !st.open.get() || st.turn.get() != turn {
                return Ok(());
            }
            st.running.set(false);
            fsp.adc_take(m, st.mask.get().unwrap_or(0))?;
            fsp.adc_end(m)
        };
        let us = channels(mask).count().max(1) as f64;
        m.native_event((m.micro_time.get() + us) / 1000.0, Rc::new(scan))
    }
    fn adc_end(self: &Rc<Self>, m: &Rc<Machine>) -> R<()> {
        let irq = "ADC0_SCAN_END";
        self.event(
            m,
            irq,
            Some(&|cpu| {
                let name = self.adc.callback.borrow().clone();
                if !cpu || name.is_empty() {
                    return Ok(());
                }
                let fields = vec![
                    ("unit", num(0.0)),
                    ("event", num(0.0)),
                    ("group_mask", num(1.0)),
                ];
                self.queue_callback(
                    m,
                    irq,
                    self.adc.ipl.get(),
                    "adc_scan_end_isr",
                    irq,
                    name,
                    "adc_callback_args_t",
                    fields,
                )
            }),
        )
    }
    fn adc_open(&self, m: &Machine, cfg: &Value, function: &str) -> R<f64> {
        let st = &self.adc;
        if st.open.get() {
            return Ok(ALREADY_OPEN);
        }
        let cfg = struct_at(m, cfg, "adc_cfg_t", function)?;
        let f = |key: &str| number(&member(&cfg, key));
        let bits = match f("resolution") {
            0.0 => 12,
            1.0 => 10,
            2.0 => 8,
            _ => return fail(format!("{function}: 분해능은 12·10·8비트입니다.")),
        };
        let settings = &self.instances["adc"];
        let name = if f("scan_end_ipl") == 255.0 {
            ""
        } else {
            settings["callback"].as_str().unwrap_or("")
        };
        let continuous = f("mode") == 2.0;
        if !name.is_empty() && continuous {
            return fail(format!("{function}: 내장 해석기는 연속 스캔(Continuous Scan)에서 스캔 완료 콜백을 실행하지 않습니다. 콜백을 비우거나 ARM GCC 빌드로 실행하세요."));
        }
        st.halt();
        st.open.set(true);
        st.continuous.set(continuous);
        st.bits.set(bits);
        st.ipl.set(f("scan_end_ipl"));
        *st.callback.borrow_mut() = Rc::from(name);
        st.mask.set(None);
        *st.values.borrow_mut() = [0.0; CHANNELS];
        st.by_elc.set(settings["trigger"] == "ELC");
        Ok(SUCCESS)
    }
    /// R_ADC_InfoGet: where the results are, for a transfer.
    fn adc_info(&self, m: &Machine, info: &Value, function: &str) -> R<()> {
        let v = struct_at(m, info, "adc_info_t", function)?;
        let mask = self.adc.mask.get().unwrap_or(0);
        let length = if mask == 0 {
            0
        } else {
            let (low, high) = (mask.trailing_zeros(), 31 - mask.leading_zeros());
            let at = abi::host_fn(m, "adc.registers", &[num(f64::from(low))])?;
            put(&v, "p_address", at);
            high - low + 1
        };
        for (key, value) in [
            ("length", f64::from(length)),
            ("transfer_size", 1.0),
            (
                "elc_event",
                raconfig::elc_event("ADC0_SCAN_END").map_or(0.0, f64::from),
            ),
            ("elc_peripheral", 8.0),
            ("calibration_data", 4_294_967_295.0),
        ] {
            set_field(m, &v, key, value)?;
        }
        Ok(())
    }
    pub fn adc_call(
        self: &Rc<Self>,
        m: &Rc<Machine>,
        name: &str,
        args: &[Value],
    ) -> R<Option<Value>> {
        let action = name.strip_prefix("R_ADC_").unwrap_or("");
        let known = [
            "Open",
            "ScanCfg",
            "ScanStart",
            "ScanStop",
            "InfoGet",
            "StatusGet",
            "Read",
            "Read32",
            "Close",
        ];
        if !known.contains(&action) {
            return Ok(None);
        }
        let a = |i: usize| arg(args, i);
        if action == "InfoGet" && (is_null(&a(0)) || is_null(&a(1))) {
            return Ok(Some(num(ASSERTION)));
        }
        self.instance(m, &a(0), name, &ADC)?;
        let st = &self.adc;
        if action == "Open" {
            return self.adc_open(m, &a(1), name).map(|v| Some(num(v)));
        }
        if !st.open.get() {
            return Ok(Some(num(NOT_OPEN)));
        }
        match action {
            "ScanCfg" => {
                let cfg = struct_at(m, &a(1), "adc_channel_cfg_t", name)?;
                let mask = u32_of(&member(&cfg, "scan_mask"));
                for ch in channels(mask) {
                    self.adc_pin(ch, name)?;
                }
                st.mask.set(Some(mask));
            }
            "ScanStart" => {
                let Some(mask) = st.mask.get() else {
                    return fail(format!("{name}: 먼저 R_ADC_ScanCfg(&g_adc0_ctrl, &g_adc0_channel_cfg)로 스캔할 채널을 정하세요."));
                };
                if st.running.get() {
                    return Ok(Some(num(IN_USE)));
                }
                // An ELC start trigger (ADC_START_SOURCE_ELC_AD0): ScanStart lets the linked event start each scan.
                if st.by_elc.get() {
                    st.armed.set(true);
                } else {
                    self.adc_take(m, mask)?;
                    if st.continuous.get() {
                        st.running.set(true);
                    } else {
                        self.adc_end(m)?;
                    }
                }
            }
            "InfoGet" => self.adc_info(m, &a(1), name)?,
            "StatusGet" => {
                let v = struct_at(m, &a(1), "adc_status_t", name)?;
                set_field(m, &v, "state", f64::from(u8::from(st.running.get())))?;
            }
            "Read" | "Read32" => {
                let ch = int(&a(1), 0.0, 28.0, &format!("{name} 채널"))? as u32;
                self.adc_pin(ch, name)?;
                // Continuous scan keeps converting: the register holds the latest input. A single scan holds what
                // ScanStart took.
                let live = st.running.get() && st.mask.get().unwrap_or(0) & 1 << ch != 0;
                let value = if live {
                    self.adc_sample(m, ch)?
                } else {
                    st.register(ch as usize)
                };
                out(m, &a(2), value, name)?;
            }
            stopped => {
                if stopped == "Close" {
                    st.open.set(false);
                }
                st.halt();
            }
        }
        Ok(Some(num(SUCCESS)))
    }
}
