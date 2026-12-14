//! The peripheral models of the chips (feature 62, stage 5 ③): what they share.
//!
//! A model keeps its registers and its state here; the JavaScript class of the same name (`src/emu/stm32f446/*.js`,
//! through `src/emu/stm32f446/rust.js`) is its face: `r` is a view of the registers, `readReg`, `writeReg`, `reset`
//! and the model's own methods call the exports at the end of this file.
//!
//! What a model asks of its chip — the time, a timed event, an interrupt line, another peripheral — goes through
//! `soc`. While the chip (`Stm32f446` of soc.js) is JavaScript, that is the import `emu.soc`, answered for the
//! model whose call is under way; when the chip itself is here, only `soc` changes.
//!
//! A model may be entered again while one of its calls is under way (setting the clock makes the timers ask whether
//! their clock is enabled), so its state is in `Cell`s and its methods take `&self`.

use std::cell::Cell;

/// The names the two sides tell each other by number: peripherals, interrupt lines, the keys of interrupt sources
/// and the reasons of a reset. `src/emu/stm32f446/rust.js` reads the list (`emu_periph_names`).
pub const NAMES: &[&str] = &[
    "RCC",
    "FLASH",
    "EXTI",
    "DBGMCU",
    "IWDG",
    "RTC",
    "SYSTEM",
    "SCHED",
    "GPIOA",
    "GPIOB",
    "GPIOC",
    "GPIOD",
    "GPIOE",
    "GPIOF",
    "GPIOG",
    "GPIOH",
    "CRC",
    "BKPSRAM",
    "DMA1",
    "DMA2",
    "OTGHS",
    "DCMI",
    "OTGFS",
    "FMC",
    "QSPI",
    "TIM2",
    "TIM3",
    "TIM4",
    "TIM5",
    "TIM6",
    "TIM7",
    "TIM12",
    "TIM13",
    "TIM14",
    "WWDG",
    "SPI2",
    "SPI3",
    "SPDIFRX",
    "USART2",
    "USART3",
    "UART4",
    "UART5",
    "I2C1",
    "I2C2",
    "I2C3",
    "FMPI2C1",
    "CAN1",
    "CAN2",
    "CEC",
    "PWR",
    "DAC",
    "TIM1",
    "TIM8",
    "USART1",
    "USART6",
    "ADC1",
    "ADC2",
    "ADC3",
    "SDIO",
    "SPI1",
    "SPI4",
    "SYSCFG",
    "TIM9",
    "TIM10",
    "TIM11",
    "SAI1",
    "SAI2",
    "ADC",
    "ADC_COMMON",
    "SRAM",
    "FLITF",
    "AFIO",
    "USB",
    "BKP",
    "rcc",
    "wwdg",
    "exti",
    "DAC1",
    "DAC2",
    "RTC_WKUP",
    "rtc",
    "ICU",
    "DEEP_STANDBY",
];
/// The number of a name of `NAMES`.
pub fn name(text: &str) -> u32 {
    NAMES
        .iter()
        .position(|n| *n == text)
        .unwrap_or_else(|| panic!("no name {text}")) as u32
}
/// The name of a number the JavaScript side gave ("" when it is none of the list).
pub fn named(index: f64) -> &'static str {
    if index >= 0.0 && (index as usize) < NAMES.len() {
        NAMES[index as usize]
    } else {
        ""
    }
}

thread_local! {
    // The model whose call is under way (its pointer as the JavaScript side knows it), and how deep the calls the
    // core makes by itself are nested.
    static CURRENT: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    static NATIVE: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}
pub(crate) fn current() -> usize {
    CURRENT.with(std::cell::Cell::get)
}
pub(crate) fn set_current(id: usize) {
    CURRENT.with(|c| c.set(id));
}
/// The bus of the chip the model under way is on, when its chip told the bus of it (`Bus::attach` of bus.js): what
/// such a model asks about the time is answered on this side.
fn chip() -> Option<&'static super::Bus> {
    let p = current() as *const Periph;
    if p.is_null() {
        return None;
    }
    // SAFETY: the model under way is alive, and so is the bus of its chip (the JavaScript objects keep each other).
    unsafe { (*p).1.get().as_ref() }
}
/// `Math.max(a, b)`: a NaN stays.
fn js_max(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else {
        a.max(b)
    }
}
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
pub(crate) fn native_depth() -> u32 {
    NATIVE.with(std::cell::Cell::get)
}
/// A run of the core starts: nothing of an earlier one that ended in an error is left.
pub(crate) fn native_reset() {
    NATIVE.with(|n| n.set(0));
}
/// Runs `call` on the model at `p` as a call of that model.
pub(crate) fn within<T>(p: *const Periph, call: impl FnOnce(&dyn Model) -> T) -> T {
    let before = current();
    set_current(p as usize);
    // SAFETY: the pointer is one `stm_periph_new` answered and the JavaScript side keeps (see the exports below).
    let answer = call(unsafe { &*p }.0.as_ref());
    set_current(before);
    answer
}
/// As `within`, for an access the core makes by itself (no JavaScript frame is between the core and the model).
pub(crate) fn within_native<T>(p: *const Periph, call: impl FnOnce(&dyn Model) -> T) -> T {
    NATIVE.with(|n| n.set(n.get() + 1));
    let answer = within(p, call);
    NATIVE.with(|n| n.set(n.get().saturating_sub(1)));
    answer
}

/// What a model asks of its chip.
pub mod soc {
    #[cfg(target_arch = "wasm32")]
    mod imp {
        #[link(wasm_import_module = "emu")]
        extern "C" {
            pub fn soc(dev: u32, op: u32, a: f64, b: f64, c: f64) -> f64;
        }
    }
    #[cfg(not(target_arch = "wasm32"))]
    pub mod mock {
        //! The chip of the tests: the time is set by hand, the calls are kept.
        use std::cell::{Cell, RefCell};
        thread_local! {
            pub static NOW_US: Cell<f64> = const { Cell::new(0.0) };
            pub static CALLS: RefCell<Vec<(u32, f64, f64, f64)>> = const { RefCell::new(Vec::new()) };
            static HANDLE: Cell<f64> = const { Cell::new(0.0) };
        }
        pub fn soc(op: u32, a: f64, b: f64, c: f64) -> f64 {
            CALLS.with(|l| l.borrow_mut().push((op, a, b, c)));
            match op {
                super::AFTER | super::AT_US | super::AT => HANDLE.with(|h| {
                    h.set(h.get() + 1.0);
                    h.get()
                }),
                super::NOW_US => NOW_US.with(Cell::get),
                super::PENDING_CSR | super::LSI_HZ => f64::NAN,
                super::OPTION_HSE => 1.0,
                super::CLOCK | super::CLOCK_FIELD => 16e6,
                super::BUS_READ => -1.0,
                super::BUS_WRITE => 1.0,
                super::GPIO_INPUT_BIT => -1.0,
                _ => 0.0,
            }
        }
        /// The calls of one kind since the last `take`.
        pub fn take(op: u32) -> Vec<(f64, f64, f64)> {
            CALLS.with(|l| {
                let mut list = l.borrow_mut();
                let out = list
                    .iter()
                    .filter(|c| c.0 == op)
                    .map(|c| (c.1, c.2, c.3))
                    .collect();
                list.clear();
                out
            })
        }
    }
    /// The question goes out with the model whose call is under way (the JavaScript side answers from that model's
    /// class and chip), and with a mark when the call came from the core's own access to a register (`NATIVE_CALL`).
    fn ask(op: u32, a: f64, b: f64, c: f64) -> f64 {
        #[cfg(target_arch = "wasm32")]
        {
            let me = super::current();
            let mark = if super::native_depth() > 0 {
                NATIVE_CALL
            } else {
                0
            };
            // SAFETY: an import of the module (src/rust-core.js provides it); it takes and answers plain numbers.
            let answer = unsafe { imp::soc(me as u32, op | mark, a, b, c) };
            // What the answer called meanwhile may have left through an error the JavaScript side caught: the model
            // under way is this one again.
            super::set_current(me);
            answer
        }
        #[cfg(not(target_arch = "wasm32"))]
        mock::soc(op, a, b, c)
    }
    /// Added to the number of a question asked while the core reads or writes a register by itself: a bus or core
    /// fault the answer ends in is then left for the core (as `emu.read` / `emu.write` leave it) instead of thrown.
    pub const NATIVE_CALL: u32 = 0x100;

    pub const AFTER: u32 = 0;
    pub const AT_US: u32 = 1;
    pub const CANCEL: u32 = 2;
    pub const IRQ: u32 = 3;
    pub const IRQ_NUMBER: u32 = 4;
    pub const SET_CLOCK: u32 = 5;
    pub const MCO_CHANGED: u32 = 6;
    pub const RESET_PERIPHERAL: u32 = 7;
    pub const SYSTEM_RESET: u32 = 8;
    pub const NOW_US: u32 = 9;
    pub const EVENT: u32 = 10;
    pub const OPTION_HSE: u32 = 11;
    pub const PENDING_CSR: u32 = 12;
    pub const LSI_HZ: u32 = 13;
    pub const CLOCK: u32 = 14;
    pub const DBG_FROZEN: u32 = 15;
    pub const EXTI_ROUTING_CHANGED: u32 = 16;
    pub const GPIO_INPUT_BIT: u32 = 17;
    pub const EXTI_PORT: u32 = 18;
    pub const EXTI_LOG: u32 = 19;
    pub const NOW: u32 = 20;
    pub const DEFER: u32 = 21;
    pub const AT: u32 = 22;
    pub const CLOCK_FIELD: u32 = 23;
    pub const DMA_PULSE: u32 = 24;
    pub const TRIGGER: u32 = 25;
    pub const TRIGGER_WANTED: u32 = 26;
    pub const AF_CHANGED: u32 = 27;
    pub const TI_LEVEL: u32 = 28;
    pub const PWM_WAVEFORM: u32 = 29;
    pub const HALTED: u32 = 30;
    pub const DBG_FROZEN_INDEX: u32 = 31;
    pub const IRQ_NUMBER_INDEX: u32 = 32;
    pub const FACE: u32 = 33;
    pub const BUS_READ: u32 = 34;
    pub const BUS_WRITE: u32 = 35;
    pub const DMA_KICK: u32 = 36;
    pub const GPIO_PUBLISH: u32 = 37;
    pub const TRIGGERS_CHANGED: u32 = 38;
    pub const DMA_PULSE_NAMED: u32 = 39;
    pub const OPTION: u32 = 40;
    pub const ANALOG_IN: u32 = 41;
    pub const SIGNALS_RANDOM: u32 = 42;
    pub const DMA_LINE: u32 = 43;
    pub const DMA_LINE_ACTIVE: u32 = 44;
    pub const DMA_REMAINING: u32 = 45;
    pub const IRQ_NUMBER_OWN: u32 = 46;
    pub const RCC_GET: u32 = 47;
    pub const EXTI_INPUT: u32 = 48;
    pub const BACKUP_ACCESS: u32 = 49;
    pub const REMAPPED: u32 = 50;
    pub const DMA_LINE_OF: u32 = 51;
    pub const DMA_REMAINING_OF: u32 = 52;
    pub const SERVICE_DMA: u32 = 53;

    /// The request lines of a model by number (`dma_line_of`): its name and this ending.
    pub const SUFFIX_TX: u32 = 0;
    pub const SUFFIX_RX: u32 = 1;

    /// The options of the chip by number (`option`), with what an absent one counts as.
    pub const OPTION_TEMPERATURE: u32 = 0;
    pub const OPTION_VBAT: u32 = 1;
    pub const OPTION_ADC_NOISE: u32 = 2;

    /// The fields of `soc.clock` by number (`clock`).
    pub const CLOCK_HCLK: u32 = 1;
    pub const CLOCK_TIM1: u32 = 4;
    pub const CLOCK_TIM2: u32 = 5;

    /// `soc.after(us, fn)`: the model's `event(n)` is called then. `kept`: the answer is a handle `cancel` takes
    /// (0 otherwise: the event cannot be taken back and the JavaScript side keeps nothing for it).
    ///
    /// On a chip that told its bus of the model the event is kept on this side (the time base orders it with the
    /// events of the JavaScript side and calls the model when it is due); its handle is below 0.
    pub fn after(us: f64, n: u32, kept: bool) -> f64 {
        if let Some((time, now)) = super::chip().and_then(super::super::Bus::time) {
            let at = time.cycle_for_us(time.now_us(now) + super::js_max(0.0, us));
            return own_event(time, super::js_max(at, now), n, kept);
        }
        ask(AFTER, us, f64::from(n), f64::from(u8::from(kept)))
    }
    /// `soc.atUs(us, fn)`, kept.
    pub fn at_us(us: f64, n: u32) -> f64 {
        if let Some((time, now)) = super::chip().and_then(super::super::Bus::time) {
            return own_event(time, super::js_max(time.cycle_for_us(us), now), n, true);
        }
        ask(AT_US, us, f64::from(n), 1.0)
    }
    /// An event of the model under way kept on this side: its handle (below 0) when it is `kept`, else 0.
    fn own_event(time: &super::super::timecore::TimeCore, cycle: f64, n: u32, kept: bool) -> f64 {
        let seq = time.at_own(cycle, super::current(), n);
        if kept {
            -(seq + 1.0)
        } else {
            0.0
        }
    }
    /// `event.cancel()` of a kept event (0: none).
    pub fn cancel(handle: f64) {
        if handle < 0.0 {
            if let Some((time, _)) = super::chip().and_then(super::super::Bus::time) {
                time.cancel_own(-handle - 1.0);
            }
        } else if handle != 0.0 {
            ask(CANCEL, handle, 0.0, 0.0);
        }
    }
    /// `soc.irq(name, key, active)`.
    pub fn irq(name: &str, key: &str, active: bool) {
        if let Some(bus) = super::chip() {
            if let Some(irq) = bus.irq_of(super::name(name)) {
                if let Some(irq) = irq {
                    bus.irq_number(irq, super::name(key), active);
                }
                return;
            }
        }
        ask(
            IRQ,
            f64::from(super::name(name)),
            f64::from(super::name(key)),
            f64::from(u8::from(active)),
        );
    }
    /// `soc.irqNumber(irq, key, active)`.
    pub fn irq_number(irq: u32, key: &str, active: bool) {
        if let Some(bus) = super::chip() {
            bus.irq_number(irq as i32, super::name(key), active);
            return;
        }
        ask(
            IRQ_NUMBER,
            f64::from(irq),
            f64::from(super::name(key)),
            f64::from(u8::from(active)),
        );
    }
    /// `soc.setClock({sysclk, hclk, pclk1, pclk2, tim1, tim2, pll48[, adc]})`: the values are at `values`.
    pub fn set_clock(values: &[f64]) {
        ask(
            SET_CLOCK,
            values.as_ptr() as usize as f64,
            values.len() as f64,
            0.0,
        );
    }
    /// `soc.mcoChanged?.()`.
    pub fn mco_changed() {
        ask(MCO_CHANGED, 0.0, 0.0, 0.0);
    }
    /// `soc.resetPeripheral(name)`.
    pub fn reset_peripheral(name: &str) {
        ask(RESET_PERIPHERAL, f64::from(super::name(name)), 0.0, 0.0);
    }
    /// `soc.systemReset(reason)`.
    pub fn system_reset(reason: &str) {
        ask(SYSTEM_RESET, f64::from(super::name(reason)), 0.0, 0.0);
    }
    /// `soc.nowUs()`.
    pub fn now_us() -> f64 {
        if let Some((time, now)) = super::chip().and_then(super::super::Bus::time) {
            return time.now_us(now);
        }
        ask(NOW_US, 0.0, 0.0, 0.0)
    }
    /// `soc.event?.()`: the event register of the core (WFE).
    pub fn event() {
        ask(EVENT, 0.0, 0.0, 0.0);
    }
    /// `soc.options.hse !== false`.
    pub fn option_hse() -> bool {
        ask(OPTION_HSE, 0.0, 0.0, 0.0) != 0.0
    }
    /// `soc.pendingCsr`, taken (the chip forgets it): the reset flags the next RCC_CSR starts with.
    pub fn pending_csr() -> Option<u32> {
        let v = ask(PENDING_CSR, 0.0, 0.0, 0.0);
        (!v.is_nan()).then_some(v as u32)
    }
    /// `soc.lsiHz ?? 32000`.
    pub fn lsi_hz() -> f64 {
        let v = ask(LSI_HZ, 0.0, 0.0, 0.0);
        if v.is_nan() {
            32000.0
        } else {
            v
        }
    }
    /// `soc.clock.pclk1`.
    pub fn pclk1() -> f64 {
        if let Some(hz) = super::chip().and_then(|bus| bus.clock(2)) {
            return hz;
        }
        ask(CLOCK, 0.0, 0.0, 0.0)
    }
    /// `soc.dbg?.frozen(name)`.
    pub fn dbg_frozen(name: &str) -> bool {
        ask(DBG_FROZEN, f64::from(super::name(name)), 0.0, 0.0) != 0.0
    }
    /// `soc.exti?.routingChanged()`.
    pub fn exti_routing_changed() {
        ask(EXTI_ROUTING_CHANGED, 0.0, 0.0, 0.0);
    }
    /// `soc.gpio[port]?.inputBit(n)`: None when the chip has no such port.
    pub fn gpio_input_bit(port: u32, n: u32) -> Option<f64> {
        let v = ask(GPIO_INPUT_BIT, f64::from(port), f64::from(n), 0.0);
        (v >= 0.0).then_some(v)
    }
    /// `soc.syscfg.extiPort(n)`: the port (0 = A) the EXTI line `n` listens to.
    pub fn exti_port(n: u32) -> f64 {
        ask(EXTI_PORT, f64::from(n), 0.0, 0.0)
    }
    /// `soc.now()`: the core cycle.
    pub fn now() -> f64 {
        if let Some((_, now)) = super::chip().and_then(super::super::Bus::time) {
            return now;
        }
        ask(NOW, 0.0, 0.0, 0.0)
    }
    /// `soc.defer(fn)`: the model's `event(n)` once the access under way is over.
    pub fn defer(n: u32) {
        if let Some((time, now)) = super::chip().and_then(super::super::Bus::time) {
            own_event(time, now, n, false);
            return;
        }
        ask(DEFER, f64::from(n), 0.0, 0.0);
    }
    /// `soc.at(cycle, fn)`, kept: the answer is the handle `cancel` takes.
    pub fn at(cycle: f64, n: u32) -> f64 {
        if let Some((time, now)) = super::chip().and_then(super::super::Bus::time) {
            return own_event(time, super::js_max(cycle, now), n, true);
        }
        ask(AT, cycle, f64::from(n), 1.0)
    }
    /// A field of `soc.clock`: sysclk, hclk, pclk1, pclk2, tim1, tim2, pll48, adc.
    pub fn clock(field: u32) -> f64 {
        if let Some(hz) = super::chip().and_then(|bus| bus.clock(field)) {
            return hz;
        }
        ask(CLOCK_FIELD, f64::from(field), 0.0, 0.0)
    }
    /// `soc.dmaPulse(name)`: the model's update request (0) or that of its channel 1..4.
    pub fn dma_pulse(which: u32) {
        ask(DMA_PULSE, f64::from(which), 0.0, 0.0);
    }
    /// `soc.trigger(name)`: the model's TRGO (0) or the compare of its channel 1..4.
    pub fn trigger(which: u32) {
        ask(TRIGGER, f64::from(which), 0.0, 0.0);
    }
    /// `soc.triggerWanted(name)`, numbered as for `trigger`.
    pub fn trigger_wanted(which: u32) -> bool {
        if let Some(wanted) =
            super::chip().and_then(|bus| bus.trigger_wanted(super::current(), which))
        {
            return wanted;
        }
        ask(TRIGGER_WANTED, f64::from(which), 0.0, 0.0) != 0.0
    }
    /// `soc.afChanged(signal)`: the model's channel 1..4 (0..3) or its complementary output (4..7).
    pub fn af_changed(which: u32) {
        ask(AF_CHANGED, f64::from(which), 0.0, 0.0);
    }
    /// The level of the pin routed to the model's channel (0..3), 0 when none is.
    pub fn ti_level(ch: u32) -> f64 {
        ask(TI_LEVEL, f64::from(ch), 0.0, 0.0)
    }
    /// `soc.options.pwmWaveform`.
    pub fn pwm_waveform() -> bool {
        if let Some(on) = super::chip().and_then(super::super::Bus::pwm_waveform) {
            return on;
        }
        ask(PWM_WAVEFORM, 0.0, 0.0, 0.0) != 0.0
    }
    /// `soc.halted`.
    pub fn halted() -> bool {
        if let Some(halted) = super::chip().and_then(super::super::Bus::halted) {
            return halted;
        }
        ask(HALTED, 0.0, 0.0, 0.0) != 0.0
    }
    /// `soc.dbg?.frozen(name)` by the number of the name.
    pub fn dbg_frozen_index(name: u32) -> bool {
        if let Some(frozen) = super::chip().and_then(|bus| bus.dbg_frozen(name)) {
            return frozen;
        }
        ask(DBG_FROZEN_INDEX, f64::from(name), 0.0, 0.0) != 0.0
    }
    /// `soc.irqNumber(irq, key, active)` with the key by its number.
    pub fn irq_number_index(irq: i32, key: u32, active: bool) {
        if let Some(bus) = super::chip() {
            bus.irq_number(irq, key, active);
            return;
        }
        ask(
            IRQ_NUMBER_INDEX,
            f64::from(irq),
            f64::from(key),
            f64::from(u8::from(active)),
        );
    }
    /// What only the model's JavaScript class can answer (its `_face(what, a, b)`): names it makes texts of, another
    /// peripheral's registers.
    pub fn face(what: u32, a: f64, b: f64) -> f64 {
        ask(FACE, f64::from(what), a, b)
    }
    /// `soc.bus.read32 / read16 / read8`. `guarded`: a bus error is the answer None; else it leaves through the call
    /// under way, as an error of the access did in the JavaScript model.
    pub fn bus_read(addr: u32, size: u32, guarded: bool) -> Option<u32> {
        let v = ask(
            BUS_READ,
            f64::from(addr),
            f64::from(size),
            f64::from(u8::from(guarded)),
        );
        (v >= 0.0).then_some(v as u32)
    }
    /// `soc.bus.write32 / write16 / write8`, likewise.
    pub fn bus_write(addr: u32, value: u32, size: u32, guarded: bool) -> Option<()> {
        let v = ask(
            BUS_WRITE,
            f64::from(addr),
            f64::from(value),
            f64::from(size | if guarded { 0x100 } else { 0 }),
        );
        (v == 0.0).then_some(())
    }
    /// `soc.dmaKick()`.
    pub fn dma_kick() {
        ask(DMA_KICK, 0.0, 0.0, 0.0);
    }
    /// `soc.gpio?.[port]?.publish(mask)` (port 0 is A).
    pub fn gpio_publish(port: u32, mask: u32) {
        ask(GPIO_PUBLISH, f64::from(port), f64::from(mask), 0.0);
    }
    /// `soc.triggersChanged?.()`.
    pub fn triggers_changed() {
        ask(TRIGGERS_CHANGED, 0.0, 0.0, 0.0);
    }
    /// `soc.dmaPulse(name)` of a request named in `NAMES`.
    pub fn dma_pulse_named(name: &str) {
        ask(DMA_PULSE_NAMED, f64::from(super::name(name)), 0.0, 0.0);
    }
    /// `soc.options.temperature ?? 25`, `vbat ?? 3.3`, `adcNoise ?? 0`.
    pub fn option(which: u32) -> f64 {
        ask(OPTION, f64::from(which), 0.0, 0.0)
    }
    /// `soc.analogIn(pin) ?? 0` of the pin of an ADC channel (0..15).
    pub fn analog_in(channel: u32) -> f64 {
        ask(ANALOG_IN, f64::from(channel), 0.0, 0.0)
    }
    /// `soc.signals.random()`.
    pub fn signals_random() -> f64 {
        ask(SIGNALS_RANDOM, 0.0, 0.0, 0.0)
    }
    /// `soc.dmaLine(this.name, active)`.
    pub fn dma_line(active: bool) {
        ask(DMA_LINE, f64::from(u8::from(active)), 0.0, 0.0);
    }
    /// `soc.dmaLineActive(this.name)`.
    pub fn dma_line_active() -> bool {
        ask(DMA_LINE_ACTIVE, 0.0, 0.0, 0.0) != 0.0
    }
    /// `soc.dmaRemaining(this.name)`.
    pub fn dma_remaining() -> f64 {
        ask(DMA_REMAINING, 0.0, 0.0, 0.0)
    }
    /// `soc.irqNumber(irq, this.name, active)`.
    pub fn irq_number_own(irq: u32, active: bool) {
        if let Some(bus) = super::chip() {
            bus.irq_number(irq as i32, super::own_key(), active);
            return;
        }
        ask(
            IRQ_NUMBER_OWN,
            f64::from(irq),
            f64::from(u8::from(active)),
            0.0,
        );
    }
    /// `soc.rcc.get(off)`.
    pub fn rcc_get(off: u32) -> u32 {
        ask(RCC_GET, f64::from(off), 0.0, 0.0) as u32
    }
    /// `soc.exti?.input(line, level, source)`: the source is none (0), "RTC alarm A" (1), "RTC alarm B" (2) or
    /// "RTC alarm" (3).
    pub fn exti_input(line: u32, level: f64, source: u32) {
        ask(EXTI_INPUT, f64::from(line), level, f64::from(source));
    }
    /// `soc.pwr?.backupAccess`: the backup domain may be written (PWR_CR.DBP).
    pub fn backup_access() -> bool {
        ask(BACKUP_ACCESS, 0.0, 0.0, 0.0) != 0.0
    }
    /// `soc.routingChanged(); soc.republishAll()`: the pin remaps changed.
    pub fn remapped() {
        ask(REMAPPED, 0.0, 0.0, 0.0);
    }
    /// `soc.dmaLine(this.name + '_TX' / '_RX', active)`.
    pub fn dma_line_of(suffix: u32, active: bool) {
        ask(
            DMA_LINE_OF,
            f64::from(suffix),
            f64::from(u8::from(active)),
            0.0,
        );
    }
    /// `soc.dmaRemaining(this.name + '_TX' / '_RX')`.
    pub fn dma_remaining_of(suffix: u32) -> f64 {
        ask(DMA_REMAINING_OF, f64::from(suffix), 0.0, 0.0)
    }
    /// `soc.serviceDma()`: the requests that are up are served now.
    pub fn service_dma() {
        ask(SERVICE_DMA, 0.0, 0.0, 0.0);
    }
    /// A line of the EXTI model's log: `source` is a port and pin (`port * 16 + pin`) or -1 for the text the caller
    /// of `input` gave.
    pub fn exti_log(line: u32, level: f64, source: f64) {
        ask(EXTI_LOG, f64::from(line), level, source);
    }
}

/// The registers of a model: 32-bit words by offset (`Peripheral.r` of core.js). An offset past the end reads 0
/// and is not written, as with the typed array.
pub struct Regs {
    words: Box<[Cell<u32>]>,
}
impl Regs {
    pub fn new(bytes: usize) -> Regs {
        Regs {
            words: (0..bytes / 4).map(|_| Cell::new(0)).collect(),
        }
    }
    pub fn pointer(&self) -> *const u32 {
        self.words.as_ptr().cast()
    }
    #[inline]
    pub fn get(&self, off: u32) -> u32 {
        self.words.get((off >> 2) as usize).map_or(0, Cell::get)
    }
    #[inline]
    pub fn set(&self, off: u32, value: u32) {
        if let Some(w) = self.words.get((off >> 2) as usize) {
            w.set(value);
        }
    }
    pub fn set_bits(&self, off: u32, bits: u32) {
        self.set(off, self.get(off) | bits);
    }
    pub fn clear_bits(&self, off: u32, bits: u32) {
        self.set(off, self.get(off) & !bits);
    }
    /// `merge(off, value, mask)`: the register with the written bytes replaced.
    pub fn merge(&self, off: u32, value: u32, mask: u32) -> u32 {
        (self.get(off) & !mask) | (value & mask)
    }
    pub fn clear(&self) {
        for w in self.words.iter() {
            w.set(0);
        }
    }
}
/// `bit(value, n)`.
#[inline]
pub fn bit(value: u32, n: u32) -> u32 {
    (value >> n) & 1
}
/// `field(value, shift, width)`.
#[inline]
pub fn field(value: u32, shift: u32, width: u32) -> u32 {
    (value >> shift)
        & if width >= 32 {
            u32::MAX
        } else {
            (1 << width) - 1
        }
}

/// A peripheral model.
pub trait Model {
    fn regs(&self) -> &Regs;
    /// `reset()`.
    fn reset(&self);
    /// `readReg(off, size, shift)`: the whole register word.
    fn read_reg(&self, off: u32, _size: u32, _shift: u32) -> u32 {
        self.regs().get(off)
    }
    /// `writeReg(off, value, mask, size)`: `value` is shifted to its place in the word and masked.
    fn write_reg(&self, off: u32, value: u32, mask: u32, _size: u32) {
        let regs = self.regs();
        regs.set(off, regs.merge(off, value, mask));
    }
    /// A timed event of the model fell due.
    fn event(&self, _n: u32) {}
    /// One of the model's own methods (the JavaScript class knows their numbers).
    fn call(&self, _method: u32, _a: f64, _b: f64, _c: f64) -> f64 {
        0.0
    }
}

/// The kinds `stm_periph_new` makes.
pub const KIND_RCC: u32 = 0;
pub const KIND_RCC_F1: u32 = 1;
pub const KIND_FLASH: u32 = 2;
pub const KIND_PWR: u32 = 3;
pub const KIND_SYSCFG: u32 = 4;
pub const KIND_EXTI: u32 = 5;
pub const KIND_DBGMCU: u32 = 6;
pub const KIND_CRC: u32 = 7;
pub const KIND_IWDG: u32 = 8;
pub const KIND_WWDG: u32 = 9;
pub const KIND_TIMER: u32 = 10;
pub const KIND_DAC: u32 = 11;
pub const KIND_DMA: u32 = 12;
pub const KIND_DMA_F1: u32 = 13;
pub const KIND_ADC: u32 = 14;
pub const KIND_ADC_F1: u32 = 15;
pub const KIND_RTC: u32 = 16;
pub const KIND_RTC_F1: u32 = 17;
pub const KIND_BKP_F1: u32 = 18;
pub const KIND_AFIO: u32 = 19;
pub const KIND_FLASH_F1: u32 = 20;
pub const KIND_DBGMCU_F1: u32 = 21;
pub const KIND_PWR_F1: u32 = 22;
pub const KIND_USART: u32 = 23;
pub const KIND_SPI: u32 = 24;
pub const KIND_I2C: u32 = 25;
pub const KIND_CAN: u32 = 26;
pub const KIND_SDIO: u32 = 27;
pub const KIND_DCMI: u32 = 28;
pub const KIND_GPIO: u32 = 29;
pub const KIND_GPIO_F1: u32 = 30;
pub const KIND_ADC_COMMON: u32 = 31;
pub const KIND_RA_ELC: u32 = 32;
pub const KIND_RA_AGT: u32 = 33;
pub const KIND_RA_WDT: u32 = 34;
pub const KIND_RA_GPT: u32 = 35;
pub const KIND_RA_ADC: u32 = 36;
pub const KIND_RA_DTC: u32 = 37;
pub const KIND_RA_DMAC: u32 = 38;
pub const KIND_RA_RTC: u32 = 39;
pub const KIND_RA_SCI: u32 = 40;
pub const KIND_RA_SPI: u32 = 41;
pub const KIND_RA_IIC: u32 = 42;
pub const KIND_RA_FACI: u32 = 43;
pub const KIND_RA_CAN: u32 = 44;
pub const KIND_RA_USBFS: u32 = 45;
pub const KIND_RA_FILE: u32 = 46;
pub const KIND_RA_SYSTEM: u32 = 47;
pub const KIND_RA_ICU: u32 = 48;
pub const KIND_RA_PORTS: u32 = 49;
pub const KIND_RA_LPM: u32 = 50;

/// A model, the bus of the chip that told the bus of it (null: none), and the number of the key its own name is as
/// what holds an interrupt line (`soc.irqNumber(irq, dev.name, active)`).
pub struct Periph(
    Box<dyn Model>,
    pub(crate) std::cell::Cell<*const super::Bus>,
    pub(crate) std::cell::Cell<u32>,
);
/// The key of the model under way (its own name).
fn own_key() -> u32 {
    let p = current() as *const Periph;
    if p.is_null() {
        return 0;
    }
    // SAFETY: the model under way is alive.
    unsafe { (*p).2.get() }
}

fn make(kind: u32) -> Box<dyn Model> {
    use super::ra6e1;
    use super::stm32::{
        adc, can, dac, dcmi, dma, f1sys, gpio, i2c, rcc, rtc, sdio, spi, system, timer, usart,
    };
    match kind {
        KIND_RCC => Box::new(rcc::Rcc::new()),
        KIND_RCC_F1 => Box::new(rcc::RccF1::new()),
        KIND_FLASH => Box::new(system::FlashInterface::new()),
        KIND_PWR => Box::new(system::Pwr::new()),
        KIND_SYSCFG => Box::new(system::Syscfg::new()),
        KIND_EXTI => Box::new(system::Exti::new()),
        KIND_DBGMCU => Box::new(system::Dbgmcu::new()),
        KIND_CRC => Box::new(system::Crc::new()),
        KIND_IWDG => Box::new(system::Iwdg::new()),
        KIND_WWDG => Box::new(system::Wwdg::new()),
        KIND_TIMER => Box::new(timer::Timer::new()),
        KIND_DAC => Box::new(dac::Dac::new()),
        KIND_DMA => Box::new(dma::Dma::new()),
        KIND_DMA_F1 => Box::new(dma::DmaF1::new()),
        KIND_ADC => Box::new(adc::Adc::new(false)),
        KIND_ADC_F1 => Box::new(adc::Adc::new(true)),
        KIND_RTC => Box::new(rtc::Rtc::new()),
        KIND_RTC_F1 => Box::new(rtc::RtcF1::new()),
        KIND_BKP_F1 => Box::new(rtc::BkpF1::new()),
        KIND_AFIO => Box::new(f1sys::Afio::new()),
        KIND_FLASH_F1 => Box::new(f1sys::FlashF1::new()),
        KIND_DBGMCU_F1 => Box::new(f1sys::DbgmcuF1::new()),
        KIND_PWR_F1 => Box::new(f1sys::PwrF1::new()),
        KIND_USART => Box::new(usart::Usart::new()),
        KIND_SPI => Box::new(spi::Spi::new()),
        KIND_I2C => Box::new(i2c::I2c::new()),
        KIND_CAN => Box::new(can::Can::new()),
        KIND_SDIO => Box::new(sdio::Sdio::new()),
        KIND_DCMI => Box::new(dcmi::Dcmi::new()),
        KIND_GPIO => Box::new(gpio::Gpio::new(false)),
        KIND_GPIO_F1 => Box::new(gpio::Gpio::new(true)),
        KIND_ADC_COMMON => Box::new(adc::AdcCommon::new()),
        KIND_RA_ELC => Box::new(ra6e1::elc::Elc::new()),
        KIND_RA_AGT => Box::new(ra6e1::agt::Agt::new()),
        KIND_RA_WDT => Box::new(ra6e1::wdt::Watchdog::new()),
        KIND_RA_GPT => Box::new(ra6e1::gpt::Gpt::new()),
        KIND_RA_ADC => Box::new(ra6e1::adc::Adc12::new()),
        KIND_RA_DTC => Box::new(ra6e1::dtc::Dtc::new()),
        KIND_RA_DMAC => Box::new(ra6e1::dmac::Dmac::new()),
        KIND_RA_RTC => Box::new(ra6e1::rtc::Rtc::new()),
        KIND_RA_SCI => Box::new(ra6e1::sci::Sci::new()),
        KIND_RA_SPI => Box::new(ra6e1::spi::Rspi::new()),
        KIND_RA_IIC => Box::new(ra6e1::iic::Iic::new()),
        KIND_RA_FACI => Box::new(ra6e1::faci::Faci::new()),
        KIND_RA_USBFS => Box::new(ra6e1::usbfs::UsbFs::new()),
        KIND_RA_FILE => Box::new(ra6e1::chip::RegFile::new()),
        KIND_RA_SYSTEM => Box::new(ra6e1::chip::System::new()),
        KIND_RA_ICU => Box::new(ra6e1::chip::Icu::new()),
        KIND_RA_PORTS => Box::new(ra6e1::chip::Ports::new()),
        KIND_RA_LPM => Box::new(ra6e1::lpm::Lpm::new()),
        _ => Box::new(ra6e1::can::Can::new()),
    }
}

// SAFETY of every export below: the pointer is the one `stm_periph_new` answered, kept by the JavaScript class and
// freed by `stm_periph_free` only when that object is collected.
macro_rules! at {
    ($p:expr) => {
        unsafe { &*$p }
    };
}
/// A model of `kind`, not yet reset (its JavaScript class calls `reset()` as the constructor did).
#[no_mangle]
pub extern "C" fn stm_periph_new(kind: u32) -> *mut Periph {
    Box::into_raw(Box::new(Periph(
        make(kind),
        std::cell::Cell::new(std::ptr::null()),
        std::cell::Cell::new(0),
    )))
}
#[no_mangle]
pub extern "C" fn stm_periph_free(p: *mut Periph) {
    // SAFETY: see `at!`.
    drop(unsafe { Box::from_raw(p) });
}
/// Where the registers are (32-bit words).
#[no_mangle]
pub extern "C" fn stm_periph_regs(p: *const Periph) -> *const u32 {
    at!(p).0.regs().pointer()
}
#[no_mangle]
pub extern "C" fn stm_periph_reset(p: *const Periph) {
    within(p, |m| m.reset());
}
#[no_mangle]
pub extern "C" fn stm_periph_read_reg(p: *const Periph, off: u32, size: u32, shift: u32) -> u32 {
    within(p, |m| m.read_reg(off, size, shift))
}
#[no_mangle]
pub extern "C" fn stm_periph_write_reg(
    p: *const Periph,
    off: u32,
    value: u32,
    mask: u32,
    size: u32,
) {
    within(p, |m| m.write_reg(off, value, mask, size));
}
#[no_mangle]
pub extern "C" fn stm_periph_event(p: *const Periph, n: u32) {
    within(p, |m| m.event(n));
}
#[no_mangle]
pub extern "C" fn stm_periph_call(p: *const Periph, method: u32, a: f64, b: f64, c: f64) -> f64 {
    within(p, |m| m.call(method, a, b, c))
}
