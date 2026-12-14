//! The RA6E1 chip's own blocks: the `RegisterFile`, `System`, `Icu` and `Ports` classes of `src/emu/ra6e1/soc.js`
//! before the move (RA6E1 User's Manual 8 Clock Generation Circuit, 13 ICU, 19 I/O Ports; offsets from R7FA6E10F.h).
//!
//! - [`RegFile`]: a byte-addressed block that keeps what software writes (MSTP, SRAM, BUS, CPSCU, DEBUG, PSCU), with
//!   the two that answer one register as 0 (FCACHE FCACHEIV, the C-cache's CCAFCT: done at once).
//! - [`System`]: clock generation, the reset status registers (they survive a reset of the block: the flags say why the
//!   MCU restarted) and the registers the low power model answers.
//! - [`Icu`]: IRQ pin detection, the event links IELSRn with their IR flag, the non-maskable sources.
//! - [`Ports`]: PCNTR1-4, PmnPFS and PWPR over one pin state per port bit.
//!
//! What stays with the JavaScript classes: the texts of pin names, the object a pin's state is published as, and
//! everything of the other models (the low power model, the DTC, what a peripheral drives on a pin).

use crate::emu::periph::{soc, Model, Regs};
use std::cell::Cell;

/// Little-endian bytes of any access size.
struct Bytes(Vec<Cell<u8>>);
impl Bytes {
    fn new(size: usize) -> Bytes {
        Bytes((0..size).map(|_| Cell::new(0)).collect())
    }
    fn clear(&self) {
        for b in &self.0 {
            b.set(0);
        }
    }
    /// A read past the end gives 0 for the bytes that are not there.
    fn get(&self, off: u32, size: u32) -> u32 {
        (0..size).fold(0, |v, i| {
            v | (u32::from(self.0.get((off + i) as usize).map_or(0, Cell::get)) << (8 * i))
        })
    }
    fn put(&self, off: u32, v: u32, size: u32) {
        for i in 0..size {
            if let Some(b) = self.0.get((off + i) as usize) {
                b.set((v >> (8 * i)) as u8);
            }
        }
    }
}
fn size_mask(size: u32) -> u32 {
    match size {
        4 => 0xffff_ffff,
        2 => 0xffff,
        _ => 0xff,
    }
}

// ------------------------------------------------------------------------------------------------ register file
/// A block that keeps what is written. `call(0, size, variant)` sets it up: variant 1 answers offset 0x104 as 0
/// (FCACHE), 2 answers offset 0x4 as 0 (the C-cache). `call(1, off, value, size)` adds a reset value.
pub struct RegFile {
    regs: Regs,
    bytes: std::cell::RefCell<Bytes>,
    variant: Cell<u32>,
    reset_values: std::cell::RefCell<Vec<(u32, u32, u32)>>,
}
impl Default for RegFile {
    fn default() -> Self {
        Self::new()
    }
}
impl RegFile {
    pub fn new() -> RegFile {
        RegFile {
            regs: Regs::new(4),
            bytes: std::cell::RefCell::new(Bytes::new(0)),
            variant: Cell::new(0),
            reset_values: std::cell::RefCell::new(Vec::new()),
        }
    }
    fn zero_at(&self) -> Option<u32> {
        match self.variant.get() {
            1 => Some(0x104),
            2 => Some(0x4),
            _ => None,
        }
    }
}
impl Model for RegFile {
    fn regs(&self) -> &Regs {
        &self.regs
    }
    fn reset(&self) {
        let bytes = self.bytes.borrow();
        bytes.clear();
        for (off, v, size) in self.reset_values.borrow().iter() {
            bytes.put(*off, *v, *size);
        }
    }
    fn read_reg(&self, off: u32, size: u32, _shift: u32) -> u32 {
        if self.zero_at() == Some(off) {
            return 0;
        }
        self.bytes.borrow().get(off, size)
    }
    fn write_reg(&self, off: u32, v: u32, _mask: u32, size: u32) {
        self.bytes.borrow().put(off, v, size);
    }
    /// 0 set up (size, variant); 1 a reset value (off, value, size); 2 `get(off, size)`; 3 `put(off, value, size)`.
    fn call(&self, method: u32, a: f64, b: f64, c: f64) -> f64 {
        match method {
            0 => {
                *self.bytes.borrow_mut() = Bytes::new(a as usize);
                self.variant.set(b as u32);
                0.0
            }
            1 => {
                self.reset_values
                    .borrow_mut()
                    .push((a as u32, b as u32, c as u32));
                0.0
            }
            2 => f64::from(self.bytes.borrow().get(a as u32, b as u32)),
            _ => {
                self.bytes.borrow().put(a as u32, b as u32, c as u32);
                0.0
            }
        }
    }
}

// ------------------------------------------------------------------------------------------------------ system
/// `soc.setClock(this.clocks())`.
const SYS_FACE_CLOCKS: u32 = 0;
/// `soc.options.hocoHz ?? 20e6` and `soc.options.mainOscHz ?? 24e6`.
const SYS_FACE_HOCO: u32 = 1;
const SYS_FACE_MAIN: u32 = 2;
/// `soc.lpm.read(off, size)`: a = off, b = size; NaN when the low power model has nothing there.
const SYS_FACE_LPM_READ: u32 = 3;
/// `soc.lpm.write(off, size, value)`: a = off * 8 + size, b = value.
const SYS_FACE_LPM_WRITE: u32 = 4;

const SYSTEM_SIZE: usize = 0x700;
/// offset, value, size: MSTPCRA, SCKDIVCR (every clock /16), SCKDIVCR2, SCKSCR (MOCO), PLLCCR, PLLCR (stopped), MOSCCR
/// (stopped), HOCOCR and MOCOCR (running), SOSCCR (stopped), LOCOCR (running), FWEPROR (flash P/E disabled).
const SYSTEM_RESET: [(u32, u32, u32); 12] = [
    (0x1c, 0xffbf_ffff, 4),
    (0x20, 0x4404_4444, 4),
    (0x24, 0x44, 1),
    (0x26, 0x01, 1),
    (0x28, 0x1300, 2),
    (0x2a, 0x01, 1),
    (0x32, 0x01, 1),
    (0x36, 0x00, 1),
    (0x38, 0x00, 1),
    (0x480, 0x01, 1),
    (0x490, 0x00, 1),
    (0x416, 0x02, 1),
];
pub struct System {
    regs: Regs,
    bytes: Bytes,
    /// RSTSR0 (PORF b0, DPSRSTF b7), RSTSR1 (IWDTRF b0, WDTRF b1, SWRF b2), RSTSR2 (CWSF b0). Power-on: PORF.
    rstsr0: Cell<u32>,
    rstsr1: Cell<u32>,
    rstsr2: Cell<u32>,
}
impl Default for System {
    fn default() -> Self {
        Self::new()
    }
}
impl System {
    pub fn new() -> System {
        System {
            regs: Regs::new(4),
            bytes: Bytes::new(SYSTEM_SIZE),
            rstsr0: Cell::new(0x01),
            rstsr1: Cell::new(0),
            rstsr2: Cell::new(0),
        }
    }
    fn get(&self, off: u32, size: u32) -> u32 {
        self.bytes.get(off, size)
    }
    /// OSCSF: HOCOSF(0), MOSCSF(3), PLLSF(5), PLL2SF(6) follow the oscillators' stop bits (stabilised at once).
    fn oscsf(&self) -> u32 {
        let mut v = 0;
        if self.get(0x36, 1) & 1 == 0 {
            v |= 1;
        }
        if self.get(0x32, 1) & 1 == 0 {
            v |= 1 << 3;
        }
        if self.get(0x2a, 1) & 1 == 0 {
            v |= 1 << 5;
        }
        if self.get(0x4a, 1) & 1 == 0 && self.get(0x48, 2) != 0 {
            v |= 1 << 6;
        }
        v
    }
    fn source_hz(&self, sel: u32) -> f64 {
        match sel {
            0 => soc::face(SYS_FACE_HOCO, 0.0, 0.0),
            1 => 8e6,
            2 | 4 => 32768.0,
            3 => soc::face(SYS_FACE_MAIN, 0.0, 0.0),
            5 => {
                // PLLCCR type 1: PLIDIV[1:0] /1,/2,/3; PLSRCSEL bit 4; PLLMUL[13:8] = mul * 2 - 1.
                let c = self.get(0x28, 2);
                let div = [1.0, 2.0, 3.0, 1.0][(c & 3) as usize];
                let src = if (c >> 4) & 1 != 0 {
                    soc::face(SYS_FACE_HOCO, 0.0, 0.0)
                } else {
                    soc::face(SYS_FACE_MAIN, 0.0, 0.0)
                };
                src / div * (f64::from(((c >> 8) & 0x3f) + 1) / 2.0)
            }
            _ => 8e6,
        }
    }
    /// The clock at `shift` of SCKDIVCR: PCLKD 0, PCLKC 4, PCLKB 8, PCLKA 12, BCLK 16, ICLK 24, FCLK 28.
    fn clock(&self, shift: u32) -> f64 {
        let base = self.source_hz(self.get(0x26, 1) & 7);
        base / f64::from(1u32 << ((self.get(0x20, 4) >> shift) & 7))
    }
    fn reset_status_read(&self, off: u32, size: u32) -> Option<u32> {
        let (r0, r1, r2) = (self.rstsr0.get(), self.rstsr1.get(), self.rstsr2.get());
        match (off, size) {
            (0xc0, 1) => Some(r1 & 0xff),
            (0xc0, 2) => Some(r1),
            (0xc0, _) => Some((self.get(0xc0, 4) & 0xffff_0000) | r1),
            (0xc1, 1) => Some(r1 >> 8),
            (0x410, 1) => Some(r0),
            (0x410, 2) => Some(r0 | (r2 << 8)),
            (0x411, 1) => Some(r2),
            _ => None,
        }
    }
    /// Flags clear by writing 0 (1 leaves them); CWSF is set by writing 1.
    fn reset_status_write(&self, off: u32, size: u32, v: u32) {
        match off {
            0xc0 => self.rstsr1.set(
                self.rstsr1.get()
                    & if size == 1 {
                        (v & 0xff) | 0xff00
                    } else {
                        v & 0xffff
                    },
            ),
            0xc1 if size == 1 => self
                .rstsr1
                .set(self.rstsr1.get() & (((v & 0xff) << 8) | 0xff)),
            0x410 => {
                self.rstsr0.set(self.rstsr0.get() & v & 0xff);
                if size >= 2 {
                    self.rstsr2.set(self.rstsr2.get() | ((v >> 8) & 1));
                }
            }
            0x411 if size == 1 => self.rstsr2.set(self.rstsr2.get() | (v & 1)),
            _ => {}
        }
    }
}
impl Model for System {
    fn regs(&self) -> &Regs {
        &self.regs
    }
    /// The reset status registers stay: they are the chip's, not the block's.
    fn reset(&self) {
        self.bytes.clear();
        for (off, v, size) in SYSTEM_RESET {
            self.bytes.put(off, v, size);
        }
    }
    fn read_reg(&self, off: u32, size: u32, _shift: u32) -> u32 {
        if size == 1 {
            match off {
                0x3c => return self.oscsf(),
                // USBCKCR: the USB clock switch is ready (USBCKSRDY) as soon as it is requested (USBCKSREQ, b6).
                0x74 => {
                    let v = self.get(0x74, 1);
                    return (v & 0x7f) | if v & 0x40 != 0 { 0x80 } else { 0 };
                }
                // OPCMTSF / SOPCMTSF: done.
                0xa0 | 0xaa => return self.get(off, 1) & !0x10,
                _ => {}
            }
        }
        // The Deep Software Standby registers (0x400-0x40C) live in the low power model: a reset keeps them.
        if off + size > 0x400 && off <= 0x40c {
            let lpm = soc::face(SYS_FACE_LPM_READ, f64::from(off), f64::from(size));
            if !lpm.is_nan() {
                return lpm as u32;
            }
        }
        self.reset_status_read(off, size)
            .unwrap_or_else(|| self.get(off, size))
    }
    fn write_reg(&self, off: u32, v: u32, _mask: u32, size: u32) {
        self.bytes.put(off, v, size);
        if matches!(off, 0x20 | 0x26 | 0x28 | 0x2a | 0x36) {
            soc::face(SYS_FACE_CLOCKS, 0.0, 0.0);
        }
        self.reset_status_write(off, size, v);
        // The low power model hears of SBYCR (0x0C: a mode was set) and of its own registers.
        if (off <= 0x0d && off + size > 0x0c) || (off + size > 0x400 && off <= 0x40c) {
            soc::face(SYS_FACE_LPM_WRITE, f64::from(off * 8 + size), f64::from(v));
        }
        // USBCKCR: USBCKSRDY (b7) is read only.
        if off == 0x74 && size == 1 {
            self.bytes.put(0x74, v & 0x7f, 1);
        }
    }
    /// 0 `get(off, size)`; 1 `put(off, value, size)`; 2 `oscsf()`; 3 the clock at shift `a` of SCKDIVCR;
    /// 4 `sourceHz(a)`; 5 RSTSRa; 6 RSTSRa = b.
    fn call(&self, method: u32, a: f64, b: f64, c: f64) -> f64 {
        let rst = |n: u32| match n {
            0 => &self.rstsr0,
            1 => &self.rstsr1,
            _ => &self.rstsr2,
        };
        match method {
            0 => f64::from(self.get(a as u32, b as u32)),
            1 => {
                self.bytes.put(a as u32, b as u32, c as u32);
                0.0
            }
            2 => f64::from(self.oscsf()),
            3 => self.clock(a as u32),
            4 => self.source_hz(a as u32),
            5 => f64::from(rst(a as u32).get()),
            _ => {
                // As the JavaScript numbers were: a 32-bit value of either sign.
                rst(a as u32).set(b as i64 as u32);
                0.0
            }
        }
    }
}

// --------------------------------------------------------------------------------------------------------- ICU
/// `soc.listenersChanged()`.
const ICU_FACE_LISTENERS: u32 = 0;
/// The core's NMI exception is pended.
const ICU_FACE_PEND_NMI: u32 = 1;
/// `soc.dtc.enabled()`.
const ICU_FACE_DTC_ENABLED: u32 = 2;
/// `soc.dtc.activate(a)`: bit 0 the CPU gets the request, bit 1 DTCE is cleared.
const ICU_FACE_DTC_ACTIVATE: u32 = 3;
/// `soc.raiseEvent(a)`.
const ICU_FACE_RAISE: u32 = 4;

const ICU_SIZE: usize = 0x500;
const IELSR: u32 = 0x300;
const SLOTS: u32 = 96;
pub struct Icu {
    regs: Regs,
    bytes: Bytes,
    nmisr: Cell<u32>,
}
impl Default for Icu {
    fn default() -> Self {
        Self::new()
    }
}
impl Icu {
    pub fn new() -> Icu {
        Icu {
            regs: Regs::new(4),
            bytes: Bytes::new(ICU_SIZE),
            nmisr: Cell::new(0),
        }
    }
    fn ielsr(&self, n: u32) -> u32 {
        self.bytes.get(IELSR + n * 4, 4)
    }
    /// The NVIC line of slot `n` follows its IR flag (bit 16).
    fn update_line(&self, n: u32) {
        soc::irq_number(n, "ICU", self.ielsr(n) & 0x10000 != 0);
    }
    fn linked(&self, event: u32) -> bool {
        (0..SLOTS).any(|n| self.ielsr(n) & 0x1ff == event)
    }
    /// An ELC event: IR in every slot linked to it. A slot with DTCE (b24) hands the event to the DTC first: the CPU
    /// gets it only when the DTC passes it on, and an end of the transfer clears DTCE.
    fn raise(&self, event: u32) {
        for n in 0..SLOTS {
            let mut v = self.ielsr(n);
            if v & 0x1ff != event {
                continue;
            }
            if v & 0x0100_0000 != 0 && soc::face(ICU_FACE_DTC_ENABLED, 0.0, 0.0) != 0.0 {
                let r = soc::face(ICU_FACE_DTC_ACTIVATE, f64::from(n), 0.0) as u32;
                v = self.ielsr(n);
                if r & 2 != 0 {
                    v &= !0x0100_0000;
                }
                if r & 1 == 0 {
                    self.bytes.put(IELSR + n * 4, v, 4);
                    continue;
                }
            }
            self.bytes.put(IELSR + n * 4, v | 0x10000, 4);
            self.update_line(n);
        }
    }
    fn nmi(&self, bit: u32) {
        self.nmisr.set(self.nmisr.get() | (1 << bit));
        if self.bytes.get(0x120, 2) & (1 << bit) != 0 {
            soc::face(ICU_FACE_PEND_NMI, 0.0, 0.0);
        }
    }
}
impl Model for Icu {
    fn regs(&self) -> &Regs {
        &self.regs
    }
    fn reset(&self) {
        self.bytes.clear();
        self.nmisr.set(0);
    }
    fn read_reg(&self, off: u32, size: u32, _shift: u32) -> u32 {
        if off == 0x140 {
            return self.nmisr.get();
        }
        self.bytes.get(off, size)
    }
    fn write_reg(&self, off: u32, v: u32, _mask: u32, size: u32) {
        let before = self.bytes.get(off, size);
        self.bytes.put(off, v, size);
        if (IELSR..0x480).contains(&off) {
            self.update_line((off - IELSR) >> 2);
        }
        // DELSRn (0x280 + 4n): the DMAC channel's activation event.
        if (0x280..0x2a0).contains(&off) {
            soc::face(ICU_FACE_LISTENERS, 0.0, 0.0);
        }
        // NMIER: bits can only be set. A source whose status is already set requests the NMI when it is enabled.
        if off == 0x120 {
            let en = (before | v) & 0xffff;
            self.bytes.put(0x120, en, 2);
            if self.nmisr.get() & en & !before != 0 {
                soc::face(ICU_FACE_PEND_NMI, 0.0, 0.0);
            }
        }
        // NMICLR: writing 1 clears the status bit.
        if off == 0x130 {
            self.nmisr.set(self.nmisr.get() & !v & 0xffff);
            self.bytes.put(0x130, 0, 2);
        }
    }
    /// 0 `get(off, size)`; 1 `put(off, value, size)`; 2 `ielsr(a)`; 3 `linked(a)`; 4 `raise(a)`; 5 `nmi(a)`;
    /// 6 NMISR; 7 an edge on the pin of IRQ channel `a` to level `b`; 8 `updateLine(a)`; 9 NMISR = a.
    fn call(&self, method: u32, a: f64, b: f64, c: f64) -> f64 {
        match method {
            0 => f64::from(self.bytes.get(a as u32, b as u32)),
            1 => {
                self.bytes.put(a as u32, b as u32, c as u32);
                0.0
            }
            2 => f64::from(self.ielsr(a as u32)),
            3 => f64::from(u8::from(self.linked(a as u32))),
            4 => {
                self.raise(a as u32);
                0.0
            }
            5 => {
                self.nmi(a as u32);
                0.0
            }
            6 => f64::from(self.nmisr.get()),
            7 => {
                // IRQMD: 0 falling, 1 rising, 2 both, 3 low level.
                let (channel, level) = (a as u32, b as u32);
                let mode = self.bytes.get(channel, 1) & 3;
                if matches!((mode, level), (0, 0) | (1, 1) | (2, _) | (3, 0)) {
                    soc::face(ICU_FACE_RAISE, f64::from(1 + channel), 0.0);
                }
                0.0
            }
            8 => {
                self.update_line(a as u32);
                0.0
            }
            _ => {
                self.nmisr.set(a as u32);
                0.0
            }
        }
    }
}

// ------------------------------------------------------------------------------------------------------- ports
/// The pins of `mask` on port `a` are published (`soc.pinState` with the state the class builds; not while the low
/// power model holds the pins).
const PORT_FACE_PUBLISH: u32 = 0;
/// `soc.digitalIn(pin)` for pin a = port * 16 + bit: NaN when the circuit has no level for it.
const PORT_FACE_DIGITAL_IN: u32 = 1;
/// `soc.peripheralOutput(pin, psel)` for pin a and PSEL b: the voltage it drives, NaN when it drives nothing. The
/// class keeps the answer for [`PORT_FACE_OUTPUT_OD`] and for the state it builds.
const PORT_FACE_OUTPUT: u32 = 2;
/// Whether the output just asked for is open drain.
const PORT_FACE_OUTPUT_OD: u32 = 3;
/// `soc.beforeInputRead()`.
const PORT_FACE_BEFORE_READ: u32 = 4;
/// An input pin a changed to level b & 1; b & 2: the pin is an IRQ input (ISEL), so the ICU sees the edge.
const PORT_FACE_EDGE: u32 = 5;

const PORT_COUNT: u32 = 15;
const PFS_BASE: u32 = 0x800;
const PWPR: u32 = 0xd03;
/// Mode of a pin's electrical state.
const MODE_INPUT: u32 = 0;
const MODE_INPUT_PULLUP: u32 = 1;
const MODE_ANALOG: u32 = 2;
const MODE_OUTPUT: u32 = 3;
#[derive(Clone, Copy)]
struct PinState {
    mode: u32,
    value: f64,
    open_drain: bool,
    pull: u32,
}
pub struct Ports {
    regs: Regs,
    pfs: Vec<Cell<u32>>,
    inputs: Vec<Cell<u32>>,
    pwpr: Cell<u32>,
    /// The state `call(10)` worked out, for the class to read.
    last: Cell<PinState>,
}
impl Default for Ports {
    fn default() -> Self {
        Self::new()
    }
}
/// Renesas places the halves of a 32-bit register in "big-endian lanes": the 16-bit register at +0 is bits 31:16.
/// A half-word that starts at the last byte of the word has no lane of its own; the shift wraps as it did in the
/// JavaScript model (a count of -8 is 24 there).
fn lane_shift(off: u32, size: u32) -> u32 {
    (((4i32 - (off & 3) as i32 - size as i32) * 8) & 31) as u32
}
fn lane(word: u32, off: u32, size: u32) -> u32 {
    if size == 4 {
        return word;
    }
    (word >> lane_shift(off, size)) & size_mask(size)
}
fn put_lane(word: u32, off: u32, size: u32, v: u32) -> u32 {
    if size == 4 {
        return v;
    }
    let shift = lane_shift(off, size);
    let mask = size_mask(size) << shift;
    (word & !mask) | ((v << shift) & mask)
}
impl Ports {
    pub fn new() -> Ports {
        Ports {
            regs: Regs::new(4),
            pfs: (0..PORT_COUNT * 16).map(|_| Cell::new(0)).collect(),
            inputs: (0..PORT_COUNT).map(|_| Cell::new(0)).collect(),
            pwpr: Cell::new(0x80),
            last: Cell::new(PinState {
                mode: MODE_INPUT,
                value: 0.0,
                open_drain: false,
                pull: 0,
            }),
        }
    }
    fn word(&self, port: u32, n: u32) -> u32 {
        self.pfs.get((port * 16 + n) as usize).map_or(0, Cell::get)
    }
    /// Bit `bit_no` of the sixteen pins of a port as one word.
    fn bits(&self, port: u32, bit_no: u32) -> u32 {
        (0..16).fold(0, |v, n| v | (((self.word(port, n) >> bit_no) & 1) << n))
    }
    fn set_bits(&self, port: u32, bit_no: u32, value: u32, mask: u32) {
        if port >= PORT_COUNT {
            return;
        }
        let mut changed = 0;
        for n in 0..16 {
            if mask & (1 << n) == 0 {
                continue;
            }
            let cell = &self.pfs[(port * 16 + n) as usize];
            let old = cell.get();
            let v = (old & !(1 << bit_no)) | (((value >> n) & 1) << bit_no);
            if v != old {
                cell.set(v);
                changed |= 1 << n;
            }
        }
        if changed != 0 {
            soc::face(PORT_FACE_PUBLISH, f64::from(port), f64::from(changed));
        }
    }
    /// Electrical description of a pin for the circuit.
    fn state(&self, port: u32, n: u32) -> PinState {
        let w = self.word(port, n);
        let (podr, pdr, pcr, ncodr) = (w & 1, (w >> 2) & 1, (w >> 4) & 1, (w >> 6) & 1);
        let (asel, pmr, psel) = ((w >> 15) & 1, (w >> 16) & 1, (w >> 24) & 31);
        let input = PinState {
            mode: if pcr != 0 {
                MODE_INPUT_PULLUP
            } else {
                MODE_INPUT
            },
            value: 0.0,
            open_drain: false,
            pull: pcr,
        };
        if asel != 0 {
            return PinState {
                mode: MODE_ANALOG,
                ..input
            };
        }
        if pmr != 0 {
            let value = soc::face(PORT_FACE_OUTPUT, f64::from(port * 16 + n), f64::from(psel));
            if value.is_nan() {
                return input;
            }
            let od = soc::face(PORT_FACE_OUTPUT_OD, 0.0, 0.0) != 0.0;
            return PinState {
                mode: MODE_OUTPUT,
                value,
                open_drain: ncodr != 0 || od,
                pull: pcr,
            };
        }
        if pdr != 0 {
            return PinState {
                mode: MODE_OUTPUT,
                value: if podr != 0 { 3.3 } else { 0.0 },
                open_drain: ncodr != 0,
                pull: pcr,
            };
        }
        input
    }
    fn input_bit(&self, port: u32, n: u32) -> u32 {
        let w = self.word(port, n);
        if (w >> 15) & 1 != 0 {
            return 0;
        }
        let level = soc::face(PORT_FACE_DIGITAL_IN, f64::from(port * 16 + n), 0.0);
        if !level.is_nan() {
            return level as u32;
        }
        let s = self.state(port, n);
        if s.mode == MODE_OUTPUT && !(s.open_drain && s.value > 0.0) {
            return u32::from(s.value > 1.65);
        }
        (w >> 4) & 1
    }
    fn pidr(&self, port: u32) -> u32 {
        soc::face(PORT_FACE_BEFORE_READ, 0.0, 0.0);
        (0..16).fold(0, |v, n| v | (self.input_bit(port, n) << n))
    }
    fn port_word(&self, port: u32, reg: u32) -> u32 {
        match reg {
            0 => (self.bits(port, 0) << 16) | self.bits(port, 2), // PCNTR1: PODR | PDR
            4 => self.pidr(port),                                 // PCNTR2: EIDR (0) | PIDR
            _ => 0,                                               // PCNTR3 / PCNTR4 are write-only
        }
    }
    fn write_port(&self, port: u32, reg: u32, word: u32, mask: u32) {
        if reg == 0 {
            if mask & 0xffff != 0 {
                self.set_bits(port, 2, word & 0xffff, mask & 0xffff);
            }
            if mask >> 16 != 0 {
                self.set_bits(port, 0, word >> 16, mask >> 16);
            }
            return;
        }
        if reg == 8 {
            // PCNTR3: POSR (15:0) sets, PORR (31:16) clears PODR.
            let (set, clear) = (word & mask & 0xffff, ((word & mask) >> 16) & 0xffff);
            if set != 0 {
                self.set_bits(port, 0, 0xffff, set);
            }
            if clear != 0 {
                self.set_bits(port, 0, 0, clear);
            }
        }
    }
    fn pfs_index(off: u32) -> Option<u32> {
        (PFS_BASE..PFS_BASE + PORT_COUNT * 0x40)
            .contains(&off)
            .then(|| (off - PFS_BASE) >> 2)
    }
    fn publish_all(&self) {
        for port in 0..PORT_COUNT {
            soc::face(PORT_FACE_PUBLISH, f64::from(port), f64::from(0xffffu32));
        }
    }
    /// After the circuit is solved again: input edges go to the chip (and, for IRQ pins, to the ICU).
    fn refresh_inputs(&self) {
        for port in 0..PORT_COUNT {
            let now = (0..16).fold(0, |v, n| v | (self.input_bit(port, n) << n));
            let cell = &self.inputs[port as usize];
            let changed = now ^ cell.get();
            cell.set(now);
            if changed == 0 {
                continue;
            }
            for n in 0..16 {
                if changed & (1 << n) == 0 {
                    continue;
                }
                let isel = (self.word(port, n) >> 14) & 1;
                soc::face(
                    PORT_FACE_EDGE,
                    f64::from(port * 16 + n),
                    f64::from(((now >> n) & 1) | (isel << 1)),
                );
            }
        }
    }
}
impl Model for Ports {
    fn regs(&self) -> &Regs {
        &self.regs
    }
    fn reset(&self) {
        for c in self.pfs.iter().chain(&self.inputs) {
            c.set(0);
        }
        self.pwpr.set(0x80);
        // After reset the SWD pins P108 (SWDIO) and P300 (SWCLK) are peripheral pins (PSEL 0, PMR 1) with pull-ups.
        for (port, bit) in [(1u32, 8u32), (3, 0)] {
            self.pfs[(port * 16 + bit) as usize].set((1 << 16) | (1 << 4));
        }
        self.publish_all();
    }
    fn read_reg(&self, off: u32, size: u32, _shift: u32) -> u32 {
        if off < 0x200 {
            return lane(self.port_word(off >> 5, off & 0x1c), off, size);
        }
        if let Some(i) = Self::pfs_index(off) {
            // PIDR (bit 1) is the pin level.
            let word = (self.pfs[i as usize].get() & !2) | (self.input_bit(i >> 4, i & 15) << 1);
            return lane(word, off, size);
        }
        if off == PWPR && size == 1 {
            return self.pwpr.get();
        }
        0
    }
    fn write_reg(&self, off: u32, v: u32, _mask: u32, size: u32) {
        if off < 0x200 {
            let (word, mask) = (
                put_lane(0, off, size, v),
                put_lane(0, off, size, 0xffff_ffff),
            );
            self.write_port(off >> 5, off & 0x1c, word, mask);
            return;
        }
        if let Some(i) = Self::pfs_index(off) {
            // PFSWE in PWPR must be set (B0WI cleared first), as on hardware.
            if self.pwpr.get() & 0x40 == 0 {
                return;
            }
            let cell = &self.pfs[i as usize];
            let old = cell.get();
            let word = put_lane(old, off, size, v) & 0x1f01_fcf5;
            if word == old {
                return;
            }
            cell.set(word);
            soc::face(
                PORT_FACE_PUBLISH,
                f64::from(i >> 4),
                f64::from(1u32 << (i & 15)),
            );
            return;
        }
        if off == PWPR && size == 1 {
            // B0WI (bit 7) must be 0 to change PFSWE (bit 6).
            let p = self.pwpr.get();
            self.pwpr.set(if p & 0x80 == 0 {
                v & 0xc0
            } else {
                (v & 0x80) | (p & 0x40)
            });
        }
    }
    /// 0 the PFS word of pin (port a, bit b); 1 `bits(a, b)`; 2 `setBits(a, b, c)` on every pin; 3 `pidr(a)`;
    /// 4 `inputBit(a, b)`; 5 `refreshInputs()`; 6 PWPR; 7 the inputs last seen on port a; 8 `publishAll()`;
    /// 9 `peek(off, size)`; 10 the state of pin (a, b): its mode, then 11 its voltage and 12 open drain | pull << 1.
    fn call(&self, method: u32, a: f64, b: f64, c: f64) -> f64 {
        let (x, y) = (a as u32, b as u32);
        match method {
            0 => f64::from(self.word(x, y)),
            1 => f64::from(self.bits(x, y)),
            2 => {
                self.set_bits(x, y, c as u32, 0xffff);
                0.0
            }
            3 => f64::from(self.pidr(x)),
            4 => f64::from(self.input_bit(x, y)),
            5 => {
                self.refresh_inputs();
                0.0
            }
            6 => f64::from(self.pwpr.get()),
            7 => f64::from(self.inputs.get(x as usize).map_or(0, Cell::get)),
            8 => {
                self.publish_all();
                0.0
            }
            9 => f64::from(if let Some(i) = Self::pfs_index(x) {
                lane(self.pfs[i as usize].get(), x, y)
            } else if x < 0x200 && x & 0x1c == 0 {
                lane(self.port_word(x >> 5, 0), x, y)
            } else {
                0
            }),
            10 => {
                let s = self.state(x, y);
                self.last.set(s);
                f64::from(s.mode)
            }
            11 => self.last.get().value,
            _ => {
                let s = self.last.get();
                f64::from(u32::from(s.open_drain) | (s.pull << 1))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_halves_of_a_port_register_are_big_endian_lanes() {
        // The 16-bit register at +0 is bits 31:16, the one at +2 bits 15:0; a byte at +3 is bits 7:0.
        assert_eq!(lane(0x1234_5678, 0, 2), 0x1234);
        assert_eq!(lane(0x1234_5678, 2, 2), 0x5678);
        assert_eq!(lane(0x1234_5678, 3, 1), 0x78);
        assert_eq!(lane(0x1234_5678, 0, 1), 0x12);
        assert_eq!(put_lane(0, 2, 2, 0xffff_ffff), 0x0000_ffff);
        assert_eq!(put_lane(0x1234_5678, 3, 1, 0xab), 0x1234_56ab);
        // A half-word across the end of the word: the wrapped shift of the JavaScript model.
        assert_eq!(lane(0x1234_5678, 3, 2), 0x12);
    }
    #[test]
    fn bytes_are_little_endian_and_a_read_past_the_end_is_zero() {
        let b = Bytes::new(4);
        b.put(0, 0x1122_3344, 4);
        assert_eq!(
            [b.get(0, 1), b.get(1, 2), b.get(2, 4)],
            [0x44, 0x2233, 0x1122]
        );
    }
    #[test]
    fn the_reset_status_flags_clear_by_writing_zero() {
        let s = System::new();
        s.rstsr1.set(0x7);
        s.reset_status_write(0xc0, 1, 0xfd);
        assert_eq!(s.rstsr1.get(), 0x5);
        s.reset_status_write(0x410, 2, 0x0100);
        assert_eq!([s.rstsr0.get(), s.rstsr2.get()], [0, 1]);
        assert_eq!(s.reset_status_read(0x410, 2), Some(0x0100));
    }
}
