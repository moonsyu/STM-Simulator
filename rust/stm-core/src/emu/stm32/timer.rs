//! General-purpose / advanced / basic timers (RM0390 sections 12-16): `src/emu/stm32f446/timer.js` before the move.
//! The counter is evaluated lazily in "phase" space u ∈ [0, L):
//!   up: CNT = u, down: CNT = ARR - u, center: CNT = u ≤ ARR ? u : 2·ARR - u.
//! Events (update, compare) are scheduled only when something observes them.
//!
//! The numbers are JavaScript's: doubles, with the 32-bit operators where the model used them. A value masked to the
//! counter's width is unsigned: the JavaScript model's `v & this.max` was a signed 32-bit value on the 32-bit timers
//! (TIM2, TIM5), so an ARR, CNT or CCR with its top bit set was negative there — a period of no length, and a schedule
//! that never ended (fixed in 1.63.53).

use crate::emu::periph::{bit, field, soc, Model, Regs};
use std::cell::Cell;

const EPS: f64 = 1e-6;
const CR1: u32 = 0x00;
const CR2: u32 = 0x04;
const SMCR: u32 = 0x08;
const DIER: u32 = 0x0c;
const SR: u32 = 0x10;
const EGR: u32 = 0x14;
const CCMR1: u32 = 0x18;
const CCMR2: u32 = 0x1c;
const CCER: u32 = 0x20;
const CNT: u32 = 0x24;
const PSC: u32 = 0x28;
const ARR: u32 = 0x2c;
const RCR: u32 = 0x30;
const CCR: [u32; 4] = [0x34, 0x38, 0x3c, 0x40];
const BDTR: u32 = 0x44;
const DCR: u32 = 0x48;
const DMAR: u32 = 0x4c;

/// The events of a timer: its scheduled update / compare, and the deferred requests.
const EV_TIMER: u32 = 1;
const EV_DMA_CH: u32 = 0x10;
const EV_TRIGGER_CC: u32 = 0x20;
const EV_DMA_UPDATE: u32 = 0x30;
const EV_TRIGGER_TRGO: u32 = 0x31;

/// JavaScript's ToInt32.
fn to_int32(v: f64) -> i32 {
    if !v.is_finite() {
        return 0;
    }
    v.trunc().rem_euclid(4_294_967_296.0) as u32 as i32
}
/// `Math.max` / `Math.min` of two numbers (NaN when either is).
fn js_max(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else {
        a.max(b)
    }
}
fn js_min(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else {
        a.min(b)
    }
}

/// The state of a channel's pin as the GPIO model reads it (`outputs[ch][comp]`).
#[derive(Clone, Copy, PartialEq, Debug)]
struct Output {
    level: u32,
    value: Option<f64>,
    /// (duty, frequency)
    pwm: Option<(f64, f64)>,
    oc: bool,
    on: bool,
}
impl Output {
    fn level(level: u32) -> Output {
        Output {
            level,
            value: None,
            pwm: None,
            oc: false,
            on: false,
        }
    }
    /// `same(a, b)` of refreshOutputs: the pin need not be published again.
    fn same(a: Option<Output>, b: Option<Output>) -> bool {
        match (a, b) {
            (None, None) => true,
            (Some(a), Some(b)) => {
                // `a.value === b.value`: two absent values are the same, a NaN is not itself.
                let value = match (a.value, b.value) {
                    (None, None) => true,
                    (Some(x), Some(y)) => x == y,
                    _ => false,
                };
                a.level == b.level && value && a.on == b.on && a.oc == b.oc
            }
            _ => false,
        }
    }
}

pub struct Timer {
    regs: Regs,
    // `info` of timer.js.
    name: Cell<u32>,
    channels: Cell<u32>,
    bits32: Cell<bool>,
    advanced: Cell<bool>,
    basic: Cell<bool>,
    up_only: Cell<bool>,
    apb: Cell<u32>,
    /// One interrupt (the others are -1), or update, capture/compare, trigger, break.
    irq: Cell<[i32; 4]>,
    event: Cell<f64>,
    arr: Cell<f64>,
    psc: Cell<f64>,
    rcr: Cell<f64>,
    repetition: Cell<f64>,
    ccr: [Cell<f64>; 4],
    c0: Cell<f64>,
    u0: Cell<f64>,
    down: Cell<bool>,
    ocref: [Cell<u32>; 4],
    ic_count: [Cell<u32>; 4],
    ti: [Cell<f64>; 4],
    burst: Cell<u32>,
    outputs: [Cell<Option<[Option<Output>; 2]>>; 4],
    updates: Cell<f64>,
    captures: Cell<f64>,
    pending_arr: Cell<Option<f64>>,
    pending_psc: Cell<Option<f64>>,
    pending_ccr: [Cell<Option<f64>>; 4],
    encoder_prev: Cell<Option<[u32; 2]>>,
    /// What `call(AF_OUTPUT)` answers: level, has value, value, has pwm, duty, frequency, oc, on.
    scratch: [Cell<f64>; 8],
    depth: Cell<u32>,
}
impl Default for Timer {
    fn default() -> Self {
        Self::new()
    }
}
impl Timer {
    pub fn new() -> Timer {
        Timer {
            regs: Regs::new(0x400),
            name: Cell::new(0),
            channels: Cell::new(0),
            bits32: Cell::new(false),
            advanced: Cell::new(false),
            basic: Cell::new(false),
            up_only: Cell::new(false),
            apb: Cell::new(1),
            irq: Cell::new([-1; 4]),
            event: Cell::new(0.0),
            arr: Cell::new(65535.0),
            psc: Cell::new(0.0),
            rcr: Cell::new(0.0),
            repetition: Cell::new(0.0),
            ccr: std::array::from_fn(|_| Cell::new(0.0)),
            c0: Cell::new(0.0),
            u0: Cell::new(0.0),
            down: Cell::new(false),
            ocref: std::array::from_fn(|_| Cell::new(0)),
            ic_count: std::array::from_fn(|_| Cell::new(0)),
            ti: std::array::from_fn(|_| Cell::new(0.0)),
            burst: Cell::new(0),
            outputs: std::array::from_fn(|_| Cell::new(None)),
            updates: Cell::new(0.0),
            captures: Cell::new(0.0),
            pending_arr: Cell::new(None),
            pending_psc: Cell::new(None),
            pending_ccr: std::array::from_fn(|_| Cell::new(None)),
            encoder_prev: Cell::new(None),
            scratch: std::array::from_fn(|_| Cell::new(0.0)),
            depth: Cell::new(0),
        }
    }
    fn get(&self, off: u32) -> u32 {
        self.regs.get(off)
    }
    fn max(&self) -> u32 {
        if self.bits32.get() {
            0xffff_ffff
        } else {
            0xffff
        }
    }
    /// A number in the counter's width (16 or 32 bits), unsigned.
    fn masked(&self, x: f64) -> f64 {
        f64::from(to_int32(x) as u32 & self.max())
    }
    /// A register value in the counter's width, unsigned.
    fn masked_word(&self, v: u32) -> f64 {
        f64::from(v & self.max())
    }
    fn channels(&self) -> usize {
        self.channels.get() as usize
    }
    fn ccmr(&self, ch: usize) -> u32 {
        self.get(if ch < 2 { CCMR1 } else { CCMR2 })
    }

    // ---------------------------------------------------------------- clocking
    fn timclk(&self) -> f64 {
        soc::clock(if self.apb.get() == 1 {
            soc::CLOCK_TIM1
        } else {
            soc::CLOCK_TIM2
        })
    }
    fn rate(&self) -> f64 {
        self.timclk() / (soc::clock(soc::CLOCK_HCLK) * (self.psc.get() + 1.0))
    }
    fn center(&self) -> u32 {
        if self.up_only.get() || self.basic.get() {
            0
        } else {
            field(self.get(CR1), 5, 2)
        }
    }
    fn dir_down(&self) -> bool {
        !self.up_only.get() && !self.basic.get() && self.center() == 0 && bit(self.get(CR1), 4) != 0
    }
    fn slave_mode(&self) -> u32 {
        if self.basic.get() || self.channels.get() < 2 {
            0
        } else {
            field(self.get(SMCR), 0, 3)
        }
    }
    fn encoder(&self) -> bool {
        (1..=3).contains(&self.slave_mode())
    }
    fn external_clock(&self) -> bool {
        self.slave_mode() == 7 || bit(self.get(SMCR), 14) != 0
    }
    fn gated(&self) -> bool {
        self.slave_mode() == 5
    }
    fn running(&self) -> bool {
        if bit(self.get(CR1), 0) == 0 || self.encoder() || self.external_clock() {
            return false;
        }
        if soc::dbg_frozen_index(self.name.get()) && soc::halted() {
            return false;
        }
        if self.gated() && self.trigger_level() == 0.0 {
            return false;
        }
        true
    }
    /// The length of a cycle in phase space.
    fn l(&self) -> f64 {
        let arr = js_max(1.0, self.arr.get());
        if self.center() != 0 {
            2.0 * arr
        } else {
            self.arr.get() + 1.0
        }
    }
    fn cnt_of(&self, u: f64) -> f64 {
        if self.encoder() || self.external_clock() {
            return u.floor(); // DIR is a status bit here
        }
        let arr = self.arr.get();
        if self.center() != 0 {
            return if u <= arr {
                u.floor()
            } else {
                (2.0 * arr - u).ceil()
            };
        }
        if self.dir_down() {
            arr - u.floor()
        } else {
            u.floor()
        }
    }
    fn u_of(&self, cnt: f64, down: bool) -> f64 {
        if self.encoder() || self.external_clock() {
            return cnt;
        }
        let arr = self.arr.get();
        if self.center() != 0 {
            return if down && cnt > 0.0 {
                2.0 * arr - cnt
            } else {
                cnt
            };
        }
        if self.dir_down() {
            arr - cnt
        } else {
            cnt
        }
    }
    /// Counting up from the internal clock, edge-aligned: the only mode in which a counter above ARR has somewhere to
    /// go (up to the top of its width, then 0 without an update event).
    fn counts_up_freely(&self) -> bool {
        !(self.encoder() || self.external_clock() || self.center() != 0 || self.dir_down())
    }
    /// The number of values the counter has: 2^16 or 2^32.
    fn width(&self) -> f64 {
        f64::from(self.max()) + 1.0
    }
    /// The phase for a value written into CNT. A value above ARR is not a position within the period. Counting up, the
    /// counter goes on from it to the top of its width and wraps to 0 with no update event: that stretch is the phase
    /// below 0 here (`masked` reads it back as the counter). Counting down it comes down through ARR to 0, which the
    /// phase `ARR - CNT` (below 0 too) already says. Center-aligned, it is taken as ARR.
    fn phase_of_written(&self, cnt: f64) -> f64 {
        let arr = self.arr.get();
        if cnt > arr && self.counts_up_freely() {
            return cnt - self.width();
        }
        if cnt > arr && self.center() != 0 {
            return arr;
        }
        js_min(self.u_of(cnt, self.down.get()), self.l() - 1e-9)
    }
    fn counter(&self) -> f64 {
        self.sync(soc::now());
        self.masked(self.cnt_of(self.u0.get()))
    }
    /// Update-event positions in phase space within one cycle (ascending, end inclusive).
    fn update_positions(&self) -> ([f64; 2], usize) {
        if self.center() != 0 {
            ([self.arr.get(), 2.0 * self.arr.get()], 2)
        } else {
            ([self.l(), 0.0], 1)
        }
    }
    fn match_positions(&self, ch: usize) -> ([f64; 2], usize) {
        let (c, arr) = (self.ccr[ch].get(), self.arr.get());
        if self.center() != 0 {
            return if c > arr {
                ([0.0; 2], 0)
            } else if c == 0.0 {
                ([2.0 * arr, 0.0], 1)
            } else if c == arr {
                ([arr, 0.0], 1)
            } else {
                ([c, 2.0 * arr - c], 2)
            };
        }
        if c > arr {
            return ([0.0; 2], 0);
        }
        let p = if self.dir_down() {
            if arr - c == 0.0 {
                self.l()
            } else {
                arr - c
            }
        } else if c == 0.0 {
            self.l()
        } else {
            c
        };
        ([p, 0.0], 1)
    }
    fn output_compare(&self, ch: usize) -> bool {
        ch < self.channels() && field(self.ccmr(ch), (ch as u32 & 1) * 8, 2) == 0
    }
    fn oc_mode(&self, ch: usize) -> u32 {
        let (r, s) = (self.ccmr(ch), (ch as u32 & 1) * 8);
        field(r, s + 4, 3) | (bit(r, s + 16) << 3)
    }

    // ------------------------------------------------------------- simulation
    fn sync(&self, now: f64) {
        if now <= self.c0.get() {
            self.c0.set(js_max(self.c0.get(), now));
            return;
        }
        if !self.running() {
            self.c0.set(now);
            return;
        }
        let mut rate = self.rate();
        let mut u = self.u0.get() + (now - self.c0.get()) * rate;
        let mut guard = 0u32;
        self.c0.set(now);
        loop {
            let (ps, n) = self.update_positions();
            let Some(pos) = ps[..n].iter().copied().find(|p| *p > self.u0.get()) else {
                break;
            };
            if u + EPS < pos {
                break;
            }
            self.matches(self.u0.get(), pos);
            let cycles_left = js_max(0.0, (u - pos) / rate);
            let wrap = pos >= self.l();
            self.u0.set(if wrap { 0.0 } else { pos });
            self.down.set(if self.center() != 0 {
                !wrap
            } else {
                self.dir_down()
            });
            self.update_event(false);
            if bit(self.get(CR1), 0) == 0 {
                u = self.u0.get(); // one-pulse stop
                break;
            }
            rate = self.rate();
            u = self.u0.get() + cycles_left * rate;
            // Fast-forward whole periods when nothing changes between them.
            let l = self.l();
            if u - self.u0.get() > 2.0 * l
                && {
                    guard += 1;
                    guard > 4
                }
                && !self.preload_pending()
            {
                let periods = ((u - self.u0.get()) / l).floor() - 1.0;
                let per_period = if self.center() != 0 { 2.0 } else { 1.0 };
                self.repeat_updates(periods * per_period);
                u -= periods * l;
            }
            if guard > 1_000_000 {
                break;
            }
        }
        self.matches(self.u0.get(), u);
        // Snap onto an event position reached within rounding error.
        let (ps, n) = self.update_positions();
        let mut snap = |p: f64| {
            if p > u && p - u < EPS && p < self.l() {
                u = p;
            }
        };
        for p in &ps[..n] {
            snap(*p);
        }
        for ch in 0..self.channels().min(4) {
            let (ps, n) = self.match_positions(ch);
            for p in &ps[..n] {
                snap(*p);
            }
        }
        self.u0.set(js_max(self.u0.get(), u));
        if self.center() != 0 {
            self.down.set(u > self.arr.get());
        }
    }
    fn preload_pending(&self) -> bool {
        self.pending_arr.get().is_some()
            || self.pending_psc.get().is_some()
            || self.pending_ccr.iter().any(|c| c.get().is_some())
    }
    fn repeat_updates(&self, count: f64) {
        if count <= 0.0 {
            return;
        }
        if self.advanced.get() {
            let per = self.rcr.get() + 1.0;
            let total = self.repetition.get() + count;
            if total >= per {
                self.set_flag(0);
                self.updates.set(self.updates.get() + (total / per).floor());
            }
            self.repetition.set(total % per);
        } else {
            self.set_flag(0);
            self.updates.set(self.updates.get() + count);
        }
        for ch in 0..self.channels() {
            if self.output_compare(ch) && self.match_positions(ch).1 != 0 {
                self.set_flag(ch as u32 + 1);
            }
        }
    }
    /// Compare matches strictly after a, up to and including b (same period).
    fn matches(&self, a: f64, b: f64) {
        for ch in 0..self.channels() {
            if !self.output_compare(ch) {
                continue;
            }
            let (ps, n) = self.match_positions(ch);
            for p in &ps[..n] {
                if *p > a && *p <= b + EPS {
                    self.compare_match(ch);
                }
            }
        }
    }
    fn compare_match(&self, ch: usize) {
        self.set_flag(ch as u32 + 1);
        match self.oc_mode(ch) {
            1 => self.ocref[ch].set(1),
            2 => self.ocref[ch].set(0),
            3 => self.ocref[ch].set(self.ocref[ch].get() ^ 1),
            _ => {}
        }
        if bit(self.get(DIER), 9 + ch as u32) != 0 && bit(self.get(CR2), 3) == 0 {
            soc::defer(EV_DMA_CH + ch as u32);
        }
        soc::defer(EV_TRIGGER_CC + ch as u32);
    }
    fn update_event(&self, software: bool) {
        if self.advanced.get() && !software {
            if self.repetition.get() < self.rcr.get() {
                self.repetition.set(self.repetition.get() + 1.0);
                self.apply_preload(false);
                return;
            }
            self.repetition.set(0.0);
            self.rcr.set(f64::from(self.get(RCR) & 0xff));
        }
        self.apply_preload(true);
        let urs = bit(self.get(CR1), 2) != 0;
        if !(software && urs) {
            self.set_flag(0);
            self.updates.set(self.updates.get() + 1.0);
            if bit(self.get(DIER), 8) != 0
                || (bit(self.get(CR2), 3) != 0 && self.get(DIER) & 0x1e00 != 0)
            {
                soc::defer(EV_DMA_UPDATE);
            }
        }
        if field(self.get(CR2), 4, 3) == 2 {
            soc::defer(EV_TRIGGER_TRGO);
        }
        if bit(self.get(CR1), 3) != 0 && !software {
            self.regs.clear_bits(CR1, 1); // OPM
        }
    }
    fn apply_preload(&self, full: bool) {
        if let Some(arr) = self.pending_arr.take() {
            self.arr.set(arr);
        }
        if !full {
            return;
        }
        if let Some(psc) = self.pending_psc.take() {
            self.psc.set(psc);
        }
        for ch in 0..4 {
            if let Some(c) = self.pending_ccr[ch].take() {
                self.ccr[ch].set(c);
            }
        }
    }
    fn set_flag(&self, n: u32) {
        if bit(self.get(SR), n) == 0 {
            self.regs.set_bits(SR, 1 << n);
        }
    }

    // -------------------------------------------------------------- registers
    fn burst_register(&self) -> u32 {
        let dcr = self.get(DCR);
        let (base, len) = (field(dcr, 0, 5), field(dcr, 8, 5) + 1);
        let reg = (base + self.burst.get()) * 4;
        self.burst.set((self.burst.get() + 1) % len);
        reg
    }
    fn generate(&self, v: u32) {
        if bit(v, 0) != 0 {
            // UG: reinitialize counter
            self.u0.set(0.0);
            self.down.set(false);
            self.c0.set(soc::now());
            self.repetition.set(0.0);
            self.rcr.set(f64::from(self.get(RCR) & 0xff));
            self.update_event(true);
        }
        for ch in 0..self.channels() {
            if bit(v, ch as u32 + 1) != 0 {
                if self.output_compare(ch) {
                    self.compare_match(ch);
                } else {
                    self.capture(ch);
                }
            }
        }
        if bit(v, 5) != 0 {
            self.set_flag(5);
        }
        if bit(v, 6) != 0 {
            self.set_flag(6);
        }
        if bit(v, 7) != 0 {
            self.set_flag(7);
            if self.advanced.get() && bit(self.get(BDTR), 14) == 0 {
                self.regs.clear_bits(BDTR, 1 << 15);
            }
        }
    }

    // ---------------------------------------------------------------- outputs
    fn output_enabled(&self, ch: usize, complementary: bool) -> bool {
        if bit(
            self.get(CCER),
            ch as u32 * 4 + if complementary { 2 } else { 0 },
        ) == 0
        {
            return false;
        }
        if self.advanced.get() && bit(self.get(BDTR), 15) == 0 {
            return false;
        }
        true
    }
    /// PWM duty of OCxREF (0..1) for averaged output, or None for non-PWM modes.
    fn pwm_duty(&self, ch: usize) -> Option<f64> {
        let mode = self.oc_mode(ch);
        if mode != 6 && mode != 7 {
            return None;
        }
        let (c, arr, center) = (self.ccr[ch].get(), self.arr.get(), self.center() != 0);
        let period = if center { 2.0 * arr } else { arr + 1.0 };
        let mut high = if center {
            js_min(2.0 * c, period)
        } else {
            js_min(c, period)
        };
        if self.dir_down() && !center {
            high = js_min(c + 1.0, period);
        }
        // `period ? high / period : 0`
        let mut duty = if period != 0.0 && !period.is_nan() {
            high / period
        } else {
            0.0
        };
        if mode == 7 {
            duty = 1.0 - duty;
        }
        Some(duty)
    }
    fn ref_value(&self, ch: usize) -> u32 {
        let mode = self.oc_mode(ch);
        let (cnt, c) = (self.cnt_of(self.u0.get()), self.ccr[ch].get());
        match mode {
            4 => 0,
            5 => 1,
            6 | 7 => {
                let down = if self.center() != 0 {
                    self.down.get()
                } else {
                    self.dir_down()
                };
                let mut active = if down { cnt <= c } else { cnt < c };
                if c > self.arr.get() {
                    active = true;
                }
                u32::from(if mode == 6 { active } else { !active })
            }
            _ => self.ocref[ch].get(),
        }
    }
    fn pwm_frequency(&self) -> f64 {
        let arr = self.arr.get();
        let period = if self.center() != 0 {
            2.0 * arr
        } else {
            arr + 1.0
        };
        self.timclk() / (self.psc.get() + 1.0) / js_max(1.0, period)
    }
    fn output_state(&self, ch: usize, comp: bool) -> Output {
        let pol = bit(self.get(CCER), ch as u32 * 4 + if comp { 3 } else { 1 });
        if !self.output_enabled(ch, comp) {
            let idle = if self.advanced.get() {
                bit(self.get(CR2), 8 + ch as u32 * 2 + u32::from(comp))
            } else {
                0
            };
            return Output::level(idle);
        }
        let waveform = soc::pwm_waveform();
        let duty = self.pwm_duty(ch);
        let enabled = bit(self.get(CR1), 0) != 0;
        if let Some(duty) = duty {
            if !waveform && enabled && duty > 0.0 && duty < 1.0 {
                let d = if comp { 1.0 - duty } else { duty };
                let eff = if pol != 0 { 1.0 - d } else { d };
                return Output {
                    level: u32::from(eff >= 0.5),
                    value: Some(3.3 * eff),
                    pwm: Some((eff, self.pwm_frequency())),
                    oc: false,
                    on: false,
                };
            }
        }
        let matches = self.match_positions(ch).1;
        if self.oc_mode(ch) == 3 && !waveform && enabled && matches != 0 {
            // One toggle per match: center-aligned mode matches twice per cycle (up and down) unless CCR is 0 or ARR.
            return Output {
                level: 1,
                value: Some(1.65),
                pwm: Some((0.5, self.pwm_frequency() * matches as f64 / 2.0)),
                oc: false,
                on: false,
            };
        }
        let mut reference = self.ref_value(ch);
        if comp {
            reference ^= 1;
        }
        Output::level(reference ^ pol)
    }
    fn refresh_outputs(&self) {
        for ch in 0..self.channels().min(4) {
            let tag = |mut o: Output, comp: bool| {
                o.oc = self.output_compare(ch);
                o.on = self.output_enabled(ch, comp);
                o
            };
            let advanced = self.advanced.get();
            let first = tag(self.output_state(ch, false), false);
            let second = advanced.then(|| tag(self.output_state(ch, true), true));
            let prev = self.outputs[ch].replace(Some([Some(first), second]));
            // Also when the channel output is switched on/off (CCxE) or between compare and capture (CCxS): the pin
            // may have been published while the timer was unclocked, and the level alone would not change.
            if prev.is_none_or(|p| !Output::same(p[0], Some(first))) {
                soc::af_changed(ch as u32);
            }
            if advanced && prev.is_none_or(|p| !Output::same(p[1], second)) {
                soc::af_changed(4 + ch as u32);
            }
        }
    }

    // ----------------------------------------------------------- scheduling
    fn need_update_event(&self) -> bool {
        let (dier, cr2) = (self.get(DIER), self.get(CR2));
        if dier & 0x101 != 0 {
            return true;
        }
        if bit(self.get(CR1), 3) != 0 {
            return true;
        }
        if self.preload_pending() {
            return true;
        }
        if field(cr2, 4, 3) == 2 && soc::trigger_wanted(0) {
            return true;
        }
        if soc::pwm_waveform() {
            for ch in 0..self.channels() {
                if self.output_compare(ch)
                    && self.output_enabled(ch, false)
                    && matches!(self.oc_mode(ch), 6 | 7)
                {
                    return true;
                }
            }
        }
        false
    }
    fn need_compare_event(&self, ch: usize) -> bool {
        if !self.output_compare(ch) {
            return false;
        }
        let (dier, mode) = (self.get(DIER), self.oc_mode(ch));
        if bit(dier, ch as u32 + 1) != 0 || bit(dier, ch as u32 + 9) != 0 {
            return true;
        }
        if soc::trigger_wanted(1 + ch as u32) {
            return true;
        }
        if (mode == 1 || mode == 2) && self.output_enabled(ch, false) {
            return true;
        }
        if soc::pwm_waveform()
            && matches!(mode, 3 | 6 | 7)
            && (self.output_enabled(ch, false) || self.output_enabled(ch, true))
        {
            return true;
        }
        false
    }
    fn schedule(&self) {
        soc::cancel(self.event.take());
        if !self.running() {
            return;
        }
        let mut next = f64::INFINITY;
        let l = self.l();
        let u0 = self.u0.get();
        let mut consider = |p: f64| {
            let mut q = p;
            while q <= u0 {
                q += l;
            }
            next = js_min(next, q);
        };
        if self.need_update_event() {
            let (ps, n) = self.update_positions();
            for p in &ps[..n] {
                consider(*p);
            }
        }
        for ch in 0..self.channels() {
            if self.need_compare_event(ch) {
                let (ps, n) = self.match_positions(ch);
                for p in &ps[..n] {
                    consider(*p);
                }
            }
        }
        if next == f64::INFINITY {
            return;
        }
        let cycle = js_max(
            soc::now() + 1.0,
            (self.c0.get() + (next - self.u0.get()) / self.rate() - 1e-6).ceil(),
        );
        self.event.set(soc::at(cycle, EV_TIMER));
    }
    fn update_irq(&self) {
        let active = self.get(SR) & self.get(DIER) & 0xff;
        let irq = self.irq.get();
        let name = self.name.get();
        if irq[1] < 0 {
            soc::irq_number_index(irq[0], name, active != 0);
        } else {
            soc::irq_number_index(irq[0], name, active & 1 != 0);
            soc::irq_number_index(irq[1], name, active & 0x1e != 0);
            soc::irq_number_index(irq[2], name, active & 0x60 != 0);
            soc::irq_number_index(irq[3], name, active & 0x80 != 0);
        }
    }

    // ----------------------------------------------------------------- inputs
    fn ti_level(&self, ch: u32) -> f64 {
        soc::ti_level(ch)
    }
    /// `tiLevel(ch) ^ bit(CCER, n)`: a 32-bit XOR of the two.
    fn ti_xor(&self, ch: u32, n: u32) -> u32 {
        (to_int32(self.ti_level(ch)) ^ bit(self.get(CCER), n) as i32) as u32
    }
    /// `triggerLevel()`: 0 is the only level that stops a gated counter.
    fn trigger_level(&self) -> f64 {
        match field(self.get(SMCR), 4, 3) {
            5 => f64::from(self.ti_xor(0, 1) as i32),
            6 => f64::from(self.ti_xor(1, 5) as i32),
            _ => 1.0,
        }
    }
    fn encoder_inputs(&self) -> [u32; 2] {
        [self.ti_xor(0, 1), self.ti_xor(1, 5)]
    }
    /// Edge on the pin of channel `ti`; dispatch to capture / encoder / slave logic.
    fn ti_edge(&self, ti: usize, level: f64) {
        self.sync(soc::now());
        self.ti[ti].set(level);
        if self.encoder() && ti < 2 {
            self.encoder_step(ti);
            return;
        }
        // Slave mode controller (TS = TI1FP1 / TI2FP2 / TI1F_ED).
        let (ts, sms) = (field(self.get(SMCR), 4, 3), self.slave_mode());
        let polarity = bit(self.get(CCER), ti as u32 * 4 + 1);
        let effective = to_int32(level) ^ polarity as i32;
        let trig = (ts == 5 && ti == 0 && effective != 0)
            || (ts == 6 && ti == 1 && effective != 0)
            || (ts == 4 && ti == 0);
        // Capture channels: direct (CCxS=01) uses TIx, indirect (10) uses the paired input.
        for ch in 0..self.channels() {
            let ccs = field(self.ccmr(ch), (ch as u32 & 1) * 8, 2);
            if ccs == 0 || bit(self.get(CCER), ch as u32 * 4) == 0 {
                continue;
            }
            let source = match ccs {
                1 => ch as i32,
                2 => (ch ^ 1) as i32,
                _ => -1,
            };
            if source != ti as i32 {
                continue;
            }
            let p = bit(self.get(CCER), ch as u32 * 4 + 1) != 0;
            let np = bit(self.get(CCER), ch as u32 * 4 + 3) != 0;
            let rising = level == 1.0;
            let ok = if p && np {
                true
            } else if p {
                !rising
            } else {
                rising
            };
            if !ok {
                continue;
            }
            let psc = 1 << field(self.ccmr(ch), (ch as u32 & 1) * 8 + 2, 2);
            let count = self.ic_count[ch].get().wrapping_add(1);
            self.ic_count[ch].set(count);
            if count % psc != 0 {
                continue;
            }
            self.capture(ch);
        }
        if trig && sms != 0 {
            self.set_flag(6);
            if sms == 4 {
                self.u0.set(0.0);
                self.c0.set(soc::now());
                self.apply_preload(true);
                if bit(self.get(CR1), 2) == 0 {
                    self.set_flag(0);
                }
            }
            if sms == 6 && bit(self.get(CR1), 0) == 0 {
                self.regs.set_bits(CR1, 1);
                self.c0.set(soc::now());
            }
            if sms == 7 {
                self.external_tick();
            }
        }
        if self.gated() {
            self.c0.set(soc::now());
        }
    }
    fn capture(&self, ch: usize) {
        let value = self.masked(self.cnt_of(self.u0.get()));
        if bit(self.get(SR), ch as u32 + 1) != 0 {
            self.regs.set_bits(SR, 1 << (ch as u32 + 9));
        }
        self.regs.set(CCR[ch], to_int32(value) as u32);
        self.set_flag(ch as u32 + 1);
        self.captures.set(self.captures.get() + 1.0);
        if bit(self.get(DIER), ch as u32 + 9) != 0 {
            soc::defer(EV_DMA_CH + ch as u32);
        }
    }
    fn external_tick(&self) {
        let cnt = self.cnt_of(self.u0.get());
        if cnt >= self.arr.get() {
            self.u0.set(0.0);
            self.update_event(false);
        } else {
            self.u0.set(self.u_of(cnt + 1.0, self.down.get()));
        }
    }
    fn encoder_step(&self, ti: usize) {
        let sms = self.slave_mode();
        let [a, b] = self.encoder_inputs();
        let prev = self.encoder_prev.get().unwrap_or([a, b]);
        self.encoder_prev.set(Some([a, b]));
        if ti == 0 && prev[0] == a {
            return;
        }
        if ti == 1 && prev[1] == b {
            return;
        }
        if (sms == 1 && ti != 1) || (sms == 2 && ti != 0) {
            return;
        }
        // RM0390 Table 76 (counting direction versus encoder signals).
        let up = if ti == 0 {
            if b != 0 {
                a == 0
            } else {
                a != 0
            }
        } else if a != 0 {
            b != 0
        } else {
            b == 0
        };
        let cnt = self.masked(self.cnt_of(self.u0.get()));
        let arr = self.arr.get();
        let next;
        if up {
            next = if cnt >= arr { 0.0 } else { cnt + 1.0 };
            if cnt >= arr {
                self.update_event(false);
            }
        } else {
            next = if cnt == 0.0 { arr } else { cnt - 1.0 };
            if cnt == 0.0 {
                self.update_event(false);
            }
        }
        if up {
            self.regs.clear_bits(CR1, 0x10);
        } else {
            self.regs.set_bits(CR1, 0x10);
        }
        self.u0.set(next); // encoder mode uses up-counting phase (DIR only reports direction)
    }
    /// The tail of `writeReg`, `onEvent` and `pinEdge`.
    fn settle(&self) {
        self.refresh_outputs();
        self.update_irq();
        self.schedule();
    }
}

/// The methods the JavaScript class calls.
const M_CONFIGURE: u32 = 0;
const M_IRQS: u32 = 1;
const M_SYNC: u32 = 2;
const M_SCHEDULE: u32 = 3;
const M_REFRESH_OUTPUTS: u32 = 4;
const M_PIN_EDGE: u32 = 5;
const M_AF_OUTPUT: u32 = 6;
const M_COUNTER: u32 = 7;
const M_ENCODER_COUNT: u32 = 8;
const M_GET: u32 = 9;
const M_SET_C0: u32 = 10;
const M_UPDATE_IRQ: u32 = 11;

// `size` and `shift` are the trait's; a burst access passes them on.
#[allow(clippy::only_used_in_recursion)]
impl Model for Timer {
    fn regs(&self) -> &Regs {
        &self.regs
    }
    fn reset(&self) {
        self.regs.clear();
        soc::cancel(self.event.take());
        let max = f64::from(self.max());
        self.arr.set(max);
        self.regs.set(ARR, self.max());
        self.psc.set(0.0);
        self.rcr.set(0.0);
        self.repetition.set(0.0);
        self.c0.set(soc::now());
        self.u0.set(0.0);
        self.down.set(false);
        for ch in 0..4 {
            self.ccr[ch].set(0.0);
            self.ocref[ch].set(0);
            self.ic_count[ch].set(0);
            self.ti[ch].set(0.0);
            self.outputs[ch].set(None);
        }
        self.burst.set(0);
        self.updates.set(0.0);
        self.captures.set(0.0);
        self.refresh_outputs();
    }
    fn read_reg(&self, off: u32, size: u32, shift: u32) -> u32 {
        self.sync(soc::now());
        if off == CNT {
            return to_int32(self.masked(self.cnt_of(self.u0.get()))) as u32;
        }
        if off == SR {
            self.update_irq();
            return self.get(SR);
        }
        if let Some(ch) = CCR.iter().position(|c| *c == off) {
            if !self.output_compare(ch) {
                self.regs.clear_bits(SR, 1 << (ch as u32 + 1));
                return self.get(off);
            }
            let value = self.pending_ccr[ch].get().unwrap_or(self.ccr[ch].get());
            return to_int32(value) as u32;
        }
        if off == DMAR {
            // The register the burst points at; a burst that points at DMAR itself has no end in the JavaScript
            // model either (it ran out of stack there): it reads 0 here.
            if self.depth.get() > 64 {
                return 0;
            }
            self.depth.set(self.depth.get() + 1);
            let value = self.read_reg(self.burst_register(), size, shift);
            self.depth.set(self.depth.get() - 1);
            return value;
        }
        if off == EGR {
            return 0;
        }
        self.get(off)
    }
    fn write_reg(&self, off: u32, value: u32, mask: u32, size: u32) {
        self.sync(soc::now());
        let old = self.get(off);
        let mut v = self.regs.merge(off, value, mask);
        match off {
            CR1 => {
                if bit(old, 4) != bit(v, 4) && self.center() != 0 {
                    v = (v & !0x10) | (old & 0x10); // DIR read-only in center mode
                }
                self.regs.set(CR1, v);
                if bit(v, 0) != 0 && bit(old, 0) == 0 {
                    self.c0.set(soc::now());
                }
            }
            SR => {
                self.regs.set(SR, old & v); // rc_w0
                self.update_irq();
                return;
            }
            EGR => self.generate(v),
            CNT => {
                let cnt = self.masked_word(v);
                self.u0.set(self.phase_of_written(cnt));
                self.c0.set(soc::now());
                self.regs.set(CNT, to_int32(cnt) as u32);
            }
            PSC => {
                self.regs.set(PSC, v & 0xffff);
                self.pending_psc.set(Some(f64::from(v & 0xffff)));
            }
            ARR => {
                let arr = self.masked_word(v);
                self.regs.set(ARR, to_int32(arr) as u32);
                if bit(self.get(CR1), 7) != 0 {
                    self.pending_arr.set(Some(arr));
                } else {
                    self.arr.set(arr);
                    if self.u0.get() >= self.l() {
                        // The counter is past the new period: counting up it goes on to the top of its width.
                        self.u0.set(if self.counts_up_freely() {
                            self.u0.get().floor() - self.width()
                        } else {
                            0.0
                        });
                    }
                }
            }
            RCR => self.regs.set(RCR, v & 0xff),
            DMAR => {
                if self.depth.get() > 64 {
                    return;
                }
                self.depth.set(self.depth.get() + 1);
                self.write_reg(self.burst_register(), value, mask, size);
                self.depth.set(self.depth.get() - 1);
                return;
            }
            CCMR1 | CCMR2 | CCER => self.regs.set(off, v),
            _ => {
                if let Some(ch) = CCR.iter().position(|c| *c == off) {
                    if !self.output_compare(ch) {
                        return; // read-only in capture mode
                    }
                    let c = self.masked_word(v);
                    self.regs.set(off, to_int32(c) as u32);
                    let pe = bit(self.ccmr(ch), (ch as u32 & 1) * 8 + 3) != 0;
                    if pe {
                        self.pending_ccr[ch].set(Some(c));
                    } else {
                        self.ccr[ch].set(c);
                    }
                } else {
                    self.regs.set(off, v);
                }
            }
        }
        if off == DCR {
            self.burst.set(0);
        }
        if off == SMCR && self.encoder() {
            self.encoder_prev.set(Some(self.encoder_inputs()));
        }
        self.settle();
    }
    fn event(&self, n: u32) {
        match n {
            EV_TIMER => {
                self.event.set(0.0);
                self.sync(soc::now());
                self.settle();
            }
            EV_DMA_UPDATE => {
                if bit(self.get(DIER), 8) != 0 {
                    soc::dma_pulse(0);
                }
                if bit(self.get(CR2), 3) != 0 {
                    for ch in 0..4 {
                        if bit(self.get(DIER), 9 + ch) != 0 {
                            soc::dma_pulse(1 + ch);
                        }
                    }
                }
            }
            EV_TRIGGER_TRGO => soc::trigger(0),
            n if (EV_DMA_CH..EV_DMA_CH + 4).contains(&n) => soc::dma_pulse(1 + n - EV_DMA_CH),
            n if (EV_TRIGGER_CC..EV_TRIGGER_CC + 4).contains(&n) => {
                soc::trigger(1 + n - EV_TRIGGER_CC);
            }
            _ => {}
        }
    }
    fn call(&self, method: u32, a: f64, b: f64, c: f64) -> f64 {
        match method {
            // `info`: the name, the channels, bits | advanced << 8 | basic << 9 | upOnly << 10 | apb << 12.
            M_CONFIGURE => {
                let flags = c as u32;
                self.name.set(a as u32);
                self.channels.set(b as u32);
                self.bits32.set(flags & 0xff == 32);
                self.advanced.set(flags & 0x100 != 0);
                self.basic.set(flags & 0x200 != 0);
                self.up_only.set(flags & 0x400 != 0);
                self.apb.set(flags >> 12);
            }
            // `info.irq`: one number (b < 0), or a and b as two of the four (c tells which pair).
            M_IRQS => {
                let mut irq = self.irq.get();
                let at = (c as usize).min(1) * 2;
                irq[at] = a as i32;
                irq[at + 1] = b as i32;
                self.irq.set(irq);
            }
            M_SYNC => self.sync(a),
            M_SCHEDULE => self.schedule(),
            M_REFRESH_OUTPUTS => self.refresh_outputs(),
            // `pinEdge`: the channels whose pin it is (a mask) and the level.
            M_PIN_EDGE => {
                let mask = a as u32;
                for ch in 0..self.channels() {
                    if mask & (1 << ch) != 0 {
                        self.ti_edge(ch, b);
                    }
                }
                if mask != 0 {
                    self.settle();
                }
            }
            // `afOutput`: -1 for null, -2 for `{level: 0}`, else where the eight numbers of the state are.
            M_AF_OUTPUT => {
                let (ch, comp) = (a as usize, b != 0.0);
                if ch >= self.channels() || !self.output_compare(ch) {
                    return -1.0;
                }
                let Some(o) = self.outputs[ch].get().and_then(|o| o[usize::from(comp)]) else {
                    return -2.0;
                };
                let numbers = [
                    f64::from(o.level),
                    f64::from(u8::from(o.value.is_some())),
                    o.value.unwrap_or(0.0),
                    f64::from(u8::from(o.pwm.is_some())),
                    o.pwm.map_or(0.0, |p| p.0),
                    o.pwm.map_or(0.0, |p| p.1),
                    f64::from(u8::from(o.oc)),
                    f64::from(u8::from(o.on)),
                ];
                for (cell, n) in self.scratch.iter().zip(numbers) {
                    cell.set(n);
                }
                return self.scratch.as_ptr() as usize as f64;
            }
            M_COUNTER => return self.counter(),
            M_ENCODER_COUNT => return self.cnt_of(self.u0.get()),
            // The numbers of the state by index, for the JavaScript fields of the same names.
            M_GET => {
                return match a as u32 {
                    0 => self.c0.get(),
                    1 => self.u0.get(),
                    2 => self.arr.get(),
                    3 => self.psc.get(),
                    4 => self.rcr.get(),
                    5 => self.repetition.get(),
                    6 => self.updates.get(),
                    7 => self.captures.get(),
                    8 => f64::from(u8::from(self.down.get())),
                    9 => f64::from(self.burst.get()),
                    10..=13 => self.ccr[a as usize - 10].get(),
                    14..=17 => f64::from(self.ocref[a as usize - 14].get()),
                    18..=21 => f64::from(self.ic_count[a as usize - 18].get()),
                    _ => f64::from(u8::from(self.event.get() != 0.0)),
                };
            }
            M_SET_C0 => self.c0.set(a),
            M_UPDATE_IRQ => self.update_irq(),
            _ => {}
        }
        0.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn timer(channels: u32, bits: u32) -> Timer {
        let t = Timer::new();
        t.call(
            M_CONFIGURE,
            0.0,
            f64::from(channels),
            f64::from(bits | (1 << 12)),
        );
        t.call(M_IRQS, 28.0, -1.0, 0.0);
        t.reset();
        t
    }
    #[test]
    fn a_masked_value_is_unsigned_in_the_counters_width() {
        // A 32-bit timer's largest value is 4294967295, not -1 (the defect fixed in 1.63.53).
        let t = timer(4, 32);
        assert_eq!(t.masked_word(0xffff_ffff), 4_294_967_295.0);
        assert_eq!(t.masked(4_294_967_295.0), 4_294_967_295.0);
        assert_eq!(t.masked(-1.0), 4_294_967_295.0);
        assert_eq!(t.masked_word(0x8000_0000), 2_147_483_648.0);
        let t = timer(4, 16);
        assert_eq!(t.masked_word(0x1_2345), 0x2345 as f64);
        assert!(js_max(0.0, f64::NAN).is_nan() && js_min(f64::NAN, 1.0).is_nan());
    }
    #[test]
    fn positions_follow_the_counting_mode() {
        let t = timer(4, 16);
        t.arr.set(99.0);
        t.ccr[0].set(25.0);
        assert_eq!(t.l(), 100.0);
        assert_eq!(t.update_positions(), ([100.0, 0.0], 1));
        assert_eq!(t.match_positions(0), ([25.0, 0.0], 1));
        t.regs.set(CR1, 1 << 5); // center-aligned
        assert_eq!(t.l(), 198.0);
        assert_eq!(t.match_positions(0), ([25.0, 173.0], 2));
        assert_eq!(t.cnt_of(150.0), 48.0);
        t.regs.set(CR1, 1 << 4); // down
        assert_eq!(t.cnt_of(10.0), 89.0);
        assert_eq!(t.match_positions(0), ([74.0, 0.0], 1));
    }
    #[test]
    fn a_pwm_channel_reads_as_its_duty() {
        let t = timer(4, 16);
        t.arr.set(999.0);
        t.ccr[1].set(250.0);
        t.regs.set(CCMR1, 6 << 12); // channel 2: PWM mode 1
        assert_eq!(t.pwm_duty(1), Some(0.25));
        assert_eq!(t.pwm_duty(0), None);
        t.regs.set(CCMR1, 7 << 12);
        assert_eq!(t.pwm_duty(1), Some(0.75));
    }
}
