//! SDIO HAL (HAL_SD_*) and FatFs (f_*) on the built-in interpreter (`src/hal-storage.js`; feature 62 stage 6): on the
//! card of the SD card part (sdcard.rs).
//!
//! The JavaScript side keeps the parts: which card is wired to what, its number here, and the project it is saved in.

use super::exec::{invoke, stop, Run};
use super::haldma::Stream;
use super::halwdg::field;
use super::{abi, fail, CellRef, Machine, Pointer, Request, StructObj, Value, R};
use crate::cparse::to_int32;
use crate::mcu::js_number;
use crate::sdcard::{self, fat, CardError, Entry, Fat32, C};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

const TIMEOUT: f64 = 2_147_483_648.0;
const OUT_OF_RANGE: f64 = 512.0;
const NO_WIDE: f64 = 268_435_456.0;

/// A file that is open: the FIL of the program and where it is in the file.
struct Open {
    file: Rc<StructObj>,
    entry: Entry,
    mode: i32,
    pos: u32,
}
/// A folder that is being read.
struct Folder {
    dir: Rc<StructObj>,
    list: Vec<Entry>,
    next: usize,
}
struct Volume {
    disk: usize,
    part: Value,
    fs: Fat32,
}
/// The FATFS a program has mounted, and its volume once a card was there.
struct Mounted {
    cell: CellRef,
    volume: Option<Volume>,
    /// The card was last there over the SPI pins (for the time of what follows a format).
    spi: bool,
    /// How often the FATFS was filled (its `id`).
    fills: f64,
}
struct Busy {
    handle: Value,
    write: bool,
}
#[derive(Default)]
pub struct Storage {
    enabled: bool,
    mounted: RefCell<Option<Mounted>>,
    files: RefCell<Vec<Open>>,
    folders: RefCell<Vec<Folder>>,
    /// The SD handle that was initialized.
    handle: RefCell<Option<Value>>,
    wide: Cell<bool>,
    busy: RefCell<Option<Rc<Busy>>>,
}
/// An error of a FatFs function: its result code, or what stops the program.
enum Stop {
    Fat(u32, String),
    Program(super::Fault),
}
impl From<super::Fault> for Stop {
    fn from(e: super::Fault) -> Stop {
        Stop::Program(e)
    }
}
impl From<CardError> for Stop {
    fn from(e: CardError) -> Stop {
        match e.code {
            Some(code) => Stop::Fat(code, e.message),
            None => Stop::Program(super::Fault::Error(e.message)),
        }
    }
}
type F<T> = Result<T, Stop>;
fn card<T>(result: C<T>) -> F<T> {
    result.map_err(Stop::from)
}
fn refuse<T>(code: u32, message: impl Into<String>) -> F<T> {
    card(fat(code, message))
}
fn num(n: f64) -> Value {
    Value::Num(n)
}
fn text(s: &str) -> Value {
    Value::Str(Rc::from(s))
}
fn raw(v: &Value) -> f64 {
    v.num().unwrap_or(f64::NAN)
}
fn int(v: &Value, min: f64, max: f64, label: &str) -> R<f64> {
    match v {
        Value::Num(n) if n.is_finite() && n.fract() == 0.0 && *n >= min && *n <= max => Ok(*n),
        _ => fail(format!(
            "{label}: {}~{} 범위의 정수가 필요합니다.",
            js_number(min),
            js_number(max)
        )),
    }
}
/// Sets a field of a structure when it has it.
fn put(s: &StructObj, key: &str, value: f64) {
    if let Some(cell) = s.field(key) {
        *cell.value.borrow_mut() = num(value);
    }
}
fn put_in(h: &Value, key: &str, value: f64) {
    if let Value::Struct(s) = h {
        put(s, key, value);
    }
}
fn same(a: &Value, b: &Value) -> bool {
    matches!((a, b), (Value::Struct(a), Value::Struct(b)) if Rc::ptr_eq(a, b))
}
/// The structure of a type a pointer points to.
fn pointed(m: &Machine, ptr: &Value, ty: &str) -> R<Rc<StructObj>> {
    match m.get(&m.pointer_cell(ptr.clone(), &num(0.0))?)? {
        Value::Struct(s) if &*s.ty == ty => Ok(s),
        _ => fail(format!("{ty} 포인터가 필요합니다.")),
    }
}
/// A pointer argument a function may be given as NULL.
fn given(v: &Value) -> bool {
    v.truthy()
}
fn set_out(m: &Machine, ptr: &Value, value: f64) -> R<()> {
    if given(ptr) {
        m.set(&m.pointer_cell(ptr.clone(), &num(0.0))?, num(value))?;
    }
    Ok(())
}
fn path_of(m: &Machine, v: &Value) -> R<String> {
    Ok(match v {
        Value::Str(s) => s.to_string(),
        _ => String::from_utf16_lossy(&m.c_text(v)?),
    })
}
async fn wait(m: &Machine, ms: f64) {
    stop(m, Request::Wait(ms)).await;
}
/// A card the circuit has: its number, its part, and whether it is wired to the SPI pins (else to the SDIO's).
struct Found {
    disk: usize,
    part: Value,
    spi: bool,
}
fn find(m: &Machine, mode: &str) -> R<Option<Found>> {
    let Value::Init(v) = abi::host_fn(m, "sd.card", &[text(mode)])? else {
        return Ok(None);
    };
    Ok(Some(Found {
        disk: v.first().map_or(f64::NAN, raw) as usize,
        part: v.get(1).cloned().unwrap_or(Value::Undefined),
        spi: v.get(2).is_some_and(Value::truthy),
    }))
}
fn dirty(m: &Machine, part: &Value) -> R<()> {
    abi::host_fn(m, "sd.dirty", std::slice::from_ref(part)).map(|_| ())
}
fn flush(m: &Machine) -> R<()> {
    abi::host_fn(m, "sd.flush", &[]).map(|_| ())
}
fn latin(bytes: &[u8]) -> Vec<f64> {
    bytes.iter().map(|b| f64::from(*b)).collect()
}
impl Storage {
    pub fn new(enabled: bool) -> Rc<Storage> {
        Rc::new(Storage {
            enabled,
            ..Storage::default()
        })
    }
    /// The card of a part was replaced (the user's file tools): its volume is not there any more.
    pub fn replaced(&self, part: &Value) {
        let mut mounted = self.mounted.borrow_mut();
        let gone = mounted
            .as_ref()
            .and_then(|v| v.volume.as_ref())
            .is_some_and(|v| v.part.same(part));
        if gone {
            *mounted = None;
        }
    }
    /// The time of a block (µs).
    fn sector_us(&self, m: &Machine, spi: bool) -> R<f64> {
        if spi {
            let clock = raw(&abi::host_fn(m, "sd.spiClock", &[])?);
            return Ok(512.0 * 8e6 / clock + 200.0);
        }
        Ok(512.0 / if self.wide.get() { 4.0 } else { 1.0 } * 8.0 / 24.0 + 100.0)
    }
    // ---- FatFs ----
    /// Makes sure the mounted volume is there.
    fn ready(&self, m: &Machine) -> F<()> {
        let no_volume = match &*self.mounted.borrow() {
            None => return refuse(sdcard::NOT_ENABLED, "f_mount로 볼륨을 먼저 마운트하세요."),
            Some(mounted) => mounted.volume.is_none(),
        };
        if no_volume {
            let Some(found) = find(m, "")? else {
                return refuse(
                    sdcard::NOT_READY,
                    "SD 카드가 연결되지 않았거나 전원이 없습니다.",
                );
            };
            let fs = card(sdcard::with_card(found.disk, |d| Fat32::new(d)))?;
            if let Some(mounted) = self.mounted.borrow_mut().as_mut() {
                mounted.spi = found.spi;
                mounted.volume = Some(Volume {
                    disk: found.disk,
                    part: found.part,
                    fs,
                });
            }
            self.fill(m)?;
        }
        let part = self
            .mounted
            .borrow()
            .as_ref()
            .and_then(|v| Some(v.volume.as_ref()?.part.clone()));
        let part = part.unwrap_or(Value::Undefined);
        if !abi::host_fn(m, "sd.wired", &[part])?.truthy() {
            return refuse(sdcard::NOT_READY, "SD 카드 연결이 끊어졌습니다.");
        }
        Ok(())
    }
    /// Work on the mounted volume and its card.
    fn on<T>(&self, m: &Machine, work: impl FnOnce(&mut Fat32, &mut sdcard::Disk) -> C<T>) -> F<T> {
        let mut mounted = self.mounted.borrow_mut();
        let Some(volume) = mounted.as_mut().and_then(|v| v.volume.as_mut()) else {
            return refuse(sdcard::NOT_ENABLED, "f_mount로 볼륨을 먼저 마운트하세요.");
        };
        volume.fs.clock = m.micro_time.get() / 1000.0;
        let fs = &mut volume.fs;
        card(sdcard::with_card(volume.disk, |disk| work(fs, disk)))
    }
    fn touched(&self, m: &Machine) -> F<()> {
        let part = self
            .mounted
            .borrow()
            .as_ref()
            .and_then(|v| Some(v.volume.as_ref()?.part.clone()));
        if let Some(part) = part {
            dirty(m, &part)?;
        }
        Ok(())
    }
    /// The fields of the program's FATFS.
    fn fill(&self, m: &Machine) -> F<()> {
        let free = self.on(m, |fs, disk| fs.free_count(disk))?;
        let mut mounted = self.mounted.borrow_mut();
        let Some(mounted) = mounted.as_mut() else {
            return Ok(());
        };
        let (Value::Struct(s), Some(v)) = (m.get(&mounted.cell)?, &mounted.volume) else {
            return Ok(());
        };
        mounted.fills += 1.0;
        let fs = &v.fs;
        put(&s, "fs_type", 3.0);
        for (key, value) in [
            ("n_fats", fs.fats),
            ("csize", fs.spc),
            ("n_fatent", fs.clusters + 2),
            ("fsize", fs.fat_size),
            ("fatbase", fs.reserved),
            ("database", fs.data),
            ("dirbase", fs.root),
            ("free_clst", free),
        ] {
            put(&s, key, f64::from(value));
        }
        put(&s, "id", mounted.fills);
        Ok(())
    }
    /// What a FatFs function takes (ms) for so many blocks.
    fn cost(&self, m: &Machine, sectors: f64) -> R<f64> {
        let spi = self.mounted.borrow().as_ref().is_some_and(|v| v.spi);
        Ok((sectors * self.sector_us(m, spi)? / 1000.0).max(0.001))
    }
    fn open_at(&self, file: &Rc<StructObj>) -> Option<usize> {
        self.files
            .borrow()
            .iter()
            .position(|o| Rc::ptr_eq(&o.file, file))
    }
    /// The state of an open file shown in its FIL.
    fn show(&self, file: &Rc<StructObj>) {
        let at = self.open_at(file);
        let files = self.files.borrow();
        let o = at.map(|i| &files[i]);
        let of = |f: &dyn Fn(&Open) -> f64| o.map_or(0.0, f);
        put(file, "fptr", of(&|o| f64::from(o.pos)));
        put(file, "fsize", of(&|o| f64::from(o.entry.size)));
        put(file, "flag", of(&|o| f64::from(o.mode)));
        put(file, "obj_id", of(&|_| 1.0));
        put(file, "sclust", of(&|o| f64::from(o.entry.cluster)));
    }
    /// An open file of the program (its FIL), or FR_INVALID_OBJECT.
    fn opened(&self, m: &Machine, ptr: &Value) -> F<Rc<StructObj>> {
        let file = pointed(m, ptr, "FIL")?;
        if self.open_at(&file).is_none() {
            return refuse(sdcard::INVALID_OBJECT, "열리지 않은 파일입니다.");
        }
        Ok(file)
    }
    fn edit<T>(&self, file: &Rc<StructObj>, work: impl FnOnce(&mut Open) -> F<T>) -> F<T> {
        let at = self.open_at(file);
        let mut files = self.files.borrow_mut();
        match at.and_then(|i| files.get_mut(i)) {
            Some(o) => work(o),
            None => refuse(sdcard::INVALID_OBJECT, "열리지 않은 파일입니다."),
        }
    }
    fn writable(&self, file: &Rc<StructObj>) -> F<()> {
        self.edit(file, |o| {
            if o.mode & 2 == 0 {
                return refuse(sdcard::DENIED, "쓰기 모드로 열지 않았습니다.");
            }
            Ok(())
        })
    }
    /// The program's FILINFO of an entry (an empty name: the end of the folder).
    fn info(&self, m: &Machine, ptr: &Value, e: Option<&Entry>) -> R<()> {
        let info = pointed(m, ptr, "FILINFO")?;
        let of = |f: &dyn Fn(&Entry) -> u32| f64::from(e.map_or(0, f));
        put(&info, "fsize", of(&|e| e.size));
        put(&info, "fdate", of(&|e| e.date));
        put(&info, "ftime", of(&|e| e.time));
        put(&info, "fattrib", of(&|e| u32::from(e.attr)));
        let name: Vec<char> = e.map_or_else(String::new, Entry::name).chars().collect();
        if let Some(Value::Array(a)) = info.field("fname").map(|c| c.value.borrow().clone()) {
            for i in 0..a.len() {
                if let Some(cell) = a.at(i) {
                    *cell.value.borrow_mut() =
                        num(name.get(i).map_or(0.0, |c| f64::from(*c as u32)));
                }
            }
        }
        Ok(())
    }
    /// Writes bytes at the place of a file; the cost follows.
    fn write(&self, m: &Machine, file: &Rc<StructObj>, data: &[u8], out: &Value) -> F<f64> {
        self.writable(file)?;
        self.edit(file, |o| {
            let (entry, pos) = (&mut o.entry, o.pos);
            self.on(m, |fs, disk| fs.write_at(disk, entry, pos, data))?;
            o.pos += data.len() as u32;
            Ok(())
        })?;
        self.touched(m)?;
        set_out(m, out, data.len() as f64)?;
        self.show(file);
        Ok(self.cost(m, (data.len() as f64 / 512.0).ceil() + 1.0)?)
    }
    /// A FatFs function but for its wait: FR_OK and what it takes (ms), and whether the card is saved after it.
    fn fatfs(&self, m: &Machine, name: &str, args: &[Value]) -> F<(Option<f64>, bool)> {
        let arg = |i: usize| args.get(i).cloned().unwrap_or(Value::Undefined);
        let (a, b, c, d) = (arg(0), arg(1), arg(2), arg(3));
        let takes =
            |sectors: f64| -> F<(Option<f64>, bool)> { Ok((Some(self.cost(m, sectors)?), false)) };
        let saved =
            |sectors: f64| -> F<(Option<f64>, bool)> { Ok((Some(self.cost(m, sectors)?), true)) };
        const DONE: (Option<f64>, bool) = (None, false);
        if name == "f_mount" {
            if matches!(a, Value::Null) || a.num() == Some(0.0) {
                flush(m)?;
                *self.mounted.borrow_mut() = None;
                return Ok(DONE);
            }
            let cell = m.pointer_cell(a, &num(0.0))?;
            if !matches!(m.get(&cell)?, Value::Struct(s) if &*s.ty == "FATFS") {
                return Ok(fail("f_mount: FATFS 포인터가 필요합니다.")?);
            }
            *self.mounted.borrow_mut() = Some(Mounted {
                cell,
                volume: None,
                spi: false,
                fills: 0.0,
            });
            if c.num() == Some(1.0) {
                self.ready(m)?;
                return takes(2.0);
            }
            return Ok(DONE);
        }
        if name == "f_mkfs" {
            let Some(found) = find(m, "")? else {
                return refuse(sdcard::NOT_READY, "SD 카드가 연결되지 않았습니다.");
            };
            card(sdcard::with_card(found.disk, |d| d.format("STMSIM")))?;
            dirty(m, &found.part)?;
            if let Some(mounted) = self.mounted.borrow_mut().as_mut() {
                mounted.volume = None;
            }
            return saved(64.0);
        }
        self.ready(m)?;
        match name {
            "f_open" => {
                let file = pointed(m, &a, "FIL")?;
                let (path, mode) = (path_of(m, &b)?, to_int32(raw(&c)));
                let entry = self.on(m, |fs, disk| fs.resolve(disk, &path))?;
                if entry.as_ref().is_some_and(Entry::is_dir) {
                    return refuse(sdcard::NO_FILE, format!("폴더는 열 수 없습니다: {path}"));
                }
                let entry = match entry {
                    Some(_) if mode & 4 != 0 => {
                        return refuse(sdcard::EXIST, format!("이미 있습니다: {path}"));
                    }
                    Some(mut e) => {
                        if mode & 8 != 0 && mode & 2 != 0 {
                            self.on(m, |fs, disk| {
                                fs.truncate(disk, &mut e, 0)?;
                                fs.write_entry(disk, &e)
                            })?;
                            self.touched(m)?;
                        }
                        e
                    }
                    None if mode & 0x1c == 0 => {
                        return refuse(sdcard::NO_FILE, format!("파일이 없습니다: {path}"));
                    }
                    None => {
                        let e = self.on(m, |fs, disk| {
                            let (dir, name) = fs.parent(disk, &path)?;
                            fs.create(disk, dir, name, 0x20, 0)
                        })?;
                        self.touched(m)?;
                        e
                    }
                };
                if entry.attr & 1 != 0 && mode & 2 != 0 {
                    return refuse(sdcard::DENIED, "읽기 전용 파일입니다.");
                }
                let pos = if mode & 0x30 == 0x30 { entry.size } else { 0 };
                let mut files = self.files.borrow_mut();
                files.retain(|o| !Rc::ptr_eq(&o.file, &file));
                files.push(Open {
                    file: file.clone(),
                    entry,
                    mode,
                    pos,
                });
                drop(files);
                self.show(&file);
                return takes(2.0);
            }
            "f_opendir" => {
                let dir = pointed(m, &a, "DIR")?;
                let path = path_of(m, &b)?;
                let list = self.on(m, |fs, disk| match fs.resolve(disk, &path)? {
                    Some(e) if e.is_dir() => {
                        let at = if e.cluster == 0 { fs.root } else { e.cluster };
                        fs.entries(disk, at)
                    }
                    _ => fat(sdcard::NO_PATH, "폴더가 없습니다."),
                })?;
                let list = list
                    .into_iter()
                    .filter(|e| !matches!(&*e.name(), "." | ".."))
                    .collect();
                let mut folders = self.folders.borrow_mut();
                folders.retain(|f| !Rc::ptr_eq(&f.dir, &dir));
                folders.push(Folder {
                    dir: dir.clone(),
                    list,
                    next: 0,
                });
                put(&dir, "obj_id", 1.0);
                return takes(1.0);
            }
            "f_readdir" | "f_closedir" => {
                let dir = match m.get(&m.pointer_cell(a, &num(0.0))?)? {
                    Value::Struct(s) => Some(s),
                    _ => None,
                };
                let mut folders = self.folders.borrow_mut();
                let at = folders
                    .iter()
                    .position(|f| dir.as_ref().is_some_and(|d| Rc::ptr_eq(&f.dir, d)));
                if name == "f_closedir" {
                    if let Some(at) = at {
                        folders.remove(at);
                    }
                    if let Some(d) = dir {
                        put(&d, "obj_id", 0.0);
                    }
                    return Ok(DONE);
                }
                let Some(folder) = at.and_then(|i| folders.get_mut(i)) else {
                    return refuse(sdcard::INVALID_OBJECT, "f_opendir가 필요합니다.");
                };
                if b.num() == Some(0.0) {
                    folder.next = 0;
                    return Ok(DONE);
                }
                let e = folder.list.get(folder.next).cloned();
                folder.next += 1;
                drop(folders);
                self.info(m, &b, e.as_ref())?;
                return Ok(DONE);
            }
            "f_stat" => {
                let path = path_of(m, &a)?;
                let e = match self.on(m, |fs, disk| fs.resolve(disk, &path))? {
                    Some(e) if !e.root => e,
                    _ => return refuse(sdcard::NO_FILE, "파일이 없습니다."),
                };
                if given(&b) {
                    self.info(m, &b, Some(&e))?;
                }
                return Ok(DONE);
            }
            "f_unlink" | "f_mkdir" | "f_rename" => {
                let path = path_of(m, &a)?;
                let to = if name == "f_rename" {
                    path_of(m, &b)?
                } else {
                    String::new()
                };
                self.on(m, |fs, disk| match name {
                    "f_unlink" => fs.unlink(disk, &path),
                    "f_mkdir" => fs.mkdir(disk, &path),
                    _ => fs.rename(disk, &path, &to),
                })?;
                self.touched(m)?;
                return saved(3.0);
            }
            "f_getfree" => {
                let (free, size) =
                    self.on(m, |fs, disk| Ok((fs.free_count(disk)?, fs.fat_size)))?;
                set_out(m, &b, f64::from(free))?;
                if given(&c) {
                    let cell = self.mounted.borrow().as_ref().map(|v| v.cell.clone());
                    let to = Value::Pointer(Pointer {
                        array: None,
                        index: 0.0,
                        cell,
                    });
                    m.set(&m.pointer_cell(c, &num(0.0))?, to)?;
                }
                self.fill(m)?;
                return takes(f64::from(size.div_ceil(16)));
            }
            _ => {}
        }
        // ---- the functions of an open file
        let file = self.opened(m, &a)?;
        match name {
            "f_close" | "f_sync" => {
                let written = self.edit(&file, |o| {
                    if o.mode & 2 == 0 {
                        return Ok(false);
                    }
                    let e = &o.entry;
                    self.on(m, |fs, disk| fs.write_entry(disk, e))
                        .map(|()| true)
                })?;
                if written {
                    self.touched(m)?;
                }
                if name == "f_close" {
                    self.files
                        .borrow_mut()
                        .retain(|o| !Rc::ptr_eq(&o.file, &file));
                }
                self.show(&file);
                saved(2.0)
            }
            "f_lseek" => {
                let to = int(&b, 0.0, 4_294_967_295.0, "f_lseek 위치")? as u32;
                let grown = self.edit(&file, |o| {
                    let grows = to > o.entry.size && o.mode & 2 != 0;
                    if grows {
                        let (size, e) = (o.entry.size, &mut o.entry);
                        let zeros = vec![0; (to - size) as usize];
                        self.on(m, |fs, disk| fs.write_at(disk, e, size, &zeros))?;
                    }
                    o.pos = to.min(o.entry.size);
                    Ok(grows)
                })?;
                if grown {
                    self.touched(m)?;
                }
                self.show(&file);
                Ok(DONE)
            }
            "f_truncate" => {
                self.writable(&file)?;
                self.edit(&file, |o| {
                    let (e, pos) = (&mut o.entry, o.pos);
                    self.on(m, |fs, disk| {
                        fs.truncate(disk, e, pos)?;
                        fs.write_entry(disk, e)
                    })
                })?;
                self.touched(m)?;
                self.show(&file);
                Ok(DONE)
            }
            "f_read" => {
                self.edit(&file, |o| {
                    if o.mode & 1 == 0 {
                        return refuse(sdcard::DENIED, "읽기 모드로 열지 않았습니다.");
                    }
                    Ok(())
                })?;
                let count = int(&c, 0.0, 131_072.0, "f_read 길이")?;
                if count > 0.0 {
                    m.buffer_check_range(&b, count, "f_read 버퍼")?;
                }
                let data = self.edit(&file, |o| {
                    let (e, pos) = (&o.entry, o.pos);
                    let data = self.on(m, |fs, disk| fs.read_at(disk, e, pos, count as u32))?;
                    o.pos += data.len() as u32;
                    Ok(data)
                })?;
                if !data.is_empty() {
                    m.buffer_write(&b, 0.0, &latin(&data))?;
                }
                set_out(m, &d, data.len() as f64)?;
                self.show(&file);
                takes((data.len() as f64 / 512.0).ceil() + 1.0)
            }
            "f_write" => {
                self.writable(&file)?;
                let count = int(&c, 0.0, 131_072.0, "f_write 길이")?;
                let data: Vec<u8> = if count > 0.0 {
                    m.buffer_read(&b, 0.0, count as usize)?
                        .into_iter()
                        .map(|v| v as u8)
                        .collect()
                } else {
                    Vec::new()
                };
                Ok((Some(self.write(m, &file, &data, &d)?), false))
            }
            _ => Ok(fail(format!("지원하지 않는 FatFs 함수: {name}"))?),
        }
    }
    /// f_gets, f_puts, f_putc and f_printf: the answer and what it takes (ms).
    fn text(&self, m: &Machine, name: &str, args: &[Value]) -> F<(Value, Option<f64>)> {
        let arg = |i: usize| args.get(i).cloned().unwrap_or(Value::Undefined);
        self.ready(m)?;
        if name == "f_gets" {
            let (buffer, length) = (arg(0), arg(1));
            let file = self.opened(m, &arg(2))?;
            let length = int(&length, 1.0, 4096.0, "f_gets 길이")?;
            m.buffer_check_range(&buffer, length, "f_gets 버퍼")?;
            let mut line = self.edit(&file, |o| {
                let (e, pos) = (&o.entry, o.pos);
                let mut line =
                    self.on(m, |fs, disk| fs.read_at(disk, e, pos, length as u32 - 1))?;
                if let Some(end) = line.iter().position(|b| *b == 10) {
                    line.truncate(end + 1);
                }
                o.pos += line.len() as u32;
                Ok(line)
            })?;
            self.show(&file);
            if line.is_empty() {
                return Ok((num(0.0), None));
            }
            line.push(0);
            m.buffer_write(&buffer, 0.0, &latin(&line))?;
            return Ok((buffer, Some(self.cost(m, 1.0)?)));
        }
        // The FIL pointer is the last argument, or the first of f_printf.
        let pointer = if name == "f_printf" {
            arg(0)
        } else {
            args.last().cloned().unwrap_or(Value::Undefined)
        };
        let file = self.opened(m, &pointer)?;
        let data = match name {
            "f_putc" => vec![to_int32(raw(&arg(0))) as u8],
            "f_puts" => path_of(m, &arg(0))?.into_bytes(),
            _ => String::from_utf16_lossy(&m.format_printf(&args[1..])?).into_bytes(),
        };
        let takes = self.write(m, &file, &data, &Value::Undefined)?;
        Ok((num(data.len() as f64), Some(takes)))
    }
    /// A FatFs function: its result, after the time it takes. An error is printed and answered.
    pub fn run(self: &Rc<Self>, m: &Rc<Machine>, name: &str, args: Vec<Value>) -> Run<Value> {
        let (sd, m, name) = (self.clone(), m.clone(), name.to_string());
        Box::pin(async move {
            let is_text = ["f_puts", "f_printf", "f_putc", "f_gets"].contains(&&*name);
            let done = if is_text {
                sd.text(&m, &name, &args)
                    .map(|(answer, takes)| (answer, takes, false))
            } else {
                sd.fatfs(&m, &name, &args)
                    .map(|(takes, save)| (num(0.0), takes, save))
            };
            match done {
                Ok((answer, takes, save)) => {
                    if let Some(ms) = takes {
                        wait(&m, ms).await;
                    }
                    if save {
                        flush(&m)?;
                    }
                    Ok(answer)
                }
                Err(Stop::Program(e)) => Err(e),
                Err(Stop::Fat(code, message)) => {
                    abi::host_fn(
                        &m,
                        "sd.print",
                        &[text(&format!("[FatFs] {name}: {message}"))],
                    )?;
                    Ok(num(match &*name {
                        "f_gets" => 0.0,
                        _ if is_text => -1.0,
                        _ => f64::from(code),
                    }))
                }
            }
        })
    }
    // ---- SDIO HAL ----
    pub fn sd_handle(&self, m: &Machine, ptr: &Value) -> R<Value> {
        pointed(m, ptr, "SD_HandleTypeDef").map(Value::Struct)
    }
    /// The card on the SDIO pins of an initialized handle.
    fn sdio(&self, m: &Machine, h: &Value) -> R<Option<Found>> {
        if !self.handle.borrow().as_ref().is_some_and(|x| same(x, h)) {
            return fail("SDIO: HAL_SD_Init이 필요합니다.");
        }
        find(m, "sdio")
    }
    fn card_info(disk: usize) -> R<[(&'static str, f64); 8]> {
        let sectors = sdcard::with_card(disk, |d| Ok(f64::from(d.sectors)))
            .map_err(|e| super::Fault::Error(e.message))?;
        Ok([
            ("CardType", 1.0),
            ("CardVersion", 1.0),
            ("Class", 1461.0),
            ("RelCardAdd", 4660.0),
            ("BlockNbr", sectors),
            ("BlockSize", 512.0),
            ("LogBlockNbr", sectors),
            ("LogBlockSize", 512.0),
        ])
    }
    fn transfer(
        m: &Machine,
        found: &Found,
        buffer: &Value,
        at: f64,
        count: f64,
        write: bool,
    ) -> R<()> {
        let stopped = |e: CardError| super::Fault::Error(e.message);
        for i in 0..count as u32 {
            let (block, offset) = (at as u32 + i, f64::from(i) * 512.0);
            if write {
                let bytes = m.buffer_read(buffer, offset, 512)?;
                let mut data = [0; 512];
                data.iter_mut().zip(bytes).for_each(|(to, v)| *to = v as u8);
                sdcard::with_card(found.disk, |d| d.write(block, &data)).map_err(stopped)?;
            } else {
                let data = sdcard::with_card(found.disk, |d| d.read(block)).map_err(stopped)?;
                m.buffer_write(buffer, offset, &latin(&data))?;
            }
        }
        if write {
            dirty(m, &found.part)?;
        }
        let what = if write { "WRITE" } else { "READ" };
        let message = format!("{what} block {} × {}", js_number(at), js_number(count));
        abi::host_fn(m, "sd.report", &[text(&message)]).map(|_| ())
    }
    fn fits(found: &Found, at: f64, count: f64) -> bool {
        let sectors = sdcard::with_card(found.disk, |d| Ok(f64::from(d.sectors))).unwrap_or(0.0);
        at >= 0.0 && at + count <= sectors
    }
    /// HAL_SD_ReadBlocks and HAL_SD_WriteBlocks.
    pub fn blocks(self: &Rc<Self>, m: &Rc<Machine>, name: &str, args: Vec<Value>) -> Run<Value> {
        let (sd, m, write) = (self.clone(), m.clone(), name.contains("Write"));
        Box::pin(async move {
            let arg = |i: usize| args.get(i).cloned().unwrap_or(Value::Undefined);
            let h = sd.sd_handle(&m, &arg(0))?;
            let found = sd.sdio(&m, &h)?;
            let (buffer, at, timeout) = (arg(1), raw(&arg(2)), raw(&arg(4)));
            let count = int(&arg(3), 1.0, 256.0, "SD 블록 수")?;
            m.buffer_check_range(&buffer, count * 512.0, "SD 버퍼")?;
            let refused = |code: f64, answer: f64| {
                put_in(&h, "ErrorCode", code);
                Ok(num(answer))
            };
            let Some(found) = found else {
                return refused(TIMEOUT, 1.0);
            };
            if !Self::fits(&found, at, count) {
                return refused(OUT_OF_RANGE, 1.0);
            }
            let ms = count * sd.sector_us(&m, false)? / 1000.0;
            if timeout != 4_294_967_295.0 && ms > timeout {
                wait(&m, timeout).await;
                return refused(TIMEOUT, 3.0);
            }
            put_in(&h, "State", 3.0);
            wait(&m, ms).await;
            Self::transfer(&m, &found, &buffer, at, count, write)?;
            put_in(&h, "State", 1.0);
            Ok(num(0.0))
        })
    }
    /// The functions that answer at once: None for a name that is not one (or that the program has itself).
    pub fn call(self: &Rc<Self>, m: &Rc<Machine>, name: &str, args: &[Value]) -> R<Option<Value>> {
        let arg = |i: usize| args.get(i).cloned().unwrap_or(Value::Undefined);
        let (a, b, c) = (arg(0), arg(1), arg(2));
        let some = |n: f64| Ok(Some(num(n)));
        match name {
            "f_size" | "f_tell" | "f_eof" | "f_error" => {
                let file = pointed(m, &a, "FIL")?;
                let files = self.files.borrow();
                let Some(o) = files.iter().find(|o| Rc::ptr_eq(&o.file, &file)) else {
                    return some(0.0);
                };
                return some(match name {
                    "f_size" => f64::from(o.entry.size),
                    "f_tell" => f64::from(o.pos),
                    "f_eof" => f64::from(u8::from(o.pos >= o.entry.size)),
                    _ => 0.0,
                });
            }
            "MX_FATFS_Init" => {
                let own = m.program.functions.contains_key(name);
                return Ok((!own).then(|| num(0.0)));
            }
            "FATFS_LinkDriver" | "FATFS_UnLinkDriver" => {
                if given(&b) {
                    let p = m.pointer(b);
                    if matches!(&p, Value::Pointer(p) if p.array.is_some()) {
                        for (i, code) in [48.0, 58.0, 47.0, 0.0].into_iter().enumerate() {
                            m.set(&m.pointer_cell(p.clone(), &num(i as f64))?, num(code))?;
                        }
                    }
                }
                return some(0.0);
            }
            "BSP_SD_IsDetected" => return some(f64::from(u8::from(find(m, "")?.is_some()))),
            "get_fattime" => {
                let (date, time) = sdcard::fat_time(m.micro_time.get() / 1000.0);
                return some(f64::from(date << 16 | time));
            }
            "__HAL_RCC_SDIO_CLK_ENABLE" => return some(0.0),
            _ if !name.starts_with("HAL_SD_") => return Ok(None),
            _ => {}
        }
        let h = self.sd_handle(m, &a)?;
        match name {
            "HAL_SD_Init" => {
                if !matches!(field(&h, "Instance")?, Value::Str(s) if &*s == "SDIO")
                    || !self.enabled
                {
                    return fail("SDIO: Pinout & Configuration에서 SDIO를 활성화하세요.");
                }
                abi::host_fn(m, "sd.callback", &[text("HAL_SD_MspInit"), a])?;
                *self.handle.borrow_mut() = Some(h.clone());
                self.wide.set(false);
                let Some(found) = find(m, "sdio")? else {
                    put_in(&h, "ErrorCode", TIMEOUT);
                    put_in(&h, "State", 0.0);
                    let message = "[SD] SDIO에 연결된 SD 카드가 없습니다(CLK=PC12, CMD=PD2, D0=PC8, 전원 확인).";
                    abi::host_fn(m, "warn", &[text(message)])?;
                    return some(1.0);
                };
                let into = field(&h, "SdCard")?;
                for (key, value) in Self::card_info(found.disk)? {
                    put_in(&into, key, value);
                }
                put_in(&h, "State", 1.0);
                put_in(&h, "ErrorCode", 0.0);
                some(0.0)
            }
            "HAL_SD_DeInit" => {
                *self.handle.borrow_mut() = None;
                self.wide.set(false);
                put_in(&h, "State", 0.0);
                some(0.0)
            }
            "HAL_SD_ConfigWideBusOperation" => {
                if self.sdio(m, &h)?.is_none() {
                    return some(1.0);
                }
                match b.num() {
                    Some(2048.0) => {
                        if !abi::host_fn(m, "sd.wide", &[])?.truthy() {
                            put_in(&h, "ErrorCode", NO_WIDE);
                            return some(1.0);
                        }
                        self.wide.set(true);
                    }
                    Some(0.0) => self.wide.set(false),
                    _ => return some(1.0),
                }
                some(0.0)
            }
            "HAL_SD_GetCardInfo" => {
                let Some(found) = self.sdio(m, &h)? else {
                    return some(1.0);
                };
                let into = field(&h, "SdCard")?;
                let out = m.get(&m.pointer_cell(b, &num(0.0))?)?;
                for (key, value) in Self::card_info(found.disk)? {
                    put_in(&into, key, value);
                    put_in(&out, key, value);
                }
                some(0.0)
            }
            "HAL_SD_GetCardState" => {
                if self.sdio(m, &h)?.is_none() {
                    return some(255.0);
                }
                let busy = self.busy.borrow();
                some(match busy.as_ref().filter(|b| same(&b.handle, &h)) {
                    Some(b) if b.write => 7.0,
                    Some(_) => 5.0,
                    None => 4.0,
                })
            }
            "HAL_SD_GetState" => field(&h, "State").map(Some),
            "HAL_SD_GetError" => field(&h, "ErrorCode").map(Some),
            "HAL_SD_Erase" => {
                let Some(found) = self.sdio(m, &h)? else {
                    return some(1.0);
                };
                let (from, to) = (raw(&b), raw(&c));
                let stopped = |e: CardError| super::Fault::Error(e.message);
                let mut n = from;
                while n <= to {
                    sdcard::with_card(found.disk, |d| d.write(n as u32, &[0; 512]))
                        .map_err(stopped)?;
                    n += 1.0;
                }
                dirty(m, &found.part)?;
                some(0.0)
            }
            "HAL_SD_Abort" => {
                self.busy.borrow_mut().take();
                put_in(&h, "State", 1.0);
                some(0.0)
            }
            _ => self.background(m, name, &h, args).map(Some),
        }
    }
    /// HAL_SD_ReadBlocks_IT / _DMA and the writes: the blocks move when their time is over, then the interrupt.
    fn background(
        self: &Rc<Self>,
        m: &Rc<Machine>,
        name: &str,
        h: &Value,
        args: &[Value],
    ) -> R<Value> {
        let parts = name
            .strip_prefix("HAL_SD_")
            .and_then(|s| s.split_once("Blocks_"));
        let Some((which @ ("Read" | "Write"), how @ ("IT" | "DMA"))) = parts else {
            return fail(format!("지원하지 않는 HAL API: {name}"));
        };
        let arg = |i: usize| args.get(i).cloned().unwrap_or(Value::Undefined);
        let (found, write, buffer, at) = (self.sdio(m, h)?, which == "Write", arg(1), raw(&arg(2)));
        let count = int(&arg(3), 1.0, 256.0, "SD 블록 수")?;
        m.buffer_check_range(&buffer, count * 512.0, "SD 버퍼")?;
        if self.busy.borrow().is_some() {
            return Ok(num(2.0));
        }
        let Some(found) = found else {
            return Ok(num(1.0));
        };
        if !Self::fits(&found, at, count) {
            put_in(h, "ErrorCode", OUT_OF_RANGE);
            return Ok(num(1.0));
        }
        let job = Rc::new(Busy {
            handle: h.clone(),
            write,
        });
        *self.busy.borrow_mut() = Some(job.clone());
        put_in(h, "State", 3.0);
        let us = count * self.sector_us(m, false)?;
        let mut irq = String::from("SDIO_IRQn");
        if how == "DMA" {
            abi::host_fn(m, "sd.dma", &[])?;
            let dma = m.dma.borrow().clone();
            let Some(dma) = dma else {
                return fail("SDIO: DMA를 쓸 수 없습니다.");
            };
            let (key, request, direction) = if write {
                ("hdmatx", "SDIO_TX", 64.0)
            } else {
                ("hdmarx", "SDIO_RX", 0.0)
            };
            let (handle, stream, _) = dma.linked(m, h, key, "SDIO")?;
            dma.check(m, &handle, &stream, request, direction)?;
            irq = Stream::irq(&stream);
        }
        abi::host_fn(m, "sd.notice", &[text(&irq)])?;
        let callback: Rc<str> = Rc::from(if write {
            "HAL_SD_TxCpltCallback"
        } else {
            "HAL_SD_RxCpltCallback"
        });
        let (sd, h, ptr) = (self.clone(), h.clone(), arg(0));
        m.native_event(
            (m.micro_time.get() + us) / 1000.0,
            Rc::new(move |m| {
                if !sd
                    .busy
                    .borrow()
                    .as_ref()
                    .is_some_and(|b| Rc::ptr_eq(b, &job))
                {
                    return Ok(());
                }
                Self::transfer(m, &found, &buffer, at, count, write)?;
                sd.busy.borrow_mut().take();
                put_in(&h, "State", 1.0);
                let (callback, ptr) = (callback.clone(), ptr.clone());
                let key = format!("SDIO:{callback}");
                m.native_job(
                    "sd.queue",
                    &irq,
                    &key,
                    Rc::new(move |m| {
                        let (m, callback, ptr) = (m.clone(), callback.clone(), ptr.clone());
                        Box::pin(async move {
                            if m.program.functions.contains_key(&callback) {
                                return invoke(&m, callback, vec![ptr]).await;
                            }
                            Ok(Value::Undefined)
                        })
                    }),
                )
            }),
        )?;
        Ok(num(0.0))
    }
}
