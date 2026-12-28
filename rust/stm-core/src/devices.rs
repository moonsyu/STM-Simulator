//! The I2C and SPI devices a circuit can hold, as their registers, screens and memories answer a program: SHT31,
//! MPU6050, SSD1306, ST7735, MAX7219, HD44780 (parallel and I2C), DS3231 with AT24C32, ADS1115, MCP4725, OV2640,
//! PCA9685 motor HAT, URM09, the SPI-mode SD card and the WS2812 bit decoder. No vendor firmware is bundled.
//!
//! Moved here from `src/device-buses.js`, `src/catalog-buses.js`, `src/ds3231.js` and `src/lcd.js` (feature 62 stage
//! 7). The JavaScript side keeps one face object per part (`version`, `powered`) with the address of its state here,
//! reads the settings of the part when it calls, and applies what a call answers.

// The exports take the addresses the JavaScript classes keep; the caller is JavaScript.
#![allow(clippy::not_unsafe_ptr_arg_deref)]

use crate::raconfig::js_round;
use crate::sdcard::with_card;
use crate::wave::{answer, input};
use std::cell::RefCell;
use std::collections::VecDeque;

pub(crate) type R<T> = Result<T, String>;

fn to_int32(v: f64) -> i32 {
    if !v.is_finite() {
        return 0;
    }
    v.trunc().rem_euclid(4_294_967_296.0) as u32 as i32
}
fn clamp(v: f64, low: f64, high: f64) -> f64 {
    if v.is_nan() {
        v
    } else {
        v.clamp(low, high)
    }
}
/// The two bytes of a number, high first.
fn word(n: f64) -> [u8; 2] {
    let n = to_int32(n);
    [(n >> 8) as u8, n as u8]
}
fn signed(n: f64) -> [u8; 2] {
    word(clamp(js_round(n), -32768.0, 32767.0))
}
pub fn crc8(bytes: &[u8]) -> u8 {
    bytes.iter().fold(255u8, |mut crc, b| {
        crc ^= b;
        for _ in 0..8 {
            crc = if crc & 128 != 0 {
                (crc << 1) ^ 0x31
            } else {
                crc << 1
            };
        }
        crc
    })
}

// ---------- the state of a device ----------

/// An error of the SD card itself as a message.
fn said<T>(r: crate::sdcard::C<T>) -> R<T> {
    r.map_err(|e| e.message)
}
/// What a call did, for the JavaScript side.
const OK: i32 = 1;
/// The screen changed.
const TOUCHED: i32 = 2;
/// The device resets itself (the JavaScript side makes a new state).
const RESET: i32 = 4;
/// Something is in the output for the part (`catalogState`) or the caller.
const OUTPUT: i32 = 8;
const FAILED: i32 = -1;
const NOTHING: i32 = -2;
/// The SD card of the part is asked for: open it and call again (nothing was taken).
const NEED_CARD: i32 = -3;

struct Oled {
    ram: Vec<u8>,
    display: bool,
    invert: bool,
    all: bool,
    mode: u8,
    col: usize,
    page: usize,
    col_start: usize,
    col_end: usize,
    page_start: usize,
    page_end: usize,
    remap: bool,
    flip: bool,
    start_line: u8,
    offset: u8,
    contrast: u8,
    pending: Vec<u8>,
    need: usize,
}
struct Tft {
    ram: Vec<u16>,
    display: bool,
    sleep: bool,
    invert: bool,
    format: u8,
    madctl: u8,
    col_start: u32,
    col_end: u32,
    row_start: u32,
    row_end: u32,
    col: u32,
    row: u32,
    command: Option<u8>,
    args: Vec<u32>,
    high: Option<u8>,
}
#[derive(Default)]
struct Matrix {
    ram: [u8; 8],
    display: bool,
    test: bool,
    intensity: u8,
    scan: u8,
    shift: Vec<u8>,
}
#[derive(Default)]
struct Sd {
    command: Vec<u8>,
    response: VecDeque<u8>,
    idle: bool,
    app: bool,
    write: Option<SdWrite>,
    reading: Option<u32>,
}
struct SdWrite {
    block: u32,
    multi: bool,
    /// The bytes after the token, none while the token is waited for.
    data: Option<Vec<u8>>,
}
enum Kind {
    Sht31 {
        sample: Option<([u8; 6], f64)>,
    },
    Mpu6050,
    Oled(Box<Oled>),
    Tft(Box<Tft>),
    Matrix(Matrix),
    Registers,
    /// The converter: its four registers and when the conversion is ready.
    Ads1115 {
        words: [u16; 4],
        ready: f64,
    },
    Mcp4725,
    Ov2640 {
        bank: usize,
        banks: Box<[[u8; 256]; 2]>,
    },
    MotorHat,
    Urm09,
    Sd(Sd),
    Ws2812(Vec<u8>),
}
pub struct Device {
    kind: Kind,
    pointer: usize,
    registers: [u8; 256],
}
impl Device {
    fn new(kind: u32) -> Device {
        let mut registers = [0; 256];
        let kind = match kind {
            0 => Kind::Sht31 { sample: None },
            1 => {
                registers[0x75] = 0x68;
                registers[0x6b] = 0x40;
                Kind::Mpu6050
            }
            2 => Kind::Oled(Box::new(Oled {
                ram: vec![0; 1024],
                display: false,
                invert: false,
                all: false,
                mode: 2,
                col: 0,
                page: 0,
                col_start: 0,
                col_end: 127,
                page_start: 0,
                page_end: 7,
                remap: false,
                flip: false,
                start_line: 0,
                offset: 0,
                contrast: 127,
                pending: Vec::new(),
                need: 0,
            })),
            3 => Kind::Tft(Box::new(Tft {
                ram: vec![0; 128 * 160],
                display: false,
                sleep: true,
                invert: false,
                format: 0x55,
                madctl: 0,
                col_start: 0,
                col_end: 127,
                row_start: 0,
                row_end: 159,
                col: 0,
                row: 0,
                command: None,
                args: Vec::new(),
                high: None,
            })),
            4 => Kind::Matrix(Matrix {
                scan: 7,
                ..Matrix::default()
            }),
            6 => Kind::Ads1115 {
                words: [0; 4],
                ready: 0.0,
            },
            7 => Kind::Mcp4725,
            8 => {
                let mut banks = Box::new([[0; 256]; 2]);
                banks[1][10] = 0x26;
                banks[1][11] = 0x42;
                Kind::Ov2640 { bank: 0, banks }
            }
            9 => Kind::MotorHat,
            10 => Kind::Sd(Sd {
                idle: true,
                ..Sd::default()
            }),
            11 => Kind::Ws2812(Vec::new()),
            12 => Kind::Urm09,
            _ => Kind::Registers,
        };
        Device {
            kind,
            pointer: 0,
            registers,
        }
    }
    /// A burst write. `p`: what the device measures now (temperature and humidity; the converter's four inputs; the
    /// motor supply).
    fn write(&mut self, bytes: &[u8], micros: f64, p: [f64; 4]) -> R<i32> {
        let Some(first) = bytes.first().copied() else {
            return Ok(OK);
        };
        let registers = &mut self.registers;
        match &mut self.kind {
            Kind::Sht31 { sample } => {
                if bytes.len() != 2 {
                    return Ok(0);
                }
                match u16::from_be_bytes([first, bytes[1]]) {
                    0x30a2 => return Ok(OK | RESET),
                    0x2400 => {}
                    _ => return Ok(0),
                }
                let t = word(js_round((p[0] + 45.0) / 175.0 * 65535.0));
                let h = word(js_round(p[1] / 100.0 * 65535.0));
                *sample = Some((
                    [t[0], t[1], crc8(&t), h[0], h[1], crc8(&h)],
                    micros + 15000.0,
                ));
                Ok(OK)
            }
            Kind::Mpu6050 => {
                self.pointer = usize::from(first & 127);
                for value in &bytes[1..] {
                    let reg = self.pointer;
                    if ![0x6b, 0x1a, 0x1b, 0x1c, 0x19].contains(&reg) {
                        return Err(format!("MPU6050: 쓰기를 지원하지 않는 레지스터 0x{reg:x}"));
                    }
                    if reg == 0x6b && value & 128 != 0 {
                        return Ok(OK | RESET);
                    }
                    registers[reg] = *value;
                    self.pointer = (reg + 1) & 127;
                }
                Ok(OK)
            }
            Kind::Oled(s) => {
                // Control byte: Co=0, D/C# selects one complete command or data stream.
                if first != 0 && first != 0x40 {
                    return Err(
                        "SSD1306: 제어 바이트 0x00(명령) 또는 0x40(데이터)를 사용하세요.".into(),
                    );
                }
                for value in &bytes[1..] {
                    if first == 0x40 {
                        s.data(*value);
                    } else {
                        s.command(*value)?;
                    }
                }
                Ok(OK | TOUCHED)
            }
            Kind::Mcp4725 => {
                if bytes.len() < 2 {
                    return Ok(0);
                }
                let (a, b) = (u32::from(first), u32::from(bytes[1]));
                let value = if a & 0x40 != 0 {
                    (b << 4) | (bytes.get(2).map_or(0, |c| u32::from(*c)) >> 4)
                } else {
                    ((a & 15) << 8) | b
                };
                answer(|o| o.push(f64::from(value) * 3.3 / 4096.0));
                Ok(OK | OUTPUT)
            }
            Kind::Ov2640 { bank, banks } => {
                for (pointer, value) in (usize::from(first)..).zip(&bytes[1..]) {
                    let reg = pointer & 255;
                    if reg == 255 {
                        *bank = usize::from(value & 1);
                    } else if !(*bank == 1 && (reg == 10 || reg == 11)) {
                        banks[*bank][reg] = *value;
                    }
                }
                self.pointer = usize::from(first);
                Ok(OK)
            }
            Kind::Ads1115 { words, ready } => {
                self.pointer = usize::from(first);
                if bytes.len() == 3 {
                    words[self.pointer & 3] = u16::from_be_bytes([bytes[1], bytes[2]]);
                    if self.pointer == 1 {
                        let config = usize::from(words[1]);
                        let mux = config >> 12 & 7;
                        let gain = [6.144, 4.096, 2.048, 1.024, 0.512, 0.256, 0.256, 0.256]
                            [config >> 9 & 7];
                        let v = if mux >= 4 {
                            p[mux - 4]
                        } else {
                            p[[0, 0, 1, 2][mux]] - p[[1, 3, 3, 3][mux]]
                        };
                        words[0] = u16::from_be_bytes(signed(v / gain * 32768.0));
                        *ready = micros + 8000.0;
                    }
                }
                Ok(OK)
            }
            _ => {
                self.pointer = usize::from(first);
                for (i, value) in bytes[1..].iter().enumerate() {
                    registers[(self.pointer + i) & 255] = *value;
                }
                if !matches!(self.kind, Kind::MotorHat) {
                    return Ok(OK);
                }
                let r = |i: usize| i32::from(self.registers[i]);
                let duty = |n: usize| -> f64 {
                    let b = 6 + n * 4;
                    let (on, off) = (r(b) | r(b + 1) << 8, r(b + 2) | r(b + 3) << 8);
                    if off & 4096 != 0 {
                        0.0
                    } else if on & 4096 != 0 {
                        1.0
                    } else {
                        f64::from((off - on + 4096) & 4095) / 4096.0
                    }
                };
                answer(|o| {
                    o.extend(
                        [(1, 0), (2, 0), (3, 5), (4, 5)].map(|(a, b)| duty(a) * duty(b) * p[0]),
                    );
                });
                Ok(OK | OUTPUT)
            }
        }
    }
    /// `count` bytes into the output, or none when the device does not answer. `p`: the seven readings of the motion
    /// sensor's axes, or the measured distance.
    fn read(&mut self, count: usize, micros: f64, p: [f64; 6]) -> Option<Vec<u8>> {
        let registers = &mut self.registers;
        match &mut self.kind {
            Kind::Sht31 { sample } => {
                let (bytes, _) = sample.filter(|(_, ready)| micros >= *ready && count == 6)?;
                *sample = None;
                return Some(bytes.to_vec());
            }
            Kind::Mpu6050 => {
                if registers[0x6b] & 0x40 == 0 {
                    let a =
                        [16384.0, 8192.0, 4096.0, 2048.0][usize::from(registers[0x1c] >> 3 & 3)];
                    let g = [131.0, 65.5, 32.8, 16.4][usize::from(registers[0x1b] >> 3 & 3)];
                    let values = [
                        p[0] * a,
                        p[1] * a,
                        p[2] * a,
                        (25.0 - 36.53) * 340.0,
                        p[3] * g,
                        p[4] * g,
                        p[5] * g,
                    ];
                    for (i, v) in values.into_iter().enumerate() {
                        registers[0x3b + 2 * i..0x3d + 2 * i].copy_from_slice(&signed(v));
                    }
                }
                let pointer = &mut self.pointer;
                return Some(
                    (0..count)
                        .map(|_| {
                            let value = registers[*pointer];
                            *pointer = (*pointer + 1) & 127;
                            value
                        })
                        .collect(),
                );
            }
            Kind::Oled(_) | Kind::Tft(_) | Kind::Matrix(_) => return None,
            Kind::Ads1115 { words, ready } => {
                if self.pointer == 0 && micros < *ready {
                    return None;
                }
                let bytes = words[self.pointer & 3].to_be_bytes();
                return Some((0..count).map(|i| bytes[i % 2]).collect());
            }
            Kind::Urm09 => registers[3..5].copy_from_slice(&word(p[0])),
            _ => {}
        }
        let pointer = &mut self.pointer;
        let kind = &self.kind;
        Some(
            (0..count)
                .map(|_| {
                    let reg = *pointer & 255;
                    *pointer += 1;
                    match kind {
                        Kind::Ov2640 { bank, .. } if reg == 255 => *bank as u8,
                        Kind::Ov2640 { bank, banks } => banks[*bank][reg],
                        _ => registers[reg],
                    }
                })
                .collect(),
        )
    }
    /// A byte on SPI. `data`: the D/C pin of a screen is high; `card`: the number of the part's open card, or -1.
    /// → what the call did; the answer byte is the first number of the output.
    fn transfer(&mut self, value: u8, data: bool, card: i32) -> R<i32> {
        let mut back = 255;
        let did = match &mut self.kind {
            Kind::Tft(s) => s.transfer(value, data)?,
            Kind::Matrix(s) => {
                s.shift.push(value);
                if s.shift.len() > 2 {
                    s.shift.remove(0);
                }
                OK
            }
            Kind::Ws2812(bytes) => {
                bytes.push(value);
                if bytes.len() < 9 {
                    OK
                } else {
                    // Three SPI bits a WS2812 bit: 110 is a one, anything else a zero.
                    let bits: Vec<u8> = bytes
                        .iter()
                        .flat_map(|b| (0..8).rev().map(move |i| b >> i & 1))
                        .collect();
                    let grb = bits
                        .chunks(3)
                        .fold(0u32, |v, b| v << 1 | u32::from(b == [1, 1, 0]));
                    bytes.clear();
                    answer(|o| o.extend([255.0, f64::from(grb)]));
                    return Ok(OK | OUTPUT);
                }
            }
            Kind::Sd(s) => match s.transfer(value, card)? {
                Some((byte, wrote)) => {
                    back = byte;
                    if wrote {
                        OK | OUTPUT
                    } else {
                        OK
                    }
                }
                None => return Ok(NEED_CARD),
            },
            _ => OK,
        };
        answer(|o| o.push(f64::from(back)));
        Ok(did)
    }
}
impl Oled {
    fn data(&mut self, value: u8) {
        self.ram[self.page * 128 + self.col] = value;
        match self.mode {
            1 => {
                self.page += 1;
                if self.page > self.page_end {
                    self.page = self.page_start;
                    self.col += 1;
                    if self.col > self.col_end {
                        self.col = self.col_start;
                    }
                }
            }
            0 => {
                self.col += 1;
                if self.col > self.col_end {
                    self.col = self.col_start;
                    self.page += 1;
                    if self.page > self.page_end {
                        self.page = self.page_start;
                    }
                }
            }
            _ => self.col = (self.col + 1) & 127,
        }
    }
    fn command(&mut self, value: u8) -> R<()> {
        if self.need > 0 {
            self.pending.push(value);
            self.need -= 1;
            if self.need > 0 {
                return Ok(());
            }
            let pending = std::mem::take(&mut self.pending);
            let (a, b) = (pending[1], pending.get(2).copied().unwrap_or(0));
            match pending[0] {
                0x20 if a > 2 => return Err("SSD1306: 주소 모드는 0~2입니다.".into()),
                0x20 => self.mode = a,
                0x21 if a > b || b > 127 => return Err("SSD1306: 열 주소 범위 0~127".into()),
                0x21 => (self.col_start, self.col_end, self.col) = (a.into(), b.into(), a.into()),
                0x22 if a > b || b > 7 => return Err("SSD1306: 페이지 주소 범위 0~7".into()),
                0x22 => {
                    (self.page_start, self.page_end, self.page) = (a.into(), b.into(), a.into())
                }
                0x81 => self.contrast = a,
                0xd3 => self.offset = a & 63,
                0xa8 if a != 63 => return Err("SSD1306: 64행 MUX만 지원합니다.".into()),
                _ => {}
            }
            return Ok(());
        }
        let count = match value {
            0x21 | 0x22 => 2,
            0x20 | 0x81 | 0xa8 | 0xd3 | 0xd5 | 0xd9 | 0xda | 0xdb | 0x8d => 1,
            _ => 0,
        };
        if count > 0 {
            self.pending = vec![value];
            self.need = count;
            return Ok(());
        }
        match value {
            0..=0xf => self.col = self.col & 0x70 | usize::from(value),
            0x10..=0x17 => self.col = self.col & 15 | usize::from(value & 7) << 4,
            0x40..=0x7f => self.start_line = value & 63,
            0xb0..=0xb7 => self.page = usize::from(value & 7),
            0xae | 0xaf => self.display = value == 0xaf,
            0xa6 | 0xa7 => self.invert = value == 0xa7,
            0xa4 | 0xa5 => self.all = value == 0xa5,
            0xa0 | 0xa1 => self.remap = value == 0xa1,
            0xc0 | 0xc8 => self.flip = value == 0xc8,
            0xe3 => {}
            _ => return Err(format!("SSD1306: 지원하지 않는 명령 0x{value:x}")),
        }
        Ok(())
    }
}
impl Tft {
    fn transfer(&mut self, value: u8, data: bool) -> R<i32> {
        const FORMAT: &str = "ST7735: RGB565(0x55)만 지원합니다.";
        if !data {
            self.command = Some(value);
            self.args.clear();
            self.high = None;
            match value {
                0x01 => return Ok(OK | RESET),
                0x10 | 0x11 => self.sleep = value == 0x10,
                0x28 | 0x29 => self.display = value == 0x29,
                0x20 | 0x21 => self.invert = value == 0x21,
                0x2c => (self.col, self.row) = (self.col_start, self.row_start),
                0x00 | 0x2a | 0x2b | 0x36 | 0x3a => {}
                _ => return Err(format!("ST7735: 지원하지 않는 명령 0x{value:x}")),
            }
            return Ok(OK | TOUCHED);
        }
        match self.command {
            Some(0x2c) => {
                if self.format != 0x55 {
                    return Err(FORMAT.into());
                }
                let Some(high) = self.high.take() else {
                    self.high = Some(value);
                    return Ok(OK);
                };
                let (mut x, mut y) = (i64::from(self.col), i64::from(self.row));
                if self.madctl & 0x20 != 0 {
                    (x, y) = (y, x);
                }
                if self.madctl & 0x40 != 0 {
                    x = 127 - x;
                }
                if self.madctl & 0x80 != 0 {
                    y = 159 - y;
                }
                let mut color = u16::from_be_bytes([high, value]);
                if self.madctl & 8 != 0 {
                    color = color & 0x7e0 | (color & 31) << 11 | color >> 11 & 31;
                }
                if (0..128).contains(&x) && (0..160).contains(&y) {
                    self.ram[(y * 128 + x) as usize] = color;
                }
                self.col += 1;
                if self.col > self.col_end {
                    self.col = self.col_start;
                    self.row += 1;
                    if self.row > self.row_end {
                        self.row = self.row_start;
                    }
                }
                Ok(OK | TOUCHED)
            }
            Some(command @ (0x2a | 0x2b)) => {
                self.args.push(value.into());
                if self.args.len() > 4 {
                    return Err("ST7735: 주소 데이터는 4바이트입니다.".into());
                }
                if self.args.len() == 4 {
                    let (a, b) = (
                        self.args[0] * 256 + self.args[1],
                        self.args[2] * 256 + self.args[3],
                    );
                    if a > b || b > 161 {
                        return Err("ST7735: 주소 창이 범위를 벗어났습니다.".into());
                    }
                    if command == 0x2a {
                        (self.col_start, self.col_end) = (a, b);
                    } else {
                        (self.row_start, self.row_end) = (a, b);
                    }
                }
                Ok(OK)
            }
            Some(0x36) => {
                self.madctl = value;
                Ok(OK | TOUCHED)
            }
            Some(0x3a) if value != 0x55 => Err(FORMAT.into()),
            Some(0x3a) => {
                self.format = value;
                Ok(OK)
            }
            _ => Err("ST7735: 데이터에 앞서 지원하는 쓰기 명령을 보내세요.".into()),
        }
    }
}
impl Matrix {
    /// The rising edge of LOAD: the last two bytes are a register and its value.
    fn latch(&mut self) -> R<i32> {
        let shift = std::mem::take(&mut self.shift);
        let [reg, value] = shift[..] else {
            return Ok(OK);
        };
        match reg {
            1..=8 => self.ram[usize::from(reg - 1)] = value,
            9 if value != 0 => {
                return Err("MAX7219: 매트릭스는 no-decode(0) 모드를 사용하세요.".into());
            }
            0 | 9 => {}
            10 => self.intensity = value & 15,
            11 => self.scan = value & 7,
            12 => self.display = value & 1 != 0,
            15 => self.test = value & 1 != 0,
            _ => return Err("MAX7219: 지원하지 않는 레지스터입니다.".into()),
        }
        Ok(OK | TOUCHED)
    }
}
impl Sd {
    /// SPI-mode SD card: CMD0/8/55/41/58 init, CMD9/10 registers, CMD13 status, CMD16 block length, CMD17/18 single
    /// and multi block read, CMD24/25 single and multi block write, CMD12 stop. SDHC block addressing.
    /// → the byte back and whether a block was written, or none when the card is not open yet.
    fn transfer(&mut self, value: u8, card: i32) -> R<Option<(u8, bool)>> {
        let open = card >= 0;
        if let Some(w) = &mut self.write {
            match &mut w.data {
                None if self.response.is_empty() => {
                    if value == 0xfe || value == 0xfc {
                        w.data = Some(Vec::with_capacity(514));
                    } else if value == 0xfd && w.multi {
                        self.write = None;
                        self.response = [0xff, 0x00, 0xff].into();
                    }
                    return Ok(Some((255, false)));
                }
                None => {}
                Some(data) => {
                    if data.len() == 513 && !open {
                        return Ok(None);
                    }
                    data.push(value);
                    if data.len() < 514 {
                        return Ok(Some((255, false)));
                    }
                    let mut block = [0; 512];
                    block.copy_from_slice(&data[..512]);
                    let (n, multi) = (w.block, w.multi);
                    if with_card(card as usize, |disk| disk.write(n, &block)).is_err() {
                        self.write = None;
                        self.response = [0x0d].into();
                        return Ok(Some((255, false)));
                    }
                    if multi {
                        w.block += 1;
                        w.data = None;
                        self.response = [0x05, 0x00, 0xff].into();
                    } else {
                        self.write = None;
                        self.response = [0x05, 0x00, 0x00, 0xff].into();
                    }
                    return Ok(Some((255, true)));
                }
            }
        }
        if self.reading.is_some() && value != 0xff {
            self.response.clear();
            self.reading = None;
        }
        let block = |n: u32| -> R<Vec<u8>> {
            let data = said(with_card(card as usize, |disk| disk.read(n)))?;
            Ok([&[0xfe], &data[..], &[0xff, 0xff]].concat())
        };
        if !self.response.is_empty() {
            let next = self.reading.filter(|_| self.response.len() == 1);
            if next.is_some() && !open {
                return Ok(None);
            }
            let byte = self.response.pop_front().unwrap_or(255);
            if let Some(n) = next {
                self.reading = Some(n + 1);
                self.response.push_back(0xff);
                let data = block(n + 1).inspect_err(|_| self.response.clear())?;
                self.response.extend(data);
            }
            return Ok(Some((byte, false)));
        }
        if self.command.is_empty() {
            if value & 0xc0 == 0x40 {
                self.command.push(value);
            }
            return Ok(Some((255, false)));
        }
        if self.command.len() == 5 && !open {
            return Ok(None);
        }
        self.command.push(value);
        if self.command.len() < 6 {
            return Ok(Some((255, false)));
        }
        let c = std::mem::take(&mut self.command);
        let (cmd, arg) = (c[0] & 63, u32::from_be_bytes([c[1], c[2], c[3], c[4]]));
        let sectors = said(with_card(card as usize, |disk| Ok(disk.sectors)))?;
        let r1 = u8::from(self.idle);
        let response: Vec<u8> = match cmd {
            12 => {
                self.reading = None;
                vec![0xff, 0x00]
            }
            0 => {
                self.idle = true;
                vec![1]
            }
            8 => vec![r1, 0, 0, 1, 0xaa],
            55 => {
                self.app = true;
                vec![r1]
            }
            41 if self.app => {
                self.idle = false;
                self.app = false;
                vec![0]
            }
            58 => vec![r1, 0x40, 0xff, 0x80, 0],
            _ if self.idle => vec![5],
            9 => {
                let size = (sectors / 1024 - 1).to_be_bytes();
                let mut csd = vec![0, 0xff, 0xfe, 0x40, 0x0e, 0x00, 0x32, 0x5b, 0x59, 0x00];
                csd.extend([size[1] & 0x3f, size[2], size[3]]);
                csd.extend([0x7f, 0x80, 0x0a, 0x40, 0x00, 0x01, 0xff, 0xff]);
                csd
            }
            10 => {
                let mut cid = vec![0, 0xff, 0xfe, 0x03, 0x53, 0x44];
                cid.extend(b"STMSD");
                cid.extend([0x10, 0x12, 0x34, 0x56, 0x78, 0x01, 0x9a, 0x01, 0xff, 0xff]);
                cid
            }
            13 => vec![0, 0],
            16 => vec![if arg == 512 { 0 } else { 0x40 }],
            17 | 18 | 24 | 25 if arg >= sectors => vec![0x40],
            17 | 18 => {
                if cmd == 18 {
                    self.reading = Some(arg);
                }
                [vec![0, 0xff], block(arg)?].concat()
            }
            24 | 25 => {
                self.write = Some(SdWrite {
                    block: arg,
                    multi: cmd == 25,
                    data: None,
                });
                vec![0]
            }
            _ => vec![4],
        };
        self.response = response.into();
        Ok(Some((255, false)))
    }
}

// ---------- HD44780 (lcd.js) ----------

/// Independent HD44780-compatible write-side model; no vendor library is bundled.
pub struct Lcd {
    ram: [u8; 128],
    cgram: [u8; 64],
    address: i32,
    in_cgram: bool,
    eight_bit: bool,
    half: Option<(u8, bool)>,
    display: bool,
    cursor: bool,
    blink: bool,
    increment: i32,
    entry_shift: bool,
    shift: i32,
    busy_until: f64,
    powered: bool,
    enable: bool,
}
impl Lcd {
    fn new() -> Lcd {
        Lcd {
            ram: [32; 128],
            cgram: [0; 64],
            address: 0,
            in_cgram: false,
            eight_bit: true,
            half: None,
            display: false,
            cursor: false,
            blink: false,
            increment: 1,
            entry_shift: false,
            shift: 0,
            busy_until: 0.0,
            powered: false,
            enable: false,
        }
    }
    fn receive(&mut self, value: u8, data: bool, micros: f64) {
        if micros < self.busy_until {
            return;
        }
        let on = |bit: u8| value & bit != 0;
        if data {
            let memory: &mut [u8] = if self.in_cgram {
                &mut self.cgram
            } else {
                &mut self.ram
            };
            let size = memory.len() as i32;
            memory[(self.address % size) as usize] = value;
            self.address = (self.address + self.increment + size) % size;
            if self.entry_shift && !self.in_cgram {
                self.shift = (self.shift + self.increment + 40) % 40;
            }
        } else if on(128) {
            self.address = i32::from(value & 127);
            self.in_cgram = false;
        } else if on(64) {
            self.address = i32::from(value & 63);
            self.in_cgram = true;
        } else if on(32) {
            self.eight_bit = on(16);
            self.half = None;
        } else if on(16) {
            if on(8) {
                self.shift = (self.shift + if on(4) { -1 } else { 1 } + 40) % 40;
            } else {
                self.address = (self.address + if on(4) { 1 } else { -1 } + 128) % 128;
            }
        } else if on(8) {
            (self.display, self.cursor, self.blink) = (on(4), on(2), on(1));
        } else if on(4) {
            self.increment = if on(2) { 1 } else { -1 };
            self.entry_shift = on(1);
        } else if value == 2 || value == 1 {
            if value == 1 {
                self.ram = [32; 128];
            }
            self.address = 0;
            self.shift = 0;
            self.in_cgram = false;
        }
        let slow = !data && (value == 1 || value == 2);
        self.busy_until = micros + if slow { 1520.0 } else { 37.0 };
    }
    /// The voltages of pins 1 – 14 (not a number where there is none); whether the glass shows.
    fn update(&mut self, v: &[f64], fault: bool, micros: f64) -> bool {
        let (gnd, supply) = (v[0], v[1]);
        let across = supply - gnd;
        if fault || !(4.5..=5.5).contains(&across) {
            if self.powered {
                *self = Lcd::new();
            }
            self.enable = false;
            return false;
        }
        self.powered = true;
        let bit = |n: usize| -> Option<bool> {
            let level = v[n - 1] - gnd;
            if level >= 2.0 {
                Some(true)
            } else if level <= 0.8 {
                Some(false)
            } else {
                None
            }
        };
        let enable = bit(6) == Some(true);
        if let (true, false, Some(rs), Some(false)) = (self.enable, enable, bit(4), bit(5)) {
            let data: Vec<Option<bool>> = (7..=14).map(bit).collect();
            let value = |bits: &[Option<bool>]| {
                bits.iter()
                    .enumerate()
                    .fold(0u8, |v, (i, b)| v | u8::from(*b == Some(true)) << i)
            };
            if self.eight_bit {
                let byte = value(&data);
                if data.iter().all(Option::is_some) || byte == 0x20 || byte == 0x30 {
                    self.receive(byte, rs, micros);
                }
            } else if data[4..].iter().all(Option::is_some) {
                let nibble = value(&data[4..]);
                match self.half.take() {
                    None => self.half = Some((nibble, rs)),
                    Some((first, was)) if was == rs => {
                        self.receive(first << 4 | nibble, rs, micros)
                    }
                    Some(_) => {}
                }
            }
        }
        self.enable = enable;
        v[2] - gnd < supply - gnd - 1.0
    }
    /// → powered, visible, cursor, blink (lit now), address, shift, the 32 codes shown, the 64 bytes of CGRAM.
    fn snapshot(&self, contrast: bool, micros: f64) {
        let lit = self.blink && (micros / 400_000.0).floor() % 2.0 == 0.0;
        answer(|o| {
            o.extend(
                [
                    self.powered,
                    self.powered && self.display && contrast,
                    self.cursor,
                    lit,
                ]
                .map(|b| f64::from(u8::from(b))),
            );
            o.extend([self.address, self.shift].map(f64::from));
            for base in [0, 64] {
                o.extend(
                    (0..16).map(|i| f64::from(self.ram[(base + (i + self.shift) % 40) as usize])),
                );
            }
            o.extend(self.cgram.map(f64::from));
        });
    }
}

// ---------- DS3231 and AT24C32 (ds3231.js) ----------

const DAY: i64 = 86400;
fn bcd(n: i64) -> u8 {
    (((n / 10) << 4) | (n % 10)) as u8
}
fn dec(v: u8) -> i64 {
    i64::from(v >> 4) * 10 + i64::from(v & 15)
}
#[derive(Clone, Copy)]
struct Fields {
    sec: i64,
    min: i64,
    hour: i64,
    date: i64,
    month: i64,
    year: i64,
}
/// `Date.UTC(...) / 1000`: fields past their range carry over.
fn seconds(f: &Fields) -> i64 {
    let months = f.month - 1;
    let (y, m) = (f.year + months.div_euclid(12), months.rem_euclid(12) + 1);
    let y = if m <= 2 { y - 1 } else { y };
    let (era, yoe) = (y.div_euclid(400), y.rem_euclid(400));
    let doy = (153 * ((m + 9) % 12) + 2) / 5;
    let days = era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719_468;
    (days + f.date - 1) * DAY + f.hour * 3600 + f.min * 60 + f.sec
}
fn fields_of(t: i64) -> Fields {
    let (z, s) = (t.div_euclid(DAY) + 719_468, t.rem_euclid(DAY));
    let (era, doe) = (z.div_euclid(146_097), z.rem_euclid(146_097));
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    Fields {
        sec: s % 60,
        min: s / 60 % 60,
        hour: s / 3600,
        date: doy - (153 * mp + 2) / 5 + 1,
        month,
        year: yoe + era * 400 + i64::from(month <= 2),
    }
}
fn hour_of(v: u8) -> i64 {
    if v & 0x40 != 0 {
        dec(v & 0x1f) % 12 + if v & 0x20 != 0 { 12 } else { 0 }
    } else {
        dec(v & 0x3f)
    }
}
/// DS3231 RTC (Analog Devices/Maxim DS3231 datasheet, Figure 1 "Timekeeping Registers", Control/Status, Aging,
/// Temperature). The clock keeps registers 00h-06h as written and adds the seconds counted since, so a set time runs
/// on; a module with its backup battery starts at the PC's local time. Alarm flags follow the alarm registers.
pub struct Rtc {
    regs: [u8; 19],
    pointer: usize,
    at: f64,
    h12: bool,
    checked: i64,
    fields: Fields,
    dow: i64,
    dow_day: i64,
}
impl Rtc {
    fn new(fields: Fields, dow: i64) -> Rtc {
        let mut regs = [0; 19];
        regs[0x0e] = 0x1c; // INTCN = 1, RS2/RS1 = 1
        regs[0x0f] = 0x08; // EN32kHz = 1 (power-on values)
        let t = seconds(&fields);
        Rtc {
            regs,
            pointer: 0,
            at: 0.0,
            h12: false,
            checked: t,
            fields,
            dow,
            dow_day: t.div_euclid(DAY),
        }
    }
    /// Clock time in seconds (local time written as UTC) at `micros` of the run.
    fn time(&self, micros: f64) -> i64 {
        seconds(&self.fields) + ((micros - self.at) / 1e6).floor().max(0.0) as i64
    }
    fn dow_at(&self, t: i64) -> i64 {
        (self.dow - 1 + t.div_euclid(DAY) - self.dow_day).rem_euclid(7) + 1
    }
    /// Alarm 1 (07h-0Ah: seconds, minutes, hours, day/date with A1M1-A1M4) and alarm 2 (0Bh-0Dh, at seconds 00).
    fn alarm(&self, t: i64, first: bool) -> bool {
        let (r, f) = (&self.regs, fields_of(t));
        let masked = |i: usize| r[i] & 0x80 != 0;
        let sec = if first {
            masked(7) || f.sec == dec(r[7] & 0x7f)
        } else {
            f.sec == 0
        };
        let o = if first { 8 } else { 11 };
        let day = r[o + 2];
        sec && (masked(o) || f.min == dec(r[o] & 0x7f))
            && (masked(o + 1) || f.hour == hour_of(r[o + 1]))
            && (masked(o + 2)
                || if day & 0x40 != 0 {
                    self.dow_at(t) == i64::from(day & 15)
                } else {
                    f.date == dec(day & 0x3f)
                })
    }
    fn update_alarms(&mut self, micros: f64) {
        let t = self.time(micros);
        for u in (self.checked + 1).max(t - 2 * DAY)..=t {
            self.regs[0x0f] |= u8::from(self.alarm(u, true)) | u8::from(self.alarm(u, false)) << 1;
        }
        self.checked = self.checked.max(t);
    }
    fn register(&mut self, reg: usize, micros: f64, temperature: f64) -> u8 {
        let t = self.time(micros);
        let f = fields_of(t);
        // Temperature: 10-bit two's complement in 0.25 °C steps (MSB integer part, LSB bits 7-6 the fraction).
        let celsius = if temperature.is_nan() {
            0.0
        } else {
            temperature.clamp(-128.0, 127.75)
        };
        let q = to_int32(js_round(celsius * 4.0));
        match reg {
            0 => bcd(f.sec),
            1 => bcd(f.min),
            2 if self.h12 => {
                let hour = if f.hour % 12 == 0 { 12 } else { f.hour % 12 };
                0x40 | if f.hour >= 12 { 0x20 } else { 0 } | bcd(hour)
            }
            2 => bcd(f.hour),
            3 => self.dow_at(t) as u8,
            4 => bcd(f.date),
            5 => bcd(f.month) | if f.year >= 2100 { 0x80 } else { 0 },
            6 => bcd(f.year % 100),
            0x0f => {
                self.update_alarms(micros);
                self.regs[reg]
            }
            0x11 => (q >> 2) as u8,
            0x12 => ((q & 3) << 6) as u8,
            _ => self.regs[reg],
        }
    }
    /// A burst write: the register pointer, then registers from it on (00h-12h, wrapping).
    fn write(&mut self, bytes: &[u8], micros: f64) -> bool {
        let mut reg = bytes.first().map_or(0, |b| usize::from(*b));
        if reg > 0x12 {
            return false;
        }
        let values = bytes.get(1..).unwrap_or(&[]);
        let time = (0..values.len()).any(|i| (reg + i) % 19 <= 6);
        self.pointer = reg;
        if values.is_empty() {
            return true;
        }
        let mut dow = self.dow;
        if time {
            // The time registers hold what was written; the seconds already counted are folded in first, keeping the
            // sub-second phase. The day-of-week register is its own counter (it does not follow a written date).
            self.update_alarms(micros);
            let t = self.time(micros);
            dow = self.dow_at(t);
            self.fields = fields_of(t);
            self.at = micros - (micros - self.at) % 1e6;
        }
        for v in values.iter().copied() {
            let f = &mut self.fields;
            match reg {
                0 => {
                    f.sec = dec(v & 0x7f);
                    self.at = micros; // writing the seconds resets the countdown chain
                }
                1 => f.min = dec(v & 0x7f),
                2 => {
                    self.h12 = v & 0x40 != 0;
                    f.hour = hour_of(v);
                }
                3 => dow = i64::from(v & 7).max(1),
                4 => f.date = dec(v & 0x3f),
                5 => {
                    f.month = dec(v & 0x1f);
                    f.year = 2000 + f.year % 100 + if v & 0x80 != 0 { 100 } else { 0 };
                }
                6 => f.year = 2000 + dec(v) + if f.year >= 2100 { 100 } else { 0 },
                0x0e => self.regs[reg] = v & !0x20, // CONV: the conversion is done at once
                0x0f => self.regs[reg] = self.regs[reg] & v & 0x83 | v & 0x08, // OSF, A2F, A1F can only be cleared
                0x11.. => {}
                _ => self.regs[reg] = v,
            }
            reg = (reg + 1) % 19;
        }
        if time {
            let t = self.time(micros);
            self.dow = dow;
            self.dow_day = t.div_euclid(DAY);
            self.checked = t;
        }
        self.pointer = reg;
        true
    }
}
/// AT24C32: 4096 bytes, erased to FFh. A write sets the 12-bit word address, then fills one 32-byte page (wrapping).
pub struct Eeprom {
    data: Vec<u8>,
    address: usize,
}

// ---------- the exports ----------

thread_local! {
    static ERROR: RefCell<String> = const { RefCell::new(String::new()) };
}
pub(crate) fn result(r: R<i32>) -> i32 {
    r.unwrap_or_else(|message| {
        ERROR.with(|e| *e.borrow_mut() = message);
        FAILED
    })
}
pub(crate) fn bytes(n: u32) -> Vec<u8> {
    input(|i| {
        i.iter()
            .take(n as usize)
            .map(|v| to_int32(*v) as u8)
            .collect()
    })
}
// SAFETY of the uses: the addresses are those the `_new` exports answered, kept by the JavaScript faces and freed only
// when those are collected.
macro_rules! at {
    ($p:expr) => {
        unsafe { &mut *$p }
    };
}
macro_rules! free {
    ($p:expr) => {
        drop(unsafe { Box::from_raw($p) })
    };
}
/// Where the message of the last -1 is, and its length in the high half.
#[no_mangle]
pub extern "C" fn stm_dev_error() -> u64 {
    ERROR.with(|e| {
        let e = e.borrow();
        (e.len() as u64) << 32 | e.as_ptr() as usize as u64
    })
}
#[no_mangle]
pub extern "C" fn stm_dev_new(kind: u32) -> *mut Device {
    Box::into_raw(Box::new(Device::new(kind)))
}
#[no_mangle]
pub extern "C" fn stm_dev_free(device: *mut Device) {
    free!(device);
}
/// The `n` bytes of the input written to the device.
#[no_mangle]
pub extern "C" fn stm_dev_write(
    device: *mut Device,
    n: u32,
    micros: f64,
    a: f64,
    b: f64,
    c: f64,
    d: f64,
) -> i32 {
    result(at!(device).write(&bytes(n), micros, [a, b, c, d]))
}
/// The count of bytes in the output, -2 when the device does not answer.
#[allow(clippy::too_many_arguments)]
#[no_mangle]
pub extern "C" fn stm_dev_read(
    device: *mut Device,
    count: u32,
    micros: f64,
    a: f64,
    b: f64,
    c: f64,
    d: f64,
    e: f64,
    f: f64,
) -> i32 {
    match at!(device).read(count as usize, micros, [a, b, c, d, e, f]) {
        Some(list) => {
            answer(|o| o.extend(list.iter().map(|b| f64::from(*b))));
            list.len() as i32
        }
        None => NOTHING,
    }
}
#[no_mangle]
pub extern "C" fn stm_dev_transfer(device: *mut Device, value: u32, data: u32, card: i32) -> i32 {
    result(at!(device).transfer(value as u8, data != 0, card))
}
/// The LOAD pin of a matrix: 1 latches what was shifted in, 0 drops it.
#[no_mangle]
pub extern "C" fn stm_dev_latch(device: *mut Device, load: u32) -> i32 {
    let Kind::Matrix(m) = &mut at!(device).kind else {
        return NOTHING;
    };
    if load == 0 {
        m.shift.clear();
        return OK;
    }
    result(m.latch())
}
/// What the screen code reads of a device: 0 display, 1 invert, 2 all, 3 remap, 4 flip, 5 start line, 6 offset, 7
/// contrast, 8 sleep, 9 test, 10 intensity, 11 scan, 12 camera bank.
#[no_mangle]
pub extern "C" fn stm_dev_get(device: *mut Device, what: u32) -> u32 {
    match (&at!(device).kind, what) {
        (Kind::Oled(s), 0) => s.display.into(),
        (Kind::Oled(s), 1) => s.invert.into(),
        (Kind::Oled(s), 2) => s.all.into(),
        (Kind::Oled(s), 3) => s.remap.into(),
        (Kind::Oled(s), 4) => s.flip.into(),
        (Kind::Oled(s), 5) => s.start_line.into(),
        (Kind::Oled(s), 6) => s.offset.into(),
        (Kind::Oled(s), 7) => s.contrast.into(),
        (Kind::Tft(s), 0) => s.display.into(),
        (Kind::Tft(s), 1) => s.invert.into(),
        (Kind::Tft(s), 8) => s.sleep.into(),
        (Kind::Matrix(s), 0) => s.display.into(),
        (Kind::Matrix(s), 9) => s.test.into(),
        (Kind::Matrix(s), 10) => s.intensity.into(),
        (Kind::Matrix(s), 11) => s.scan.into(),
        (Kind::Ov2640 { bank, .. }, 12) => *bank as u32,
        _ => 0,
    }
}
/// Where the picture memory of a screen (or a bank of the camera's registers) is.
#[no_mangle]
pub extern "C" fn stm_dev_ram(device: *mut Device, bank: u32) -> usize {
    match &at!(device).kind {
        Kind::Oled(s) => s.ram.as_ptr() as usize,
        Kind::Tft(s) => s.ram.as_ptr() as usize,
        Kind::Matrix(s) => s.ram.as_ptr() as usize,
        Kind::Ov2640 { banks, .. } => banks[(bank & 1) as usize].as_ptr() as usize,
        _ => 0,
    }
}
#[no_mangle]
pub extern "C" fn stm_lcd_new() -> *mut Lcd {
    Box::into_raw(Box::new(Lcd::new()))
}
#[no_mangle]
pub extern "C" fn stm_lcd_free(lcd: *mut Lcd) {
    free!(lcd);
}
#[no_mangle]
pub extern "C" fn stm_lcd_receive(lcd: *mut Lcd, value: u32, data: u32, micros: f64) {
    at!(lcd).receive(value as u8, data != 0, micros);
}
/// The 14 voltages of the input; the snapshot is in the output.
#[no_mangle]
pub extern "C" fn stm_lcd_update(lcd: *mut Lcd, fault: u32, micros: f64) {
    let lcd = at!(lcd);
    let contrast = input(|v| lcd.update(v, fault != 0, micros));
    let shown = if lcd.powered { micros } else { 0.0 };
    lcd.snapshot(contrast, shown);
}
#[no_mangle]
pub extern "C" fn stm_lcd_snapshot(lcd: *mut Lcd, contrast: u32, micros: f64) {
    at!(lcd).snapshot(contrast != 0, micros);
}
/// 0 `powered`, 1 `display`.
#[no_mangle]
pub extern "C" fn stm_lcd_get(lcd: *mut Lcd, what: u32) -> u32 {
    let lcd = at!(lcd);
    u32::from(if what == 0 { lcd.powered } else { lcd.display })
}
#[no_mangle]
pub extern "C" fn stm_lcd_power(lcd: *mut Lcd, on: u32) {
    at!(lcd).powered = on != 0;
}
/// The local time the clock starts at: seconds, minutes, hours, date, month, year and day of the week (1 – 7).
#[no_mangle]
pub extern "C" fn stm_rtcdev_new(
    sec: i32,
    min: i32,
    hour: i32,
    date: i32,
    month: i32,
    year: i32,
    dow: i32,
) -> *mut Rtc {
    let [sec, min, hour, date, month, year, dow] =
        [sec, min, hour, date, month, year, dow].map(i64::from);
    let fields = Fields {
        sec,
        min,
        hour,
        date,
        month,
        year,
    };
    Box::into_raw(Box::new(Rtc::new(fields, dow)))
}
#[no_mangle]
pub extern "C" fn stm_rtcdev_free(rtc: *mut Rtc) {
    free!(rtc);
}
#[no_mangle]
pub extern "C" fn stm_rtcdev_time(rtc: *mut Rtc, micros: f64) -> f64 {
    at!(rtc).time(micros) as f64
}
#[no_mangle]
pub extern "C" fn stm_rtcdev_write(rtc: *mut Rtc, n: u32, micros: f64) -> u32 {
    at!(rtc).write(&bytes(n), micros).into()
}
#[no_mangle]
pub extern "C" fn stm_rtcdev_read(rtc: *mut Rtc, count: u32, micros: f64, temperature: f64) {
    let rtc = at!(rtc);
    let list: Vec<f64> = (0..count)
        .map(|_| {
            let v = rtc.register(rtc.pointer, micros, temperature);
            rtc.pointer = (rtc.pointer + 1) % 19;
            f64::from(v)
        })
        .collect();
    answer(|o| o.extend(list));
}
#[no_mangle]
pub extern "C" fn stm_eeprom_new() -> *mut Eeprom {
    Box::into_raw(Box::new(Eeprom {
        data: vec![255; 4096],
        address: 0,
    }))
}
#[no_mangle]
pub extern "C" fn stm_eeprom_free(eeprom: *mut Eeprom) {
    free!(eeprom);
}
#[no_mangle]
pub extern "C" fn stm_eeprom_write(eeprom: *mut Eeprom, n: u32) -> u32 {
    let (e, b) = (at!(eeprom), bytes(n));
    if b.len() < 2 {
        return u32::from(b.len() == 1); // the first address byte alone is acknowledged
    }
    e.address = (usize::from(b[0]) << 8 | usize::from(b[1])) & 4095;
    for v in &b[2..] {
        e.data[e.address] = *v;
        e.address = e.address & !31 | (e.address + 1) & 31;
    }
    1
}
#[no_mangle]
pub extern "C" fn stm_eeprom_read(eeprom: *mut Eeprom, count: u32) {
    let e = at!(eeprom);
    answer(|o| {
        for _ in 0..count {
            o.push(f64::from(e.data[e.address]));
            e.address = (e.address + 1) & 4095;
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    const NONE: [f64; 4] = [0.0; 4];

    #[test]
    fn a_humidity_sensor_answers_when_it_is_ready() {
        let mut d = Device::new(0);
        assert_eq!(d.write(&[0x24, 0x00], 0.0, [25.0, 50.0, 0.0, 0.0]), Ok(OK));
        assert_eq!(d.read(6, 1000.0, [0.0; 6]), None);
        let got = d.read(6, 15000.0, [0.0; 6]).unwrap();
        assert_eq!(got[2], crc8(&got[..2]));
        assert_eq!(d.read(6, 20000.0, [0.0; 6]), None);
        assert_eq!(d.write(&[0x30, 0xa2], 0.0, NONE), Ok(OK | RESET));
    }

    #[test]
    fn screens_take_commands_and_pictures() {
        let mut d = Device::new(2);
        assert_eq!(
            d.write(&[0, 0xaf, 0x20, 0, 0x21, 126, 127], 0.0, NONE),
            Ok(OK | TOUCHED)
        );
        d.write(&[0x40, 1, 2, 3], 0.0, NONE).unwrap();
        let Kind::Oled(s) = &d.kind else { panic!() };
        assert_eq!(
            (s.ram[126], s.ram[127], s.ram[254], s.display),
            (1, 2, 3, true)
        );
        assert!(d
            .write(&[0, 0x20, 3], 0.0, NONE)
            .unwrap_err()
            .contains("주소 모드"));
        let mut t = Device::new(3);
        for b in [0x2c, 0x00] {
            t.transfer(b, false, -1).unwrap();
        }
        assert!(t.transfer(1, true, -1).is_err());
        t.transfer(0x2c, false, -1).unwrap();
        t.transfer(0xf8, true, -1).unwrap();
        assert_eq!(t.transfer(0x00, true, -1), Ok(OK | TOUCHED));
        let Kind::Tft(s) = &t.kind else { panic!() };
        assert_eq!((s.ram[0], s.col), (0xf800, 1));
    }

    #[test]
    fn the_clock_runs_on_and_rolls_over() {
        let f = Fields {
            sec: 59,
            min: 59,
            hour: 23,
            date: 31,
            month: 12,
            year: 2099,
        };
        let mut rtc = Rtc::new(f, 5);
        assert_eq!(seconds(&fields_of(seconds(&f))), seconds(&f));
        let got: Vec<u8> = (0..7).map(|r| rtc.register(r, 1e6, 25.0)).collect();
        assert_eq!(got, [0, 0, 0, 6, 1, 0x81, 0]);
        assert_eq!(
            (
                rtc.register(0x11, 0.0, -0.25),
                rtc.register(0x12, 0.0, -0.25)
            ),
            (0xff, 0xc0)
        );
    }

    #[test]
    fn a_character_display_takes_bytes_and_nibbles() {
        let mut lcd = Lcd::new();
        lcd.receive(0x0c, false, 0.0);
        lcd.receive(b'A', true, 100.0);
        lcd.receive(b'B', true, 110.0); // busy: lost
        assert_eq!((lcd.ram[0], lcd.ram[1], lcd.display), (b'A', 32, true));
        assert!(!lcd.update(
            &[0.0, 3.3, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
            false,
            200.0
        ));
    }
}
