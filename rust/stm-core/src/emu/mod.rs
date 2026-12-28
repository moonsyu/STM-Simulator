//! The Cortex-M emulator core (feature 62, stage 5): memory, the NVIC and system control space, and the CPU
//! (`src/emu/bus.js`, `scs.js` and `cpu.js` before the move).
//!
//! The state lives here, in the WebAssembly memory. The JavaScript classes `Bus`, `Nvic`, `Scs` and `Cpu` keep their
//! names and fields: a field reads and writes this memory at the offset `layout()` tells (the peripheral models, the
//! debugger and the sessions use them as before), a method calls an export of this module. What is outside the
//! memory this module knows — peripherals, bit-band, the flash controller — is asked of the JavaScript `Bus` through
//! the imports of `host`.
//!
//! Every field JavaScript may change while a call of this module is under way (a peripheral model reached through an
//! import sets a pending interrupt, a semihosting call writes r0) is a `Cell`, and the methods take `&self`.

// The exports take the pointers the JavaScript classes keep (see `at!` below): they cannot be `unsafe fn`s with a
// caller that checks, the caller is JavaScript.
#![allow(clippy::not_unsafe_ptr_arg_deref)]

pub mod cpu;
pub mod debugger;
pub mod elf;
mod exec;
mod fp;
pub mod periph;
pub mod ra6e1;
pub mod scs;
pub mod stm32;
pub mod timecore;

use std::cell::Cell;

/// What stops an instruction: a fault of the core (`FaultSignal` of cpu.js) or of the bus (`BusFaultSignal`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Fault {
    Core {
        exc: u32,
        bits: u32,
        addr: Option<u32>,
    },
    Bus {
        addr: u32,
        ifetch: bool,
    },
}
pub type R<T> = Result<T, Fault>;

/// What the JavaScript side answers: memory outside the fast paths, and the callbacks of the machine.
pub mod host {
    use super::Fault;
    use std::cell::Cell;

    #[cfg(target_arch = "wasm32")]
    mod imp {
        #[link(wasm_import_module = "emu")]
        extern "C" {
            pub fn read(addr: u32, size: u32) -> u32;
            pub fn write(addr: u32, value: u32, size: u32);
            pub fn bkpt(imm: u32) -> u32;
            pub fn wake(n: u32);
            pub fn itm(port: u32, byte: u32);
            pub fn reset_request();
            pub fn hclk() -> f64;
            pub fn sync();
            pub fn tick();
            pub fn peek(addr: u32, size: u32) -> f64;
        }
    }
    thread_local! {
        // The fault an import met (a bus error of the JavaScript `Bus`, a fault a device raised): the import answers
        // 0 and leaves it here.
        static PENDING: Cell<Option<Fault>> = const { Cell::new(None) };
    }
    /// Called by the JavaScript side from inside an import.
    /// The first fault of an access stays (a model that goes on after a fault may meet another).
    pub fn set_fault(fault: Fault) {
        PENDING.with(|p| {
            if p.get().is_none() {
                p.set(Some(fault));
            }
        });
    }
    pub(super) fn taken() -> Option<Fault> {
        PENDING.with(Cell::take)
    }
    /// `soc.sync()` as the tick of the chip's device at the end of a slice: an error of an event leaves as it is.
    pub fn tick() {
        #[cfg(target_arch = "wasm32")]
        // SAFETY: as for `read`.
        unsafe {
            imp::tick();
        }
    }
    /// `soc.sync()`: the chip runs the timed events that are due.
    pub fn sync() {
        #[cfg(target_arch = "wasm32")]
        // SAFETY: as for `read`.
        unsafe {
            imp::sync();
        }
    }
    /// `bus.slowRead(addr, size)`.
    pub fn read(addr: u32, size: u32) -> Result<u32, Fault> {
        #[cfg(target_arch = "wasm32")]
        // SAFETY: an import of the module; src/rust-core.js provides it and it takes and answers plain numbers.
        let value = unsafe { imp::read(addr, size) };
        #[cfg(not(target_arch = "wasm32"))]
        let value = {
            let _ = size;
            set_fault(Fault::Bus {
                addr,
                ifetch: false,
            });
            0
        };
        match taken() {
            Some(fault) => Err(fault),
            None => Ok(value),
        }
    }
    /// `bus.peek(addr, size, {allowSideEffects: false})`: what a debugger sees there without changing it.
    pub fn peek(addr: u32, size: u32) -> Option<u32> {
        #[cfg(target_arch = "wasm32")]
        // SAFETY: as for `read`.
        let value = unsafe { imp::peek(addr, size) };
        #[cfg(not(target_arch = "wasm32"))]
        let value = {
            let _ = (addr, size);
            -1.0
        };
        (value >= 0.0).then_some(value as u32)
    }
    /// `bus.slowWrite(addr, value, size)`.
    pub fn write(addr: u32, value: u32, size: u32) -> Result<(), Fault> {
        #[cfg(target_arch = "wasm32")]
        // SAFETY: as for `read`.
        unsafe {
            imp::write(addr, value, size);
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let _ = (value, size);
            set_fault(Fault::Bus {
                addr,
                ifetch: false,
            });
        }
        match taken() {
            Some(fault) => Err(fault),
            None => Ok(()),
        }
    }
    /// `cpu.onBkpt(imm)`: whether the program goes on.
    pub fn bkpt(imm: u32) -> bool {
        #[cfg(target_arch = "wasm32")]
        // SAFETY: as for `read`.
        return unsafe { imp::bkpt(imm) } != 0;
        #[cfg(not(target_arch = "wasm32"))]
        {
            let _ = imm;
            false
        }
    }
    /// `cpu.onWake(n)`: the core leaves WFI / WFE.
    pub fn wake(n: u32) {
        #[cfg(target_arch = "wasm32")]
        // SAFETY: as for `read`.
        unsafe {
            imp::wake(n);
        }
        #[cfg(not(target_arch = "wasm32"))]
        let _ = n;
    }
    /// `machine.onItm(port, byte)`.
    pub fn itm(port: u32, byte: u32) {
        #[cfg(target_arch = "wasm32")]
        // SAFETY: as for `read`.
        unsafe {
            imp::itm(port, byte);
        }
        #[cfg(not(target_arch = "wasm32"))]
        let _ = (port, byte);
    }
    /// `machine.requestReset('SYSRESETREQ')`.
    pub fn reset_request() {
        #[cfg(target_arch = "wasm32")]
        // SAFETY: as for `read`.
        unsafe {
            imp::reset_request();
        }
    }
    /// `machine.clock.hclk`, 16 MHz when there is none.
    pub fn hclk() -> f64 {
        #[cfg(target_arch = "wasm32")]
        // SAFETY: as for `read`.
        return unsafe { imp::hclk() };
        #[cfg(not(target_arch = "wasm32"))]
        16e6
    }
}

/// Which chip's memory a `Bus` is: where flash and SRAM are and how much of them there is.
pub const KIND_F446: u32 = 0;
pub const KIND_F103: u32 = 1;
pub const KIND_RA6E1: u32 = 2;
const F103_FLASH: u32 = 0x20000;
const F103_SRAM: u32 = 0x5000;
const RA_FLASH: u32 = 0x10_0000;

/// Flash, SRAM and the system memory of a chip. The bytes are read and written by the JavaScript `Bus` too (its
/// typed arrays are views of them), so they are reached through raw pointers only.
pub struct Bus {
    kind: u32,
    flash: *mut u8,
    flash_len: usize,
    sram: *mut u8,
    sram_len: usize,
    rom: *mut u8,
    rom_len: usize,
    /// The register blocks of models on this side, by address (sorted by base): the core reads and writes them
    /// without asking the JavaScript `Bus`. What is not here (bit-band, system memory, a block the chip does not have,
    /// a model that is still JavaScript) is asked of it as before.
    devices: std::cell::RefCell<Vec<Device>>,
    /// The chip's RCC (0: none — nothing is gated), its time base, and the core's cycle count.
    rcc: Cell<*const periph::Periph>,
    time: Cell<*const timecore::TimeCore>,
    cycles: Cell<*const Cell<f64>>,
    /// `soc.clock` as the chip last set it: sysclk, hclk, pclk1, pclk2, tim1, tim2, pll48, adc (NaN: the chip has no
    /// such field). Not yet told: the JavaScript side is asked.
    clock: [Cell<f64>; 8],
    clock_told: Cell<bool>,
    /// The chip's DBGMCU (null: none) and `soc.halted` (the debugger holds the core), once the chip told of them.
    dbg: Cell<*const periph::Periph>,
    halted: Cell<bool>,
    chip_told: Cell<bool>,
    /// `soc.irqSources`: for each interrupt line that was ever driven, the keys of what holds it active — in the
    /// order they came (an emptied line stays in the list, as the Map of the JavaScript chip kept it). A key is a
    /// number the JavaScript side gives a name (the names of `periph::NAMES` have their own).
    irq_sources: std::cell::RefCell<Vec<(i32, Vec<u32>)>>,
    /// The interrupt number of a name of `periph::NAMES` (`IRQ[name]` of the chip's table; below 0: none), once told.
    irq_of_name: std::cell::RefCell<Vec<i32>>,
    scs: Cell<*const Scs>,
    /// Who takes the triggers of a timer (`soc.trigger(name)` / `soc.triggerWanted(name)`): the ADCs and the DAC with
    /// the values the trigger's name has in their tables, once the chip told of them.
    trigger_users: std::cell::RefCell<Vec<TriggerUser>>,
    triggers_told: Cell<bool>,
    /// `soc.options.pwmWaveform`, once told.
    pwm_waveform: Cell<Option<bool>>,
}
/// A model that takes trigger `which` (0 TRGO, 1..4 CC1..CC4) of the timer `source`: its method for "wanted?"
/// is called with `a` and `b`. (That a trigger fired is told through the JavaScript chip, as before.)
#[derive(Clone, Copy)]
struct TriggerUser {
    source: usize,
    which: u32,
    user: *const periph::Periph,
    wants: u32,
    a: f64,
    b: f64,
}
/// A register block of a model on this side.
#[derive(Clone, Copy)]
struct Device {
    base: u32,
    size: u32,
    periph: *const periph::Periph,
    /// The model takes the offset and size of the access as they are (the RA6E1 models); else the access is the
    /// register word with the lane's shift and mask (`Peripheral.read` / `write` of the STM32 models).
    raw: bool,
    /// The name the RCC gates the block by (its number in `periph::NAMES`), below 0 when it is not gated.
    gate: i32,
}
/// A block of `len` bytes and 8 more (as the JavaScript buffers had: an unaligned word at the very end stays
/// inside), aligned for the typed arrays the JavaScript side lays over it.
fn block_layout(len: usize) -> std::alloc::Layout {
    std::alloc::Layout::from_size_align(len + 8, 8).expect("a block of the emulator")
}
fn block(len: usize, fill: u8) -> *mut u8 {
    // SAFETY: the layout has a size above zero; the block is filled before it is used.
    unsafe {
        let p = std::alloc::alloc(block_layout(len));
        assert!(!p.is_null(), "no memory for the emulator");
        p.write_bytes(fill, len + 8);
        p
    }
}
impl Bus {
    pub fn new(kind: u32) -> Bus {
        let (flash_len, sram_len, rom_len) = if kind == KIND_RA6E1 {
            (RA_FLASH as usize, 0x40000, 0)
        } else {
            (0x80000, 0x20000, 0x10000)
        };
        Bus {
            kind,
            flash: block(flash_len, 0xff),
            flash_len,
            sram: block(sram_len, 0),
            sram_len,
            rom: block(rom_len, 0),
            rom_len,
            devices: std::cell::RefCell::new(Vec::new()),
            rcc: Cell::new(std::ptr::null()),
            time: Cell::new(std::ptr::null()),
            cycles: Cell::new(std::ptr::null()),
            clock: [const { Cell::new(f64::NAN) }; 8],
            clock_told: Cell::new(false),
            dbg: Cell::new(std::ptr::null()),
            halted: Cell::new(false),
            chip_told: Cell::new(false),
            irq_sources: std::cell::RefCell::new(Vec::new()),
            irq_of_name: std::cell::RefCell::new(Vec::new()),
            scs: Cell::new(std::ptr::null()),
            trigger_users: std::cell::RefCell::new(Vec::new()),
            triggers_told: Cell::new(false),
            pwm_waveform: Cell::new(None),
        }
    }
    fn users(&self, source: usize, which: u32) -> Option<Vec<TriggerUser>> {
        self.triggers_told.get().then(|| {
            self.trigger_users
                .borrow()
                .iter()
                .filter(|u| u.source == source && u.which == which)
                .copied()
                .collect()
        })
    }
    /// `soc.triggerWanted(name)` for trigger `which` of the timer at `source`, when the chip told of its users.
    pub(crate) fn trigger_wanted(&self, source: usize, which: u32) -> Option<bool> {
        let users = self.users(source, which)?;
        Some(
            users
                .iter()
                .any(|u| periph::within(u.user, |m| m.call(u.wants, u.a, u.b, 0.0)) != 0.0),
        )
    }
    pub(crate) fn pwm_waveform(&self) -> Option<bool> {
        self.pwm_waveform.get()
    }
    /// `soc.irqNumber(irq, key, active)`: the line is active while any key holds it. The NVIC is told when the
    /// line changes, and again on every activation (a level that is raised again pends again).
    pub(crate) fn irq_number(&self, irq: i32, key: u32, active: bool) {
        let (before, after) = {
            let mut sources = self.irq_sources.borrow_mut();
            let at = match sources.iter().position(|(n, _)| *n == irq) {
                Some(at) => at,
                None => {
                    sources.push((irq, Vec::new()));
                    sources.len() - 1
                }
            };
            let keys = &mut sources[at].1;
            let before = !keys.is_empty();
            if active {
                if !keys.contains(&key) {
                    keys.push(key);
                }
            } else {
                keys.retain(|k| *k != key);
            }
            (before, !keys.is_empty())
        };
        let scs = self.scs.get();
        if (before != after || active) && !scs.is_null() {
            // SAFETY: the SCS of the core this bus belongs to (set when the core was made, alive as long as it).
            unsafe { &*scs }.nvic.set_line(irq, after);
        }
    }
    /// The interrupt number of a name, when the chip told of its table: `Some(None)` is a name without one.
    pub(crate) fn irq_of(&self, name: u32) -> Option<Option<i32>> {
        let table = self.irq_of_name.borrow();
        if table.is_empty() {
            return None;
        }
        Some(table.get(name as usize).copied().filter(|irq| *irq >= 0))
    }
    /// `soc.halted`, when the chip told of itself.
    pub(crate) fn halted(&self) -> Option<bool> {
        self.chip_told.get().then(|| self.halted.get())
    }
    /// `soc.dbg?.frozen(name)` by the number of the name, when the chip told of itself.
    pub(crate) fn dbg_frozen(&self, name: u32) -> Option<bool> {
        if !self.chip_told.get() {
            return None;
        }
        let dbg = self.dbg.get();
        Some(!dbg.is_null() && periph::within(dbg, |m| m.call(0, f64::from(name), 0.0, 0.0)) != 0.0)
    }
    /// The chip's time base with the cycles since its last reset (`soc.now()`), when the chip told of it.
    pub(crate) fn time(&self) -> Option<(&timecore::TimeCore, f64)> {
        let (time, cycles) = (self.time.get(), self.cycles.get());
        if time.is_null() || cycles.is_null() {
            return None;
        }
        // SAFETY: see `sync`.
        let (time, cycles) = unsafe { (&*time, (*cycles).get()) };
        Some((time, time.now(cycles)))
    }
    /// A field of `soc.clock` by its number, when the chip told of its clocks.
    pub(crate) fn clock(&self, field: u32) -> Option<f64> {
        if !self.clock_told.get() {
            return None;
        }
        self.clock.get(field as usize).map(Cell::get)
    }
    /// The block at `a`, when a model on this side has it.
    #[inline]
    fn device(&self, a: u32) -> Option<Device> {
        let devices = self.devices.borrow();
        let i = devices.partition_point(|d| d.base <= a);
        let d = *devices.get(i.checked_sub(1)?)?;
        (a - d.base < d.size).then_some(d)
    }
    /// What `soc.sync()` does before every access: the timed events that are due run first.
    fn sync(&self) {
        let (time, cycles) = (self.time.get(), self.cycles.get());
        if time.is_null() || cycles.is_null() {
            return;
        }
        // SAFETY: the time base and the core's cycle count are kept alive by the JavaScript objects that own this bus.
        if unsafe { (*time).due((*cycles).get()) } >= 0.0 {
            host::sync();
        }
    }
    /// The tick of the chip's device after a slice: its timed events that are due.
    pub(crate) fn tick(&self) {
        let (time, cycles) = (self.time.get(), self.cycles.get());
        if time.is_null() || cycles.is_null() {
            return;
        }
        // SAFETY: see `sync`.
        if unsafe { (*time).due((*cycles).get()) } >= 0.0 {
            host::tick();
        }
    }
    /// `peripheral.clocked()`: an unclocked block reads as 0 and ignores writes.
    fn clocked(&self, d: Device) -> bool {
        let rcc = self.rcc.get();
        d.gate < 0
            || rcc.is_null()
            || periph::within_native(rcc, |m| m.call(0, f64::from(d.gate), 0.0, 0.0)) != 0.0
    }
    fn device_read(&self, d: Device, a: u32, size: u32) -> R<u32> {
        self.sync();
        let mask = match size {
            4 => u32::MAX,
            2 => 0xffff,
            _ => 0xff,
        };
        let value = if !self.clocked(d) {
            0
        } else {
            let off = a - d.base;
            periph::within_native(d.periph, |m| {
                if d.raw {
                    m.read_reg(off, size, 0) & mask
                } else {
                    let shift = (off & 3) * 8;
                    let word = m.read_reg(off & !3, size, shift);
                    if size == 4 {
                        word
                    } else {
                        (word >> shift) & mask
                    }
                }
            })
        };
        match host::taken() {
            Some(fault) => Err(fault),
            None => Ok(value),
        }
    }
    fn device_write(&self, d: Device, a: u32, value: u32, size: u32) -> R<()> {
        self.sync();
        if self.clocked(d) {
            let off = a - d.base;
            periph::within_native(d.periph, |m| {
                if d.raw {
                    m.write_reg(off, value, 0, size);
                } else if size == 4 {
                    m.write_reg(off & !3, value, u32::MAX, size);
                } else {
                    let shift = (off & 3) * 8;
                    let mask = (if size == 1 { 0xff } else { 0xffff }) << shift;
                    m.write_reg(off & !3, (value << shift) & mask, mask, size);
                }
            });
        }
        match host::taken() {
            Some(fault) => Err(fault),
            None => Ok(()),
        }
    }
    /// An address outside the memory blocks: a model on this side, else the JavaScript `Bus`.
    #[inline]
    fn outside_read(&self, a: u32, size: u32) -> R<u32> {
        match self.device(a) {
            Some(d) => self.device_read(d, a, size),
            None => host::read(a, size),
        }
    }
    #[inline]
    fn outside_write(&self, a: u32, value: u32, size: u32) -> R<()> {
        match self.device(a) {
            Some(d) => self.device_write(d, a, value, size),
            None => host::write(a, value, size),
        }
    }
    pub fn flash(&self) -> (*mut u8, usize) {
        (self.flash, self.flash_len)
    }
    pub fn sram(&self) -> (*mut u8, usize) {
        (self.sram, self.sram_len)
    }
    pub fn rom(&self) -> (*mut u8, usize) {
        (self.rom, self.rom_len)
    }
    /// Where normal memory of `a` is: the block and the offset in it. `write`: flash is not written this way.
    #[inline]
    fn place(&self, a: u32, write: bool, size: u32) -> R<Option<*mut u8>> {
        if self.kind == KIND_RA6E1 {
            if (a >> 18) == 0x800 {
                // SAFETY: the offset is masked to the block's length.
                return Ok(Some(unsafe { self.sram.add((a & 0x3ffff) as usize) }));
            }
            if a < RA_FLASH && !write {
                // SAFETY: `a` is below the block's length.
                return Ok(Some(unsafe { self.flash.add(a as usize) }));
            }
            return Ok(None);
        }
        let hi = a >> 19;
        if (a >> 17) == 0x1000 {
            let o = a & 0x1ffff;
            if self.kind == KIND_F103 && o >= F103_SRAM {
                return Err(Fault::Bus {
                    addr: a,
                    ifetch: false,
                });
            }
            // SAFETY: the offset is masked to the block's length.
            return Ok(Some(unsafe { self.sram.add(o as usize) }));
        }
        if hi == 0x100 || hi == 0 {
            let o = a & 0x7ffff;
            if self.kind == KIND_F103 && o >= F103_FLASH {
                return Err(Fault::Bus {
                    addr: a,
                    ifetch: false,
                });
            }
            if !write {
                // SAFETY: the offset is masked to the block's length.
                return Ok(Some(unsafe { self.flash.add(o as usize) }));
            }
        }
        let _ = size;
        Ok(None)
    }
    /// The bytes of flash and SRAM as they are (None: the address is of neither), for a debugger.
    pub fn peek_memory(&self, a: u32, size: u32) -> Option<u32> {
        let place = if self.kind == KIND_RA6E1 {
            self.place(a, false, size).ok().flatten()?
        } else if (a >> 17) == 0x1000 {
            // SAFETY: the offset is masked to the block's length.
            unsafe { self.sram.add((a & 0x1ffff) as usize) }
        } else if (a >> 19) == 0x100 || (a >> 19) == 0 {
            // SAFETY: the offset is masked to the block's length.
            unsafe { self.flash.add((a & 0x7ffff) as usize) }
        } else {
            return None;
        };
        // SAFETY: up to four bytes from a place inside a block (its 8 spare bytes cover the end).
        Some(unsafe {
            match size {
                4 => place.cast::<u32>().read_unaligned(),
                2 => u32::from(place.cast::<u16>().read_unaligned()),
                _ => u32::from(place.read()),
            }
        })
    }
    /// `bus.read32(a)`: an int32.
    #[inline]
    pub fn read32(&self, a: u32) -> R<i32> {
        match self.place(a, false, 4)? {
            // SAFETY: four bytes from a place inside a block (its 8 spare bytes cover the end).
            Some(p) => Ok(unsafe { p.cast::<i32>().read_unaligned() }),
            None => self.outside_read(a, 4).map(|v| v as i32),
        }
    }
    /// `bus.read16(a)`: unsigned.
    #[inline]
    pub fn read16(&self, a: u32) -> R<u32> {
        match self.place(a, false, 2)? {
            // SAFETY: as for `read32`.
            Some(p) => Ok(u32::from(unsafe { p.cast::<u16>().read_unaligned() })),
            None => self.outside_read(a, 2).map(|v| v & 0xffff),
        }
    }
    /// `bus.read8(a)`: unsigned.
    #[inline]
    pub fn read8(&self, a: u32) -> R<u32> {
        match self.place(a, false, 1)? {
            // SAFETY: as for `read32`.
            Some(p) => Ok(u32::from(unsafe { p.read() })),
            None => self.outside_read(a, 1).map(|v| v & 0xff),
        }
    }
    #[inline]
    pub fn write32(&self, a: u32, v: i32) -> R<()> {
        match self.place(a, true, 4)? {
            // SAFETY: as for `read32`; only SRAM is written here.
            Some(p) => {
                unsafe { p.cast::<i32>().write_unaligned(v) };
                Ok(())
            }
            None => self.outside_write(a, v as u32, 4),
        }
    }
    #[inline]
    pub fn write16(&self, a: u32, v: i32) -> R<()> {
        match self.place(a, true, 2)? {
            // SAFETY: as for `write32`.
            Some(p) => {
                unsafe { p.cast::<u16>().write_unaligned(v as u16) };
                Ok(())
            }
            None => self.outside_write(a, (v as u32) & 0xffff, 2),
        }
    }
    #[inline]
    pub fn write8(&self, a: u32, v: i32) -> R<()> {
        match self.place(a, true, 1)? {
            // SAFETY: as for `write32`.
            Some(p) => {
                unsafe { p.write(v as u8) };
                Ok(())
            }
            None => self.outside_write(a, (v as u32) & 0xff, 1),
        }
    }
    /// The half-word of flash the core fetches without asking the bus (`cpu.flash16[(pc & 0x7ffff) >>> 1]`).
    #[inline]
    pub fn flash16(&self, pc: u32) -> u32 {
        // SAFETY: the offset is masked below 512 KB, inside the flash block of every kind.
        u32::from(unsafe {
            self.flash
                .add((pc & 0x7fffe) as usize)
                .cast::<u16>()
                .read_unaligned()
        })
    }
    /// `bus.fetch16(a)`: an instruction half-word at an even address.
    pub fn fetch16(&self, a: u32) -> R<u32> {
        let fault = Err(Fault::Bus {
            addr: a,
            ifetch: true,
        });
        // SAFETY (all reads below): the offsets are masked or checked to lie inside the blocks.
        let at = |block: *mut u8, o: u32| {
            u32::from(unsafe { block.add((o & !1) as usize).cast::<u16>().read_unaligned() })
        };
        if self.kind == KIND_RA6E1 {
            if a < RA_FLASH {
                return Ok(at(self.flash, a));
            }
            if (a >> 18) == 0x800 {
                return Ok(at(self.sram, a & 0x3ffff));
            }
            return fault;
        }
        let hi = a >> 19;
        if hi == 0x100 || hi == 0 {
            if self.kind == KIND_F103 && (a & 0x7ffff) >= F103_FLASH {
                return fault;
            }
            return Ok(at(self.flash, a & 0x7ffff));
        }
        if (a >> 17) == 0x1000 {
            if self.kind == KIND_F103 && (a & 0x1ffff) >= F103_SRAM {
                return fault;
            }
            return Ok(at(self.sram, a & 0x1ffff));
        }
        if (a >> 16) == 0x1fff {
            // `romDV.getUint16(a & 0xffff)`: the address may be odd here.
            // SAFETY: inside the 64 KB block and its spare bytes.
            return Ok(u32::from(unsafe {
                self.rom
                    .add((a & 0xffff) as usize)
                    .cast::<u16>()
                    .read_unaligned()
            }));
        }
        fault
    }
}
impl Drop for Bus {
    fn drop(&mut self) {
        for (p, len) in [
            (self.flash, self.flash_len),
            (self.sram, self.sram_len),
            (self.rom, self.rom_len),
        ] {
            // SAFETY: the blocks were made by `block` with these lengths and are freed once.
            unsafe { std::alloc::dealloc(p, block_layout(len)) };
        }
    }
}

/// A flag of the state as JavaScript reads it: 0 or 1.
pub(crate) type Flag = Cell<u32>;

// ---------- what the JavaScript side calls ----------

use cpu::Cpu;
use scs::Scs;
use serde_json::{json, Value};

/// SAFETY of every export below: the pointers are those the `*_new` exports answered and the JavaScript classes keep
/// (src/emu/bus.js, scs.js, cpu.js); they are freed by `*_free` only when the JavaScript object is collected.
macro_rules! at {
    ($p:expr) => {
        unsafe { &*$p }
    };
}

#[no_mangle]
pub extern "C" fn stm_emu_bus_new(kind: u32) -> *mut Bus {
    Box::into_raw(Box::new(Bus::new(kind)))
}
/// A model's register block at `base` (see `Device`). A block mapped again at the same base takes the place of the old.
#[no_mangle]
pub extern "C" fn stm_emu_bus_map(
    bus: *const Bus,
    base: u32,
    size: u32,
    periph: *const periph::Periph,
    raw: u32,
    gate: i32,
    key: u32,
) {
    // SAFETY: a model the JavaScript side keeps (see `periph`'s exports).
    unsafe { &*periph }.1.set(bus);
    unsafe { &*periph }.2.set(key);
    let mut devices = at!(bus).devices.borrow_mut();
    devices.retain(|d| d.base != base);
    let at = devices.partition_point(|d| d.base < base);
    devices.insert(
        at,
        Device {
            base,
            size,
            periph,
            raw: raw != 0,
            gate,
        },
    );
}
/// The chip of the bus: its time base and its RCC (0: none).
#[no_mangle]
pub extern "C" fn stm_emu_bus_chip(
    bus: *const Bus,
    time: *const timecore::TimeCore,
    rcc: *const periph::Periph,
    dbg: *const periph::Periph,
) {
    at!(bus).time.set(time);
    at!(bus).rcc.set(rcc);
    at!(bus).dbg.set(dbg);
    at!(bus).chip_told.set(true);
}
/// `soc.irqNumber(irq, key, active)` with the key by its number.
#[no_mangle]
pub extern "C" fn stm_emu_bus_irq(bus: *const Bus, irq: i32, key: u32, active: u32) {
    at!(bus).irq_number(irq, key, active != 0);
}
/// `IRQ[name] = irq` of the chip's table, for the name with number `name`.
#[no_mangle]
pub extern "C" fn stm_emu_bus_irq_name(bus: *const Bus, name: u32, irq: i32) {
    let mut table = at!(bus).irq_of_name.borrow_mut();
    if table.len() <= name as usize {
        table.resize(name as usize + 1, -1);
    }
    table[name as usize] = irq;
}
/// `soc.irqSources` read out: `what` 0 the number of lines, 1 the interrupt number of line `i`, 2 the number of
/// its keys, 3 its `j`-th key; 4 clears the list.
#[no_mangle]
pub extern "C" fn stm_emu_bus_irq_sources(bus: *const Bus, what: u32, i: u32, j: u32) -> f64 {
    let mut sources = at!(bus).irq_sources.borrow_mut();
    let line = sources.get(i as usize);
    match what {
        0 => sources.len() as f64,
        1 => line.map_or(-1.0, |(irq, _)| f64::from(*irq)),
        2 => line.map_or(0.0, |(_, keys)| keys.len() as f64),
        3 => line
            .and_then(|(_, keys)| keys.get(j as usize))
            .map_or(-1.0, |k| f64::from(*k)),
        _ => {
            sources.clear();
            0.0
        }
    }
}
/// A user of trigger `which` of the timer `source` (see `TriggerUser`); the users are asked in the order they are told.
#[no_mangle]
pub extern "C" fn stm_emu_bus_trigger_user(
    bus: *const Bus,
    source: *const periph::Periph,
    which: u32,
    user: *const periph::Periph,
    wants: u32,
    a: f64,
    b: f64,
) {
    at!(bus).trigger_users.borrow_mut().push(TriggerUser {
        source: source as usize,
        which,
        user,
        wants,
        a,
        b,
    });
    at!(bus).triggers_told.set(true);
}
/// An option of the chip changed: 0 `pwmWaveform`.
#[no_mangle]
pub extern "C" fn stm_emu_bus_option(bus: *const Bus, which: u32, value: f64) {
    if which == 0 {
        at!(bus).pwm_waveform.set(Some(value != 0.0));
    }
}
/// `soc.halted` changed.
#[no_mangle]
pub extern "C" fn stm_emu_bus_halted(bus: *const Bus, halted: u32) {
    at!(bus).halted.set(halted != 0);
}
/// `soc.clock` changed: the eight fields, in the order of `Bus::clock`.
#[no_mangle]
pub extern "C" fn stm_emu_bus_clock(
    bus: *const Bus,
    sysclk: f64,
    hclk: f64,
    pclk1: f64,
    pclk2: f64,
    tim1: f64,
    tim2: f64,
    pll48: f64,
    adc: f64,
) {
    let bus = at!(bus);
    for (cell, hz) in bus
        .clock
        .iter()
        .zip([sysclk, hclk, pclk1, pclk2, tim1, tim2, pll48, adc])
    {
        cell.set(hz);
    }
    bus.clock_told.set(true);
}
/// The core reaches no model by itself any more (the chip of the bus is taken apart).
#[no_mangle]
pub extern "C" fn stm_emu_bus_unmap(bus: *const Bus) {
    for d in at!(bus).devices.borrow().iter() {
        // SAFETY: as in `stm_emu_bus_map`.
        unsafe { &*d.periph }.1.set(std::ptr::null());
    }
    at!(bus).clock_told.set(false);
    at!(bus).chip_told.set(false);
    at!(bus).triggers_told.set(false);
    at!(bus).trigger_users.borrow_mut().clear();
    at!(bus).dbg.set(std::ptr::null());
    at!(bus).devices.borrow_mut().clear();
    at!(bus).time.set(std::ptr::null());
    at!(bus).rcc.set(std::ptr::null());
}
#[no_mangle]
pub extern "C" fn stm_emu_bus_free(bus: *mut Bus) {
    // SAFETY: see `at!`.
    drop(unsafe { Box::from_raw(bus) });
}
/// Where a block of the bus is (0 flash, 1 SRAM, 2 system memory).
#[no_mangle]
pub extern "C" fn stm_emu_bus_block(bus: *const Bus, which: u32) -> *mut u8 {
    let bus = at!(bus);
    match which {
        0 => bus.flash,
        1 => bus.sram,
        _ => bus.rom,
    }
}
#[no_mangle]
pub extern "C" fn stm_emu_scs_new() -> *mut Scs {
    Box::into_raw(Box::new(Scs::new()))
}
#[no_mangle]
pub extern "C" fn stm_emu_scs_free(scs: *mut Scs) {
    // SAFETY: see `at!`.
    drop(unsafe { Box::from_raw(scs) });
}
#[no_mangle]
pub extern "C" fn stm_emu_scs_reset(scs: *const Scs) {
    at!(scs).reset();
}
#[no_mangle]
pub extern "C" fn stm_emu_scs_read(scs: *const Scs, offset: u32, size: u32) -> u32 {
    at!(scs).read(offset, size)
}
#[no_mangle]
pub extern "C" fn stm_emu_scs_peek(scs: *const Scs, offset: u32, size: u32) -> u32 {
    at!(scs).peek(offset, size)
}
#[no_mangle]
pub extern "C" fn stm_emu_scs_write(scs: *const Scs, offset: u32, value: u32, size: u32) {
    at!(scs).write(offset, value, size);
}
#[no_mangle]
pub extern "C" fn stm_emu_scs_read32(scs: *const Scs, offset: u32) -> u32 {
    at!(scs).read32(offset)
}
#[no_mangle]
pub extern "C" fn stm_emu_scs_write32(
    scs: *const Scs,
    offset: u32,
    value: u32,
    mask: u32,
    size: u32,
) {
    at!(scs).write32(offset, value, mask, size);
}
#[no_mangle]
pub extern "C" fn stm_emu_scs_tick(scs: *const Scs, cycles: f64) {
    at!(scs).tick(cycles);
}
#[no_mangle]
pub extern "C" fn stm_emu_scs_next_event(scs: *const Scs, now: f64) -> f64 {
    at!(scs).next_event(now)
}
#[no_mangle]
pub extern "C" fn stm_emu_scs_enable_swv(scs: *const Scs) {
    at!(scs).enable_swv();
}
#[no_mangle]
pub extern "C" fn stm_emu_scs_misc(scs: *const Scs, dwt: u32, offset: u32) -> u32 {
    at!(scs).kept(dwt != 0, offset)
}
#[no_mangle]
pub extern "C" fn stm_emu_nvic_reset(scs: *const Scs) {
    at!(scs).nvic.reset();
}
#[no_mangle]
pub extern "C" fn stm_emu_nvic_set_pri_group(scs: *const Scs, g: u32) {
    at!(scs).nvic.set_pri_group(g);
}
#[no_mangle]
pub extern "C" fn stm_emu_nvic_group_pri(scs: *const Scs, p: i32) -> i32 {
    at!(scs).nvic.group_pri(p)
}
#[no_mangle]
pub extern "C" fn stm_emu_nvic_set_pending(scs: *const Scs, irq: i32) {
    at!(scs).nvic.set_pending(irq);
}
#[no_mangle]
pub extern "C" fn stm_emu_nvic_clear_pending(scs: *const Scs, irq: i32) {
    at!(scs).nvic.clear_pending(irq);
}
#[no_mangle]
pub extern "C" fn stm_emu_nvic_set_line(scs: *const Scs, irq: i32, active: u32) {
    at!(scs).nvic.set_line(irq, active != 0);
}
#[no_mangle]
pub extern "C" fn stm_emu_nvic_set_pending_exc(scs: *const Scs, n: u32) {
    at!(scs).nvic.set_pending_exc(n as usize);
}
#[no_mangle]
pub extern "C" fn stm_emu_nvic_clear_pending_exc(scs: *const Scs, n: u32) {
    at!(scs).nvic.clear_pending_exc(n as usize);
}
#[no_mangle]
pub extern "C" fn stm_emu_nvic_set_enabled(scs: *const Scs, n: u32, on: u32) {
    at!(scs).nvic.set_enabled(n as usize, on != 0);
}
#[no_mangle]
pub extern "C" fn stm_emu_nvic_set_priority(scs: *const Scs, n: u32, p: u32) {
    at!(scs).nvic.set_priority(n as usize, p);
}
#[no_mangle]
pub extern "C" fn stm_emu_nvic_activate(scs: *const Scs, n: u32) {
    at!(scs).nvic.activate(n as usize);
}
#[no_mangle]
pub extern "C" fn stm_emu_nvic_deactivate(scs: *const Scs, n: u32) {
    at!(scs).nvic.deactivate(n as usize);
}
#[no_mangle]
pub extern "C" fn stm_emu_nvic_best_pending(scs: *const Scs, include_disabled: u32) -> u32 {
    at!(scs).nvic.best_pending(include_disabled != 0) as u32
}
#[no_mangle]
pub extern "C" fn stm_emu_nvic_any_external_pending(scs: *const Scs) -> u32 {
    u32::from(at!(scs).nvic.any_external_pending())
}
#[no_mangle]
pub extern "C" fn stm_emu_cpu_new(bus: *const Bus, scs: *const Scs) -> *mut Cpu {
    let cpu = Box::into_raw(Box::new(Cpu::new(bus, scs)));
    at!(bus).cycles.set(&at!(cpu).cycles);
    at!(bus).scs.set(scs);
    at!(scs).cpu.set(cpu);
    at!(scs).nvic.cpu.set(cpu);
    cpu
}
#[no_mangle]
pub extern "C" fn stm_emu_cpu_free(cpu: *mut Cpu) {
    // SAFETY: see `at!`.
    drop(unsafe { Box::from_raw(cpu) });
}
#[no_mangle]
pub extern "C" fn stm_emu_cpu_clear(cpu: *const Cpu) {
    at!(cpu).clear_state();
}
#[no_mangle]
pub extern "C" fn stm_emu_cpu_reset(cpu: *const Cpu) {
    at!(cpu).reset();
}
#[no_mangle]
pub extern "C" fn stm_emu_cpu_run(cpu: *const Cpu, end_cycles: f64, ignore_bp_once: u32) -> i32 {
    periph::native_reset();
    at!(cpu).run(end_cycles, ignore_bp_once != 0)
}
#[no_mangle]
pub extern "C" fn stm_emu_cpu_run_slices(
    cpu: *const Cpu,
    target: f64,
    slice: f64,
    limit: f64,
    ignore_bp_once: u32,
) -> i32 {
    periph::native_reset();
    at!(cpu).run_slices(target, slice, limit, ignore_bp_once != 0)
}
/// `machine._sync` for the SCS: its timers are brought to the core's cycle count `now`.
#[no_mangle]
pub extern "C" fn stm_emu_scs_sync(scs: *const Scs, now: f64) {
    at!(scs).sync_to(now);
}
#[no_mangle]
pub extern "C" fn stm_emu_cpu_step_one(cpu: *const Cpu) -> i32 {
    periph::native_reset();
    at!(cpu).step_one()
}
/// `cpu.step()`: one instruction; 1 when it ended in a fault (the caller raises it with `stm_emu_cpu_raise`).
#[no_mangle]
pub extern "C" fn stm_emu_cpu_step(cpu: *const Cpu) -> u32 {
    let cpu = at!(cpu);
    match cpu.step() {
        Ok(()) => 0,
        Err(fault) => {
            cpu.thrown.set(Some(fault));
            1
        }
    }
}
/// The fault the last `stm_emu_cpu_step` ended in, as the core takes it (`cpu.handleSignal`).
#[no_mangle]
pub extern "C" fn stm_emu_cpu_handle(cpu: *const Cpu) {
    let cpu = at!(cpu);
    if let Some(fault) = cpu.thrown.take() {
        cpu.handle_signal(fault);
    }
}
/// A bus error met outside a run, as the core takes it.
#[no_mangle]
pub extern "C" fn stm_emu_cpu_handle_bus(cpu: *const Cpu, addr: u32, ifetch: u32) {
    at!(cpu).handle_signal(Fault::Bus {
        addr,
        ifetch: ifetch != 0,
    });
}
#[no_mangle]
pub extern "C" fn stm_emu_cpu_check_exceptions(cpu: *const Cpu) -> u32 {
    u32::from(at!(cpu).check_exceptions())
}
#[no_mangle]
pub extern "C" fn stm_emu_cpu_exec_priority(cpu: *const Cpu) -> i32 {
    at!(cpu).exec_priority()
}
#[no_mangle]
pub extern "C" fn stm_emu_cpu_apsr(cpu: *const Cpu) -> u32 {
    at!(cpu).apsr()
}
#[no_mangle]
pub extern "C" fn stm_emu_cpu_xpsr(cpu: *const Cpu) -> u32 {
    at!(cpu).xpsr()
}
#[no_mangle]
pub extern "C" fn stm_emu_cpu_set_apsr(cpu: *const Cpu, v: u32) {
    at!(cpu).set_apsr_nzcvq(v);
}
/// MSP (`which` 0) or PSP (1).
#[no_mangle]
pub extern "C" fn stm_emu_cpu_sp(cpu: *const Cpu, which: u32) -> u32 {
    let cpu = at!(cpu);
    if which == 0 {
        cpu.get_msp()
    } else {
        cpu.get_psp()
    }
}
#[no_mangle]
pub extern "C" fn stm_emu_cpu_set_sp(cpu: *const Cpu, which: u32, v: u32) {
    let cpu = at!(cpu);
    if which == 0 {
        cpu.set_msp(v);
    } else {
        cpu.set_psp(v);
    }
}
/// The breakpoints of the next run: cleared (`addr` given with `add` 0), then added one by one.
#[no_mangle]
pub extern "C" fn stm_emu_cpu_breakpoint(cpu: *const Cpu, add: u32, addr: u32) {
    let cpu = at!(cpu);
    let mut set = cpu.breakpoints.borrow_mut();
    if add == 0 {
        set.clear();
    } else {
        set.insert(addr);
    }
}
#[no_mangle]
pub extern "C" fn stm_emu_cpu_raise(
    cpu: *const Cpu,
    exc: u32,
    bits: u32,
    addr: u32,
    has_addr: u32,
) {
    at!(cpu).raise_fault(exc, bits, (has_addr != 0).then_some(addr));
}
/// A fault met inside an import: a bus error (`kind` 0; `flags` 1 for an instruction fetch) or a fault a device
/// raised (`kind` 1; `flags` 1 when it has an address).
#[no_mangle]
pub extern "C" fn stm_emu_fault(kind: u32, exc: u32, bits: u32, addr: u32, flags: u32) {
    host::set_fault(if kind == 0 {
        Fault::Bus {
            addr,
            ifetch: flags != 0,
        }
    } else {
        Fault::Core {
            exc,
            bits,
            addr: (flags != 0).then_some(addr),
        }
    });
}

/// Where the fields of the state are, for the JavaScript classes: `{cpu: {name: [offset, type, count]}, scs, nvic}`
/// with `nvic` counted from the start of the `Scs`. Types: i32, u32, f64, u8, i16, bool (an i32 that is 0 or 1).
pub fn layout() -> Value {
    json!({"cpu": cpu::layout(), "scs": scs::layout(), "nvic": scs::nvic_layout()})
}
/// One of this module's functions by name (`src/rust-core.js` `rustTable`).
pub fn call(name: &str, _args: &[Value]) -> Option<Result<Value, String>> {
    match name {
        "emu_layout" => Some(Ok(layout())),
        // The names the peripheral models and their JavaScript classes tell each other by number.
        "emu_periph_names" => Some(Ok(json!(periph::NAMES))),
        // `PERIPHERAL_BUS` of rcc.js: [name, bus] in the order of the enable registers.
        "emu_peripheral_bus" => Some(Ok(json!(stm32::rcc::peripheral_bus()))),
        // The triggers the DAC and ADC models select by number, as the names the chip calls them.
        "emu_stm32_tables" => Some(Ok(json!({
            "dacTsel": stm32::dac::TSEL,
            "adcExtsel": stm32::adc::EXTSEL, "adcJextsel": stm32::adc::JEXTSEL,
            "adcExtselF1": stm32::adc::EXTSEL_F1, "adcJextselF1": stm32::adc::JEXTSEL_F1,
        }))),
        _ => None,
    }
}
