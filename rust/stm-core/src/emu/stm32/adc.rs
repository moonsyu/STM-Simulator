//! ADC1/2/3 of the STM32F446 (RM0390 section 13) and ADC1/2 of the STM32F103 (RM0008 section 11):
//! `src/emu/stm32f446/adc.js` and `src/emu/stm32f103/adc.js` before the move.
//! Single / continuous / scan, regular and injected sequences, software and timer triggers, EOC/EOCS, overrun,
//! analog watchdog, DMA (DDS) and internal temperature / VREFINT. The F103 has a fixed 12-bit resolution,
//! (sample + 12.5) ADC cycles per conversion, the CR2 control bits of the F1 (ADON restarts a conversion,
//! SWSTART/JSWSTART need EXTTRIG/JEXTTRIG with EXTSEL = 111) and self-clearing RSTCAL/CAL.

use crate::emu::periph::{bit, field, soc, Model, Regs};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

const SR: u32 = 0x00;
const CR1: u32 = 0x04;
const CR2: u32 = 0x08;
const SMPR1: u32 = 0x0c;
const SMPR2: u32 = 0x10;
const HTR: u32 = 0x24;
const LTR: u32 = 0x28;
const SQR1: u32 = 0x2c;
const SQR2: u32 = 0x30;
const SQR3: u32 = 0x34;
const JSQR: u32 = 0x38;
const DR: u32 = 0x4c;
const SAMPLE: [f64; 8] = [3.0, 15.0, 28.0, 56.0, 84.0, 112.0, 144.0, 480.0];
const SAMPLE_F1: [f64; 8] = [1.5, 7.5, 13.5, 28.5, 41.5, 55.5, 71.5, 239.5];
/// The triggers EXTSEL / JEXTSEL select, by their value (`emu_stm32_tables`).
pub const EXTSEL: [&str; 16] = [
    "TIM1_CC1",
    "TIM1_CC2",
    "TIM1_CC3",
    "TIM2_CC2",
    "TIM2_CC3",
    "TIM2_CC4",
    "TIM2_TRGO",
    "TIM3_CC1",
    "TIM3_TRGO",
    "TIM4_CC4",
    "TIM5_CC1",
    "TIM5_CC2",
    "TIM5_CC3",
    "TIM8_CC1",
    "TIM8_TRGO",
    "EXTI11",
];
pub const JEXTSEL: [&str; 16] = [
    "TIM1_CC4",
    "TIM1_TRGO",
    "TIM2_CC1",
    "TIM2_TRGO",
    "TIM3_CC2",
    "TIM3_CC4",
    "TIM4_CC1",
    "TIM4_CC2",
    "TIM4_CC3",
    "TIM4_TRGO",
    "TIM5_CC4",
    "TIM5_TRGO",
    "TIM8_CC2",
    "TIM8_CC3",
    "TIM8_CC4",
    "EXTI15",
];
pub const EXTSEL_F1: [&str; 8] = [
    "TIM1_CC1",
    "TIM1_CC2",
    "TIM1_CC3",
    "TIM2_CC2",
    "TIM3_TRGO",
    "TIM4_CC4",
    "EXTI11",
    "SWSTART",
];
pub const JEXTSEL_F1: [&str; 8] = [
    "TIM1_TRGO",
    "TIM1_CC4",
    "TIM2_TRGO",
    "TIM2_CC1",
    "TIM3_CC4",
    "TIM4_TRGO",
    "EXTI15",
    "JSWSTART",
];

/// What the JavaScript class answers (`_face`): the ADC clock, ADC_CCR of the common block, the warning of a
/// stale read.
const FACE_ADCCLK: u32 = 0;
const FACE_CCR: u32 = 1;
const FACE_STALE: u32 = 2;
/// The events that are not a conversion's end: the calibration bits of the F1 clear themselves.
const EV_CLEAR_CR2: u32 = 0x8000_0000;

/// `Math.round`.
fn js_round(v: f64) -> f64 {
    (v + 0.5).floor()
}
/// JavaScript's ToInt32.
fn to_int32(v: f64) -> i32 {
    if !v.is_finite() {
        return 0;
    }
    v.trunc().rem_euclid(4_294_967_296.0) as u32 as i32
}
/// `Math.max(0, Math.min(3.3, v))`.
fn clamped(v: f64) -> f64 {
    if v.is_nan() {
        f64::NAN
    } else {
        v.clamp(0.0, 3.3)
    }
}

/// A sequence under way: its channels and how far it is.
struct Job {
    list: RefCell<Vec<u32>>,
    i: Cell<usize>,
}
impl Job {
    fn new(list: Vec<u32>) -> Rc<Job> {
        Rc::new(Job {
            list: RefCell::new(list),
            i: Cell::new(0),
        })
    }
    fn len(&self) -> usize {
        self.list.borrow().len()
    }
}

pub struct Adc {
    regs: Regs,
    f1: bool,
    index: Cell<u32>,
    /// The handle of the conversion scheduled last (0: none).
    event: Cell<f64>,
    seq: RefCell<Option<Rc<Job>>>,
    inj: RefCell<Option<Rc<Job>>>,
    /// The conversions scheduled and not yet done: the event's number, its sequence and channel.
    pending: RefCell<Vec<(u32, Rc<Job>, u32)>>,
    next_event: Cell<u32>,
    /// The number of the conversion `event` is the handle of.
    latest: Cell<u32>,
    conversions: Cell<f64>,
    last: [Cell<Option<f64>>; 32],
    fresh: Cell<bool>,
    last_regular: Cell<Option<u32>>,
    noticed: Cell<bool>,
}
impl Adc {
    pub fn new(f1: bool) -> Adc {
        Adc {
            regs: Regs::new(0x100),
            f1,
            index: Cell::new(0),
            event: Cell::new(0.0),
            seq: RefCell::new(None),
            inj: RefCell::new(None),
            pending: RefCell::new(Vec::new()),
            next_event: Cell::new(1),
            latest: Cell::new(0),
            conversions: Cell::new(0.0),
            last: std::array::from_fn(|_| Cell::new(None)),
            fresh: Cell::new(false),
            last_regular: Cell::new(None),
            noticed: Cell::new(false),
        }
    }
    fn get(&self, off: u32) -> u32 {
        self.regs.get(off)
    }
    fn seq(&self) -> Option<Rc<Job>> {
        self.seq.borrow().clone()
    }
    fn inj(&self) -> Option<Rc<Job>> {
        self.inj.borrow().clone()
    }
    /// A regular conversion started by an external (timer / EXTI) trigger, not by software.
    fn external_trigger(&self) -> bool {
        let cr2 = self.get(CR2);
        if self.f1 {
            // EXTTRIG with EXTSEL = 111 is the software start HAL uses.
            bit(cr2, 20) != 0 && field(cr2, 17, 3) != 7
        } else {
            field(cr2, 28, 2) != 0
        }
    }
    /// Single conversion mode: DR is read again without a new conversion while the input has moved. The value is
    /// right (the chip keeps the last result too), but the program will not follow the input, so it is said once.
    fn stale_read(&self) {
        if self.fresh.replace(false) {
            return;
        }
        let cr2 = self.get(CR2);
        let Some(ch) = self.last_regular.get() else {
            return;
        };
        if self.noticed.get()
            || self.seq.borrow().is_some()
            || bit(cr2, 1) != 0
            || bit(cr2, 8) != 0
            || self.external_trigger()
        {
            return;
        }
        let shift = 12 - self.resolution();
        let now = to_int32(js_round(clamped(self.voltage(ch)) / 3.3 * 4095.0)) >> shift;
        let last = self.last[ch as usize & 31].get().map_or(now, to_int32);
        // `Math.abs(now - last) << shift <= 40`
        let moved = to_int32(f64::from(now) - f64::from(last)).wrapping_abs() << shift;
        if moved <= 40 {
            return;
        }
        self.noticed.set(true);
        soc::face(FACE_STALE, 0.0, 0.0);
    }
    fn adcclk(&self) -> f64 {
        soc::face(FACE_ADCCLK, 0.0, 0.0)
    }
    fn resolution(&self) -> u32 {
        if self.f1 {
            12
        } else {
            [12, 10, 8, 6][field(self.get(CR1), 24, 2) as usize]
        }
    }
    fn on(&self) -> bool {
        bit(self.get(CR2), 0) != 0
    }
    fn sample_cycles(&self, ch: u32) -> f64 {
        let (reg, n) = if ch >= 10 {
            (SMPR1, ch - 10)
        } else {
            (SMPR2, ch)
        };
        let table = if self.f1 { &SAMPLE_F1 } else { &SAMPLE };
        table[field(self.get(reg), (n * 3) & 31, 3) as usize]
    }
    fn conversion_us(&self, ch: u32) -> f64 {
        let cycles = if self.f1 {
            self.sample_cycles(ch) + 12.5
        } else {
            self.sample_cycles(ch) + f64::from(self.resolution())
        };
        cycles / self.adcclk() * 1e6
    }
    fn sequence(&self) -> Vec<u32> {
        let len = field(self.get(SQR1), 20, 4) + 1;
        let scan = bit(self.get(CR1), 8) != 0;
        (0..if scan { len } else { 1 })
            .map(|i| {
                let reg = if i < 6 {
                    SQR3
                } else if i < 12 {
                    SQR2
                } else {
                    SQR1
                };
                field(self.get(reg), (i % 6) * 5, 5)
            })
            .collect()
    }
    fn injected_sequence(&self) -> Vec<u32> {
        let j = self.get(JSQR);
        let len = field(j, 20, 2) + 1;
        (4 - len..4).map(|i| field(j, i * 5, 5)).collect()
    }
    /// Analog input voltage for channel ch at the current time.
    fn voltage(&self, ch: u32) -> f64 {
        let index = self.index.get();
        if self.f1 {
            let tsvrefe = bit(self.get(CR2), 23) != 0;
            if index == 0 && ch == 16 {
                return if tsvrefe {
                    1.43 - 0.0043 * (soc::option(soc::OPTION_TEMPERATURE) - 25.0)
                } else {
                    0.0
                };
            }
            if index == 0 && ch == 17 {
                return if tsvrefe { 1.2 } else { 0.0 };
            }
            if ch >= 16 {
                return 0.0;
            }
            return soc::analog_in(ch);
        }
        let ccr = soc::face(FACE_CCR, 0.0, 0.0) as u32;
        if index == 0
            && (ch == 16 || ch == 18)
            && bit(ccr, 23) != 0
            && !(ch == 18 && bit(ccr, 22) != 0)
        {
            return 0.76 + 0.0025 * (soc::option(soc::OPTION_TEMPERATURE) - 25.0);
        }
        if index == 0 && ch == 18 && bit(ccr, 22) != 0 {
            return soc::option(soc::OPTION_VBAT) / 4.0;
        }
        if index == 0 && ch == 17 && bit(ccr, 23) != 0 {
            return 1.21;
        }
        if ch >= 16 {
            return 0.0;
        }
        // ADC3 IN4-9/14/15 are on port F (absent on LQFP64)
        if index == 2 && ((4..=9).contains(&ch) || ch >= 14) {
            return 0.0;
        }
        soc::analog_in(ch)
    }
    fn convert(&self, ch: u32) -> i32 {
        let v = clamped(self.voltage(ch));
        let bits = self.resolution();
        let mut value = to_int32(js_round(v / 3.3 * 4095.0)) >> (12 - bits);
        let noise = soc::option(soc::OPTION_ADC_NOISE);
        if noise != 0.0 && !noise.is_nan() {
            let jitter = js_round((soc::signals_random() - 0.5) * 2.0 * noise);
            let top = f64::from((1i32 << bits) - 1);
            let sum = f64::from(value) + jitter;
            // Math.max(0, Math.min(top, sum))
            let bounded = if sum.is_nan() {
                f64::NAN
            } else {
                sum.min(top).max(0.0)
            };
            // The value stays a number here (it may be NaN) and becomes an integer where it is used.
            value = to_int32(bounded);
        }
        value
    }
    fn align(&self, value: i32, offset: i32) -> u32 {
        let mut v = value.wrapping_sub(offset);
        if bit(self.get(CR2), 11) != 0 {
            v = (v << (16 - self.resolution())) & 0xffff;
            if self.resolution() == 6 {
                v = (v >> 8) & 0xff;
            }
        }
        (v & 0xffff) as u32
    }

    // ------------------------------------------------------------ conversions
    fn start_regular(&self) {
        if self.seq.borrow().is_some() {
            return; // already converting
        }
        self.regs.set_bits(SR, 0x10); // STRT
        *self.seq.borrow_mut() = Some(Job::new(self.sequence()));
        self.next();
    }
    fn start_injected(&self) {
        if self.inj.borrow().is_some() {
            return;
        }
        self.regs.set_bits(SR, 0x08);
        *self.inj.borrow_mut() = Some(Job::new(self.injected_sequence()));
        if self.event.get() == 0.0 {
            self.next();
        }
    }
    fn next(&self) {
        let Some(job) = self.inj().or_else(|| self.seq()) else {
            return;
        };
        if !self.on() {
            return;
        }
        let ch = job.list.borrow().get(job.i.get()).copied().unwrap_or(0);
        let n = self.next_event.get();
        self.next_event
            .set(if n >= 0x7fff_ffff { 1 } else { n + 1 });
        self.pending.borrow_mut().push((n, job, ch));
        self.latest.set(n);
        // The handle of a conversion scheduled before is not cancelled here: both fall due, as they did.
        self.event.set(soc::after(self.conversion_us(ch), n, true));
    }
    fn finish(&self, job: Rc<Job>, ch: u32) {
        let value = self.convert(ch);
        self.conversions.set(self.conversions.get() + 1.0);
        self.last[ch as usize & 31].set(Some(f64::from(value)));
        let injected = self.inj().is_some_and(|inj| Rc::ptr_eq(&inj, &job));
        if injected {
            let slot = (4 - job.len() + job.i.get()) as u32;
            let offset = (self.get(0x14 + slot * 4) & 0xfff) as i32;
            self.regs.set(0x3c + slot * 4, self.align(value, offset));
            job.i.set(job.i.get() + 1);
            if job.i.get() >= job.len() {
                self.regs.set_bits(SR, 4);
                *self.inj.borrow_mut() = None;
            }
            self.update_irq();
            self.next();
            return;
        }
        let (cr1, cr2) = (self.get(CR1), self.get(CR2));
        if bit(cr1, 23) != 0
            && (bit(cr1, 9) == 0 || field(cr1, 0, 5) == ch)
            && (value > (self.get(HTR) & 0xfff) as i32 || value < (self.get(LTR) & 0xfff) as i32)
        {
            self.regs.set_bits(SR, 1);
        }
        let dma = bit(cr2, 8) != 0;
        let eoc = bit(self.get(SR), 1) != 0;
        if dma && soc::dma_line_active() {
            // OVR
            self.regs.set_bits(SR, 0x20);
            *self.seq.borrow_mut() = None;
            self.update_irq();
            return;
        }
        if !dma && bit(cr2, 10) != 0 && eoc && bit(cr1, 26) != 0 {
            self.regs.set_bits(SR, 0x20);
        }
        self.regs.set(DR, self.align(value, 0));
        self.fresh.set(true);
        self.last_regular.set((job.len() == 1).then_some(ch));
        job.i.set(job.i.get() + 1);
        let last = job.i.get() >= job.len();
        if bit(cr2, 10) != 0 || last {
            self.regs.set_bits(SR, 2);
        }
        if dma {
            let remaining = soc::dma_remaining();
            if bit(cr2, 9) != 0 || remaining > 0.0 {
                soc::dma_line(true);
            }
        }
        if last {
            if bit(cr2, 1) != 0 {
                job.i.set(0);
                *job.list.borrow_mut() = self.sequence();
            } else {
                *self.seq.borrow_mut() = None;
            }
            if bit(cr1, 10) != 0 && !self.injected_sequence().is_empty() {
                self.start_injected();
            }
        }
        self.update_irq();
        if self.seq.borrow().is_some() || self.inj.borrow().is_some() {
            self.next();
        }
    }
    fn update_irq(&self) {
        let (sr, cr1) = (self.get(SR), self.get(CR1));
        let active = (bit(sr, 1) != 0 && bit(cr1, 5) != 0)
            || (bit(sr, 2) != 0 && bit(cr1, 7) != 0)
            || (bit(sr, 0) != 0 && bit(cr1, 6) != 0)
            || (bit(sr, 5) != 0 && bit(cr1, 26) != 0);
        soc::irq_number_own(18, active); // IRQ.ADC
    }
    /// `this.event?.cancel(); this.event = null`.
    fn cancel_event(&self) {
        let handle = self.event.take();
        if handle != 0.0 {
            soc::cancel(handle);
            let latest = self.latest.get();
            self.pending.borrow_mut().retain(|p| p.0 != latest);
        }
    }
    /// ADON cleared: the conversion under way is dropped.
    fn stop(&self) {
        self.cancel_event();
        *self.seq.borrow_mut() = None;
        *self.inj.borrow_mut() = None;
        self.regs.clear_bits(SR, 0x18);
    }
    /// Whether the regular (0) or the injected (1) trigger selected is the one of these numbers.
    fn selected(&self, ext: f64, jext: f64) -> (bool, bool) {
        let cr2 = self.get(CR2);
        if self.f1 {
            (
                bit(cr2, 20) != 0 && f64::from(field(cr2, 17, 3)) == ext,
                bit(cr2, 15) != 0 && f64::from(field(cr2, 12, 3)) == jext,
            )
        } else {
            (
                field(cr2, 28, 2) != 0 && f64::from(field(cr2, 24, 4)) == ext,
                field(cr2, 20, 2) != 0 && f64::from(field(cr2, 16, 4)) == jext,
            )
        }
    }
}
impl Model for Adc {
    fn regs(&self) -> &Regs {
        &self.regs
    }
    fn reset(&self) {
        self.regs.clear();
        self.regs.set(HTR, 0xfff);
        self.cancel_event();
        *self.seq.borrow_mut() = None;
        *self.inj.borrow_mut() = None;
        self.conversions.set(0.0);
        for l in &self.last {
            l.set(None);
        }
        self.fresh.set(false);
        self.last_regular.set(None);
        self.noticed.set(false);
        self.update_irq();
    }
    fn read_reg(&self, off: u32, _size: u32, _shift: u32) -> u32 {
        if off == DR {
            self.stale_read();
            self.regs.clear_bits(SR, 2);
            self.update_irq();
            soc::dma_line(false);
        }
        self.get(off)
    }
    fn write_reg(&self, off: u32, value: u32, mask: u32, _size: u32) {
        let old = self.get(off);
        let v = self.regs.merge(off, value, mask);
        if off == SR {
            let keep = if self.f1 { !0x1f } else { !0x3f };
            self.regs.set(SR, old & (v | keep));
            self.update_irq();
            return;
        }
        if off != CR2 {
            self.regs.set(off, v);
            if off == CR1 {
                self.update_irq();
            }
            return;
        }
        if self.f1 {
            let was_on = bit(old, 0) != 0;
            self.regs.set(CR2, v & !((1 << 22) | (1 << 21)));
            if bit(v, 0) == 0 {
                self.stop();
                self.regs.clear_bits(CR2, 0xc);
            }
            // Calibration: RSTCAL and CAL clear themselves (CAL takes 83 ADC cycles).
            if bit(v, 3) != 0 && bit(old, 3) == 0 {
                soc::after(2.0 / self.adcclk() * 1e6, EV_CLEAR_CR2 | (1 << 3), false);
            }
            if bit(v, 2) != 0 && bit(old, 2) == 0 {
                soc::after(83.0 / self.adcclk() * 1e6, EV_CLEAR_CR2 | (1 << 2), false);
            }
            // Writing ADON=1 again while on starts a regular conversion (software start without EXTTRIG).
            if was_on && mask & 1 != 0 && value & 1 != 0 && (v & !1) == (old & !1) {
                self.start_regular();
            }
            if bit(v, 22) != 0 && bit(v, 20) != 0 && field(v, 17, 3) == 7 && self.on() {
                self.start_regular();
            }
            if bit(v, 21) != 0 && bit(v, 15) != 0 && field(v, 12, 3) == 7 && self.on() {
                self.start_injected();
            }
        } else {
            self.regs.set(CR2, v & !((1 << 30) | (1 << 22)));
            if bit(v, 0) == 0 {
                self.stop();
            }
            if bit(v, 30) != 0 && self.on() {
                self.start_regular();
            }
            if bit(v, 22) != 0 && self.on() {
                self.start_injected();
            }
        }
        if bit(old, 8) != 0 && bit(v, 8) == 0 {
            soc::dma_line(false);
        }
        soc::triggers_changed();
    }
    fn event(&self, n: u32) {
        if n & EV_CLEAR_CR2 != 0 {
            self.regs.clear_bits(CR2, n & !EV_CLEAR_CR2);
            return;
        }
        let found = {
            let mut pending = self.pending.borrow_mut();
            pending
                .iter()
                .position(|p| p.0 == n)
                .map(|at| pending.remove(at))
        };
        let Some((_, job, ch)) = found else { return };
        self.event.set(0.0);
        self.finish(job, ch);
    }
    /// 0: the index of the ADC (ADC1 is 0); 1: `trigger(name)` with the name as its EXTSEL and JEXTSEL values
    /// (-1: not one of them); 2: `wants(name)`, likewise; 3: `stats.conversions`; 4: whether a conversion is
    /// scheduled.
    fn call(&self, method: u32, a: f64, b: f64, _c: f64) -> f64 {
        match method {
            0 => self.index.set(a as u32),
            1 => {
                if !self.on() {
                    return 0.0;
                }
                if self.selected(a, b).0 {
                    self.start_regular();
                }
                // The injected selection is read after the regular start, as it was.
                if self.selected(a, b).1 {
                    self.start_injected();
                }
            }
            2 => {
                if !self.on() {
                    return 0.0;
                }
                let (regular, injected) = self.selected(a, b);
                return f64::from(u8::from(regular || injected));
            }
            3 => return self.conversions.get(),
            4 => return f64::from(u8::from(self.event.get() != 0.0)),
            // 5: `sampleCycles(ch)`; 6: `conversionUs(ch)`; 7: `resolution()`; 8: `on()`.
            5 => return self.sample_cycles(a as u32),
            6 => return self.conversion_us(a as u32),
            7 => return f64::from(self.resolution()),
            _ => return f64::from(u8::from(self.on())),
        }
        0.0
    }
}

/// The common registers of the ADCs (ADC_CSR, ADC_CCR, ADC_CDR): the status and data of the ADCs beside them are
/// read through the JavaScript class, which knows them.
pub struct AdcCommon {
    regs: Regs,
}
/// What the JavaScript class does for the common block (`_face`): how many ADCs there are, the status register of
/// the ADC `a`, its data register.
const COMMON_COUNT: u32 = 0;
const COMMON_SR: u32 = 1;
const COMMON_DR: u32 = 2;
impl Default for AdcCommon {
    fn default() -> Self {
        Self::new()
    }
}
impl AdcCommon {
    pub fn new() -> AdcCommon {
        AdcCommon {
            regs: Regs::new(0x100),
        }
    }
}
impl Model for AdcCommon {
    fn regs(&self) -> &Regs {
        &self.regs
    }
    fn reset(&self) {
        self.regs.clear();
    }
    fn read_reg(&self, off: u32, _size: u32, _shift: u32) -> u32 {
        match off {
            0x00 => {
                let count = soc::face(COMMON_COUNT, 0.0, 0.0) as u32;
                (0..count).fold(0, |v, i| {
                    v | (soc::face(COMMON_SR, f64::from(i), 0.0) as u32 & 0x3f) << (i * 8)
                })
            }
            0x08 => {
                (soc::face(COMMON_DR, 0.0, 0.0) as u32 & 0xffff)
                    | (soc::face(COMMON_DR, 1.0, 0.0) as u32 & 0xffff) << 16
            }
            _ => self.regs.get(off),
        }
    }
    fn write_reg(&self, off: u32, value: u32, mask: u32, _size: u32) {
        self.regs.set(off, self.regs.merge(off, value, mask));
    }
    fn event(&self, _n: u32) {}
    /// 0 `prescaler()`: what ADC_CCR divides PCLK2 by.
    fn call(&self, _method: u32, _a: f64, _b: f64, _c: f64) -> f64 {
        f64::from((field(self.regs.get(0x04), 16, 2) + 1) * 2)
    }
}
