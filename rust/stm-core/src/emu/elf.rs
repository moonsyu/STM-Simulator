//! ELF32 little-endian reader: segments, sections, symbols and the DWARF `.debug_line` program, versions 2 to 5
//! (`src/emu/elf.js` before the move; feature 62 stage 5).
//!
//! The answer is tables: the JavaScript side lays the byte ranges over the file it gave and looks addresses up in
//! them. A read past the end of the file is the error JavaScript's DataView raised (`Truncated`).

use crate::mcu::js_number;
use crate::raconfig::out;
use serde_json::{json, Value};

const PT_LOAD: u32 = 1;
const SHT_SYMTAB: u32 = 2;
const SYM_TYPES: [&str; 7] = [
    "NOTYPE", "OBJECT", "FUNC", "SECTION", "FILE", "COMMON", "TLS",
];
const SYM_BINDS: [&str; 3] = ["LOCAL", "GLOBAL", "WEAK"];
const BROKEN: &str = "ELF 파일이 손상되었거나 잘렸습니다. 다시 빌드하거나 원본 파일을 여세요.";
/// The message of the RangeError a DataView raises, kept for a line table that could not be read.
const OUTSIDE: &str = "Offset is outside the bounds of the DataView";

/// A read past the end of the data.
#[derive(Debug)]
struct Truncated;
type T<V> = Result<V, Truncated>;

fn u16_at(b: &[u8], o: usize) -> T<u32> {
    b.get(o..o.checked_add(2).ok_or(Truncated)?)
        .map(|s| u32::from(u16::from_le_bytes([s[0], s[1]])))
        .ok_or(Truncated)
}
fn u32_at(b: &[u8], o: usize) -> T<u32> {
    b.get(o..o.checked_add(4).ok_or(Truncated)?)
        .map(|s| u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
        .ok_or(Truncated)
}
/// The text up to the next zero byte (or the end): an offset past the end is an empty text.
fn cstr(b: &[u8], o: usize) -> String {
    let rest = b.get(o..).unwrap_or(&[]);
    let end = rest.iter().position(|c| *c == 0).unwrap_or(rest.len());
    String::from_utf8_lossy(&rest[..end]).into_owned()
}

/// `normalizePath(p)`: forward slashes, without `.` and `a/..` pieces.
pub fn normalize_path(p: &str) -> String {
    let s = p.replace('\\', "/");
    let mut parts: Vec<&str> = Vec::new();
    for part in s.split('/') {
        if part.is_empty() || part == "." {
            continue;
        }
        if part == ".." && parts.last().is_some_and(|last| *last != "..") {
            parts.pop();
        } else {
            parts.push(part);
        }
    }
    let joined = parts.join("/");
    if s.starts_with('/') {
        format!("/{joined}")
    } else {
        joined
    }
}
fn basename(p: &str) -> String {
    let s = normalize_path(p);
    s.rsplit('/').next().unwrap_or("").to_string()
}
fn join_path(dir: &str, name: &str) -> String {
    let b = name.as_bytes();
    let drive = b.len() >= 3
        && b[0].is_ascii_alphabetic()
        && b[1] == b':'
        && (b[2] == b'\\' || b[2] == b'/');
    if dir.is_empty() || name.starts_with('/') || drive {
        return normalize_path(name);
    }
    normalize_path(&format!("{}/{name}", dir.replace('\\', "/")))
}
/// File names compared: the whole path, a path suffix, then the base name.
pub fn file_matches(candidate: &str, query: &str) -> bool {
    let (a, b) = (
        normalize_path(candidate).to_lowercase(),
        normalize_path(query).to_lowercase(),
    );
    if b.is_empty() {
        return false;
    }
    a == b
        || a.ends_with(&format!("/{b}"))
        || b.ends_with(&format!("/{a}"))
        || basename(&a) == basename(&b)
}

struct Reader<'a> {
    b: &'a [u8],
    off: usize,
}
impl Reader<'_> {
    fn u8(&mut self) -> T<u32> {
        let v = *self.b.get(self.off).ok_or(Truncated)?;
        self.off += 1;
        Ok(u32::from(v))
    }
    /// `this.b[this.off++]`: a byte past the end is `undefined` — NaN here, and the place still moves on.
    fn byte(&mut self) -> f64 {
        let v = self.b.get(self.off).map_or(f64::NAN, |b| f64::from(*b));
        self.off = self.off.saturating_add(1);
        v
    }
    fn i8(&mut self) -> T<i32> {
        let v = *self.b.get(self.off).ok_or(Truncated)?;
        self.off += 1;
        Ok(i32::from(v as i8))
    }
    fn u16(&mut self) -> T<u32> {
        let v = u16_at(self.b, self.off)?;
        self.off += 2;
        Ok(v)
    }
    fn u32(&mut self) -> T<u32> {
        let v = u32_at(self.b, self.off)?;
        self.off += 4;
        Ok(v)
    }
    /// A 64-bit number as JavaScript had it: a double.
    fn u64(&mut self) -> T<f64> {
        let lo = self.u32()?;
        let hi = self.u32()?;
        Ok(f64::from(hi) * 4_294_967_296.0 + f64::from(lo))
    }
    fn uleb(&mut self) -> T<f64> {
        let (mut result, mut shift) = (0.0, 0);
        loop {
            let byte = self.byte();
            let byte = if byte.is_nan() { 0 } else { byte as u32 };
            result += f64::from(byte & 0x7f) * 2f64.powi(shift);
            shift += 7;
            if byte & 0x80 == 0 {
                return Ok(result);
            }
        }
    }
    fn sleb(&mut self) -> T<f64> {
        let (mut result, mut shift) = (0.0, 0);
        loop {
            let byte = self.byte();
            let byte = if byte.is_nan() { 0 } else { byte as u32 };
            result += f64::from(byte & 0x7f) * 2f64.powi(shift);
            shift += 7;
            if byte & 0x80 == 0 {
                if byte & 0x40 != 0 {
                    result -= 2f64.powi(shift);
                }
                return Ok(result);
            }
        }
    }
    fn cstr(&mut self) -> String {
        let s = cstr(self.b, self.off);
        let rest = self.b.get(self.off..).unwrap_or(&[]);
        self.off += rest.iter().position(|c| *c == 0).unwrap_or(rest.len()) + 1;
        s
    }
    /// Moves on by a count that is a double (a length read from the file).
    fn skip(&mut self, n: f64) {
        self.off = place(self.off as f64 + n);
    }
}
/// An offset that is a double, as a place in the data (past the end when it is too large or not a number).
fn place(v: f64) -> usize {
    let far = usize::MAX / 2;
    if v >= 0.0 && v < far as f64 {
        v as usize
    } else {
        far
    }
}
/// `v >>> 0`.
fn to_u32(v: f64) -> u32 {
    if !v.is_finite() {
        return 0;
    }
    v.trunc().rem_euclid(4_294_967_296.0) as u32
}

/// What a DWARF form holds.
enum Form {
    Text(String),
    Number(f64),
    Bytes(Vec<u8>),
    Nothing,
}
impl Form {
    /// `String(v)`.
    fn text(&self) -> String {
        match self {
            Form::Text(s) => s.clone(),
            Form::Number(n) => js_number(*n),
            Form::Bytes(b) => b.iter().map(u8::to_string).collect::<Vec<_>>().join(","),
            Form::Nothing => "null".to_string(),
        }
    }
    /// `Number(v)`.
    fn number(&self) -> f64 {
        match self {
            Form::Text(s) => crate::raconfig::to_num(Some(&json!(s))),
            Form::Number(n) => *n,
            Form::Bytes(b) => match b.len() {
                0 => 0.0,
                1 => f64::from(b[0]),
                _ => f64::NAN,
            },
            Form::Nothing => 0.0,
        }
    }
}
struct Strings<'a> {
    off64: bool,
    line_str: Option<&'a [u8]>,
    str: Option<&'a [u8]>,
}
fn read_form(r: &mut Reader, form: f64, ctx: &Strings) -> Result<Form, String> {
    let cut = |_: Truncated| OUTSIDE.to_string();
    let offset = |r: &mut Reader| -> Result<usize, String> {
        Ok(if ctx.off64 {
            place(r.u64().map_err(cut)?)
        } else {
            r.u32().map_err(cut)? as usize
        })
    };
    let bytes = |r: &mut Reader, n: f64| {
        let start = r.off.min(r.b.len());
        let end = place(r.off as f64 + n).min(r.b.len()).max(start);
        r.skip(n);
        Form::Bytes(r.b[start..end].to_vec())
    };
    let number = |v: T<u32>| v.map(|n| Form::Number(f64::from(n))).map_err(cut);
    Ok(match form as i64 {
        0x08 => Form::Text(r.cstr()), // string
        0x1f => {
            let o = offset(r)?;
            Form::Text(ctx.line_str.map_or(String::new(), |s| cstr(s, o))) // line_strp
        }
        0x0e => {
            let o = offset(r)?;
            Form::Text(ctx.str.map_or(String::new(), |s| cstr(s, o))) // strp
        }
        0x0f | 0x1a => Form::Number(r.uleb().map_err(cut)?), // udata, strx (the index only)
        0x0d => Form::Number(r.sleb().map_err(cut)?),        // sdata
        0x0b | 0x0c | 0x25 => number(r.u8())?,               // data1, flag, strx1
        0x05 | 0x26 => number(r.u16())?,                     // data2, strx2
        0x06 | 0x28 => number(r.u32())?,                     // data4, strx4
        0x07 => Form::Number(r.u64().map_err(cut)?),         // data8
        0x1e => bytes(r, 16.0),                              // data16
        0x09 => {
            let n = r.uleb().map_err(cut)?;
            bytes(r, n) // block
        }
        0x0a => {
            let n = r.u8().map_err(cut)?;
            r.skip(f64::from(n));
            Form::Nothing // block1
        }
        0x03 => {
            let n = r.u16().map_err(cut)?;
            r.skip(f64::from(n));
            Form::Nothing // block2
        }
        0x04 => {
            let n = r.u32().map_err(cut)?;
            r.skip(f64::from(n));
            Form::Nothing // block4
        }
        0x19 => Form::Number(1.0), // flag_present
        0x27 => {
            let low = r.u16().map_err(cut)?;
            let high = r.u8().map_err(cut)?;
            Form::Number(f64::from(low + (high << 16)))
        }
        _ => return Err(format!("지원하지 않는 DWARF form 0x{:x}", form as i64)),
    })
}
fn entry_formats(r: &mut Reader) -> T<Vec<(f64, f64)>> {
    let count = r.byte();
    let mut formats = Vec::new();
    let mut i = 0.0;
    while i < count {
        formats.push((r.uleb()?, r.uleb()?));
        i += 1.0;
    }
    Ok(formats)
}

/// A row of the line program: where, which file, line and column, and the flags.
struct Row {
    address: u32,
    file: String,
    line: f64,
    column: f64,
    is_stmt: bool,
    end: bool,
    seq: u32,
}
/// `files[i] || ''` for an index that is a double.
fn at_index(list: &[String], i: f64) -> &str {
    if i >= 0.0 && i.fract() == 0.0 && (i as usize) < list.len() {
        &list[i as usize]
    } else {
        ""
    }
}
/// The rows of `.debug_line` and the file names in the order they were met.
fn debug_line(
    data: &[u8],
    line_str: Option<&[u8]>,
    str: Option<&[u8]>,
) -> Result<(Vec<Row>, Vec<String>), String> {
    let cut = |_: Truncated| OUTSIDE.to_string();
    let mut r = Reader { b: data, off: 0 };
    let mut rows: Vec<Row> = Vec::new();
    let mut file_set: Vec<String> = Vec::new();
    let mut seq_id = 0;
    while r.off < data.len() {
        let mut unit_length = f64::from(r.u32().map_err(cut)?);
        let mut off64 = false;
        if unit_length == 4_294_967_295.0 {
            unit_length = r.u64().map_err(cut)?;
            off64 = true;
        }
        if unit_length == 0.0 {
            break;
        }
        let unit_end = place(r.off as f64 + unit_length);
        let version = r.u16().map_err(cut)?;
        if !(2..=5).contains(&version) {
            r.off = unit_end;
            continue;
        }
        // The single bytes are read as JavaScript read them: one past the end is NaN (`undefined`), not an error.
        let mut addr_size = 4.0;
        if version >= 5 {
            addr_size = r.byte();
            r.byte();
        }
        let header_length = if off64 {
            r.u64().map_err(cut)?
        } else {
            f64::from(r.u32().map_err(cut)?)
        };
        let prog_start = place(r.off as f64 + header_length);
        let min_inst = r.byte();
        if version >= 4 {
            r.byte(); // maximum operations per instruction
        }
        let default_is_stmt = r.byte() != 0.0;
        let line_base = f64::from(r.i8().map_err(cut)?);
        let line_range = r.byte();
        let opcode_base = r.byte();
        let mut std_lens = vec![0.0f64];
        let mut i = 1.0;
        while i < opcode_base {
            std_lens.push(r.byte());
            i += 1.0;
        }
        let mut dirs: Vec<String> = Vec::new();
        let mut files: Vec<String> = Vec::new();
        let ctx = Strings {
            off64,
            line_str,
            str,
        };
        if version >= 5 {
            let dfmt = entry_formats(&mut r).map_err(cut)?;
            let dcount = r.uleb().map_err(cut)?;
            let mut i = 0.0;
            while i < dcount {
                let mut path = String::new();
                for (content, form) in &dfmt {
                    let v = read_form(&mut r, *form, &ctx)?;
                    if *content == 1.0 {
                        path = v.text();
                    }
                }
                dirs.push(path);
                i += 1.0;
            }
            let ffmt = entry_formats(&mut r).map_err(cut)?;
            let fcount = r.uleb().map_err(cut)?;
            let mut i = 0.0;
            while i < fcount {
                let (mut name, mut dir) = (String::new(), 0.0);
                for (content, form) in &ffmt {
                    let v = read_form(&mut r, *form, &ctx)?;
                    if *content == 1.0 {
                        name = v.text();
                    } else if *content == 2.0 {
                        dir = v.number();
                    }
                }
                files.push(join_path(at_index(&dirs, dir), &name));
                i += 1.0;
            }
        } else {
            dirs.push(String::new());
            loop {
                let d = r.cstr();
                if d.is_empty() {
                    break;
                }
                dirs.push(d);
            }
            files.push(String::new()); // counted from 1
            loop {
                let name = r.cstr();
                if name.is_empty() {
                    break;
                }
                let dir = r.uleb().map_err(cut)?;
                r.uleb().map_err(cut)?;
                r.uleb().map_err(cut)?;
                files.push(join_path(at_index(&dirs, dir), &name));
            }
        }
        for f in &files {
            if !f.is_empty() && !file_set.contains(f) {
                file_set.push(f.clone());
            }
        }
        r.off = prog_start;

        // The state machine
        let (mut address, mut file, mut line, mut column, mut is_stmt) =
            (0.0f64, 1.0f64, 1.0f64, 0.0f64, default_is_stmt);
        macro_rules! emit {
            ($end:expr) => {{
                rows.push(Row {
                    address: to_u32(address),
                    file: at_index(&files, file).to_string(),
                    line,
                    column,
                    is_stmt,
                    end: $end,
                    seq: seq_id,
                });
                if $end {
                    seq_id += 1;
                }
            }};
        }
        while r.off < unit_end {
            let op = r.byte();
            if op >= opcode_base {
                let adj = op - opcode_base;
                address += (adj / line_range).floor() * min_inst;
                line += line_base + (adj % line_range);
                emit!(false);
            } else if op == 0.0 {
                let len = r.uleb().map_err(cut)?;
                let next = place(r.off as f64 + len);
                let sub = r.byte();
                match if sub.is_nan() { -1 } else { sub as i32 } {
                    1 => {
                        emit!(true);
                        address = 0.0;
                        file = 1.0;
                        line = 1.0;
                        column = 0.0;
                        is_stmt = default_is_stmt;
                    }
                    2 => {
                        address = if addr_size == 8.0 {
                            r.u64().map_err(cut)?
                        } else {
                            f64::from(r.u32().map_err(cut)?)
                        };
                    }
                    3 => {
                        let name = r.cstr();
                        let dir = r.uleb().map_err(cut)?;
                        r.uleb().map_err(cut)?;
                        r.uleb().map_err(cut)?;
                        files.push(join_path(at_index(&dirs, dir), &name));
                    }
                    _ => {}
                }
                r.off = next;
            } else {
                match if op.is_nan() { -1 } else { op as i32 } {
                    1 => emit!(false),
                    2 => address += r.uleb().map_err(cut)? * min_inst,
                    3 => line += r.sleb().map_err(cut)?,
                    4 => file = r.uleb().map_err(cut)?,
                    5 => column = r.uleb().map_err(cut)?,
                    6 => is_stmt = !is_stmt,
                    7 | 10 | 11 => {}
                    8 => address += ((255.0 - opcode_base) / line_range).floor() * min_inst,
                    9 => address += f64::from(r.u16().map_err(cut)?),
                    12 => {
                        r.uleb().map_err(cut)?;
                    }
                    _ => {
                        // `stdLens[op]`: nothing for an opcode the table does not have
                        let count = if op.is_nan() {
                            f64::NAN
                        } else {
                            std_lens.get(op as usize).copied().unwrap_or(f64::NAN)
                        };
                        let mut i = 0.0;
                        while i < count {
                            r.uleb().map_err(cut)?;
                            i += 1.0;
                        }
                    }
                }
            }
        }
        r.off = unit_end;
    }
    Ok((rows, file_set))
}

/// The line table as tables: `names` (the file names the rows use), `rows` as [address, name, line, column, isStmt,
/// end, seq], `ranges` as [start, end, name, line, column, isStmt] sorted by start, and `entries` (where a line
/// starts: breakpoint places) as [address, name, line].
fn line_table(rows: &[Row], files: Vec<String>) -> Value {
    let mut names: Vec<&str> = Vec::new();
    let mut index: Vec<usize> = Vec::with_capacity(rows.len());
    for row in rows {
        let at = names
            .iter()
            .position(|n| *n == row.file)
            .unwrap_or_else(|| {
                names.push(&row.file);
                names.len() - 1
            });
        index.push(at);
    }
    let flat_rows: Vec<Value> = rows
        .iter()
        .zip(&index)
        .map(|(r, name)| {
            json!([
                r.address,
                name,
                out(r.line),
                out(r.column),
                r.is_stmt,
                r.end,
                r.seq
            ])
        })
        .collect();
    // The address ranges of each sequence, in the order the sequences were met.
    let mut seqs: Vec<(u32, Vec<usize>)> = Vec::new();
    for (i, row) in rows.iter().enumerate() {
        match seqs.iter_mut().find(|(seq, _)| *seq == row.seq) {
            Some((_, list)) => list.push(i),
            None => seqs.push((row.seq, vec![i])),
        }
    }
    let mut ranges: Vec<(u32, Value)> = Vec::new();
    let mut entries: Vec<Value> = Vec::new();
    for (_, mut seq) in seqs {
        seq.sort_by(|a, b| {
            let (a, b) = (&rows[*a], &rows[*b]);
            a.address.cmp(&b.address).then(a.end.cmp(&b.end))
        });
        // A sequence of a function removed by --gc-sections is relocated to address 0 by ld. On the RA6E1 real code
        // starts just after the vector table at 0, so such sequences would shadow it (STM32 code starts at
        // 0x0800_0000); no code the app builds is linked at 0 (the vector table is data there).
        if rows[seq[0]].address == 0 {
            continue;
        }
        let mut prev: Option<(f64, &str)> = None;
        for (k, i) in seq.iter().enumerate() {
            let row = &rows[*i];
            if row.end {
                break;
            }
            if let Some(next) = seq.get(k + 1).map(|n| &rows[*n]) {
                if next.address > row.address {
                    ranges.push((
                        row.address,
                        json!([
                            row.address,
                            next.address,
                            index[*i],
                            out(row.line),
                            out(row.column),
                            row.is_stmt
                        ]),
                    ));
                }
            }
            let same = prev.is_some_and(|(line, file)| line == row.line && file == row.file);
            if row.is_stmt && row.line > 0.0 && !same {
                entries.push(json!([row.address, index[*i], out(row.line)]));
            }
            if row.is_stmt {
                prev = Some((row.line, &row.file));
            }
        }
    }
    ranges.sort_by_key(|(start, _)| *start);
    let ranges: Vec<Value> = ranges.into_iter().map(|(_, r)| r).collect();
    json!({"files": files, "names": names, "rows": flat_rows, "ranges": ranges, "entries": entries})
}

/// The file as tables, or the message of what is wrong with it.
pub fn parse(bytes: &[u8]) -> Result<Value, String> {
    if bytes.len() < 52 || bytes[..4] != [0x7f, 0x45, 0x4c, 0x46] {
        return Err("ELF 파일이 아닙니다".to_string());
    }
    if bytes[4] != 1 {
        return Err("32비트 ELF만 지원합니다".to_string());
    }
    if bytes[5] != 1 {
        return Err("little-endian ELF만 지원합니다".to_string());
    }
    parse_checked(bytes).unwrap_or_else(|Truncated| Err(BROKEN.to_string()))
}
fn parse_checked(bytes: &[u8]) -> T<Result<Value, String>> {
    let u16 = |o: usize| u16_at(bytes, o);
    let u32 = |o: usize| u32_at(bytes, o);
    let (machine, entry, phoff, shoff) = (u16(18)?, u32(24)?, u32(28)? as usize, u32(32)? as usize);
    let (phentsize, phnum, shentsize, shnum, shstrndx) = (
        u16(42)? as usize,
        u16(44)? as usize,
        u16(46)? as usize,
        u16(48)? as usize,
        u16(50)? as usize,
    );
    let header = json!({
        "type": u16(16)?, "machine": machine, "version": u32(20)?, "entry": entry, "phoff": phoff, "shoff": shoff,
        "flags": u32(36)?, "ehsize": u16(40)?, "phentsize": phentsize, "phnum": phnum, "shentsize": shentsize,
        "shnum": shnum, "shstrndx": shstrndx,
    });
    if machine != 40 {
        return Ok(Err(format!(
            "ARM(Cortex-M) ELF가 아닙니다 (e_machine {machine}). STM32용 arm-none-eabi-gcc로 빌드한 ELF를 여세요."
        )));
    }
    if phoff + phnum * phentsize > bytes.len() || shoff + shnum * shentsize > bytes.len() {
        return Ok(Err(BROKEN.to_string()));
    }
    let mut segments = Vec::with_capacity(phnum);
    for i in 0..phnum {
        let o = phoff + i * phentsize;
        segments.push(json!({
            "type": u32(o)?, "offset": u32(o + 4)?, "vaddr": u32(o + 8)?, "paddr": u32(o + 12)?,
            "filesz": u32(o + 16)?, "memsz": u32(o + 20)?, "flags": u32(o + 24)?, "align": u32(o + 28)?,
        }));
    }
    // (name offset, type, offset, size, link) of each section, with the rest of its fields
    let mut heads = Vec::with_capacity(shnum);
    let mut sections = Vec::with_capacity(shnum);
    for i in 0..shnum {
        let o = shoff + i * shentsize;
        let (name_off, kind, offset, size, link) = (
            u32(o)?,
            u32(o + 4)?,
            u32(o + 16)?,
            u32(o + 20)?,
            u32(o + 24)?,
        );
        heads.push((
            name_off as usize,
            kind,
            offset as usize,
            size as usize,
            link as usize,
        ));
        sections.push(json!({
            "nameOff": name_off, "type": kind, "flags": u32(o + 8)?, "addr": u32(o + 12)?, "offset": offset,
            "size": size, "link": link, "info": u32(o + 28)?, "addralign": u32(o + 32)?, "entsize": u32(o + 36)?,
            "name": "",
        }));
    }
    let mut names = vec![String::new(); shnum];
    if shstrndx < shnum {
        let strtab = heads[shstrndx].2;
        for (i, head) in heads.iter().enumerate() {
            names[i] = cstr(bytes, strtab + head.0);
            sections[i]["name"] = json!(names[i]);
        }
    }
    // Symbols as [name, value, size, type, bind, shndx]
    let mut symbols: Vec<(String, u32, u32, String, String, u32)> = Vec::new();
    for head in &heads {
        if head.1 != SHT_SYMTAB {
            continue;
        }
        let Some(strtab) = heads.get(head.4).map(|s| s.2) else {
            return Ok(Err(
                "Cannot read properties of undefined (reading 'offset')".to_string(),
            ));
        };
        for i in 1..head.3 / 16 {
            let o = head.2 + i * 16;
            let name = cstr(bytes, strtab + u32(o)? as usize);
            let (value, size) = (u32(o + 4)?, u32(o + 8)?);
            // `bytes[o + 12]` past the end is undefined: type and bind 0
            let info = bytes.get(o + 12).copied().unwrap_or(0);
            let word = |list: &[&str], i: u8| {
                list.get(i as usize)
                    .map_or(i.to_string(), |s| (*s).to_string())
            };
            symbols.push((
                name,
                value,
                size,
                word(&SYM_TYPES, info & 15),
                word(&SYM_BINDS, info >> 4),
                u16(o + 14)?,
            ));
        }
    }
    // Functions as [symbol, start, end], by start (in the order of the symbols among equals)
    let mut functions: Vec<(usize, u32, f64)> = symbols
        .iter()
        .enumerate()
        .filter(|(_, s)| s.3 == "FUNC" && !s.0.is_empty())
        .map(|(i, s)| (i, s.1 & !1, f64::from(s.1 & !1) + f64::from(s.2.max(2))))
        .collect();
    functions.sort_by_key(|f| f.1);
    // The symbol a name finds: the first of that name, or a later one that is not local when the kept one is
    let mut by_name: Vec<(&str, usize)> = Vec::new();
    let mut seen: std::collections::HashMap<&str, usize> = std::collections::HashMap::new();
    for (i, s) in symbols.iter().enumerate() {
        if s.0.is_empty() {
            continue;
        }
        match seen.get(s.0.as_str()) {
            Some(at) => {
                if symbols[by_name[*at].1].4 == "LOCAL" && s.4 != "LOCAL" {
                    by_name[*at].1 = i;
                }
            }
            None => {
                seen.insert(&s.0, by_name.len());
                by_name.push((&s.0, i));
            }
        }
    }
    let section = |name: &str| {
        let i = names.iter().position(|n| n == name)?;
        // A section without bits in the file has no data.
        Some(if heads[i].1 == 8 {
            &[][..]
        } else {
            let start = heads[i].2.min(bytes.len());
            &bytes[start..(heads[i].2 + heads[i].3).min(bytes.len()).max(start)]
        })
    };
    let lines = match section(".debug_line").filter(|d| !d.is_empty()) {
        None => {
            json!({"files": [], "names": [], "rows": [], "ranges": [], "entries": [], "none": true})
        }
        Some(data) => match debug_line(data, section(".debug_line_str"), section(".debug_str")) {
            Ok((rows, files)) => line_table(&rows, files),
            Err(message) => {
                json!({"files": [], "names": [], "rows": [], "ranges": [], "entries": [], "error": message})
            }
        },
    };
    let symbols: Vec<Value> = symbols
        .iter()
        .map(|s| json!([s.0, s.1, s.2, s.3, s.4, s.5]))
        .collect();
    let functions: Vec<Value> = functions.iter().map(|f| json!([f.0, f.1, f.2])).collect();
    let by_name: Vec<usize> = by_name.iter().map(|(_, i)| *i).collect();
    let _ = (entry, PT_LOAD);
    Ok(Ok(json!({
        "header": header, "segments": segments, "sections": sections, "symbols": symbols, "functions": functions,
        "byName": by_name, "lineTable": lines,
    })))
}

/// One of this module's functions by name, with its arguments in order (`src/rust-core.js` `rustFn`).
pub fn call(name: &str, args: &[Value]) -> Option<Result<Value, String>> {
    let text = |i: usize| args.get(i).and_then(Value::as_str).unwrap_or("");
    Some(Ok(match name {
        "elf_normalize_path" => json!(normalize_path(text(0))),
        "elf_file_matches" => json!(file_matches(text(0), text(1))),
        // [file names, query] → which of the names match
        "elf_files_matching" => {
            let names = args
                .first()
                .and_then(Value::as_array)
                .map_or(&[][..], Vec::as_slice);
            json!(names
                .iter()
                .map(|n| file_matches(n.as_str().unwrap_or(""), text(1)))
                .collect::<Vec<_>>())
        }
        _ => return None,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths() {
        assert_eq!(normalize_path("a\\.\\b/../c"), "a/c");
        assert_eq!(normalize_path("/x/../../y"), "/../y");
        assert_eq!(
            join_path("C:\\proj", "Core/Src/main.c"),
            "C:/proj/Core/Src/main.c"
        );
        assert_eq!(join_path("/a", "/b/c.c"), "/b/c.c");
        assert!(file_matches("/a/b/main.c", "main.c"));
        assert!(file_matches(
            "C:\\proj\\Core\\Src\\main.c",
            "Core/Src/main.c"
        ));
        assert!(!file_matches("/a/b/main.c", "gpio.c"));
        assert!(!file_matches("/a/b/main.c", ""));
    }

    #[test]
    fn not_an_elf() {
        assert_eq!(parse(&[0; 64]).unwrap_err(), "ELF 파일이 아닙니다");
        let mut x86 = vec![0u8; 64];
        x86[..6].copy_from_slice(&[0x7f, 0x45, 0x4c, 0x46, 1, 1]);
        x86[18] = 3;
        assert!(parse(&x86)
            .unwrap_err()
            .starts_with("ARM(Cortex-M) ELF가 아닙니다 (e_machine 3)"));
        x86[18] = 40;
        x86[28] = 60; // program headers past the end
        x86[44] = 4;
        x86[42] = 32;
        assert_eq!(parse(&x86).unwrap_err(), BROKEN);
    }

    #[test]
    fn numbers_of_the_line_program() {
        let mut r = Reader {
            b: &[0xe5, 0x8e, 0x26, 0x7f, 0x80, 0x7f],
            off: 0,
        };
        assert_eq!(r.uleb().unwrap(), 624_485.0);
        assert_eq!(r.sleb().unwrap(), -1.0);
        assert_eq!(r.sleb().unwrap(), -128.0);
        assert!(r.u8().is_err());
        assert_eq!(to_u32(-1.0), 0xffff_ffff);
        assert_eq!(to_u32(4_294_967_298.0), 2);
    }
}
