//! RA6E1 low power modes: `src/emu/ra6e1/lpm.js` before the move, as FSP r_lpm drives them (r_lpm.c; offsets from
//! R7FA6E10F.h R_SYSTEM_Type / R_ICU_Type):
//!   R_SYSTEM  0x00C SBYCR (SSBY b15: WFI enters Software Standby, 0: Sleep)   0x092 SNZCR (SNZE b7: not modelled)
//!             0x400 DPSBYCR (DEEPCUT b1:0, IOKEEP b6, DPSBY b7: with SSBY, WFI enters Deep Software Standby)
//!             0x402-0x405 DPSIER0-3 (cancel source enables)   0x406-0x409 DPSIFR0-3 (flags, cleared by writing 0)
//!             0x40A-0x40C DPSIEGR0-2 (edge of the pin sources: 1 rising)
//!   R_ICU     0x1A0 WUPEN, 0x1A4 WUPEN1 (Software Standby wake source enables)
//!
//! The core's WFI is the entry: when it sleeps and is about to wait for the next event, the mode the registers select
//! starts.
//!   Sleep                  the CPU stops, the peripherals run. A watchdog with its stop control set stops counting.
//!   Software Standby       the PCLK domain stops: the GPT timers, an AGT counting PCLKB and the WDT keep their counts;
//!                          the RTC, an AGT on LOCO or the sub-clock and the IWDT (without stop control) run. Only a
//!                          request whose WUPEN bit is set reaches the ICU; requests of other modules that come up
//!                          meanwhile are handed over at wake-up; edges of IRQ pins that are no wake sources are lost.
//!   Deep Software Standby  everything stops but the RTC and (DEEPCUT 0, LOCO or sub-clock) the AGT. An enabled cancel
//!                          source sets its DPSIFR flag and ends the mode with an internal reset; with IOKEEP the pins
//!                          keep their state until software clears the bit.
//! DPSBYCR, DPSIER, DPSIFR and DPSIEGR are kept across the resets the model makes itself and start over at power-on
//! and at a pin reset.
//!
//! The JavaScript class keeps the models this one stops (it knows them by the numbers below), the run log with its
//! texts, and the names of pins.

use crate::emu::periph::{soc, Model, Regs};
use crate::raconfig;
use std::cell::{Cell, RefCell};

const SBYCR: u32 = 0x0c;
const SNZCR: u32 = 0x92;
const DPSBYCR: u32 = 0x400;
const DPSIER: u32 = 0x402;
const DPSIFR: u32 = 0x406;
const DPSIEGR: u32 = 0x40a;
const DPSIER_MASK: u32 = 0x0d1f_dff3;
const DPSIEGR_MASK: u32 = 0x0013_dff3;

/// ELC events: ICU IRQ0..15 are 1..16; the RTC's alarm and periodic requests; the AGT1 / AGT3 underflows.
const EVENT_RTC_ALARM: u32 = 0x54;
const EVENT_RTC_PERIOD: u32 = 0x55;
const fn agt_event(ch: u32) -> u32 {
    0x40 + 3 * ch
}
/// WUPEN bits (`RA_LPM_WAKE_BITS`; IRQn is bit n).
const WAKE_IWDT: u32 = 16;
const WAKE_RTCALM: u32 = 24;
const WAKE_RTCPRD: u32 = 25;
const WAKE_AGT1UD: u32 = 28;
const WAKE_AGT3UD: u32 = 32;
/// Every WUPEN / WUPEN1 bit that is a source, in bit order.
const WAKE_BITS: [u32; 29] = [
    0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 18, 19, 24, 25, 27, 28, 29, 30, 31,
    32, 33, 34,
];
/// DPSIER bits (`RA_LPM_CANCEL_BITS`; an IRQn-DS pin is bit n).
const CANCEL_RTC_INTERVAL: u32 = 18;
const CANCEL_RTC_ALARM: u32 = 19;
const CANCEL_AGT1: u32 = 26;
const CANCEL_AGT3: u32 = 27;
const CANCEL_BITS: [u32; 21] = [
    0, 1, 4, 5, 6, 7, 8, 9, 10, 11, 12, 14, 15, 16, 17, 18, 19, 20, 24, 26, 27,
];

/// Modes, as `call(0)` answers them.
const NONE: u32 = 0;
const SLEEP: u32 = 1;
const STANDBY: u32 = 2;
const DEEP: u32 = 3;
/// How a model was stopped for the mode.
const HOW_WATCHDOG: u32 = 0;
const HOW_SYSTICK: u32 = 1;
const HOW_TIMER: u32 = 2;
const HOW_RTC: u32 = 3;
/// The models the class keeps: the two watchdogs, SysTick, the RTC, the GPT and AGT timers by channel.
const DEV_WDT: u32 = 0;
const DEV_IWDT: u32 = 1;
const DEV_SYSTICK: u32 = 2;
const DEV_RTC: u32 = 3;
const DEV_GPT: u32 = 10;
const DEV_AGT: u32 = 20;
/// What is asked of a model (`FACE_DEV`, a = op * 100 + model).
const OP_RUNNING: u32 = 0;
const OP_STOP: u32 = 1;
const OP_START: u32 = 2;
/// A watchdog stops counting: whether it was counting.
const OP_FREEZE: u32 = 3;
const OP_THAW: u32 = 4;
/// A watchdog's stop control register (SLCSTP b7).
const OP_CSTPR: u32 = 5;
/// Whether an AGT counts LOCO or the sub-clock (AGTMR1.TCK 4 / 6).
const OP_LOW_SPEED: u32 = 6;
/// The RTC's RCR4 (RCKSEL b0: LOCO) and RCR1 (AIE b0, PIE b2, PES b7:4).
const OP_RCR4: u32 = 7;
const OP_RCR1: u32 = 8;
/// The model plans its requests again.
const OP_PLAN: u32 = 9;
/// Whether the chip has the model (a timer channel).
const OP_EXISTS: u32 = 10;

/// `soc.system.get(a, b)`.
const FACE_SYSTEM: u32 = 0;
/// WUPEN (a = 0) or WUPEN1 (a = 1).
const FACE_WUPEN: u32 = 1;
/// `soc.icu.ielsr(a)`.
const FACE_IELSR: u32 = 2;
/// Whether NVIC input a is enabled.
const FACE_NVIC_ENABLED: u32 = 3;
const FACE_DEV: u32 = 4;
/// `soc.ports.publishAll()`.
const FACE_PUBLISH: u32 = 5;
/// `soc.icu.raise(a)` and `soc.icu.nmi(a)`.
const FACE_RAISE: u32 = 6;
const FACE_NMI: u32 = 7;
/// The log: a mode is entered (a; the class reads the sources with `call(20..)`); the core woke from mode a for
/// exception b after `call(24)` microseconds; a cancel of Deep Software Standby by the source of DPSIER bit a; a
/// new program start; the warning that Snooze is not modelled.
const FACE_LOG_ENTER: u32 = 8;
const FACE_LOG_WAKE: u32 = 9;
const FACE_LOG_CANCEL: u32 = 10;
const FACE_LOG_RESET: u32 = 11;
const FACE_WARN_SNOOZE: u32 = 12;

/// Why a configured source cannot end the mode now (`LPM_WHY` of ra-lpm.js, in this order after 0 = it can).
const WHY_OK: u32 = 0;
const WHY_OFF: u32 = 1;
const WHY_STOPPED: u32 = 2;
const WHY_IDLE: u32 = 3;
const WHY_UNMODELLED: u32 = 4;
const WHY_NO_PIN: u32 = 5;
/// A reason that is not about one source: no interrupt is enabled (Sleep); no source is configured.
const EXTRA_NO_IRQ: u32 = 1;
const EXTRA_NONE: u32 = 2;

#[derive(Default)]
struct Sources {
    /// (bit, why) of every configured source, in bit order.
    list: Vec<(u32, u32)>,
    extra: u32,
    ok: bool,
}
pub struct Lpm {
    regs: Regs,
    dpsbycr: Cell<u32>,
    dpsier: Cell<u32>,
    dpsifr: Cell<u32>,
    dpsiegr: Cell<u32>,
    /// The pins keep the state they had (IOKEEP after a cancel) until software clears the bit.
    hold: Cell<bool>,
    mode: Cell<u32>,
    since: Cell<f64>,
    /// (model, how) of what the mode stopped, in the order it was stopped.
    frozen: RefCell<Vec<(u32, u32)>>,
    deferred: RefCell<Vec<u32>>,
    deferred_nmi: RefCell<Vec<u32>>,
    /// r_lpm has set the mode (SBYCR is written by every configure).
    via_lpm: Cell<bool>,
    /// A bare WFI in a program that never set a mode: the core's sleep as before, not a log entry.
    quiet: Cell<bool>,
    sources: RefCell<Sources>,
    /// How long the mode that just ended lasted, for the log.
    lasted: Cell<f64>,
}
impl Default for Lpm {
    fn default() -> Self {
        Self::new()
    }
}
fn dev(op: u32, model: u32) -> f64 {
    soc::face(FACE_DEV, f64::from(op * 100 + model), 0.0)
}
fn dev_is(op: u32, model: u32) -> bool {
    dev(op, model) != 0.0
}
impl Lpm {
    pub fn new() -> Lpm {
        Lpm {
            regs: Regs::new(4),
            dpsbycr: Cell::new(0x01),
            dpsier: Cell::new(0),
            dpsifr: Cell::new(0),
            dpsiegr: Cell::new(0),
            hold: Cell::new(false),
            mode: Cell::new(NONE),
            since: Cell::new(0.0),
            frozen: RefCell::new(Vec::new()),
            deferred: RefCell::new(Vec::new()),
            deferred_nmi: RefCell::new(Vec::new()),
            via_lpm: Cell::new(false),
            quiet: Cell::new(false),
            sources: RefCell::new(Sources::default()),
            lasted: Cell::new(0.0),
        }
    }
    fn deepcut(&self) -> u32 {
        self.dpsbycr.get() & 3
    }
    fn iokeep(&self) -> bool {
        (self.dpsbycr.get() >> 6) & 1 != 0
    }
    fn take_frozen(&self) -> Vec<(u32, u32)> {
        std::mem::take(&mut *self.frozen.borrow_mut())
    }
    /// The mode ends: an RTC stopped for it counts again — it is not reset, whatever ends the mode.
    fn clear(&self) {
        for (model, how) in self.take_frozen() {
            if how == HOW_RTC {
                dev(OP_START, model);
            }
        }
        self.since.set(0.0);
        self.via_lpm.set(false);
        self.clear_mode();
    }
    fn clear_mode(&self) {
        self.mode.set(NONE);
        self.deferred.borrow_mut().clear();
        self.deferred_nmi.borrow_mut().clear();
        self.quiet.set(false);
    }
    /// Power-on or a pin reset: the Deep Software Standby registers start over (DPSBYCR: DEEPCUT 01b).
    fn power_on(&self) {
        self.dpsbycr.set(0x01);
        self.dpsier.set(0);
        self.dpsifr.set(0);
        self.dpsiegr.set(0);
        self.hold.set(false);
        self.clear();
    }
    // ----------------------------------------------------------------------------------------- registers
    fn read_byte(&self, off: u32) -> Option<u32> {
        let lane = |word: u32, base: u32| (word >> (8 * (off - base))) & 0xff;
        if off == DPSBYCR {
            Some(self.dpsbycr.get())
        } else if (DPSIER..DPSIER + 4).contains(&off) {
            Some(lane(self.dpsier.get(), DPSIER))
        } else if (DPSIFR..DPSIFR + 4).contains(&off) {
            Some(lane(self.dpsifr.get(), DPSIFR))
        } else if (DPSIEGR..DPSIEGR + 3).contains(&off) {
            Some(lane(self.dpsiegr.get(), DPSIEGR))
        } else {
            None
        }
    }
    fn outside(off: u32, size: u32) -> bool {
        off + size <= DPSBYCR || off > DPSIEGR + 2
    }
    fn read(&self, off: u32, size: u32) -> Option<u32> {
        if Self::outside(off, size) {
            return None;
        }
        Some((0..size).fold(0, |v, i| {
            let byte = self
                .read_byte(off + i)
                .unwrap_or_else(|| soc::face(FACE_SYSTEM, f64::from(off + i), 1.0) as u32);
            v | (byte << (8 * i))
        }))
    }
    fn write(&self, off: u32, size: u32, value: u32) {
        if off <= SBYCR + 1 && off + size > SBYCR {
            self.via_lpm.set(true);
        }
        if Self::outside(off, size) {
            return;
        }
        for i in 0..size {
            self.write_byte(off + i, (value >> (8 * i)) & 0xff);
        }
    }
    fn write_byte(&self, off: u32, b: u32) {
        let lane = |word: u32, base: u32, mask: u32| {
            let sh = 8 * (off - base);
            ((word & !(0xff << sh)) | (b << sh)) & mask
        };
        if off == DPSBYCR {
            self.dpsbycr.set(b & 0xc3);
            // IOKEEP cleared: the pins take what the port registers say now.
            if self.hold.get() && b & 0x40 == 0 {
                self.hold.set(false);
                soc::face(FACE_PUBLISH, 0.0, 0.0);
            }
        } else if (DPSIER..DPSIER + 4).contains(&off) {
            self.dpsier
                .set(lane(self.dpsier.get(), DPSIER, DPSIER_MASK));
            // A cancel source is listened to from now on: the RTC and the AGT plan their requests again.
            dev(OP_PLAN, DEV_RTC);
            for ch in [1, 3] {
                dev(OP_PLAN, DEV_AGT + ch);
            }
        } else if (DPSIFR..DPSIFR + 4).contains(&off) {
            // Writing 0 clears a flag, 1 leaves it.
            let sh = 8 * (off - DPSIFR);
            self.dpsifr.set(self.dpsifr.get() & !((!b & 0xff) << sh));
        } else if (DPSIEGR..DPSIEGR + 3).contains(&off) {
            self.dpsiegr
                .set(lane(self.dpsiegr.get(), DPSIEGR, DPSIEGR_MASK));
        }
    }
    fn wupen(&self) -> (u32, u32) {
        (
            soc::face(FACE_WUPEN, 0.0, 0.0) as u32,
            soc::face(FACE_WUPEN, 1.0, 0.0) as u32,
        )
    }
    fn wake_enabled(bit: u32, (lo, hi): (u32, u32)) -> bool {
        if bit < 32 {
            (lo >> bit) & 1 != 0
        } else {
            (hi >> (bit - 32)) & 1 != 0
        }
    }
    // -------------------------------------------------------------------------------------------- events
    /// The WUPEN bit of an event.
    fn wake_bit(event: u32) -> Option<u32> {
        match event {
            1..=16 => Some(event - 1),
            EVENT_RTC_ALARM => Some(WAKE_RTCALM),
            EVENT_RTC_PERIOD => Some(WAKE_RTCPRD),
            e if e == agt_event(1) => Some(WAKE_AGT1UD),
            e if e == agt_event(3) => Some(WAKE_AGT3UD),
            _ => None,
        }
    }
    /// The DPSIER bit of an event that cancels Deep Software Standby.
    fn cancel_bit(event: u32) -> Option<u32> {
        match event {
            EVENT_RTC_ALARM => Some(CANCEL_RTC_ALARM),
            EVENT_RTC_PERIOD => Some(CANCEL_RTC_INTERVAL),
            e if e == agt_event(1) => Some(CANCEL_AGT1),
            e if e == agt_event(3) => Some(CANCEL_AGT3),
            _ => None,
        }
    }
    /// Whether a model should time `event` although no IELSR slot links it: an enabled cancel source.
    fn listens(&self, event: u32) -> bool {
        Self::cancel_bit(event).is_some_and(|bit| (self.dpsier.get() >> bit) & 1 != 0)
    }
    /// A peripheral's event request: false when the mode keeps it from the ICU.
    fn event(&self, event: u32) -> bool {
        if let Some(bit) = Self::cancel_bit(event).filter(|bit| (self.dpsier.get() >> bit) & 1 != 0)
        {
            self.dpsifr.set(self.dpsifr.get() | (1 << bit));
            if self.mode.get() == DEEP {
                self.cancel(bit);
                return false;
            }
        }
        match self.mode.get() {
            DEEP => false,
            STANDBY => {
                if Self::wake_bit(event).is_some_and(|w| Self::wake_enabled(w, self.wupen())) {
                    return true;
                }
                // Not a wake source: an IRQ pin edge is not seen; another module's request waits for the clocks.
                let mut deferred = self.deferred.borrow_mut();
                if !(1..=16).contains(&event) && !deferred.contains(&event) {
                    deferred.push(event);
                }
                false
            }
            _ => true,
        }
    }
    /// A watchdog's NMI request (0 IWDT, 1 WDT): in Software Standby only the IWDT with its WUPEN bit ends the mode.
    fn nmi(&self, bit: u32) -> bool {
        match self.mode.get() {
            DEEP => false,
            STANDBY if !(bit == 0 && (self.wupen().0 >> WAKE_IWDT) & 1 != 0) => {
                let mut deferred = self.deferred_nmi.borrow_mut();
                if !deferred.contains(&bit) {
                    deferred.push(bit);
                }
                false
            }
            _ => true,
        }
    }
    /// The IRQn-DS pin of channel `ch` changed level: with its DPSIER bit and the edge DPSIEGR selects it requests the
    /// cancel.
    fn pin_edge(&self, ch: u32, level: u32) {
        if (self.dpsier.get() >> ch) & 1 == 0 || level != (self.dpsiegr.get() >> ch) & 1 {
            return;
        }
        self.dpsifr.set(self.dpsifr.get() | (1 << ch));
        if self.mode.get() == DEEP {
            self.cancel(ch);
        }
    }
    // --------------------------------------------------------------------------------------------- entry
    /// The core sleeps in WFI and waits for the next event: the mode SBYCR / DPSBYCR select begins.
    fn enter(&self) {
        let ssby = (soc::face(FACE_SYSTEM, f64::from(SBYCR), 2.0) as u32 >> 15) & 1;
        let mode = if ssby == 0 {
            SLEEP
        } else if self.dpsbycr.get() & 0x80 != 0 {
            DEEP
        } else {
            STANDBY
        };
        self.mode.set(mode);
        self.since.set(soc::now_us());
        self.frozen.borrow_mut().clear();
        self.deferred.borrow_mut().clear();
        self.deferred_nmi.borrow_mut().clear();
        self.freeze(mode);
        self.quiet.set(mode == SLEEP && !self.via_lpm.get());
        if self.quiet.get() {
            return;
        }
        if mode == STANDBY && soc::face(FACE_SYSTEM, f64::from(SNZCR), 1.0) as u32 & 0x80 != 0 {
            soc::face(FACE_WARN_SNOOZE, 0.0, 0.0);
        }
        let found = self.find_sources(mode);
        *self.sources.borrow_mut() = found;
        soc::face(FACE_LOG_ENTER, f64::from(mode), 0.0);
    }
    fn stop(&self, model: u32, how: u32) {
        self.frozen.borrow_mut().push((model, how));
    }
    fn has(&self, model: u32) -> bool {
        self.frozen.borrow().iter().any(|(m, _)| *m == model)
    }
    fn freeze(&self, mode: u32) {
        let watchdog = |model: u32, always: bool| {
            if (always || dev(OP_CSTPR, model) as u32 & 0x80 != 0) && dev_is(OP_FREEZE, model) {
                self.stop(model, HOW_WATCHDOG);
            }
        };
        watchdog(DEV_WDT, mode != SLEEP);
        watchdog(DEV_IWDT, mode == DEEP);
        if mode == SLEEP {
            return;
        }
        // The core's own timer counts the system clock, which stops: SysTick keeps its count and cannot end the mode.
        if dev_is(OP_RUNNING, DEV_SYSTICK) {
            dev(OP_STOP, DEV_SYSTICK);
            self.stop(DEV_SYSTICK, HOW_SYSTICK);
        }
        for ch in 0..10 {
            let model = DEV_GPT + ch;
            if dev_is(OP_EXISTS, model) && dev_is(OP_RUNNING, model) {
                dev(OP_STOP, model);
                self.stop(model, HOW_TIMER);
            }
        }
        for ch in 0..10 {
            let model = DEV_AGT + ch;
            if !dev_is(OP_EXISTS, model) || !dev_is(OP_RUNNING, model) {
                continue;
            }
            let keeps = dev_is(OP_LOW_SPEED, model) && (mode == STANDBY || self.deepcut() == 0);
            if !keeps {
                dev(OP_STOP, model);
                self.stop(model, HOW_TIMER);
            }
        }
        // Deep Software Standby without the LOCO supply: an RTC that counts LOCO (RCR4.RCKSEL 1) stops.
        if mode == DEEP
            && self.deepcut() != 0
            && dev_is(OP_RUNNING, DEV_RTC)
            && dev(OP_RCR4, DEV_RTC) as u32 & 1 != 0
        {
            dev(OP_STOP, DEV_RTC);
            self.stop(DEV_RTC, HOW_RTC);
        }
    }
    fn thaw(&self) {
        for (model, how) in self.take_frozen() {
            match how {
                HOW_WATCHDOG => dev(OP_THAW, model),
                _ => dev(OP_START, model),
            };
        }
    }
    /// The configured sources of a mode, and whether at least one can end it now (else why not).
    fn find_sources(&self, mode: u32) -> Sources {
        let mut found = Sources::default();
        let irq_on = |event: u32| {
            (0..96).any(|n| {
                soc::face(FACE_IELSR, f64::from(n), 0.0) as u32 & 0x1ff == event
                    && soc::face(FACE_NVIC_ENABLED, f64::from(n), 0.0) != 0.0
            })
        };
        let rtc_request = |bit: u32| {
            if !dev_is(OP_RUNNING, DEV_RTC) {
                return false;
            }
            let rcr1 = dev(OP_RCR1, DEV_RTC) as u32;
            rcr1 & bit != 0 && (bit != 4 || (rcr1 >> 4) >= 6)
        };
        let agt_why = |ch: u32, need_irq: bool| {
            let model = DEV_AGT + ch;
            if self.has(model) {
                WHY_STOPPED
            } else if !dev_is(OP_RUNNING, model) {
                WHY_IDLE
            } else if need_irq && !irq_on(agt_event(ch)) {
                WHY_OFF
            } else {
                WHY_OK
            }
        };
        let off_unless = |on: bool| if on { WHY_OK } else { WHY_OFF };
        if mode == SLEEP {
            let any = (0..96).any(|n| soc::face(FACE_NVIC_ENABLED, f64::from(n), 0.0) != 0.0);
            if any || dev_is(OP_RUNNING, DEV_WDT) || dev_is(OP_RUNNING, DEV_IWDT) {
                found.ok = true;
            } else {
                found.extra = EXTRA_NO_IRQ;
            }
            return found;
        }
        if mode == STANDBY {
            let wupen = self.wupen();
            for bit in WAKE_BITS {
                if !Self::wake_enabled(bit, wupen) {
                    continue;
                }
                let why = match bit {
                    0..=15 => off_unless(irq_on(1 + bit)),
                    WAKE_RTCALM => off_unless(irq_on(EVENT_RTC_ALARM) && rtc_request(1)),
                    WAKE_RTCPRD => off_unless(irq_on(EVENT_RTC_PERIOD) && rtc_request(4)),
                    WAKE_AGT1UD => agt_why(1, true),
                    WAKE_AGT3UD => agt_why(3, true),
                    WAKE_IWDT => {
                        if dev_is(OP_RUNNING, DEV_IWDT) {
                            WHY_OK
                        } else {
                            WHY_IDLE
                        }
                    }
                    _ => WHY_UNMODELLED,
                };
                found.list.push((bit, why));
            }
            // The IWDT's reset ends the mode too.
            if dev_is(OP_RUNNING, DEV_IWDT) {
                found.ok = true;
            }
        } else {
            let stopped_or = |on: bool| {
                if self.has(DEV_RTC) {
                    WHY_STOPPED
                } else {
                    off_unless(on)
                }
            };
            for bit in CANCEL_BITS {
                if (self.dpsier.get() >> bit) & 1 == 0 {
                    continue;
                }
                let why = match bit {
                    0..=15 => {
                        if ds_pin(bit) {
                            WHY_OK
                        } else {
                            WHY_NO_PIN
                        }
                    }
                    CANCEL_RTC_ALARM => stopped_or(rtc_request(1)),
                    CANCEL_RTC_INTERVAL => stopped_or(rtc_request(4)),
                    CANCEL_AGT1 => agt_why(1, false),
                    CANCEL_AGT3 => agt_why(3, false),
                    _ => WHY_UNMODELLED,
                };
                found.list.push((bit, why));
            }
        }
        if found.list.iter().any(|(_, why)| *why == WHY_OK) {
            found.ok = true;
        }
        if found.list.is_empty() {
            found.extra = EXTRA_NONE;
        }
        found
    }
    // ------------------------------------------------------------------------------------------- leaving
    /// The core left WFI for exception `exc`: Sleep or Software Standby ends. (Should an exception of the core itself
    /// come in Deep Software Standby, the program goes on without a reset, and the log says so.)
    fn wake(&self, exc: u32) {
        let mode = self.mode.get();
        if mode == NONE {
            return;
        }
        let deferred = std::mem::take(&mut *self.deferred.borrow_mut());
        let nmis = std::mem::take(&mut *self.deferred_nmi.borrow_mut());
        let (quiet, since) = (self.quiet.get(), self.since.get());
        self.thaw();
        self.clear_mode();
        if !quiet {
            self.lasted.set(soc::now_us() - since);
            soc::face(FACE_LOG_WAKE, f64::from(mode), f64::from(exc));
        }
        // What the stopped modules asked for meanwhile reaches the ICU now.
        for event in deferred {
            soc::face(FACE_RAISE, f64::from(event), 0.0);
        }
        for bit in nmis {
            soc::face(FACE_NMI, f64::from(bit), 0.0);
        }
    }
    /// A Deep Software Standby cancel request by the source of DPSIER bit `bit`: the internal reset, with the I/O
    /// hold when IOKEEP is set.
    fn cancel(&self, bit: u32) {
        let since = self.since.get();
        // The timers and watchdogs are reset anyway; an RTC stopped for the mode counts again.
        for (model, how) in self.take_frozen() {
            if how == HOW_RTC {
                dev(OP_START, model);
            }
        }
        self.hold.set(self.iokeep());
        self.lasted.set(soc::now_us() - since);
        soc::face(FACE_LOG_CANCEL, f64::from(bit), 0.0);
        self.clear_mode();
        soc::system_reset("DEEP_STANDBY");
    }
}
/// Whether IRQ channel `ch` has an IRQn-DS pin.
fn ds_pin(ch: u32) -> bool {
    raconfig::IRQ_DS
        .iter()
        .any(|pin| raconfig::irq_of(pin) == Some(ch))
}
impl Model for Lpm {
    fn regs(&self) -> &Regs {
        &self.regs
    }
    /// An MCU reset: the mode ends (the reset cancels it), the Deep Software Standby registers and the I/O hold stay.
    fn reset(&self) {
        self.clear();
        soc::face(FACE_LOG_RESET, 0.0, 0.0);
    }
    /// 0 the mode; 1 since (µs); 2 DPSBYCR; 3 DPSIER; 4 DPSIFR; 5 DPSIEGR; 6 the I/O hold; 7 the number of stopped
    /// models, 8 the a-th one as model * 8 + how; 9 the number of held-back events, 10 the a-th; 11 and 12 the same
    /// for the NMI requests; 13 r_lpm has set the mode; 14 the entry is not logged; 15 `powerOn()`; 16 `read(a, b)`
    /// (NaN: not here); 17 `write(a, b, c)`; 18 `listens(a)`; 19 `event(a)`; 20 the number of sources of the entry,
    /// 21 the a-th as bit * 8 + why, 22 the reason that is about no source, 23 whether a source can end the mode;
    /// 24 how long the mode that just ended lasted; 25 `nmi(a)`; 26 an edge to level b on the IRQn-DS pin of channel
    /// a; 27 `enter()`; 28 `wake(a)`; 29 a cancel by the source of DPSIER bit a; 30 `clear()`; 31 register a (0 DPSBYCR,
    /// 1 DPSIER, 2 DPSIFR, 3 DPSIEGR) = b, as it is (a test or a debugger sets it).
    fn call(&self, method: u32, a: f64, b: f64, c: f64) -> f64 {
        let (x, y) = (a as u32, b as u32);
        let flag = |on: bool| f64::from(u8::from(on));
        match method {
            0 => f64::from(self.mode.get()),
            1 => self.since.get(),
            2 => f64::from(self.dpsbycr.get()),
            3 => f64::from(self.dpsier.get()),
            4 => f64::from(self.dpsifr.get()),
            5 => f64::from(self.dpsiegr.get()),
            6 => flag(self.hold.get()),
            7 => self.frozen.borrow().len() as f64,
            8 => self
                .frozen
                .borrow()
                .get(x as usize)
                .map_or(-1.0, |(model, how)| f64::from(model * 8 + how)),
            9 => self.deferred.borrow().len() as f64,
            10 => f64::from(self.deferred.borrow().get(x as usize).copied().unwrap_or(0)),
            11 => self.deferred_nmi.borrow().len() as f64,
            12 => f64::from(
                self.deferred_nmi
                    .borrow()
                    .get(x as usize)
                    .copied()
                    .unwrap_or(0),
            ),
            13 => flag(self.via_lpm.get()),
            14 => flag(self.quiet.get()),
            15 => {
                self.power_on();
                0.0
            }
            16 => self.read(x, y).map_or(f64::NAN, f64::from),
            17 => {
                self.write(x, y, c as i64 as u32);
                0.0
            }
            18 => flag(self.listens(x)),
            19 => flag(self.event(x)),
            20 => self.sources.borrow().list.len() as f64,
            21 => self
                .sources
                .borrow()
                .list
                .get(x as usize)
                .map_or(-1.0, |(bit, why)| f64::from(bit * 8 + why)),
            22 => f64::from(self.sources.borrow().extra),
            23 => flag(self.sources.borrow().ok),
            24 => self.lasted.get(),
            25 => flag(self.nmi(x)),
            26 => {
                self.pin_edge(x, y);
                0.0
            }
            27 => {
                self.enter();
                0.0
            }
            28 => {
                self.wake(x);
                0.0
            }
            29 => {
                self.cancel(x);
                0.0
            }
            30 => {
                self.clear();
                0.0
            }
            _ => {
                [&self.dpsbycr, &self.dpsier, &self.dpsifr, &self.dpsiegr][(x & 3) as usize]
                    .set(b as i64 as u32);
                0.0
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bit_tables_are_those_of_the_settings() {
        let bits = |table: &[(String, u32)]| table.iter().map(|(_, b)| *b).collect::<Vec<u32>>();
        assert_eq!(bits(&raconfig::LPM_WAKE_BITS), WAKE_BITS);
        assert_eq!(bits(&raconfig::LPM_CANCEL_BITS), CANCEL_BITS);
        let bit =
            |table: &[(String, u32)], name: &str| table.iter().find(|(k, _)| k == name).unwrap().1;
        assert_eq!(
            ["IWDT", "RTCALM", "RTCPRD", "AGT1UD", "AGT3UD"]
                .map(|n| bit(&raconfig::LPM_WAKE_BITS, n)),
            [
                WAKE_IWDT,
                WAKE_RTCALM,
                WAKE_RTCPRD,
                WAKE_AGT1UD,
                WAKE_AGT3UD
            ]
        );
        assert_eq!(
            ["RTC_INTERVAL", "RTC_ALARM", "AGT1", "AGT3"]
                .map(|n| bit(&raconfig::LPM_CANCEL_BITS, n)),
            [
                CANCEL_RTC_INTERVAL,
                CANCEL_RTC_ALARM,
                CANCEL_AGT1,
                CANCEL_AGT3
            ]
        );
    }
    #[test]
    fn the_events_of_the_wake_and_cancel_sources() {
        assert_eq!(Lpm::wake_bit(1), Some(0));
        assert_eq!(Lpm::wake_bit(16), Some(15));
        assert_eq!(Lpm::wake_bit(0x43), Some(WAKE_AGT1UD));
        assert_eq!(Lpm::wake_bit(0x49), Some(WAKE_AGT3UD));
        assert_eq!(Lpm::wake_bit(0x40), None);
        assert_eq!(Lpm::cancel_bit(0x54), Some(CANCEL_RTC_ALARM));
        assert_eq!(Lpm::cancel_bit(3), None);
        // IRQ1 has an IRQn-DS pin (P205); IRQ13 (P015 only) has none.
        assert!(ds_pin(1) && ds_pin(2) && !ds_pin(13));
    }
    #[test]
    fn the_deep_standby_registers_take_their_bits_and_flags_clear_by_zero() {
        let l = Lpm::new();
        assert!(Lpm::outside(0x3fe, 2) && !Lpm::outside(0x3ff, 2) && Lpm::outside(0x40d, 1));
        l.dpsifr.set(0x0f0f);
        l.write_byte(DPSIFR, 0xf0);
        assert_eq!(l.dpsifr.get(), 0x0f00);
        l.write_byte(DPSIEGR + 2, 0xff);
        assert_eq!(l.dpsiegr.get(), 0x0013_0000);
        assert_eq!(l.read_byte(DPSIEGR + 2), Some(0x13));
        assert_eq!(l.read_byte(0x401), None);
    }
}
