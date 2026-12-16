//! RA6E1 flash sequencer (FACI, "flash HP") for the data flash: `src/emu/ra6e1/flash.js` before the move, as FSP
//! r_flash_hp drives it.
//!   0x10 FASTAT  CFAE b7, CMDLK b4 (read-only), DFAE b3 (cleared by writing 0)
//!   0x14 FAEINT  0x18 FRDYIE  0x30 FSADDR  0x34 FEADDR
//!   0x80 FSTATR  FRDY b15, ILGLERR b14, ERSERR b13, PRGERR b12, FLWEERR b6
//!   0x84 FENTRYR key 0xAA; FENTRYD b7 (data flash P/E mode), FENTRYC b0
//!   0xD0 FBCCNT  0xD4 FBCSTAT  0xD8 FBCADDR  0xE0 FCPSR  0xE4 FPCKAR (key 0x1E)
//! Commands, as bytes written to the command area in data flash P/E mode: 0xE8, N, N data words, 0xD0 (program 4
//! bytes at FSADDR); 0x20, 0xD0 (erase the block at FSADDR); 0x71, 0xD0 (blank check FSADDR … FEADDR); 0xB3 forced
//! stop; 0x50 status clear.
//! A command runs for its time with FRDY 0; when FRDY returns the flash-ready event (0x31) is raised if FRDYIE is
//! set. An error sets its FSTATR flag and the command-locked state, in which only status clear and forced stop are
//! accepted; FASTAT ANDed with FAEINT raises the flash access error event (0x30).
//!
//! The data flash itself (its bytes and which units are blank) and the wording of the notes are the JavaScript
//! class's: the store is shared with the session and the screen.

use crate::emu::periph::{soc, Model, Regs};
use std::cell::{Cell, RefCell};

const FASTAT: u32 = 0x10;
const FAEINT: u32 = 0x14;
const FRDYIE: u32 = 0x18;
const FSADDR: u32 = 0x30;
const FEADDR: u32 = 0x34;
const FMEPROT: u32 = 0x44;
const FSTATR: u32 = 0x80;
const FENTRYR: u32 = 0x84;
const FSUINITR: u32 = 0x8c;
const FCMDR: u32 = 0xa0;
const FBCCNT: u32 = 0xd0;
const FBCSTAT: u32 = 0xd4;
const FBCADDR: u32 = 0xd8;
const FCPSR: u32 = 0xe0;
const FPCKAR: u32 = 0xe4;
const FRDY: u32 = 0x8000;
const ILGLERR: u32 = 0x4000;
const ERSERR: u32 = 0x2000;
const PRGERR: u32 = 0x1000;
const FLWEERR: u32 = 0x40;
const ERRORS: u32 = ILGLERR | ERSERR | PRGERR | FLWEERR;
const CMDLK: u32 = 0x10;
const FASTAT_ACCESS: u32 = 0x88;
const FAEINT_MASK: u32 = 0x98;

/// What the JavaScript class does for the model (`_face`).
/// A note for the user: `a` which (`NOTE_*`), `b` a value it names.
const FACE_NOTE: u32 = 0;
/// The event `a` is raised (`soc.raiseEvent`).
const FACE_RAISE: u32 = 1;
/// Whether FWEPROR lets the flash be programmed (`soc.flashWriteEnabled`).
const FACE_WRITE_ENABLED: u32 = 2;
/// The offset of the first programmed byte in `b` bytes from the offset `a` (-1: all blank).
const FACE_FIRST_PROGRAMMED: u32 = 3;
/// The block that holds the offset `a` is erased.
const FACE_ERASE: u32 = 4;
/// The four bytes `b` (little-endian) are programmed at the offset `a`: 1 when the unit was blank.
const FACE_PROGRAM: u32 = 5;

/// A command written while not in a P/E mode (`b`: the value).
const NOTE_NOT_PE: f64 = 0.0;
/// A command written before FRDY returned.
const NOTE_BUSY: f64 = 1.0;
/// FENTRYR written before FRDY returned.
const NOTE_ENTRY_BUSY: f64 = 2.0;
/// The command-locked state begins (the notes below it): code flash programming is not supported.
const NOTE_CODE_FLASH: f64 = 3.0;
/// A command byte the model does not have (`b`).
const NOTE_UNKNOWN: f64 = 4.0;
const NOTE_WORD_COUNT: f64 = 5.0;
const NOTE_DATA_SIZE: f64 = 6.0;
const NOTE_LAST_BYTE: f64 = 7.0;
const NOTE_BLANK_RANGE: f64 = 8.0;
const NOTE_ERASE_ADDRESS: f64 = 9.0;
const NOTE_PROGRAM_ADDRESS: f64 = 10.0;
/// FWEPROR does not allow programming (FLWEERR).
const NOTE_WRITE_PROTECTED: f64 = 11.0;
/// A unit that was not blank was programmed again (PRGERR).
const NOTE_NOT_BLANK: f64 = 12.0;

/// What a command does when its time is over.
#[derive(Clone, Copy)]
enum Result {
    Nothing,
    /// A blank check: the first programmed offset, or -1.
    Blank(f64),
    /// A program of a unit that was not blank.
    ProgramFailed,
}
#[derive(Clone, Copy)]
struct Op {
    until: f64,
    result: Result,
    /// The number of the event that ends it (an event of an operation that is gone does nothing).
    event: u32,
}
/// The command being written to the command area.
enum Seq {
    Program { count: Option<u32>, words: Vec<u32> },
    Erase,
    Blank,
}

pub struct Faci {
    regs: Regs,
    ev: Cell<f64>,
    events: Cell<u32>,
    op: Cell<Option<Op>>,
    seq: RefCell<Option<Seq>>,
    err_line: Cell<bool>,
    fastat: Cell<u32>,
    faeint: Cell<u32>,
    frdyie: Cell<u32>,
    fsaddr: Cell<u32>,
    feaddr: Cell<u32>,
    errors: Cell<u32>,
    fentryr: Cell<u32>,
    fbccnt: Cell<u32>,
    fbcstat: Cell<u32>,
    fbcaddr: Cell<u32>,
    fcpsr: Cell<u32>,
    fpckar: Cell<u32>,
    fmeprot: Cell<u32>,
    fsuinitr: Cell<u32>,
    fcmdr: Cell<u32>,
    /// The data flash: where it is, how long, the bytes of a program unit, and the times of the commands (blank
    /// check per unit, erase, write) — the numbers of src/ra-data-flash.js.
    base: Cell<u32>,
    size: Cell<f64>,
    unit: Cell<u32>,
    times: [Cell<f64>; 3],
}
impl Default for Faci {
    fn default() -> Self {
        Self::new()
    }
}
impl Faci {
    pub fn new() -> Faci {
        Faci {
            regs: Regs::new(4),
            ev: Cell::new(0.0),
            events: Cell::new(0),
            op: Cell::new(None),
            seq: RefCell::new(None),
            err_line: Cell::new(false),
            fastat: Cell::new(0),
            faeint: Cell::new(FAEINT_MASK),
            frdyie: Cell::new(0),
            fsaddr: Cell::new(0),
            feaddr: Cell::new(0),
            errors: Cell::new(0),
            fentryr: Cell::new(0),
            fbccnt: Cell::new(0),
            fbcstat: Cell::new(0),
            fbcaddr: Cell::new(0),
            fcpsr: Cell::new(0),
            fpckar: Cell::new(0),
            fmeprot: Cell::new(1),
            fsuinitr: Cell::new(0),
            fcmdr: Cell::new(0xffff),
            base: Cell::new(0x0800_0000),
            size: Cell::new(8192.0),
            unit: Cell::new(4),
            times: Default::default(),
        }
    }
    fn note(which: f64, value: u32) {
        soc::face(FACE_NOTE, which, f64::from(value));
    }
    fn raise(event: u32) {
        soc::face(FACE_RAISE, f64::from(event), 0.0);
    }
    /// µs until FRDY returns to 1 (0 when the sequencer is ready).
    fn busy_us(&self) -> f64 {
        self.settle();
        self.op
            .get()
            .map_or(0.0, |op| (op.until - soc::now_us()).max(0.0))
    }
    fn settle(&self) {
        if self
            .op
            .get()
            .is_some_and(|op| soc::now_us() >= op.until - 1e-6)
        {
            self.complete();
        }
    }
    fn start(&self, us: f64, result: Result) {
        let event = self.events.get().wrapping_add(1) & 0x7fff_ffff;
        self.events.set(event);
        self.op.set(Some(Op {
            until: soc::now_us() + us,
            result,
            event,
        }));
        self.ev.set(soc::after(us, event, true));
    }
    fn complete(&self) {
        let op = self.op.take();
        soc::cancel(self.ev.take());
        match op.map(|op| op.result) {
            Some(Result::Blank(first)) => {
                self.fbcstat.set(u32::from(first >= 0.0));
                self.fbcaddr.set(if first < 0.0 {
                    0
                } else {
                    self.base.get().wrapping_add(first as u32)
                });
            }
            Some(Result::ProgramFailed) => {
                Self::note(NOTE_NOT_BLANK, 0);
                self.lock(PRGERR);
            }
            _ => {}
        }
        // FRDY 0 → 1: the flash-ready interrupt, then the access-error one when the command ended in an error.
        if self.frdyie.get() & 1 != 0 {
            Self::raise(0x31);
        }
        self.error_line();
    }
    fn lock(&self, bits: u32) {
        self.errors.set(self.errors.get() | bits);
        self.fastat.set(self.fastat.get() | CMDLK);
        *self.seq.borrow_mut() = None;
    }
    fn error_line(&self) {
        let line = self.fastat.get() & self.faeint.get() & FAEINT_MASK != 0;
        if line && !self.err_line.get() {
            Self::raise(0x30);
        }
        self.err_line.set(line);
    }
    fn illegal(&self, why: f64, value: u32) {
        Self::note(why, value);
        self.lock(ILGLERR);
        self.error_line();
    }
    // ------------------------------------------------------------ the command-issuing area
    fn command(&self, value: u32, size: u32) {
        self.settle();
        let v = value & if size == 1 { 0xff } else { 0xffff };
        if size == 1 {
            self.fcmdr
                .set(((v << 8) | (self.fcmdr.get() >> 8)) & 0xffff);
        }
        if self.fentryr.get() & 0x81 == 0 {
            Self::note(NOTE_NOT_PE, v);
            return;
        }
        // Forced stop: whatever runs ends at once; the command-locked state and the error flags are cleared.
        if size == 1 && v == 0xb3 {
            let running = self.op.take().is_some();
            soc::cancel(self.ev.take());
            *self.seq.borrow_mut() = None;
            self.errors.set(0);
            self.fastat.set(self.fastat.get() & !CMDLK);
            self.error_line();
            if running && self.frdyie.get() & 1 != 0 {
                Self::raise(0x31);
            }
            return;
        }
        if self.op.get().is_some() {
            Self::note(NOTE_BUSY, 0);
            return;
        }
        let writing = self.seq.borrow().is_some();
        // Status clear: ILGLERR and the command-locked state stay while an access violation flag (CFAE / DFAE) is
        // set.
        if size == 1 && v == 0x50 && !writing {
            let keep = if self.fastat.get() & FASTAT_ACCESS != 0 {
                ILGLERR
            } else {
                0
            };
            self.errors.set(self.errors.get() & keep);
            if self.errors.get() & ERRORS == 0 {
                self.fastat.set(self.fastat.get() & !CMDLK);
            }
            self.error_line();
            return;
        }
        if self.fastat.get() & CMDLK != 0 {
            return; // command-locked: nothing but status clear and forced stop
        }
        if self.fentryr.get() & 0x81 != 0x80 {
            self.illegal(NOTE_CODE_FLASH, 0);
            return;
        }
        if !writing {
            let seq = match (size, v) {
                (1, 0xe8) => Seq::Program {
                    count: None,
                    words: Vec::new(),
                },
                (1, 0x20) => Seq::Erase,
                (1, 0x71) => Seq::Blank,
                _ => {
                    self.illegal(NOTE_UNKNOWN, v);
                    return;
                }
            };
            *self.seq.borrow_mut() = Some(seq);
            return;
        }
        // The word count, then the data words of a program command.
        let mut bad = None;
        let mut taken = false;
        if let Some(Seq::Program { count, words }) = self.seq.borrow_mut().as_mut() {
            match count {
                None => {
                    if size != 1 || v != self.unit.get() / 2 {
                        bad = Some(NOTE_WORD_COUNT);
                    } else {
                        *count = Some(v);
                    }
                    taken = true;
                }
                Some(n) if (words.len() as u32) < *n => {
                    if size != 2 {
                        bad = Some(NOTE_DATA_SIZE);
                    } else {
                        words.push(v);
                    }
                    taken = true;
                }
                _ => {}
            }
        }
        if let Some(why) = bad {
            self.illegal(why, 0);
            return;
        }
        if taken {
            return;
        }
        if size != 1 || v != 0xd0 {
            self.illegal(NOTE_LAST_BYTE, 0);
            return;
        }
        // The command leaves the sequence before it runs (an error in it writes the sequence again).
        let seq = self.seq.borrow_mut().take();
        if let Some(seq) = seq {
            self.execute(seq);
        }
    }
    /// The offset of an address in the data flash, when `length` bytes from it are inside.
    fn offset(&self, address: u32, length: f64) -> Option<f64> {
        let o = f64::from(address) - f64::from(self.base.get());
        (o >= 0.0 && o + length <= self.size.get()).then_some(o)
    }
    fn execute(&self, seq: Seq) {
        if let Seq::Blank = seq {
            let (from, to) = (
                self.offset(self.fsaddr.get(), 1.0),
                self.offset(self.feaddr.get(), 1.0),
            );
            let (Some(from), Some(to)) = (from, to) else {
                self.illegal(NOTE_BLANK_RANGE, 0);
                return;
            };
            if to < from {
                self.illegal(NOTE_BLANK_RANGE, 0);
                return;
            }
            let first = soc::face(FACE_FIRST_PROGRAMMED, from, to - from + 1.0);
            let units = (to / 4.0).floor() - (from / 4.0).floor() + 1.0;
            self.start(self.times[0].get() * units, Result::Blank(first));
            return;
        }
        // Program and erase need the flash P/E protect register opened (R_SYSTEM->FWEPROR = 1, flash_hp_init).
        if soc::face(FACE_WRITE_ENABLED, 0.0, 0.0) == 0.0 {
            Self::note(NOTE_WRITE_PROTECTED, 0);
            self.lock(FLWEERR);
            self.error_line();
            return;
        }
        let Seq::Program { words, .. } = seq else {
            let Some(at) = self.offset(self.fsaddr.get(), 1.0) else {
                self.illegal(NOTE_ERASE_ADDRESS, 0);
                return;
            };
            soc::face(FACE_ERASE, at, 0.0);
            self.start(self.times[1].get(), Result::Nothing);
            return;
        };
        let unit = f64::from(self.unit.get());
        let at = match self.offset(self.fsaddr.get(), unit) {
            Some(at) if at % unit == 0.0 => at,
            _ => {
                self.illegal(NOTE_PROGRAM_ADDRESS, 0);
                return;
            }
        };
        // The words as bytes, low byte first.
        let data = words
            .iter()
            .enumerate()
            .fold(0u32, |v, (i, w)| v | (w & 0xffff) << (16 * i as u32));
        let ok = soc::face(FACE_PROGRAM, at, f64::from(data)) != 0.0;
        self.start(
            self.times[2].get(),
            if ok {
                Result::Nothing
            } else {
                Result::ProgramFailed
            },
        );
    }
    // ------------------------------------------------------------ registers
    fn word(&self, base: u32) -> u32 {
        match base {
            FASTAT => self.fastat.get(),
            FAEINT => self.faeint.get(),
            FRDYIE => self.frdyie.get(),
            FSADDR => self.fsaddr.get(),
            FEADDR => self.feaddr.get(),
            FMEPROT => self.fmeprot.get(),
            FSTATR => (if self.op.get().is_some() { 0 } else { FRDY }) | self.errors.get(),
            FENTRYR => self.fentryr.get(),
            FSUINITR => self.fsuinitr.get(),
            FCMDR => self.fcmdr.get(),
            FBCCNT => self.fbccnt.get(),
            FBCSTAT => self.fbcstat.get(),
            FBCADDR => self.fbcaddr.get(),
            FCPSR => self.fcpsr.get(),
            FPCKAR => self.fpckar.get(),
            _ => 0,
        }
    }
    fn peek(&self, off: u32, size: u32) -> u32 {
        let v = self.word(off & !3) >> ((off & 3) * 8);
        match size {
            4 => v,
            2 => v & 0xffff,
            _ => v & 0xff,
        }
    }
    /// FENTRYR (key 0xAA): read mode ↔ one of the P/E modes; from one P/E mode to the other only through read mode.
    fn entry(&self, v: u32, key: u32) {
        if key != 0xaa {
            return;
        }
        if self.op.get().is_some() {
            Self::note(NOTE_ENTRY_BUSY, 0);
            return;
        }
        let mode = v & 0x81;
        if mode == 0 {
            self.fentryr.set(0);
            *self.seq.borrow_mut() = None;
        } else if self.fentryr.get() == 0 && (mode == 0x80 || mode == 0x01) {
            self.fentryr.set(mode);
            *self.seq.borrow_mut() = None;
        }
    }
}
impl Model for Faci {
    fn regs(&self) -> &Regs {
        &self.regs
    }
    fn reset(&self) {
        soc::cancel(self.ev.take());
        self.op.set(None);
        *self.seq.borrow_mut() = None;
        self.err_line.set(false);
        self.fastat.set(0);
        self.faeint.set(FAEINT_MASK);
        self.frdyie.set(0);
        self.fsaddr.set(0);
        self.feaddr.set(0);
        self.errors.set(0);
        self.fentryr.set(0);
        self.fbccnt.set(0);
        self.fbcstat.set(0);
        self.fbcaddr.set(0);
        self.fcpsr.set(0);
        self.fpckar.set(0);
        self.fmeprot.set(1);
        self.fsuinitr.set(0);
        self.fcmdr.set(0xffff);
    }
    /// The offset and size are those of the access.
    fn read_reg(&self, off: u32, size: u32, _shift: u32) -> u32 {
        self.settle();
        self.peek(off, size)
    }
    fn write_reg(&self, off: u32, value: u32, _mask: u32, size: u32) {
        self.settle();
        if off & 3 != 0 {
            return; // every register starts a 4-byte slot and FSP writes each at its start
        }
        let v = match size {
            4 => value,
            2 => value & 0xffff,
            _ => value & 0xff,
        };
        let key = (v >> 8) & 0xff;
        match off {
            FASTAT => {
                self.fastat.set(self.fastat.get() & (v | !FASTAT_ACCESS));
                self.error_line();
            }
            FAEINT => {
                self.faeint.set(v & FAEINT_MASK);
                self.error_line();
            }
            FRDYIE => self.frdyie.set(v & 1),
            FSADDR => self.fsaddr.set(value),
            FEADDR => self.feaddr.set(value),
            FMEPROT if key == 0xd9 => self.fmeprot.set(v & 1),
            FENTRYR => self.entry(v, key),
            FBCCNT => self.fbccnt.set(v & 1),
            FCPSR => self.fcpsr.set(v & 1),
            FPCKAR if key == 0x1e => self.fpckar.set(v & 0xff),
            _ => {}
        }
    }
    /// The time of a command is over (an event of a command that is gone does nothing).
    fn event(&self, n: u32) {
        if self.op.get().is_some_and(|op| op.event == n) {
            self.complete();
        }
    }
    /// 0 the data flash is at `a`, `b` bytes long, with program units of `c` bytes; 1 the times of a blank check
    /// of one unit (`a`), an erase (`b`) and a write (`c`); 2 `command(a, b)`; 3 `busyUs()`; 4 `settle()`;
    /// 5 `peek(a, b)`; 6 a field (`a`: 0 fastat, 1 faeint, 2 frdyie, 3 fsaddr, 4 feaddr, 5 errors, 6 fentryr,
    /// 7 fbccnt, 8 fbcstat, 9 fbcaddr, 10 fcpsr, 11 fpckar, 12 fmeprot, 13 fsuinitr, 14 fcmdr, 15 whether a command
    /// runs, 16 whether one is being written, 17 the error line, 18 when the running command ends); 7 the running command
    /// ends now (the interpreter, where a call cannot wait).
    fn call(&self, method: u32, a: f64, b: f64, c: f64) -> f64 {
        match method {
            0 => {
                self.base.set(a as u32);
                self.size.set(b);
                self.unit.set(c as u32);
            }
            1 => {
                for (t, v) in self.times.iter().zip([a, b, c]) {
                    t.set(v);
                }
            }
            2 => self.command(a as u32, b as u32),
            3 => return self.busy_us(),
            4 => self.settle(),
            5 => return f64::from(self.peek(a as u32, b as u32)),
            7 => {
                if self.op.get().is_some() {
                    self.complete();
                }
            }
            _ => {
                return match a as u32 {
                    0 => f64::from(self.fastat.get()),
                    1 => f64::from(self.faeint.get()),
                    2 => f64::from(self.frdyie.get()),
                    3 => f64::from(self.fsaddr.get()),
                    4 => f64::from(self.feaddr.get()),
                    5 => f64::from(self.errors.get()),
                    6 => f64::from(self.fentryr.get()),
                    7 => f64::from(self.fbccnt.get()),
                    8 => f64::from(self.fbcstat.get()),
                    9 => f64::from(self.fbcaddr.get()),
                    10 => f64::from(self.fcpsr.get()),
                    11 => f64::from(self.fpckar.get()),
                    12 => f64::from(self.fmeprot.get()),
                    13 => f64::from(self.fsuinitr.get()),
                    14 => f64::from(self.fcmdr.get()),
                    15 => f64::from(u8::from(self.op.get().is_some())),
                    16 => f64::from(u8::from(self.seq.borrow().is_some())),
                    17 => f64::from(u8::from(self.err_line.get())),
                    _ => self.op.get().map_or(f64::NAN, |op| op.until),
                }
            }
        }
        0.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn faci() -> Faci {
        let f = Faci::new();
        f.call(0, f64::from(0x0800_0000u32), 8192.0, 4.0);
        f.call(1, 48.0, 6000.0, 400.0);
        f.reset();
        soc::mock::take(soc::FACE);
        f
    }
    fn notes() -> Vec<f64> {
        soc::mock::take(soc::FACE)
            .into_iter()
            .filter(|c| c.0 == f64::from(FACE_NOTE))
            .map(|c| c.1)
            .collect()
    }

    #[test]
    fn the_pe_mode_is_entered_with_the_key_and_left_through_read_mode() {
        let f = faci();
        f.write_reg(FENTRYR, 0x0080, 0, 2);
        assert_eq!(f.fentryr.get(), 0, "no key");
        f.write_reg(FENTRYR, 0xaa80, 0, 2);
        assert_eq!(f.read_reg(FENTRYR, 2, 0), 0x80);
        f.write_reg(FENTRYR, 0xaa01, 0, 2);
        assert_eq!(f.fentryr.get(), 0x80, "not from one P/E mode to the other");
        f.write_reg(FENTRYR, 0xaa00, 0, 2);
        assert_eq!(f.fentryr.get(), 0);
        f.command(0xe8, 1);
        assert_eq!(notes(), [NOTE_NOT_PE]);
        assert_eq!(
            f.fcmdr.get(),
            0xe8ff,
            "FCMDR keeps the last two command bytes"
        );
    }

    #[test]
    fn a_wrong_sequence_locks_the_commands_until_the_status_is_cleared() {
        let f = faci();
        f.write_reg(FENTRYR, 0xaa80, 0, 2);
        f.command(0x20, 1);
        f.command(0x00, 1);
        assert_eq!(notes(), [NOTE_LAST_BYTE]);
        assert_eq!(
            (f.read_reg(FSTATR, 2, 0), f.fastat.get()),
            (FRDY | ILGLERR, CMDLK)
        );
        f.command(0x20, 1);
        assert!(f.seq.borrow().is_none(), "locked: the command is not taken");
        f.command(0x50, 1);
        assert_eq!((f.errors.get(), f.fastat.get()), (0, 0));
    }

    #[test]
    fn an_erase_needs_the_write_protection_opened() {
        let f = faci();
        f.write_reg(FENTRYR, 0xaa80, 0, 2);
        f.write_reg(FSADDR, 0x0800_0040, 0, 4);
        f.command(0x20, 1);
        f.command(0xd0, 1);
        assert_eq!(
            notes(),
            [NOTE_WRITE_PROTECTED],
            "the mock chip keeps FWEPROR closed"
        );
        assert_eq!(f.errors.get(), FLWEERR);
    }
}
