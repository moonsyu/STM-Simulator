//! SDHC card model (`src/emu/stm32f446/sdcard.js` before the move): the SD bus command set the SDIO host uses and
//! the SPI mode an SD module on an SPI bus uses.
//!
//! The card's blocks are the JavaScript side's (a disk image or the project's block device): the model asks for a
//! block, hands one over or has a range erased through the import `emu.card`, by the number the JavaScript `SdCard`
//! gave it.

// The exports take the pointers the JavaScript class keeps; the caller is JavaScript.
#![allow(clippy::not_unsafe_ptr_arg_deref)]

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;

/// The blocks of a card, on the JavaScript side.
mod storage {
    #[cfg(target_arch = "wasm32")]
    mod imp {
        #[link(wasm_import_module = "emu")]
        extern "C" {
            pub fn card(op: u32, id: u32, a: f64, b: f64) -> f64;
        }
    }
    fn ask(op: u32, id: u32, a: f64, b: f64) -> f64 {
        #[cfg(target_arch = "wasm32")]
        // SAFETY: an import of the module (src/rust-core.js provides it); it takes and answers plain numbers, and
        // reads or writes the 512 bytes at the address it is given while the call lasts.
        return unsafe { imp::card(op, id, a, b) };
        #[cfg(not(target_arch = "wasm32"))]
        {
            let _ = (op, id, a, b);
            0.0
        }
    }
    /// `card.readBlock(n)`: None past the end of the card.
    pub fn read(id: u32, block: f64) -> Option<Vec<u8>> {
        let mut buf = vec![0u8; 512];
        (ask(0, id, block, buf.as_mut_ptr() as usize as f64) != 0.0).then_some(buf)
    }
    /// `card.writeBlock(n, data)`.
    pub fn write(id: u32, block: f64, data: &[u8]) -> bool {
        let mut buf = [0u8; 512];
        let n = data.len().min(512);
        buf[..n].copy_from_slice(&data[..n]);
        ask(1, id, block, buf.as_ptr() as usize as f64) != 0.0
    }
    /// The blocks from `first` to `last` (and below the card's end) become zeros.
    pub fn erase(id: u32, first: f64, last: f64) {
        ask(2, id, first, last);
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum State {
    Idle,
    Ready,
    Ident,
    Stby,
    Tran,
    Data,
    Rcv,
    Prg,
}
/// The kinds of response (`type` of the JavaScript result): none, r1, r1b, r2, r3, r6, r7.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    None,
    R1,
    R1b,
    R2,
    R3,
    R6,
    R7,
}
/// What a command with a data phase tells the host: bytes to read, or the block the transfer starts at.
#[derive(Clone, Debug, Default)]
pub struct DataPhase {
    pub start: Option<u32>,
    pub bytes: Option<Vec<u8>>,
    /// `dir` of the JavaScript result: 0 read, 1 write.
    pub write: bool,
    /// One block, or as many as the host asks for.
    pub single: bool,
}
#[derive(Clone, Debug)]
pub struct Response {
    pub kind: Kind,
    pub resp: Vec<u32>,
    pub data: Option<DataPhase>,
}

#[derive(Clone, Copy, PartialEq)]
enum Phase {
    Token,
    Data,
    Done,
}
struct SpiWrite {
    block: u32,
    multi: bool,
    phase: Phase,
    data: Vec<u8>,
}
#[derive(Default)]
struct Spi {
    mode: bool,
    ready: bool,
    cmd: Vec<u32>,
    out: VecDeque<u32>,
    /// The block a read goes on with, and whether more follow.
    read: Option<(u32, bool)>,
    write: Option<SpiWrite>,
}

pub struct SdCard {
    id: u32,
    blocks: f64,
    rca_value: u32,
    pub state: Cell<State>,
    app: Cell<bool>,
    rca: Cell<u32>,
    busy_polls: Cell<i32>,
    block_len: Cell<u32>,
    width: Cell<u32>,
    erase_start: Cell<u32>,
    erase_end: Cell<u32>,
    spi: RefCell<Spi>,
    commands: Cell<f64>,
}
impl SdCard {
    pub fn new(id: u32, blocks: f64, rca: u32) -> SdCard {
        SdCard {
            id,
            blocks,
            rca_value: rca,
            state: Cell::new(State::Idle),
            app: Cell::new(false),
            rca: Cell::new(0),
            busy_polls: Cell::new(2),
            block_len: Cell::new(512),
            width: Cell::new(1),
            erase_start: Cell::new(0),
            erase_end: Cell::new(0),
            spi: RefCell::new(Spi::default()),
            commands: Cell::new(0.0),
        }
    }
    pub fn reset(&self) {
        self.state.set(State::Idle);
        self.app.set(false);
        self.rca.set(0);
        self.busy_polls.set(2);
        self.block_len.set(512);
        self.width.set(1);
        self.erase_start.set(0);
        self.erase_end.set(0);
        *self.spi.borrow_mut() = Spi::default();
    }
    fn status(&self) -> u32 {
        ((self.state.get() as u32) << 9) | 0x100 | if self.app.get() { 0x20 } else { 0 }
    }
    fn cid(&self) -> Vec<u32> {
        vec![0x0353_4453, 0x494d_3136, 0x4780_5a1b, 0x3c01_45ff]
    }
    fn csd(&self) -> Vec<u32> {
        // CSD v2.0: C_SIZE = blocks/1024 - 1, READ_BL_LEN 9, TRAN_SPEED 0x32 (25 MHz).
        let c_size = ((self.blocks / 1024.0).floor() - 1.0).max(0.0) as i64 as u32;
        let bits: [u32; 16] = [
            0x40,
            0x0e,
            0x00,
            0x32,
            0x5b,
            0x59,
            0x00,
            (c_size >> 16) & 0x3f,
            (c_size >> 8) & 0xff,
            c_size & 0xff,
            0x7f,
            0x80,
            0x0a,
            0x40,
            0x00,
            0x01,
        ];
        bits.chunks(4)
            .map(|b| (b[0] << 24) | (b[1] << 16) | (b[2] << 8) | b[3])
            .collect()
    }
    /// SD 3.0, 1+4 bit bus.
    fn scr() -> Vec<u8> {
        vec![0x02, 0x35, 0x80, 0x00, 0, 0, 0, 0]
    }
    fn bytes_of(words: &[u32]) -> Vec<u8> {
        words.iter().flat_map(|w| w.to_be_bytes()).collect()
    }
    pub fn read_block(&self, n: f64) -> Option<Vec<u8>> {
        storage::read(self.id, n)
    }
    pub fn write_block(&self, n: f64, data: &[u8]) -> bool {
        storage::write(self.id, n, data)
    }
    fn r1(&self, extra: u32) -> Response {
        Response {
            kind: Kind::R1,
            resp: vec![self.status() | extra],
            data: None,
        }
    }
    fn with_bytes(&self, extra: u32, bytes: Vec<u8>) -> Response {
        Response {
            data: Some(DataPhase {
                bytes: Some(bytes),
                ..DataPhase::default()
            }),
            ..self.r1(extra)
        }
    }
    /// SD bus command. None: the card does not answer.
    pub fn command(&self, index: u32, arg: u32) -> Option<Response> {
        self.commands.set(self.commands.get() + 1.0);
        let app = self.app.replace(false);
        let plain = |kind: Kind, resp: Vec<u32>| {
            Some(Response {
                kind,
                resp,
                data: None,
            })
        };
        if app {
            match index {
                41 => {
                    if matches!(self.state.get(), State::Idle | State::Ready) {
                        self.busy_polls.set(self.busy_polls.get() - 1);
                        if self.busy_polls.get() <= 0 {
                            self.state.set(State::Ready);
                        }
                    }
                    let ready = if self.state.get() == State::Ready {
                        0x8000_0000
                    } else {
                        0
                    };
                    return plain(Kind::R3, vec![ready | 0x4000_0000 | 0x00ff_8000]);
                }
                6 => {
                    self.width.set(if arg & 3 == 2 { 4 } else { 1 });
                    return Some(self.r1(0x20));
                }
                51 => return Some(self.with_bytes(0x20, Self::scr())),
                13 => return Some(self.with_bytes(0x20, vec![0; 64])),
                22 => return Some(self.with_bytes(0x20, vec![0; 4])),
                23 | 42 => return Some(self.r1(0x20)),
                _ => {}
            }
        }
        let blocks = |write: bool, single: bool| {
            if f64::from(arg) >= self.blocks {
                return plain(Kind::R1, vec![self.status() | 0x4000_0000]);
            }
            self.state.set(if write { State::Rcv } else { State::Data });
            Some(Response {
                data: Some(DataPhase {
                    start: Some(arg),
                    bytes: None,
                    write,
                    single,
                }),
                ..self.r1(0)
            })
        };
        match index {
            0 => {
                self.reset();
                plain(Kind::None, vec![])
            }
            2 => {
                if self.state.get() != State::Ready {
                    return None;
                }
                self.state.set(State::Ident);
                plain(Kind::R2, self.cid())
            }
            3 => {
                self.state.set(State::Stby);
                self.rca.set(self.rca_value);
                plain(Kind::R6, vec![(self.rca.get() << 16) | 0x0500])
            }
            6 => Some(self.with_bytes(0, vec![0; 64])),
            7 => {
                if arg >> 16 == self.rca.get() {
                    self.state.set(State::Tran);
                    plain(Kind::R1b, vec![self.status()])
                } else {
                    self.state.set(State::Stby);
                    plain(Kind::None, vec![])
                }
            }
            8 => plain(Kind::R7, vec![arg & 0xfff]),
            9 => plain(Kind::R2, self.csd()),
            10 => plain(Kind::R2, self.cid()),
            12 => {
                self.state.set(State::Tran);
                plain(Kind::R1b, vec![self.status()])
            }
            13 | 59 => Some(self.r1(0)),
            16 => {
                self.block_len.set(if arg != 0 { arg } else { 512 });
                Some(self.r1(0))
            }
            17 | 18 => blocks(false, index == 17),
            24 | 25 => blocks(true, index == 24),
            32 => {
                self.erase_start.set(arg);
                Some(self.r1(0))
            }
            33 => {
                self.erase_end.set(arg);
                Some(self.r1(0))
            }
            38 => {
                storage::erase(
                    self.id,
                    f64::from(self.erase_start.get()),
                    f64::from(self.erase_end.get()),
                );
                plain(Kind::R1b, vec![self.status()])
            }
            55 => {
                self.app.set(true);
                Some(self.r1(0x20))
            }
            58 => plain(Kind::R3, vec![0xc0ff_8000]),
            // ILLEGAL_COMMAND
            _ => plain(Kind::R1, vec![self.status() | 0x0040_0000]),
        }
    }

    // ------------------------------------------------------------ SPI mode
    fn queue_data(spi: &mut Spi, bytes: &[u8]) {
        spi.out.extend([0xff, 0xfe]);
        spi.out.extend(bytes.iter().map(|b| u32::from(*b)));
        spi.out.extend([0xff, 0xff]);
    }
    fn queue_read(&self) {
        let Some((block, more)) = self.spi.borrow().read else {
            return;
        };
        self.spi.borrow_mut().read = Some((block.wrapping_add(1), more));
        let data = self.read_block(f64::from(block));
        let mut spi = self.spi.borrow_mut();
        let Some(data) = data else {
            spi.out.push_back(0x09);
            spi.read = None;
            return;
        };
        Self::queue_data(&mut spi, &data);
        if !more {
            spi.read = None;
        }
    }
    fn spi_write_byte(&self, value: u32) -> u32 {
        let mut spi = self.spi.borrow_mut();
        let Some(mut w) = spi.write.take() else {
            return 0xff;
        };
        match w.phase {
            Phase::Token => {
                if value == 0xfd && w.multi {
                    // The stop token of a multiple block write: the write is over.
                    spi.out.extend([0x00, 0xff]);
                    return 0xff;
                }
                if value == 0xfe || value == 0xfc {
                    w.phase = Phase::Data;
                    w.data.clear();
                }
                spi.write = Some(w);
            }
            Phase::Data => {
                w.data.push(value as u8);
                if w.data.len() != 514 {
                    spi.write = Some(w);
                    return 0xff;
                }
                // 512 bytes and the two CRC bytes: the block is written and the data response follows.
                let block = w.block;
                w.block = w.block.wrapping_add(1);
                w.phase = if w.multi { Phase::Token } else { Phase::Done };
                let data = w.data[..512].to_vec();
                spi.out.extend([0x05 | 0xe0, 0x00, 0x00]);
                if w.multi {
                    spi.write = Some(w);
                }
                drop(spi);
                self.write_block(f64::from(block), &data);
            }
            Phase::Done => spi.write = Some(w),
        }
        0xff
    }
    /// One full-duplex byte exchange while CS is low.
    pub fn spi_byte(&self, value: u32) -> u32 {
        {
            let spi = self.spi.borrow();
            if spi.write.is_some() && spi.out.is_empty() {
                drop(spi);
                return self.spi_write_byte(value);
            }
        }
        let mut spi = self.spi.borrow_mut();
        if spi.cmd.is_empty() && spi.write.is_none() && value & 0xc0 == 0x40 {
            let b = spi.out.pop_front().unwrap_or(0xff);
            spi.out.clear();
            spi.cmd = vec![value];
            return b;
        }
        if spi.cmd.is_empty() {
            if let Some(b) = spi.out.pop_front() {
                let again = spi.out.is_empty() && spi.read.is_some_and(|r| r.1);
                drop(spi);
                if again {
                    self.queue_read();
                }
                return b;
            }
            return 0xff;
        }
        spi.cmd.push(value);
        if spi.cmd.len() < 6 {
            return 0xff;
        }
        let c = std::mem::take(&mut spi.cmd);
        let cmd = c[0] & 0x3f;
        let arg = (c[1] << 24) | (c[2] << 16) | (c[3] << 8) | c[4];
        spi.out = VecDeque::from([0xff]); // NCR
        if cmd == 12 {
            // stop byte + R1
            spi.read = None;
            spi.out.push_back(0x00);
            return 0xff;
        }
        if cmd == 0 {
            drop(spi);
            self.reset();
            let mut spi = self.spi.borrow_mut();
            spi.mode = true;
            spi.out = VecDeque::from([0xff, 0x01]);
            return 0xff;
        }
        // `r1()` reads the ready flag when it is called.
        let poll = |spi: &mut Spi| {
            self.busy_polls.set(self.busy_polls.get() - 1);
            if self.busy_polls.get() <= 0 {
                spi.ready = true;
                self.state.set(State::Tran);
            }
        };
        let r1 = |spi: &Spi| u32::from(!spi.ready);
        if self.app.get() {
            self.app.set(false);
            match cmd {
                41 => {
                    poll(&mut spi);
                    let r = r1(&spi);
                    spi.out.push_back(r);
                    return 0xff;
                }
                13 => {
                    let r = r1(&spi);
                    spi.out.extend([r, 0x00]);
                    return 0xff;
                }
                51 => {
                    let r = r1(&spi);
                    spi.out.push_back(r);
                    Self::queue_data(&mut spi, &Self::scr());
                    return 0xff;
                }
                23 => {
                    let r = r1(&spi);
                    spi.out.push_back(r);
                    return 0xff;
                }
                _ => {}
            }
        }
        let r = r1(&spi);
        match cmd {
            1 => {
                poll(&mut spi);
                let r = r1(&spi);
                spi.out.push_back(r);
            }
            8 => spi
                .out
                .extend([r, 0x00, 0x00, (arg >> 8) & 0x0f, arg & 0xff]),
            9 => {
                spi.out.push_back(r);
                Self::queue_data(&mut spi, &Self::bytes_of(&self.csd()));
            }
            10 => {
                spi.out.push_back(r);
                Self::queue_data(&mut spi, &Self::bytes_of(&self.cid()));
            }
            13 => spi.out.extend([r, 0x00]),
            16 | 59 => spi.out.push_back(r),
            17 | 18 => {
                if f64::from(arg) >= self.blocks {
                    spi.out.push_back(0x40);
                } else {
                    spi.out.push_back(r);
                    spi.read = Some((arg, cmd == 18));
                    drop(spi);
                    self.queue_read();
                }
            }
            24 | 25 => {
                if f64::from(arg) >= self.blocks {
                    spi.out.push_back(0x40);
                } else {
                    spi.out.push_back(r);
                    spi.write = Some(SpiWrite {
                        block: arg,
                        multi: cmd == 25,
                        phase: Phase::Token,
                        data: Vec::new(),
                    });
                }
            }
            55 => {
                self.app.set(true);
                spi.out.push_back(r);
            }
            58 => {
                let ocr = if spi.ready { 0xc0 } else { 0x40 };
                spi.out.extend([r, ocr, 0xff, 0x80, 0x00]);
            }
            _ => spi.out.push_back(r | 0x04),
        }
        0xff
    }
    pub fn deselect(&self) {
        let mut spi = self.spi.borrow_mut();
        spi.cmd.clear();
        if spi.write.is_none() {
            spi.out.clear();
        }
    }
}

// ---------- what the JavaScript side calls ----------

thread_local! {
    /// What `stm_sdcard_command` and `stm_sdcard_words` answer: numbers.
    static OUTPUT: RefCell<Vec<f64>> = const { RefCell::new(Vec::new()) };
}
fn answer(numbers: Vec<f64>) -> u32 {
    OUTPUT.with(|o| {
        let n = numbers.len() as u32;
        *o.borrow_mut() = numbers;
        n
    })
}
// SAFETY of every export below: the pointer is the one `stm_sdcard_new` answered, kept by the JavaScript `SdCard` and
// freed only when that object is collected.
macro_rules! at {
    ($p:expr) => {
        unsafe { &*$p }
    };
}
#[no_mangle]
pub extern "C" fn stm_sdcard_new(id: u32, blocks: f64, rca: u32) -> *mut SdCard {
    Box::into_raw(Box::new(SdCard::new(id, blocks, rca)))
}
#[no_mangle]
pub extern "C" fn stm_sdcard_free(card: *mut SdCard) {
    // SAFETY: see `at!`.
    drop(unsafe { Box::from_raw(card) });
}
#[no_mangle]
pub extern "C" fn stm_sdcard_reset(card: *const SdCard) {
    at!(card).reset();
}
/// Where the numbers of the last answer are.
#[no_mangle]
pub extern "C" fn stm_sdcard_output() -> *const f64 {
    OUTPUT.with(|o| o.borrow().as_ptr())
}
/// `command(index, arg)`: the count of numbers of the answer — 0 for null, else the kind, the count of response
/// words and the words, then the data phase: 0 none; 1 bytes (their count and the bytes); 2 blocks (the start,
/// write, single).
#[no_mangle]
pub extern "C" fn stm_sdcard_command(card: *const SdCard, index: u32, arg: u32) -> u32 {
    let Some(r) = at!(card).command(index, arg) else {
        return answer(Vec::new());
    };
    let mut out = vec![f64::from(r.kind as u8), r.resp.len() as f64];
    out.extend(r.resp.iter().map(|w| f64::from(*w)));
    match r.data {
        None => out.push(0.0),
        Some(DataPhase {
            bytes: Some(bytes), ..
        }) => {
            out.extend([1.0, bytes.len() as f64]);
            out.extend(bytes.iter().map(|b| f64::from(*b)));
        }
        Some(d) => out.extend([
            2.0,
            f64::from(d.start.unwrap_or(0)),
            f64::from(u8::from(d.write)),
            f64::from(u8::from(d.single)),
        ]),
    }
    answer(out)
}
#[no_mangle]
pub extern "C" fn stm_sdcard_spi_byte(card: *const SdCard, value: u32) -> u32 {
    at!(card).spi_byte(value)
}
#[no_mangle]
pub extern "C" fn stm_sdcard_deselect(card: *const SdCard) {
    at!(card).deselect();
}
/// 0 `status()`, 1 the state (0 idle … 7 prg), 2 `app`, 3 `rca`, 4 `width`, 5 `blockLen`, 6 `stats.commands`,
/// 7 `spi.ready`, 8 `spi.mode`, 9 `busyPolls`.
#[no_mangle]
pub extern "C" fn stm_sdcard_get(card: *const SdCard, what: u32) -> f64 {
    let c = at!(card);
    match what {
        0 => f64::from(c.status()),
        1 => f64::from(c.state.get() as u8),
        2 => f64::from(u8::from(c.app.get())),
        3 => f64::from(c.rca.get()),
        4 => f64::from(c.width.get()),
        5 => f64::from(c.block_len.get()),
        6 => c.commands.get(),
        7 => f64::from(u8::from(c.spi.borrow().ready)),
        8 => f64::from(u8::from(c.spi.borrow().mode)),
        _ => f64::from(c.busy_polls.get()),
    }
}
/// The state of the card, set from outside (0 idle … 7 prg).
#[no_mangle]
pub extern "C" fn stm_sdcard_set_state(card: *const SdCard, state: u32) {
    at!(card).state.set(match state {
        0 => State::Idle,
        1 => State::Ready,
        2 => State::Ident,
        3 => State::Stby,
        4 => State::Tran,
        5 => State::Data,
        6 => State::Rcv,
        _ => State::Prg,
    });
}
/// 0 `cid()`, 1 `csd()` (four words each), 2 `scr()` (eight bytes): the count of numbers of the answer.
#[no_mangle]
pub extern "C" fn stm_sdcard_words(card: *const SdCard, which: u32) -> u32 {
    let c = at!(card);
    answer(match which {
        0 => c.cid().iter().map(|w| f64::from(*w)).collect(),
        1 => c.csd().iter().map(|w| f64::from(*w)).collect(),
        _ => SdCard::scr().iter().map(|b| f64::from(*b)).collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_card_gets_ready_after_two_polls_and_identifies() {
        let c = SdCard::new(1, 65536.0, 0x1234);
        assert_eq!(c.command(8, 0x1aa).unwrap().resp, [0x1aa]);
        c.command(55, 0);
        assert_eq!(c.command(41, 0x4010_0000).unwrap().resp[0] & 0x8000_0000, 0);
        c.command(55, 0);
        assert_ne!(c.command(41, 0x4010_0000).unwrap().resp[0] & 0x8000_0000, 0);
        assert_eq!(c.command(2, 0).unwrap().kind, Kind::R2);
        assert_eq!(c.command(3, 0).unwrap().resp, [0x1234_0500]);
        assert_eq!(c.command(7, 0x1234_0000).unwrap().kind, Kind::R1b);
        assert_eq!(c.state.get(), State::Tran);
        // CSD v2.0 of 65536 blocks: C_SIZE = 63.
        assert_eq!((c.csd()[2] >> 16) & 0xff, 0x3f);
        assert!(c.command(17, 70000).unwrap().data.is_none(), "past the end");
        assert_eq!(c.command(99, 0).unwrap().resp[0] & 0x0040_0000, 0x0040_0000);
    }
    #[test]
    fn spi_mode_answers_the_reset_command_with_idle() {
        let c = SdCard::new(1, 2048.0, 0x1234);
        for b in [0x40, 0, 0, 0, 0, 0x95] {
            c.spi_byte(b);
        }
        assert_eq!([c.spi_byte(0xff), c.spi_byte(0xff)], [0xff, 0x01]);
        // CMD8 then CMD58: R7 and the OCR while the card is still idle.
        for b in [0x48, 0, 0, 1, 0xaa, 0x87] {
            c.spi_byte(b);
        }
        let r7: Vec<u32> = (0..6).map(|_| c.spi_byte(0xff)).collect();
        assert_eq!(r7, [0xff, 0x01, 0x00, 0x00, 0x01, 0xaa]);
    }
}
