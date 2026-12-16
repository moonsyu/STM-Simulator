//! In-memory SD card (`src/sdcard.js`; feature 62): sparse 512-byte sectors, a FAT32 volume (8.3 names, FatFs
//! FF_USE_LFN=0 style) and a compact project encoding: `SD1:<sizeMB>:<base64 of [u32 sector][zero-RLE 512 B]...>`.
//!
//! The cards of a session are kept here by number; the JavaScript side has a face for each (its sectors through the
//! numeric exports), the FatFs functions of the interpreter work on them directly (interp/halsd.rs).

use crate::interp::halrtc::{civil_from_days, days_from_civil};
use serde_json::{json, Value};
use std::cell::RefCell;
use std::collections::BTreeMap;

pub const IMAGE_LIMIT: usize = 4 * 1024 * 1024;
const SIZES: [u32; 3] = [64, 128, 256];
const DEFAULT_MB: u32 = 64;
type Sector = [u8; 512];
const EMPTY: Sector = [0; 512];

/// FatFs result codes.
pub const FR: [(&str, u32); 20] = [
    ("OK", 0),
    ("DISK_ERR", 1),
    ("INT_ERR", 2),
    ("NOT_READY", 3),
    ("NO_FILE", 4),
    ("NO_PATH", 5),
    ("INVALID_NAME", 6),
    ("DENIED", 7),
    ("EXIST", 8),
    ("INVALID_OBJECT", 9),
    ("WRITE_PROTECTED", 10),
    ("INVALID_DRIVE", 11),
    ("NOT_ENABLED", 12),
    ("NO_FILESYSTEM", 13),
    ("MKFS_ABORTED", 14),
    ("TIMEOUT", 15),
    ("LOCKED", 16),
    ("NOT_ENOUGH_CORE", 17),
    ("TOO_MANY_OPEN_FILES", 18),
    ("INVALID_PARAMETER", 19),
];
pub const NOT_READY: u32 = 3;
pub const NO_FILE: u32 = 4;
pub const NO_PATH: u32 = 5;
pub const INVALID_NAME: u32 = 6;
pub const DENIED: u32 = 7;
pub const EXIST: u32 = 8;
pub const INVALID_OBJECT: u32 = 9;
pub const NOT_ENABLED: u32 = 12;
pub const NO_FILESYSTEM: u32 = 13;

/// A FatFs result other than FR_OK (`code`), or an error of the card itself (no code: it stops the program).
#[derive(Debug, Clone, PartialEq)]
pub struct CardError {
    pub code: Option<u32>,
    pub message: String,
}
pub type C<T> = Result<T, CardError>;
pub fn fat<T>(code: u32, message: impl Into<String>) -> C<T> {
    Err(CardError {
        code: Some(code),
        message: message.into(),
    })
}
fn plain<T>(message: impl Into<String>) -> C<T> {
    Err(CardError {
        code: None,
        message: message.into(),
    })
}
impl CardError {
    /// As the JavaScript side tells the two apart (sdcard.js `asked`).
    fn text(self) -> String {
        match self.code {
            Some(code) => format!("\u{1}FR{code}\u{1}{}", self.message),
            None => self.message,
        }
    }
}

pub struct Disk {
    pub size_mb: u32,
    pub sectors: u32,
    map: BTreeMap<u32, Box<Sector>>,
}
const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
pub fn base64(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for part in bytes.chunks(3) {
        let n = part.iter().fold(0u32, |n, b| (n << 8) | u32::from(*b)) << (8 * (3 - part.len()));
        for i in 0..4 {
            if i <= part.len() {
                out.push(char::from(B64[(n >> (18 - 6 * i)) as usize & 63]));
            } else {
                out.push('=');
            }
        }
    }
    out
}
fn unbase64(text: &str) -> Option<Vec<u8>> {
    let text = text.trim_end_matches('=').as_bytes();
    if text.len() % 4 == 1 {
        return None;
    }
    let mut out = Vec::with_capacity(text.len() / 4 * 3 + 2);
    for part in text.chunks(4) {
        let mut n = 0u32;
        for i in 0..4 {
            let digit = match part.get(i) {
                None => 0,
                Some(c) => B64.iter().position(|b| b == c)? as u32,
            };
            n = (n << 6) | digit;
        }
        out.extend_from_slice(&n.to_be_bytes()[1..part.len()]);
    }
    Some(out)
}
/// The size and the base64 part of an image text.
fn image_parts(text: &str) -> Option<(&str, &str)> {
    let (size, data) = text.strip_prefix("SD1:")?.split_once(':')?;
    let digits = !size.is_empty() && size.bytes().all(|b| b.is_ascii_digit());
    let data_ok = data.bytes().all(|b| b == b'=' || B64.contains(&b));
    (digits && data_ok).then_some((size, data))
}
impl Disk {
    pub fn new(size_mb: f64) -> C<Disk> {
        let Some(size) = SIZES.iter().find(|s| f64::from(**s) == size_mb) else {
            return plain("SD 카드 용량은 64/128/256 MB 중에서 선택하세요.");
        };
        Ok(Disk {
            size_mb: *size,
            sectors: size * 2048,
            map: BTreeMap::new(),
        })
    }
    fn at(&self, n: u32) -> C<&Sector> {
        if n >= self.sectors {
            return plain(format!("SD 블록 주소 범위를 벗어났습니다: {n}"));
        }
        Ok(self.map.get(&n).map_or(&EMPTY, |s| s))
    }
    pub fn read(&self, n: u32) -> C<Sector> {
        self.at(n).copied()
    }
    pub fn write(&mut self, n: u32, data: &Sector) -> C<()> {
        self.at(n)?;
        if data.iter().all(|b| *b == 0) {
            self.map.remove(&n);
        } else {
            self.map.insert(n, Box::new(*data));
        }
        Ok(())
    }
    pub fn encode(&self) -> C<String> {
        let mut out = Vec::new();
        for (n, s) in &self.map {
            out.extend_from_slice(&n.to_le_bytes());
            let mut i = 0;
            while i < 512 {
                if s[i] != 0 {
                    out.push(s[i]);
                    i += 1;
                    continue;
                }
                let run = s[i..].iter().take(255).take_while(|b| **b == 0).count();
                i += run;
                out.extend_from_slice(&[0, run as u8]);
            }
        }
        let text = format!("SD1:{}:{}", self.size_mb, base64(&out));
        if text.len() > IMAGE_LIMIT {
            return plain(
                "SD 카드 이미지가 프로젝트 저장 한도(4 MB)를 넘었습니다. 파일을 줄이세요.",
            );
        }
        Ok(text)
    }
    pub fn decode(text: &str) -> C<Disk> {
        let Some((size, data)) = image_parts(text) else {
            return plain("SD 카드 이미지 형식이 올바르지 않습니다.");
        };
        let mut disk = Disk::new(size.parse().unwrap_or(f64::NAN))?;
        let broken = || plain("SD 카드 이미지가 손상되었습니다.");
        let Some(bytes) = unbase64(data) else {
            return broken();
        };
        let mut i = 0;
        while i < bytes.len() {
            let Some(head) = bytes.get(i..i + 4) else {
                return broken();
            };
            let n = u32::from_le_bytes([head[0], head[1], head[2], head[3]]);
            i += 4;
            let mut s = EMPTY;
            let mut k = 0;
            while k < 512 {
                match (bytes.get(i), bytes.get(i + 1)) {
                    (Some(0), Some(run)) => {
                        k += usize::from(*run);
                        i += 2;
                    }
                    (Some(0), None) | (None, _) => return broken(),
                    (Some(b), _) => {
                        s[k] = *b;
                        k += 1;
                        i += 1;
                    }
                }
            }
            if k != 512 {
                return broken();
            }
            disk.map.insert(n, Box::new(s));
        }
        Ok(disk)
    }
    /// The card of a project property ('' = a freshly formatted FAT32 card).
    pub fn open(image: &str, size_mb: f64) -> C<Disk> {
        if !image.is_empty() {
            return Disk::decode(image);
        }
        let known = SIZES.iter().any(|s| f64::from(*s) == size_mb);
        let mut disk = Disk::new(if known {
            size_mb
        } else {
            f64::from(DEFAULT_MB)
        })?;
        disk.format("STMSIM")?;
        Ok(disk)
    }
    pub fn format(&mut self, label: &str) -> C<()> {
        self.map.clear();
        let (total, reserved) = (self.sectors, 32);
        let fat_size = (total - reserved).div_ceil(129);
        let data = reserved + 2 * fat_size;
        let clusters = total - data;
        let mut name = [b' '; 11];
        for (to, c) in name.iter_mut().zip(label.to_uppercase().chars()) {
            *to = c as u8;
        }
        let mut bs = EMPTY;
        bs[..3].copy_from_slice(&[0xeb, 0x58, 0x90]);
        bs[3..11].copy_from_slice(b"MSDOS5.0");
        set16(&mut bs, 11, 512);
        bs[13] = 1;
        set16(&mut bs, 14, reserved);
        bs[16] = 2;
        bs[21] = 0xf8;
        set16(&mut bs, 24, 63);
        set16(&mut bs, 26, 255);
        set32(&mut bs, 32, total);
        set32(&mut bs, 36, fat_size);
        set32(&mut bs, 44, 2);
        set16(&mut bs, 48, 1);
        set16(&mut bs, 50, 6);
        bs[64] = 0x80;
        bs[66] = 0x29;
        set32(&mut bs, 67, 0x2026_1020);
        bs[71..82].copy_from_slice(&name);
        bs[82..90].copy_from_slice(b"FAT32   ");
        set16(&mut bs, 510, 0xaa55);
        self.write(0, &bs)?;
        self.write(6, &bs)?;
        let mut info = EMPTY;
        set32(&mut info, 0, 0x4161_5252);
        set32(&mut info, 484, 0x6141_7272);
        set32(&mut info, 488, clusters - 1);
        set32(&mut info, 492, 3);
        set16(&mut info, 510, 0xaa55);
        self.write(1, &info)?;
        self.write(7, &info)?;
        let mut table = EMPTY;
        set32(&mut table, 0, 0x0fff_fff8);
        set32(&mut table, 4, 0x0fff_ffff);
        set32(&mut table, 8, 0x0fff_ffff);
        self.write(reserved, &table)?;
        self.write(reserved + fat_size, &table)?;
        let mut root = EMPTY;
        root[..11].copy_from_slice(&name);
        root[11] = 8;
        self.write(data, &root)
    }
}
fn get16(b: &Sector, o: usize) -> u32 {
    u32::from(b[o]) | u32::from(b[o + 1]) << 8
}
fn get32(b: &Sector, o: usize) -> u32 {
    get16(b, o) | get16(b, o + 2) << 16
}
fn set16(b: &mut Sector, o: usize, v: u32) {
    b[o..o + 2].copy_from_slice(&v.to_le_bytes()[..2]);
}
fn set32(b: &mut Sector, o: usize, v: u32) {
    b[o..o + 4].copy_from_slice(&v.to_le_bytes());
}
pub type Name = [u8; 11];
/// An 8.3 short name (FF_USE_LFN=0): up to 8 + 3 characters, uppercase.
pub fn short_name(name: &str) -> C<Name> {
    let wrong = || fat(INVALID_NAME, format!("8.3 형식이 아닌 파일 이름: {name}"));
    let (base, ext) = match name.split_once('.') {
        None => (name, None),
        Some((base, ext)) => (base, Some(ext)),
    };
    let long = |s: &str, max: usize| !(1..=max).contains(&s.encode_utf16().count());
    if long(base, 8) || ext.is_some_and(|e| e.contains('.') || long(e, 3)) {
        return wrong();
    }
    let allowed =
        |c: char| c.is_ascii_uppercase() || c.is_ascii_digit() || "!#$%&'()-@^_`{}~".contains(c);
    let (base, ext) = (base.to_uppercase(), ext.unwrap_or("").to_uppercase());
    if !base.chars().all(allowed) || !ext.chars().all(allowed) {
        return fat(
            INVALID_NAME,
            format!("파일 이름에 사용할 수 없는 문자: {name}"),
        );
    }
    let mut out = [b' '; 11];
    out[..8]
        .iter_mut()
        .zip(base.bytes())
        .for_each(|(to, c)| *to = c);
    out[8..]
        .iter_mut()
        .zip(ext.bytes())
        .for_each(|(to, c)| *to = c);
    Ok(out)
}
pub fn display_name(raw: &Name) -> String {
    let part = |b: &[u8]| {
        b.iter()
            .map(|b| char::from(*b))
            .collect::<String>()
            .trim_end()
            .to_string()
    };
    let (base, ext) = (part(&raw[..8]), part(&raw[8..]));
    if ext.is_empty() {
        base
    } else {
        format!("{base}.{ext}")
    }
}
fn split_path(path: &str) -> Vec<&str> {
    let digits = path.bytes().take_while(u8::is_ascii_digit).count();
    let rest = if digits > 0 && path[digits..].starts_with(':') {
        &path[digits + 1..]
    } else {
        path
    };
    rest.split('/').filter(|p| !p.is_empty()).collect()
}
/// The FAT date and time `ms` after the start of 2026: (date, time).
pub fn fat_time(ms: f64) -> (u32, u32) {
    let ms = ms.floor();
    let days = (ms / 86_400_000.0).floor();
    let (year, month, day) = civil_from_days(days_from_civil(2026, 1, 1) as f64 + days);
    let s = ((ms - days * 86_400_000.0) / 1000.0).floor() as u32;
    (
        ((year as u32).wrapping_sub(1980) << 9) | ((month as u32) << 5) | day as u32,
        ((s / 3600) << 11) | ((s / 60 % 60) << 5) | ((s % 60) >> 1),
    )
}
#[derive(Clone, Debug)]
pub struct Entry {
    pub raw: Name,
    pub attr: u8,
    pub cluster: u32,
    pub size: u32,
    pub date: u32,
    pub time: u32,
    sector: u32,
    offset: usize,
    pub root: bool,
}
impl Entry {
    pub fn name(&self) -> String {
        display_name(&self.raw)
    }
    pub fn is_dir(&self) -> bool {
        self.attr & 0x10 != 0
    }
    fn is_dots(&self) -> bool {
        self.raw[0] == b'.'
    }
}
/// The FAT32 volume of a card.
pub struct Fat32 {
    pub spc: u32,
    pub reserved: u32,
    pub fats: u32,
    pub fat_size: u32,
    pub root: u32,
    pub data: u32,
    pub clusters: u32,
    next: u32,
    /// The time of the program in ms, for the entries written.
    pub clock: f64,
}
impl Fat32 {
    pub fn new(disk: &Disk) -> C<Fat32> {
        let b = disk.read(0)?;
        if get16(&b, 510) != 0xaa55
            || get16(&b, 11) != 512
            || get32(&b, 36) == 0
            || &b[82..87] != b"FAT32"
        {
            return fat(
                NO_FILESYSTEM,
                "FAT32 파일시스템이 없습니다. f_mkfs로 포맷하세요.",
            );
        }
        let (spc, reserved, fats) = (u32::from(b[13]), get16(&b, 14), u32::from(b[16]));
        let (fat_size, total) = (get32(&b, 36), get32(&b, 32));
        let data = reserved + fats * fat_size;
        let next = get32(&disk.read(1)?, 492);
        Ok(Fat32 {
            spc,
            reserved,
            fats,
            fat_size,
            root: get32(&b, 44),
            data,
            clusters: total.saturating_sub(data) / spc.max(1),
            next: if next == 0 { 3 } else { next },
            clock: 0.0,
        })
    }
    fn cluster_bytes(&self) -> u32 {
        self.spc * 512
    }
    fn sector(&self, c: u32) -> u32 {
        self.data
            .wrapping_add(c.wrapping_sub(2).wrapping_mul(self.spc))
    }
    fn fat(&self, disk: &Disk, c: u32) -> C<u32> {
        let s = disk.at(self.reserved + c / 128)?;
        Ok(get32(s, (c % 128) as usize * 4) & 0x0fff_ffff)
    }
    fn set_fat(&self, disk: &mut Disk, c: u32, v: u32) -> C<()> {
        let o = (c % 128) as usize * 4;
        for f in 0..self.fats {
            let s = self.reserved + f * self.fat_size + c / 128;
            let mut b = disk.read(s)?;
            let kept = get32(&b, o) & 0xf000_0000;
            set32(&mut b, o, kept | (v & 0x0fff_ffff));
            disk.write(s, &b)?;
        }
        Ok(())
    }
    fn chain(&self, disk: &Disk, mut c: u32) -> C<Vec<u32>> {
        let mut out = Vec::new();
        while (2..0x0fff_fff8).contains(&c) && out.len() <= self.clusters as usize {
            out.push(c);
            c = self.fat(disk, c)?;
        }
        Ok(out)
    }
    pub fn free_count(&self, disk: &Disk) -> C<u32> {
        let (mut free, end) = (0, self.clusters + 2);
        for i in 0..self.fat_size {
            let first = i * 128;
            if first >= end {
                break;
            }
            let (from, to) = (first.max(2), (first + 128).min(end));
            match disk.map.get(&(self.reserved + i)) {
                None => free += to - from,
                Some(b) => {
                    let empty = |c: &u32| get32(b, (c - first) as usize * 4) & 0x0fff_ffff == 0;
                    free += (from..to).filter(empty).count() as u32;
                }
            }
        }
        Ok(free)
    }
    fn sync_info(&self, disk: &mut Disk, delta: i64) -> C<()> {
        let mut b = disk.read(1)?;
        let free = get32(&b, 488);
        if free != u32::MAX {
            set32(&mut b, 488, (i64::from(free) + delta) as u32);
        }
        set32(&mut b, 492, self.next);
        disk.write(1, &b)
    }
    fn alloc(&mut self, disk: &mut Disk, previous: u32) -> C<u32> {
        let mut c = self.next.max(2);
        for _ in 0..self.clusters {
            if self.fat(disk, c)? == 0 {
                self.set_fat(disk, c, 0x0fff_ffff)?;
                if previous != 0 {
                    self.set_fat(disk, previous, c)?;
                }
                self.next = c + 1;
                for i in 0..self.spc {
                    disk.write(self.sector(c) + i, &EMPTY)?;
                }
                self.sync_info(disk, -1)?;
                return Ok(c);
            }
            c = if c + 1 >= self.clusters + 2 { 2 } else { c + 1 };
        }
        fat(DENIED, "SD 카드에 남은 공간이 없습니다.")
    }
    fn free_chain(&self, disk: &mut Disk, c: u32) -> C<()> {
        let chain = self.chain(disk, c)?;
        for x in &chain {
            self.set_fat(disk, *x, 0)?;
        }
        if chain.is_empty() {
            return Ok(());
        }
        self.sync_info(disk, chain.len() as i64)
    }
    /// The entries of a folder's cluster chain (none for a label, a long name or a deleted one).
    pub fn entries(&self, disk: &Disk, folder: u32) -> C<Vec<Entry>> {
        let mut out = Vec::new();
        for c in self.chain(disk, folder)? {
            for i in 0..self.spc {
                let sector = self.sector(c) + i;
                let b = disk.at(sector)?;
                for o in (0..512).step_by(32) {
                    if b[o] == 0 {
                        return Ok(out);
                    }
                    let attr = b[o + 11];
                    if b[o] == 0xe5 || attr == 0x0f || attr & 8 != 0 {
                        continue;
                    }
                    let mut raw = [0; 11];
                    raw.copy_from_slice(&b[o..o + 11]);
                    out.push(Entry {
                        raw,
                        attr,
                        cluster: get16(b, o + 20) << 16 | get16(b, o + 26),
                        size: get32(b, o + 28),
                        date: get16(b, o + 24),
                        time: get16(b, o + 22),
                        sector,
                        offset: o,
                        root: false,
                    });
                }
            }
        }
        Ok(out)
    }
    fn find(&self, disk: &Disk, folder: u32, raw: &Name) -> C<Option<Entry>> {
        Ok(self
            .entries(disk, folder)?
            .into_iter()
            .find(|e| e.raw == *raw))
    }
    fn inside(&self, e: &Entry) -> u32 {
        if e.cluster == 0 {
            self.root
        } else {
            e.cluster
        }
    }
    pub fn resolve(&self, disk: &Disk, path: &str) -> C<Option<Entry>> {
        let mut entry = Entry {
            raw: [b' '; 11],
            attr: 0x10,
            cluster: self.root,
            size: 0,
            date: 0,
            time: 0,
            sector: 0,
            offset: 0,
            root: true,
        };
        for part in split_path(path) {
            if !entry.is_dir() {
                return fat(NO_PATH, format!("경로가 없습니다: {path}"));
            }
            if part == "." {
                continue;
            }
            match self.find(disk, self.inside(&entry), &short_name(part)?)? {
                Some(next) => entry = next,
                None => return Ok(None),
            }
        }
        Ok(Some(entry))
    }
    /// The folder a path's last name is in, and that name.
    pub fn parent(&self, disk: &Disk, path: &str) -> C<(u32, Name)> {
        let parts = split_path(path);
        let Some((last, before)) = parts.split_last() else {
            return fat(INVALID_NAME, "파일 이름이 없습니다.");
        };
        let before = before.join("/");
        let Some(dir) = self.resolve(disk, &before)? else {
            return fat(NO_PATH, format!("폴더가 없습니다: {before}"));
        };
        if !dir.is_dir() {
            return fat(NO_PATH, format!("폴더가 아닙니다: {before}"));
        }
        Ok((self.inside(&dir), short_name(last)?))
    }
    pub fn write_entry(&self, disk: &mut Disk, e: &Entry) -> C<()> {
        let (mut b, o) = (disk.read(e.sector)?, e.offset);
        b[o..o + 11].copy_from_slice(&e.raw);
        b[o + 11] = e.attr;
        set16(&mut b, o + 20, e.cluster >> 16);
        set16(&mut b, o + 26, e.cluster & 0xffff);
        set32(&mut b, o + 28, e.size);
        let (date, time) = fat_time(self.clock);
        set16(&mut b, o + 22, time);
        set16(&mut b, o + 24, date);
        set16(&mut b, o + 14, time);
        set16(&mut b, o + 16, date);
        set16(&mut b, o + 18, date);
        disk.write(e.sector, &b)
    }
    pub fn create(
        &mut self,
        disk: &mut Disk,
        folder: u32,
        raw: Name,
        attr: u8,
        cluster: u32,
    ) -> C<Entry> {
        let chain = self.chain(disk, folder)?;
        let mut place = None;
        'all: for c in &chain {
            for i in 0..self.spc {
                let sector = self.sector(*c) + i;
                let b = disk.at(sector)?;
                if let Some(o) = (0..512).step_by(32).find(|o| b[*o] == 0 || b[*o] == 0xe5) {
                    place = Some((sector, o));
                    break 'all;
                }
            }
        }
        let (sector, offset) = match place {
            Some(place) => place,
            None => {
                let c = self.alloc(disk, chain.last().copied().unwrap_or(0))?;
                (self.sector(c), 0)
            }
        };
        let e = Entry {
            raw,
            attr,
            cluster,
            size: 0,
            date: 0,
            time: 0,
            sector,
            offset,
            root: false,
        };
        self.write_entry(disk, &e)?;
        Ok(e)
    }
    fn remove(&self, disk: &mut Disk, e: &Entry) -> C<()> {
        let mut b = disk.read(e.sector)?;
        b[e.offset] = 0xe5;
        disk.write(e.sector, &b)
    }
    pub fn mkdir(&mut self, disk: &mut Disk, path: &str) -> C<()> {
        let (dir, name) = self.parent(disk, path)?;
        if self.find(disk, dir, &name)?.is_some() {
            return fat(EXIST, format!("이미 있습니다: {path}"));
        }
        let c = self.alloc(disk, 0)?;
        self.create(disk, dir, name, 0x10, c)?;
        let mut b = EMPTY;
        let up = if dir == self.root { 0 } else { dir };
        for (o, name, cluster) in [(0, b".          ", c), (32, b"..         ", up)] {
            b[o..o + 11].copy_from_slice(name);
            b[o + 11] = 0x10;
            set16(&mut b, o + 20, cluster >> 16);
            set16(&mut b, o + 26, cluster & 0xffff);
        }
        disk.write(self.sector(c), &b)
    }
    pub fn unlink(&self, disk: &mut Disk, path: &str) -> C<()> {
        let (dir, name) = self.parent(disk, path)?;
        let Some(e) = self.find(disk, dir, &name)? else {
            return fat(NO_FILE, format!("파일이 없습니다: {path}"));
        };
        if e.attr & 1 != 0 {
            return fat(DENIED, "읽기 전용 파일입니다.");
        }
        if e.is_dir() && self.entries(disk, e.cluster)?.iter().any(|x| !x.is_dots()) {
            return fat(DENIED, "비어 있지 않은 폴더입니다.");
        }
        self.remove(disk, &e)?;
        if e.cluster != 0 {
            self.free_chain(disk, e.cluster)?;
        }
        Ok(())
    }
    pub fn rename(&mut self, disk: &mut Disk, from: &str, to: &str) -> C<()> {
        let (dir, name) = self.parent(disk, from)?;
        let Some(e) = self.find(disk, dir, &name)? else {
            return fat(NO_FILE, format!("파일이 없습니다: {from}"));
        };
        let (dir, name) = self.parent(disk, to)?;
        if self.find(disk, dir, &name)?.is_some() {
            return fat(EXIST, format!("이미 있습니다: {to}"));
        }
        let mut made = self.create(disk, dir, name, e.attr, e.cluster)?;
        made.size = e.size;
        self.write_entry(disk, &made)?;
        self.remove(disk, &e)
    }
    /// The sector of a byte of a file and the offset in it.
    fn place(&self, chain: &[u32], at: u32) -> C<(u32, usize)> {
        let (c, within) = (at / self.cluster_bytes(), at % self.cluster_bytes());
        match chain.get(c as usize) {
            Some(c) => Ok((self.sector(*c) + within / 512, (within % 512) as usize)),
            None => plain("SD 블록 주소 범위를 벗어났습니다: NaN"),
        }
    }
    pub fn read_at(&self, disk: &Disk, f: &Entry, pos: u32, count: u32) -> C<Vec<u8>> {
        let end = pos.saturating_add(count).min(f.size);
        let mut out = Vec::new();
        if end <= pos {
            return Ok(out);
        }
        let chain = self.chain(disk, f.cluster)?;
        let mut at = pos;
        while at < end {
            let (sector, o) = self.place(&chain, at)?;
            let n = (512 - o).min((end - at) as usize);
            out.extend_from_slice(&disk.at(sector)?[o..o + n]);
            at += n as u32;
        }
        Ok(out)
    }
    pub fn write_at(&mut self, disk: &mut Disk, f: &mut Entry, pos: u32, bytes: &[u8]) -> C<()> {
        let end = pos + bytes.len() as u32;
        if f.cluster == 0 && !bytes.is_empty() {
            f.cluster = self.alloc(disk, 0)?;
        }
        let mut chain = self.chain(disk, f.cluster)?;
        while chain.len() < end.div_ceil(self.cluster_bytes()) as usize {
            chain.push(self.alloc(disk, chain.last().copied().unwrap_or(0))?);
        }
        let mut done = 0;
        while done < bytes.len() {
            let (sector, o) = self.place(&chain, pos + done as u32)?;
            let n = (512 - o).min(bytes.len() - done);
            let mut b = disk.read(sector)?;
            b[o..o + n].copy_from_slice(&bytes[done..done + n]);
            disk.write(sector, &b)?;
            done += n;
        }
        f.size = f.size.max(end);
        Ok(())
    }
    pub fn truncate(&self, disk: &mut Disk, f: &mut Entry, size: u32) -> C<()> {
        let keep = size.div_ceil(self.cluster_bytes()) as usize;
        let chain = self.chain(disk, f.cluster)?;
        if keep == 0 && f.cluster != 0 {
            self.free_chain(disk, f.cluster)?;
            f.cluster = 0;
        } else if chain.len() > keep {
            self.free_chain(disk, chain[keep])?;
            self.set_fat(disk, chain[keep - 1], 0x0fff_ffff)?;
        }
        f.size = f.size.min(size);
        Ok(())
    }
    fn list(&self, disk: &Disk, folder: u32, prefix: &str, out: &mut Vec<Value>) -> C<()> {
        for e in self
            .entries(disk, folder)?
            .iter()
            .filter(|e| !matches!(&*e.name(), "." | ".."))
        {
            let path = format!("{prefix}/{}", e.name());
            out.push(json!({"path": path, "name": e.name(), "size": e.size, "dir": e.is_dir(), "attr": e.attr, "date": e.date, "time": e.time}));
            if e.is_dir() && e.cluster != 0 {
                self.list(disk, e.cluster, &path, out)?;
            }
        }
        Ok(())
    }
}

// ---- the cards of the sessions, and the helpers of the card's image (part-media-ui.js)

thread_local! {
    static CARDS: RefCell<Vec<Option<Disk>>> = const { RefCell::new(Vec::new()) };
    static BUFFER: RefCell<Sector> = const { RefCell::new(EMPTY) };
}
fn keep(disk: Disk) -> usize {
    CARDS.with_borrow_mut(|cards| {
        let at = cards
            .iter()
            .position(Option::is_none)
            .unwrap_or(cards.len());
        if at == cards.len() {
            cards.push(None);
        }
        cards[at] = Some(disk);
        at
    })
}
/// Works on a kept card.
pub fn with_card<T>(id: usize, work: impl FnOnce(&mut Disk) -> C<T>) -> C<T> {
    CARDS.with_borrow_mut(|cards| match cards.get_mut(id) {
        Some(Some(disk)) => work(disk),
        _ => plain("SD 카드가 없습니다."),
    })
}
/// The bytes of a block, in and out of the module.
#[no_mangle]
pub extern "C" fn stm_sd_buffer() -> *mut u8 {
    BUFFER.with(|b| b.as_ptr().cast())
}
/// A block of a card into the buffer (0: no such block).
#[no_mangle]
pub extern "C" fn stm_sd_read(id: u32, n: f64) -> u32 {
    let block = with_card(id as usize, |d| {
        if n < f64::from(d.sectors) {
            d.read(n as u32)
        } else {
            plain("")
        }
    });
    block.map_or(0, |s| {
        BUFFER.with_borrow_mut(|b| *b = s);
        1
    })
}
#[no_mangle]
pub extern "C" fn stm_sd_write(id: u32, n: f64) -> u32 {
    let data = BUFFER.with_borrow(|b| *b);
    let done = with_card(id as usize, |d| {
        if n < f64::from(d.sectors) {
            d.write(n as u32, &data)
        } else {
            plain("")
        }
    });
    u32::from(done.is_ok())
}
#[no_mangle]
pub extern "C" fn stm_sd_free(id: u32) {
    CARDS.with_borrow_mut(|cards| {
        if let Some(card) = cards.get_mut(id as usize) {
            *card = None;
        }
    });
}
fn read_file(image: &str, path: &str) -> C<Vec<u8>> {
    let disk = Disk::open(image, 0.0)?;
    let fs = Fat32::new(&disk)?;
    match fs.resolve(&disk, path)? {
        Some(e) if !e.is_dir() => fs.read_at(&disk, &e, 0, e.size),
        _ => fat(NO_FILE, format!("파일이 없습니다: {path}")),
    }
}
fn write_file(image: &str, path: &str, bytes: &[u8]) -> C<String> {
    let mut disk = Disk::open(image, 0.0)?;
    let mut fs = Fat32::new(&disk)?;
    let mut folder = String::new();
    if let Some((_, before)) = split_path(path).split_last() {
        for part in before {
            folder = format!("{folder}/{part}");
            if fs.resolve(&disk, &folder)?.is_none() {
                fs.mkdir(&mut disk, &folder)?;
            }
        }
    }
    let mut e = match fs.resolve(&disk, path)? {
        Some(e) if e.is_dir() => return fat(DENIED, format!("폴더입니다: {path}")),
        Some(e) => e,
        None => {
            let (dir, name) = fs.parent(&disk, path)?;
            fs.create(&mut disk, dir, name, 0x20, 0)?
        }
    };
    if e.cluster != 0 {
        fs.truncate(&mut disk, &mut e, 0)?;
    }
    e.size = 0;
    fs.write_at(&mut disk, &mut e, 0, bytes)?;
    fs.write_entry(&mut disk, &e)?;
    disk.encode()
}
pub fn call(name: &str, args: &[Value]) -> Option<Result<Value, String>> {
    let text = |i: usize| args.get(i).and_then(Value::as_str).unwrap_or("");
    let num = |i: usize| args.get(i).and_then(Value::as_f64).unwrap_or(f64::NAN);
    let opened = |disk: Disk| json!([keep_info(&disk), keep(disk)]);
    let result = match name {
        "sd_tables" => Ok(json!({
            "sizes": SIZES, "size": DEFAULT_MB, "limit": IMAGE_LIMIT,
            "fr": FR.iter().map(|(k, v)| (k.to_string(), json!(v))).collect::<serde_json::Map<_, _>>(),
        })),
        // A card from an image text, '' for a formatted one of the size; a blank one; each → [size in MB, number].
        "sd_open" => Disk::open(text(0), num(1)).map(opened),
        "sd_blank" => Disk::new(num(0)).map(opened),
        "sd_decode" => Disk::decode(text(0)).map(opened),
        "sd_encode" => with_card(num(0) as usize, |d| d.encode()).map(Value::from),
        "sd_format" => with_card(num(0) as usize, |d| d.format(text(1))).map(|()| Value::Null),
        // What the volume of a card is: its clusters and how many are free.
        "sd_volume" => with_card(num(0) as usize, |d| {
            let fs = Fat32::new(d)?;
            Ok(json!({"clusters": fs.clusters, "free": fs.free_count(d)?}))
        }),
        "sd_image" => Disk::new(num(0))
            .and_then(|mut d| d.format(text(1)).and_then(|()| d.encode()))
            .map(Value::from),
        "sd_files" => Disk::open(text(0), 0.0).and_then(|d| {
            let (fs, mut out) = (Fat32::new(&d)?, Vec::new());
            fs.list(&d, fs.root, "", &mut out)?;
            Ok(Value::from(out))
        }),
        "sd_read_file" => read_file(text(0), text(1)).map(|b| Value::from(base64(&b))),
        "sd_write_file" => unbase64(text(2))
            .map_or_else(|| plain("파일 내용이 올바르지 않습니다."), Ok)
            .and_then(|bytes| write_file(text(0), text(1), &bytes))
            .map(Value::from),
        "sd_delete_file" => Disk::open(text(0), 0.0)
            .and_then(|mut d| {
                let fs = Fat32::new(&d)?;
                fs.unlink(&mut d, text(1))?;
                d.encode()
            })
            .map(Value::from),
        "sd_short_name" => {
            short_name(text(0)).map(|raw| Value::from(String::from_utf8_lossy(&raw).into_owned()))
        }
        _ => return None,
    };
    Some(result.map_err(CardError::text))
}
fn keep_info(disk: &Disk) -> u32 {
    disk.size_mb
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_card_keeps_files_through_its_text() {
        let blank = Disk::open("", 64.0)
            .and_then(|d| d.encode())
            .unwrap_or_default();
        let one = write_file(&blank, "/LOGS/DAY1.TXT", b"hello\n").unwrap_or_default();
        let big: Vec<u8> = (0..5000u32).map(|i| (i % 251) as u8).collect();
        let two = write_file(&one, "readme.txt", &big).unwrap_or_default();
        assert_eq!(
            read_file(&two, "/logs/day1.txt").as_deref(),
            Ok(&b"hello\n"[..])
        );
        assert_eq!(read_file(&two, "0:/README.TXT"), Ok(big));
        assert_eq!(
            read_file(&two, "/LOGS").map_err(|e| e.code),
            Err(Some(NO_FILE))
        );
        assert_eq!(
            write_file(&two, "a-very-long-name.txt", b"").map_err(|e| e.code),
            Err(Some(INVALID_NAME))
        );
    }
    #[test]
    fn base64_goes_both_ways() {
        for n in 0..9u8 {
            let bytes: Vec<u8> = (0..n)
                .map(|i| i.wrapping_mul(97).wrapping_add(200))
                .collect();
            assert_eq!(unbase64(&base64(&bytes)), Some(bytes));
        }
        assert_eq!(base64(b"Ma"), "TWE=");
        assert_eq!(unbase64("A"), None);
    }
    #[test]
    fn dates_are_of_2026() {
        assert_eq!(fat_time(0.0), ((46 << 9) | (1 << 5) | 1, 0));
        assert_eq!(
            fat_time(40.0 * 86_400_000.0 + 3_723_000.0),
            ((46 << 9) | (2 << 5) | 10, (1 << 11) | (2 << 5) | 1)
        );
    }
}
