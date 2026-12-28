//! What a debugger asks of a running ELF: the call stack, variables and registers as text, a line of source at a time
//! and what a fault was (feature 62 stage 7; from `src/firmware-session.js` and `src/emu/machine.js`).

use super::cpu::Cpu;
use super::{host, Bus};
use crate::jsre;
use crate::jsval::js_number;
use regex_lite::Regex;
use serde_json::{json, Value};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

/// The exception numbers that count here.
const HARDFAULT: u32 = 3;
const FAULTS: [u32; 3] = [4, 5, 6];

/// A stretch of code of one source line.
struct Range {
    start: u32,
    end: u32,
    file: usize,
    line: f64,
    statement: bool,
}
struct Function {
    name: Rc<str>,
    start: u32,
    end: f64,
}
struct Symbol {
    name: Rc<str>,
    value: u32,
    size: u32,
    object: bool,
}
/// A global's C type, from its declaration in the sources (the ELF tells none).
#[derive(Clone, Copy)]
struct CType {
    size: u32,
    array: bool,
    float: bool,
    signed: bool,
}
/// Where the code goes on after a step of source is under way (`step_begin`).
#[derive(Clone, Copy, Default)]
struct Step {
    kind: u32,
    sp: u32,
    ipsr: u32,
    /// The range the step began in, and the function.
    range: Option<usize>,
    function: Option<usize>,
}

/// An ELF as the debugger reads it, with the sources it was built from.
#[derive(Default)]
pub struct Image {
    files: Vec<String>,
    ranges: Vec<Range>,
    functions: Vec<Function>,
    symbols: Vec<Symbol>,
    by_name: HashMap<Rc<str>, usize>,
    sources: RefCell<String>,
    /// The main source of an FSP project is the editor's main.c, built as src/hal_entry.c.
    fsp: Cell<bool>,
    types: RefCell<HashMap<String, Option<CType>>>,
    step: Cell<Step>,
}

fn unsigned(v: &Value) -> u32 {
    v.as_u64().unwrap_or(0) as u32
}
fn rows(v: &Value) -> impl Iterator<Item = &Value> {
    v.as_array().into_iter().flatten()
}
fn hex8(v: u32) -> String {
    format!("0x{v:08X}")
}
fn base_name(file: &str) -> &str {
    file.rsplit(['/', '\\']).next().unwrap_or(file)
}
/// `new RegExp(pattern)` with JavaScript's classes; kept, as an expression is read again at every stop.
fn pattern(text: &'static str) -> Rc<Regex> {
    thread_local!(static KEPT: RefCell<HashMap<&'static str, Rc<Regex>>> = RefCell::default());
    KEPT.with_borrow_mut(|k| {
        Rc::clone(
            k.entry(text)
                .or_insert_with(|| Rc::new(jsre::re(&format!("(?i){text}")))),
        )
    })
}

/// Memory as a debugger reads it: nothing is changed by it, and None where nothing can be read.
fn peek(bus: &Bus, addr: u32, size: u32) -> Option<u32> {
    if let Some(v) = bus.peek_memory(addr, size) {
        return Some(v);
    }
    host::peek(addr, size)
}
fn signed(v: u32, size: u32) -> i64 {
    match size {
        4 => i64::from(v as i32),
        2 => i64::from(v as u16 as i16),
        _ => i64::from(v as u8 as i8),
    }
}

impl Image {
    /// From the tables of `elf::parse`.
    pub fn new(tables: &Value) -> Image {
        let lines = &tables["lineTable"];
        let usable = lines.get("error").is_none() && lines.get("none").is_none();
        let mut image = Image::default();
        if usable {
            image.files = rows(&lines["names"])
                .map(|n| n.as_str().unwrap_or("").to_string())
                .collect();
            image.ranges = rows(&lines["ranges"])
                .map(|r| Range {
                    start: unsigned(&r[0]),
                    end: unsigned(&r[1]),
                    file: unsigned(&r[2]) as usize,
                    line: r[3].as_f64().unwrap_or(f64::NAN),
                    statement: r[5] == true,
                })
                .collect();
        }
        image.symbols = rows(&tables["symbols"])
            .map(|s| Symbol {
                name: s[0].as_str().unwrap_or("").into(),
                value: unsigned(&s[1]),
                size: unsigned(&s[2]),
                object: s[3] == "OBJECT",
            })
            .collect();
        image.functions = rows(&tables["functions"])
            .map(|f| Function {
                name: Rc::clone(&image.symbols[unsigned(&f[0]) as usize].name),
                start: unsigned(&f[1]),
                end: f[2].as_f64().unwrap_or(0.0),
            })
            .collect();
        image.by_name = rows(&tables["byName"])
            .map(|i| unsigned(i) as usize)
            .map(|i| (Rc::clone(&image.symbols[i].name), i))
            .collect();
        image
    }
    fn range_at(&self, addr: u32) -> Option<usize> {
        let at = self
            .ranges
            .partition_point(|r| r.start <= addr)
            .checked_sub(1)?;
        let r = &self.ranges[at];
        (addr < r.end && r.line != 0.0).then_some(at)
    }
    fn function_at(&self, addr: u32) -> Option<usize> {
        let after = self.functions.partition_point(|f| f.start <= addr);
        (after.saturating_sub(4)..after)
            .rev()
            .find(|i| addr >= self.functions[*i].start && f64::from(addr) < self.functions[*i].end)
    }
    fn name_at(&self, addr: u32) -> Option<&Rc<str>> {
        self.function_at(addr).map(|f| &self.functions[f].name)
    }
    fn symbol(&self, name: &str) -> Option<&Symbol> {
        self.by_name.get(name).map(|i| &self.symbols[*i])
    }
    /// The editor's name of a source file in the line table.
    fn source_name<'a>(&self, file: &'a str) -> &'a str {
        let name = base_name(file);
        let main = file.strip_suffix("hal_entry.c").is_some_and(|dir| {
            let dir = dir.strip_suffix(['/', '\\']).unwrap_or("");
            dir.strip_suffix("src")
                .is_some_and(|d| d.ends_with(['/', '\\']))
        });
        if self.fsp.get() && main {
            "main.c"
        } else {
            name
        }
    }
    fn location(&self, addr: u32) -> Value {
        self.range_at(addr).map_or(Value::Null, |at| {
            let r = &self.ranges[at];
            json!({ "file": self.source_name(&self.files[r.file]), "line": r.line })
        })
    }

    // ---- the call stack ----
    /// Frame-pointer-less unwinding: the current function, LR, then the return addresses found on the stack. A stack
    /// word is one only if the instruction before it is a call: a BL is decoded and must target the function found so
    /// far; a BLX of a register (function pointers) cannot be checked.
    fn returns_into(&self, bus: &Bus, word: u32, callee: Option<&Rc<str>>) -> bool {
        let to = word & !1;
        if word & 1 == 0 || self.function_at(to).is_none() {
            return false;
        }
        let half = |back: u32| peek(bus, to.wrapping_sub(back), 2);
        let (first, second) = (half(4), half(2));
        if let (Some(h1), Some(h2)) = (first, second) {
            if h1 & 0xf800 == 0xf000 && h2 & 0xd000 == 0xd000 {
                let s = h1 >> 10 & 1;
                let i = |bit: u32| 1 - ((h2 >> bit & 1) ^ s);
                let far =
                    s << 24 | i(13) << 23 | i(11) << 22 | (h1 & 0x3ff) << 12 | (h2 & 0x7ff) << 1;
                let target = to
                    .wrapping_add(far)
                    .wrapping_sub(if s != 0 { 1 << 25 } else { 0 });
                return callee.is_none_or(|c| self.name_at(target) == Some(c));
            }
        }
        second.is_some_and(|h2| h2 & 0xff87 == 0x4780)
    }
    pub fn call_stack(&self, cpu: &Cpu, bus: &Bus) -> Value {
        let mut frames: Vec<(Rc<str>, u32)> = Vec::new();
        let push = |frames: &mut Vec<(Rc<str>, u32)>, pc: u32| {
            if let Some(name) = self.name_at(pc) {
                if frames.last().is_none_or(|f| f.0 != *name || f.1 != pc) {
                    frames.push((Rc::clone(name), pc));
                }
            }
        };
        let from = |word: u32| (word & !1).wrapping_sub(2);
        let last = |frames: &Vec<(Rc<str>, u32)>| frames.last().map(|f| Rc::clone(&f.0));
        // An exception frame (r0-r3, r12, lr, pc, xpsr; 26 words with FP state) sits where EXC_RETURN was pushed.
        let exception = |frames: &mut Vec<(Rc<str>, u32)>, frame: u32, exc: u32| {
            let word = |at: u32| peek(bus, frame.wrapping_add(at), 4);
            let Some(pc) = word(24) else {
                return frame;
            };
            push(frames, pc & !1);
            let lr = word(20).unwrap_or(0);
            if self.returns_into(bus, lr, last(frames).as_ref()) {
                push(frames, from(lr));
            }
            let size = if exc & 0x10 != 0 { 32 } else { 104 };
            frame.wrapping_add(size + (word(28).unwrap_or(0) >> 9 & 1) * 4)
        };
        let is_exception = |word: u32| word >= 0xffff_ffe0;
        let mut sp = cpu.r[13].get() as u32;
        push(&mut frames, cpu.pc.get());
        let lr = cpu.r[14].get() as u32;
        if is_exception(lr) {
            sp = exception(&mut frames, sp, lr);
        } else if self.returns_into(bus, lr, last(&frames).as_ref()) {
            push(&mut frames, from(lr));
        }
        let mut words = 0;
        while words < 512 && frames.len() < 16 {
            let Some(word) = peek(bus, sp, 4) else {
                break;
            };
            words += 1;
            if is_exception(word) {
                sp = exception(&mut frames, sp.wrapping_add(4), word);
                continue;
            }
            let inner = last(&frames);
            if self.returns_into(bus, word, inner.as_ref())
                && inner.as_ref() != self.name_at(word & !1)
            {
                push(&mut frames, from(word));
            }
            if frames.last().is_some_and(|f| &*f.0 == "main") {
                break;
            }
            sp = sp.wrapping_add(4);
        }
        frames.dedup_by(|b, a| a.0 == b.0);
        let shown = frames.iter();
        shown
            .map(|(name, pc)| json!({ "name": **name, "loc": self.location(*pc) }))
            .collect()
    }

    // ---- values ----
    /// The type of a global and whether it is an array, from its declaration in the sources. The name is a pattern as
    /// it is: the `.` of a static local (`read_cmd.3`) stands for the `[` of `read_cmd[3]`.
    fn declared(&self, name: &str) -> Option<CType> {
        if let Some(known) = self.types.borrow().get(name) {
            return *known;
        }
        let kind = jsre::re(&format!(
            r"\b(u?int(?:8|16|32|64)_t|(?:unsigned\s+|signed\s+)?(?:char|short|int|long)|unsigned|float|double)\s+(?:\w+\s*(?:\[[^\]]*\])?\s*(?:=[^,;]*)?,\s*)*{}\s*(\[)?",
            name
        ));
        let sources = self.sources.borrow();
        let found = kind.captures(&sources).map(|m| {
            let text = &m[1];
            let has = |part: &str| text.contains(part);
            CType {
                size: match () {
                    () if has("64") || has("double") => 8,
                    () if has("8_t") || has("char") => 1,
                    () if has("16") || has("short") => 2,
                    () => 4,
                },
                array: m.get(2).is_some(),
                float: has("float") || has("double"),
                // char is unsigned on ARM.
                signed: !text.starts_with('u') && !has("unsigned") && text != "char",
            }
        });
        self.types.borrow_mut().insert(name.to_string(), found);
        found
    }
    /// One value of a type at an address, as the C program sees it.
    fn value_at(bus: &Bus, addr: u32, kind: CType) -> String {
        if kind.size == 8 {
            let word = |at: u32| {
                let byte = |i: u32| peek(bus, addr.wrapping_add(at + i), 1).unwrap_or(0);
                byte(0) | byte(1) << 8 | byte(2) << 16 | byte(3) << 24
            };
            let bits = u64::from(word(4)) << 32 | u64::from(word(0));
            return match (kind.float, kind.signed) {
                (true, _) => js_number(f64::from_bits(bits)),
                (_, true) => (bits as i64).to_string(),
                _ => bits.to_string(),
            };
        }
        let Some(v) = peek(bus, addr, kind.size) else {
            return "읽을 수 없음".into();
        };
        match (kind.float, kind.signed) {
            (true, _) => js_number(f64::from(f32::from_bits(v))),
            (_, true) => signed(v, kind.size).to_string(),
            _ => v.to_string(),
        }
    }
    fn symbol_text(&self, bus: &Bus, s: &Symbol) -> String {
        let (size, kind) = (s.size, self.declared(&s.name));
        if let Some(kind) = kind {
            if (kind.array || size != kind.size) && size % kind.size == 0 {
                let count = size / kind.size;
                let shown: Vec<String> = (0..count.min(16))
                    .map(|i| Self::value_at(bus, s.value.wrapping_add(i * kind.size), kind))
                    .collect();
                let more = if count > 16 { ", …" } else { "" };
                return format!("{{{}{more}}}", shown.join(", "));
            }
            if size == kind.size {
                let text = Self::value_at(bus, s.value, kind);
                if kind.float {
                    return text;
                }
                // The word at the place as the bus reads it (8 bytes are read as one, which gives the first).
                let raw = peek(bus, s.value, if size == 8 { 1 } else { size }).unwrap_or(0);
                return format!("{text} (0x{raw:x})");
            }
        }
        if [1, 2, 4].contains(&size) {
            let v = peek(bus, s.value, size).unwrap_or(0);
            return format!("{v} ({}, 0x{v:x})", signed(v, size));
        }
        let bytes: Vec<String> = (0..size.min(16))
            .map(|i| format!("{:02x}", peek(bus, s.value.wrapping_add(i), 1).unwrap_or(0)))
            .collect();
        format!("[{}{}]", bytes.join(" "), if size > 16 { " …" } else { "" })
    }
    /// The globals of the RAM as rows (the first 200; the caller puts them in the order of their names).
    pub fn globals(&self, bus: &Bus) -> Value {
        let shown = self.symbols.iter().filter(|s| {
            s.object
                && !s.name.is_empty()
                && (0x2000_0000..0x2002_0000).contains(&s.value)
                && !s.name.starts_with('_')
                && !s.name.contains('.')
        });
        shown
            .take(200)
            .map(|s| {
                let kind = if s.size <= 4 {
                    format!("{}-bit", s.size * 8)
                } else {
                    format!("{} B", s.size)
                };
                json!({ "name": *s.name, "type": kind, "value": self.symbol_text(bus, s) })
            })
            .collect()
    }
    /// An expression of the watch list: a register, a global, an element of one, `&name`, `*(uint32_t *)0x40020014`.
    pub fn evaluate(&self, cpu: &Cpu, bus: &Bus, expression: &str) -> Result<String, String> {
        let text = jsre::trim(expression);
        if let Some(v) = register(cpu, &text.to_lowercase()) {
            return Ok(hex8(v));
        }
        let deref = pattern(
            r"^\*\s*\(\s*(volatile\s+)?(u?int(8|16|32)_t|float|char|unsigned|int|short)\s*\*\s*\)\s*(0x[0-9a-f]+|\d+|&?\w+)\s*$",
        );
        if let Some(m) = deref.captures(text) {
            let (kind, place) = (m[2].to_lowercase(), &m[4]);
            let size = match () {
                () if kind.contains('8') || kind.contains("char") => 1,
                () if kind.contains("16") || kind.contains("short") => 2,
                () => 4,
            };
            let addr = if place.starts_with(|c: char| c.is_ascii_digit()) {
                let n = crate::jsval::js_to_number(place);
                // `>>> 0` of the number.
                Some(if n.is_finite() {
                    n.rem_euclid(4_294_967_296.0) as u32
                } else {
                    0
                })
            } else {
                self.symbol(&place.replacen('&', "", 1)).map(|s| s.value)
            };
            let addr = addr.ok_or_else(|| format!("주소를 찾을 수 없습니다: {place}"))?;
            let v = peek(bus, addr, size)
                .ok_or_else(|| format!("읽을 수 없는 주소: {}", hex8(addr)))?;
            if kind == "float" {
                return Ok(js_number(f64::from(f32::from_bits(v))));
            }
            let shown = if kind.starts_with('u') {
                i64::from(v)
            } else {
                signed(v, size)
            };
            return Ok(format!("{shown} (0x{v:x})"));
        }
        let index = pattern(r"^(\w+)\s*\[\s*(\d+)\s*\]$");
        if let Some(m) = index.captures(text) {
            if let Some(s) = self.symbol(&m[1]) {
                // The size of an element comes from the array's declaration, else from what divides the whole.
                let kind = self.declared(&m[1]);
                let element = kind.map_or_else(
                    || [4, 2, 1].into_iter().find(|e| s.size % e == 0).unwrap_or(1),
                    |k| k.size,
                );
                let at = m[2].parse::<f64>().unwrap_or(f64::INFINITY);
                if at * f64::from(element) + f64::from(element) > f64::from(s.size) {
                    let count = js_number(f64::from(s.size) / f64::from(element));
                    return Err(format!(
                        "{}의 범위를 벗어난 인덱스입니다 (요소 {count}개).",
                        &m[1]
                    ));
                }
                let plain = CType {
                    size: element,
                    array: false,
                    float: false,
                    signed: false,
                };
                let addr = s.value.wrapping_add(at as u32 * element);
                return Ok(Self::value_at(bus, addr, kind.unwrap_or(plain)));
            }
            return Err(format!("알 수 없는 식: {text}"));
        }
        let (name, address) = text.strip_prefix('&').map_or((text, false), |n| (n, true));
        match self.symbol(name) {
            Some(s) if address => Ok(hex8(s.value)),
            Some(s) => Ok(self.symbol_text(bus, s)),
            None => Err(format!("알 수 없는 식: {text}")),
        }
    }
    /// An expression as one number for the variable graph (hexadecimal text such as &x or a register is read as that).
    pub fn number(&self, cpu: &Cpu, bus: &Bus, expression: &str) -> Result<f64, String> {
        let shown = self.evaluate(cpu, bus, expression)?;
        let text = jsre::trim(&shown);
        if let Some(digits) = text.strip_prefix("0x") {
            if !digits.is_empty() && digits.bytes().all(|c| c.is_ascii_hexdigit()) {
                return Ok(u64::from_str_radix(digits, 16).map_or(f64::INFINITY, |n| n as f64));
            }
        }
        if !pattern(r"^[-+]?(\d|\.\d|inf|nan)").is_match(text) {
            return Err(
                "숫자 하나로 읽을 수 없는 값입니다(배열은 [0]처럼 요소를 고르세요).".into(),
            );
        }
        let number = pattern(r"^[-+]?(\d+\.?\d*(e[-+]?\d+)?|\.\d+(e[-+]?\d+)?|Infinity)");
        Ok(number
            .find(text)
            .map_or(f64::NAN, |m| m.as_str().parse().unwrap_or(f64::NAN)))
    }

    // ---- a line of source at a time ----
    /// A step begins: `kind` 0 into (a line), 1 over, 2 out. False when there are no lines to step by.
    fn step_begin(&self, cpu: &Cpu, kind: u32) -> bool {
        let pc = cpu.pc.get();
        self.step.set(Step {
            kind,
            sp: cpu.r[13].get() as u32,
            ipsr: cpu.ipsr.get(),
            range: self.range_at(pc),
            function: self.function_at(pc),
        });
        kind == 2 || !self.ranges.is_empty()
    }
    /// After an instruction of the step: whether the step is over.
    fn step_done(&self, cpu: &Cpu) -> u32 {
        let (step, pc, sp) = (self.step.get(), cpu.pc.get(), cpu.r[13].get() as u32);
        let same_exception = cpu.ipsr.get() == step.ipsr;
        if step.kind == 2 {
            if !same_exception {
                // The handler the step began in has ended.
                let over = step.ipsr != 0 && cpu.scs().nvic.active[step.ipsr as usize].get() == 0;
                return u32::from(over);
            }
            let here = self.function_at(pc);
            let left = here != step.function;
            let known = step.function.is_some();
            return u32::from(
                sp > step.sp && (!known || left)
                    || sp >= step.sp && known && here.is_some() && left,
            );
        }
        let Some(at) = self.range_at(pc) else {
            return 0;
        };
        let line = &self.ranges[at];
        if !line.statement || line.start != pc {
            return 0;
        }
        if step.kind == 1 && (!same_exception || sp < step.sp) {
            return 0;
        }
        if let Some(start) = step.range.map(|r| &self.ranges[r]) {
            if line.line == start.line && line.file == start.file && sp == step.sp {
                return 0;
            }
        }
        // Stepping into a call skips the prologue (the function's own declaration line) as GDB does: the stop is on
        // the first line of the body, with the frame set up (a step over then stays in the function).
        let entry = self
            .function_at(pc)
            .is_some_and(|f| self.functions[f].start == pc);
        u32::from(step.kind != 0 || !entry)
    }

    // ---- faults ----
    /// What stopped the program, or an empty text. `hint`: what lives at the address of a bus error.
    fn fault(&self, cpu: &Cpu, hint: &str) -> String {
        let scs = cpu.scs();
        let (cfsr, hfsr) = (scs.cfsr.get(), scs.hfsr.get());
        let last = &cpu.last_fault;
        let had = last[0].get() != 0;
        if cfsr == 0 && hfsr == 0 && cpu.locked_up.get() == 0 && !had {
            return String::new();
        }
        let access = if cfsr & 1 << 7 != 0 {
            format!(
                "접근 권한이 없는 메모리에 접근했습니다 {}",
                hex8(scs.mmfar.get())
            )
        } else {
            "접근 권한이 없는 메모리에 접근했습니다".to_string()
        };
        let bus = if cfsr & 1 << 15 != 0 {
            let hint = if hint.is_empty() {
                String::new()
            } else {
                format!(" ({hint})")
            };
            format!("잘못된 메모리 접근 {}{hint}", hex8(scs.bfar.get()))
        } else {
            "잘못된 메모리 접근".to_string()
        };
        let causes = [
            (0, "실행할 수 없는 영역에서 명령어를 가져오려 했습니다"),
            (1, access.as_str()),
            (4, "예외 진입 중 스택 저장 실패(MemManage)"),
            (3, "예외 복귀 중 스택 복원 실패(MemManage)"),
            (8, "명령어를 가져오는 중 버스 오류가 발생했습니다"),
            (9, bus.as_str()),
            (10, "부정확한(imprecise) 버스 오류: 쓰기 주소를 확인하세요"),
            (12, "예외 진입 중 스택 저장 실패(스택 오버플로 가능성)"),
            (11, "예외 복귀 중 스택 복원 실패"),
            (16, "정의되지 않은 명령어를 실행했습니다"),
            (
                17,
                "잘못된 실행 상태(Thumb 비트 0): 함수 포인터를 확인하세요",
            ),
            (18, "잘못된 예외 복귀 값(EXC_RETURN)"),
            (
                19,
                "FPU가 꺼져 있는데 부동소수점 명령을 실행했습니다(CPACR 확인)",
            ),
            (24, "정렬되지 않은 메모리 접근"),
            (25, "0으로 나누었습니다"),
        ];
        let mut said: Vec<&str> = causes
            .iter()
            .filter(|(bit, _)| cfsr & 1 << bit != 0)
            .map(|c| c.1)
            .collect();
        if hfsr & 2 != 0 {
            said.push("벡터 테이블을 읽는 중 오류가 발생했습니다");
        }
        if cpu.lockup[0].get() != 0 {
            match cpu.lockup[1].get() {
                1 => said.push("리셋 벡터를 읽을 수 없습니다"),
                2 => said.push("벡터 테이블을 읽을 수 없습니다"),
                _ => {}
            }
        }
        let (exc, target) = (last[1].get(), last[2].get());
        let kind = if had {
            if target == HARDFAULT || exc == HARDFAULT {
                "HardFault".to_string()
            } else {
                exception_name(exc)
            }
        } else {
            match cfsr {
                c if c & 0xffff_0000 != 0 => "UsageFault",
                c if c & 0xff00 != 0 => "BusFault",
                c if c & 0xff != 0 => "MemManage",
                _ => "HardFault",
            }
            .to_string()
        };
        let raised = if had && target == HARDFAULT && FAULTS.contains(&exc) {
            format!(" ({}에서 승격)", exception_name(exc))
        } else {
            String::new()
        };
        let causes = if said.is_empty() {
            "알 수 없는 폴트".to_string()
        } else {
            said.join(", ")
        };
        let mut text = format!("{kind}{raised}: {causes}");
        if had {
            let pc = last[6].get();
            text += &format!(" (PC={}", hex8(pc));
            if let Some(f) = self.function_at(pc).map(|f| &self.functions[f]) {
                text += &match pc - f.start {
                    0 => format!(" {}", f.name),
                    offset => format!(" {}+0x{offset:x}", f.name),
                };
            }
            if let Some(r) = self.range_at(pc).map(|r| &self.ranges[r]) {
                let file = self.files[r.file].rsplit('/').next().unwrap_or("");
                text += &format!(" {file}:{}", js_number(r.line));
            }
            text.push(')');
        }
        if cpu.locked_up.get() != 0 {
            text += " — 코어가 잠금(lockup) 상태로 멈췄습니다";
        }
        text
    }
}

pub fn exception_name(n: u32) -> String {
    match n {
        1 => "Reset",
        2 => "NMI",
        3 => "HardFault",
        4 => "MemManage",
        5 => "BusFault",
        6 => "UsageFault",
        11 => "SVCall",
        12 => "DebugMonitor",
        14 => "PendSV",
        15 => "SysTick",
        16.. => return format!("IRQ{}", n - 16),
        _ => return format!("Exception{n}"),
    }
    .to_string()
}
/// A core register by its name in the watch list.
fn register(cpu: &Cpu, name: &str) -> Option<u32> {
    Some(match name {
        "sp" => cpu.r[13].get() as u32,
        "lr" => cpu.r[14].get() as u32,
        "pc" => cpu.pc.get(),
        "xpsr" => cpu.xpsr(),
        "msp" => cpu.get_msp(),
        "psp" => cpu.get_psp(),
        _ => {
            let n: usize = name
                .strip_prefix('r')
                .filter(|n| !n.starts_with(['0', '+']) || *n == "0")?
                .parse()
                .ok()?;
            if n > 12 {
                return None;
            }
            cpu.r[n].get() as u32
        }
    })
}
/// The register rows of the debugger.
fn registers(cpu: &Cpu) -> Value {
    let row = |name: &str, value: String| json!({ "name": name, "value": value });
    let mut list: Vec<Value> = (0..13)
        .map(|i| row(&format!("r{i}"), hex8(cpu.r[i].get() as u32)))
        .collect();
    for name in ["sp", "lr", "pc", "xpsr"] {
        list.push(row(name, hex8(register(cpu, name).unwrap_or(0))));
    }
    list.push(row("primask", cpu.primask.get().to_string()));
    list.push(row("basepri", hex8(cpu.basepri.get())));
    list.push(row("cycles", js_number(cpu.cycles.get())));
    Value::Array(list)
}
/// The address after the call at `pc` (BL, or BLX of a register), 0 when there is none.
fn call_at(bus: &Bus, pc: u32) -> u32 {
    let Ok(first) = bus.fetch16(pc) else {
        return 0;
    };
    if first & 0xff87 == 0x4780 {
        return pc.wrapping_add(2);
    }
    let far = first & 0xf800 == 0xf000
        && bus
            .fetch16(pc.wrapping_add(2))
            .is_ok_and(|second| second & 0xd000 == 0xd000);
    if far {
        pc.wrapping_add(4)
    } else {
        0
    }
}

thread_local! {
    /// The answer of the last call that gives a text (`stm_dbg_text` / `stm_dbg_text_len`).
    static TEXT: RefCell<String> = const { RefCell::new(String::new()) };
}
fn answer(text: String) -> u32 {
    TEXT.set(text);
    1
}
fn answered(result: Result<String, String>) -> u32 {
    match result {
        Ok(text) => answer(text),
        Err(message) => {
            TEXT.set(message);
            0
        }
    }
}
// Every pointer below is one `stm_dbg_new`, `stm_emu_cpu_new` or `stm_emu_bus_new` gave and that is not freed.
macro_rules! at {
    ($p:expr) => {
        // SAFETY: see above; the objects are only read here.
        unsafe { &*$p }
    };
}
/// # Safety
/// `text` must address `len` readable bytes of UTF-8.
unsafe fn text_at<'a>(text: *const u8, len: usize) -> std::borrow::Cow<'a, str> {
    String::from_utf8_lossy(std::slice::from_raw_parts(text, len))
}

/// The debugger of an ELF file (0 when the file cannot be read).
///
/// # Safety
/// `bytes` must address `len` readable bytes.
#[no_mangle]
pub unsafe extern "C" fn stm_dbg_new(bytes: *const u8, len: usize) -> *mut Image {
    match super::elf::parse(std::slice::from_raw_parts(bytes, len)) {
        Ok(tables) => Box::into_raw(Box::new(Image::new(&tables))),
        Err(_) => std::ptr::null_mut(),
    }
}
/// # Safety
/// `image` must be one `stm_dbg_new` gave; it is not used again.
#[no_mangle]
pub unsafe extern "C" fn stm_dbg_free(image: *mut Image) {
    drop(Box::from_raw(image));
}
/// The sources the ELF was built from, one after the other, and whether it is an FSP project.
///
/// # Safety
/// `image` as above; `text` must address `len` readable bytes.
#[no_mangle]
pub unsafe extern "C" fn stm_dbg_sources(
    image: *const Image,
    text: *const u8,
    len: usize,
    fsp: u32,
) {
    let image = at!(image);
    image.sources.replace(text_at(text, len).into_owned());
    image.types.borrow_mut().clear();
    image.fsp.set(fsp != 0);
}
#[no_mangle]
pub extern "C" fn stm_dbg_text() -> *const u8 {
    TEXT.with_borrow(|t| t.as_ptr())
}
#[no_mangle]
pub extern "C" fn stm_dbg_text_len() -> usize {
    TEXT.with_borrow(String::len)
}
/// 0 the call stack, 1 the globals, 2 the registers, 3 where the code at the program counter is: as JSON text.
#[no_mangle]
pub extern "C" fn stm_dbg_list(image: *const Image, cpu: *const Cpu, what: u32) {
    let (image, cpu) = (at!(image), at!(cpu));
    let list = match what {
        0 => image.call_stack(cpu, cpu.bus()),
        1 => image.globals(cpu.bus()),
        2 => registers(cpu),
        _ => image.location(cpu.pc.get()),
    };
    answer(list.to_string());
}
/// The value of an expression as text: 1, or 0 with the message of what is wrong.
///
/// # Safety
/// `image` and `cpu` as above; `text` must address `len` readable bytes.
#[no_mangle]
pub unsafe extern "C" fn stm_dbg_evaluate(
    image: *const Image,
    cpu: *const Cpu,
    text: *const u8,
    len: usize,
) -> u32 {
    let cpu = at!(cpu);
    answered(at!(image).evaluate(cpu, cpu.bus(), &text_at(text, len)))
}
/// The value of an expression as one number; the message of what is wrong is the text then (else it is empty).
///
/// # Safety
/// As `stm_dbg_evaluate`.
#[no_mangle]
pub unsafe extern "C" fn stm_dbg_number(
    image: *const Image,
    cpu: *const Cpu,
    text: *const u8,
    len: usize,
) -> f64 {
    let cpu = at!(cpu);
    TEXT.set(String::new());
    at!(image)
        .number(cpu, cpu.bus(), &text_at(text, len))
        .unwrap_or_else(|message| {
            TEXT.set(message);
            f64::NAN
        })
}
/// What stopped the program, with `hint` for the address of a bus error (without an ELF: no names).
///
/// # Safety
/// `cpu` as above, `image` too or null; `hint` must address `len` readable bytes.
#[no_mangle]
pub unsafe extern "C" fn stm_dbg_fault(
    image: *const Image,
    cpu: *const Cpu,
    hint: *const u8,
    len: usize,
) {
    let hint = text_at(hint, len);
    answer(if image.is_null() {
        Image::default().fault(at!(cpu), &hint)
    } else {
        at!(image).fault(at!(cpu), &hint)
    });
}
#[no_mangle]
pub extern "C" fn stm_dbg_step_begin(image: *const Image, cpu: *const Cpu, kind: u32) -> u32 {
    u32::from(at!(image).step_begin(at!(cpu), kind))
}
#[no_mangle]
pub extern "C" fn stm_dbg_step_done(image: *const Image, cpu: *const Cpu) -> u32 {
    at!(image).step_done(at!(cpu))
}
#[no_mangle]
pub extern "C" fn stm_dbg_call_at(cpu: *const Cpu) -> u32 {
    let cpu = at!(cpu);
    call_at(cpu.bus(), cpu.pc.get())
}
