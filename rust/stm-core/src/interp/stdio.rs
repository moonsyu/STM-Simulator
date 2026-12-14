//! The C library of a running program: printf formatting, `<string.h>`, the text-to-number functions of
//! `<stdlib.h>`, `<ctype.h>`, and memory as bytes (`src/hal-stdio.js` before the move; feature 62 stage 6).
//!
//! A C text is a run of character codes ended by 0: it is kept here as UTF-16 units, as the JavaScript code had it
//! in a string.

use super::tree::Decl;
use super::{
    bytes_number, fail, integer, new_array, number_bytes, CellRef, Machine, Pointer, Scope, Value,
    R,
};
use crate::jsre::is_space;
use std::rc::Rc;

pub type Text = Vec<u16>;
fn text_of(s: &str) -> Text {
    s.encode_utf16().collect()
}
fn string_of(t: &[u16]) -> String {
    String::from_utf16_lossy(t)
}
fn num(n: f64) -> Value {
    Value::Num(n)
}
fn is_float_type(t: Option<&str>) -> bool {
    matches!(t, Some("float" | "double"))
}
fn unit(t: &[u16], i: usize) -> Option<char> {
    t.get(i).and_then(|u| char::from_u32(u32::from(*u)))
}
fn digit(c: Option<char>) -> bool {
    c.is_some_and(|c| c.is_ascii_digit())
}
/// A structure's member with where it lies in memory.
struct Member {
    decl: Rc<Decl>,
    at: usize,
    size: usize,
}

impl Machine {
    /// `format([value])` of the JavaScript runtime: the text a value stands for — a text itself, the characters a
    /// pointer points at up to the 0, anything else as it prints.
    pub fn c_text(&self, value: &Value) -> R<Text> {
        if value.is_pointer() || value.is_array() {
            let p = self.pointer(value.clone());
            let mut out = Text::new();
            for i in 0..4096 {
                let cell = self.pointer_cell(p.clone(), &num(f64::from(i)))?;
                let n = self.get(&cell)?;
                if matches!(n, Value::Num(v) if v == 0.0) {
                    return Ok(out);
                }
                out.push(crate::cparse::to_int32(integer(&n)?) as u16);
            }
            return fail("문자열 종료 문자가 없습니다.");
        }
        Ok(text_of(&value.text()))
    }
    /// Writes a text and its terminating 0 into a char buffer (each cell checked against the array).
    pub fn write_c_string(&self, buffer: &Value, text: &[u16]) -> R<()> {
        for (i, u) in text.iter().enumerate() {
            let cell = self.pointer_cell(buffer.clone(), &num(i as f64))?;
            self.set(&cell, num(f64::from(u & 255)))?;
        }
        let end = self.pointer_cell(buffer.clone(), &num(text.len() as f64))?;
        self.set(&end, num(0.0))?;
        Ok(())
    }
    /// The bytes one element of a buffer takes (a char / uint8_t cell is 1, uint16_t 2, the rest 4, double 8).
    fn element_size(&self, cell: &CellRef) -> R<usize> {
        if cell.is_ty("pointer") {
            return Ok(4);
        }
        let t = match cell.ty().filter(|t| !t.is_empty()) {
            Some(t) => t,
            None => Rc::from(if matches!(self.get(cell)?, Value::Num(_)) {
                "uint8_t"
            } else {
                "int"
            }),
        };
        Ok(self.type_size(&t)? as usize)
    }
    fn members(&self, t: &str, name: &str) -> R<Vec<Member>> {
        if self.program.unions.contains_key(t) {
            return fail(format!("{name}: 공용체({t})는 바이트로 옮기지 못합니다."));
        }
        let fields = self.program.structs.get(t).cloned().unwrap_or_default();
        let mut at = 0.0f64;
        let mut out = Vec::with_capacity(fields.len());
        for f in fields.iter() {
            let (size, alignment) = if f.pointer {
                (4.0, 4.0)
            } else if let Some(n) = f.enum_size {
                (n, n)
            } else {
                let l = self.type_layout(&f.ty, 0)?;
                (l.size, l.alignment)
            };
            at = (at / alignment).ceil() * alignment;
            let count = if f.array { f.count } else { 1.0 };
            out.push(Member {
                decl: f.clone(),
                at: at as usize,
                size: size as usize,
            });
            at += size * count;
        }
        Ok(out)
    }
    fn member_cells(&self, s: &super::StructObj, f: &Member) -> Vec<CellRef> {
        let Some(cell) = s.field(&f.decl.name) else {
            return Vec::new();
        };
        if f.decl.array {
            if let Value::Array(array) = &*cell.value.borrow() {
                return array.cells.borrow().clone();
            }
            return Vec::new();
        }
        vec![cell]
    }
    /// The bytes of a number of `t` or of a structure value, as the C program has them in memory (little-endian).
    pub fn value_bytes(&self, value: &Value, t: &str, name: &str) -> R<Vec<f64>> {
        if let Value::Struct(s) = value {
            let mut out = vec![0.0; self.type_size(&s.ty)? as usize];
            for f in self.members(&s.ty, name)? {
                for (i, c) in self.member_cells(s, &f).iter().enumerate() {
                    let v = self.get(c)?;
                    if f.decl.pointer {
                        if !matches!(v, Value::Num(n) if n == 0.0) {
                            return fail(format!(
                                "{name}: 포인터 멤버({})에 값이 든 구조체는 바이트로 옮기지 못합니다.",
                                f.decl.name
                            ));
                        }
                        continue;
                    }
                    if v.is_array() {
                        return fail(format!(
                            "{name}: 2차원 배열 멤버({})가 든 구조체는 바이트로 옮기지 못합니다.",
                            f.decl.name
                        ));
                    }
                    // An enum member in the size ARM GCC gives it.
                    let bytes = match (&v, f.decl.enum_size) {
                        (Value::Num(n), Some(_)) => number_bytes(*n, f.size, false),
                        _ => self.value_bytes(&v, &f.decl.ty, name)?,
                    };
                    for (k, b) in bytes.into_iter().enumerate() {
                        let at = f.at + i * f.size + k;
                        if out.len() <= at {
                            out.resize(at + 1, 0.0);
                        }
                        out[at] = b;
                    }
                }
            }
            return Ok(out);
        }
        let Value::Num(n) = value else {
            return fail(format!(
                "{name}: 숫자 배열 또는 구조체만 바이트로 옮길 수 있습니다."
            ));
        };
        Ok(number_bytes(
            *n,
            self.type_size(t)? as usize,
            is_float_type(Some(t)),
        ))
    }
    /// The value of `t` (a number, or a structure owned by `owner`) these bytes hold. `unsigned_char`: a char is
    /// read as ARM GCC has it (unsigned) — the RA data flash read path.
    pub fn bytes_value(
        &self,
        bytes: &[f64],
        t: &str,
        owner: Option<&Rc<Scope>>,
        name: &str,
        unsigned_char: bool,
    ) -> R<Value> {
        let t = if unsigned_char && t == "char" {
            "uint8_t"
        } else {
            t
        };
        if !self.program.structs.contains_key(t) {
            let n = bytes_number(bytes, self.type_size(t)? as usize, is_float_type(Some(t)));
            return Ok(self.coerce(Some(t), num(n)));
        }
        let current = self.scope();
        let value = self.default_value(t, Some(owner.unwrap_or(&current)), 0)?;
        let Value::Struct(s) = &value else {
            return Ok(value);
        };
        let part = |from: usize, to: usize| &bytes[from.min(bytes.len())..to.min(bytes.len())];
        for f in self.members(t, name)? {
            if f.decl.pointer {
                continue;
            }
            for (i, c) in self.member_cells(s, &f).iter().enumerate() {
                if c.value.borrow().is_array() {
                    return fail(format!(
                        "{name}: 2차원 배열 멤버({})가 든 구조체는 바이트로 옮기지 못합니다.",
                        f.decl.name
                    ));
                }
                let slice = part(f.at + i * f.size, f.at + (i + 1) * f.size);
                let next = if f.decl.enum_size.is_some() {
                    let n = bytes_number(slice, f.size, false);
                    let top = 2f64.powi(8 * f.size as i32);
                    let signed = f.decl.enum_signed && n >= top / 2.0;
                    self.coerce(Some(&f.decl.ty), num(if signed { n - top } else { n }))
                } else {
                    self.bytes_value(slice, &f.decl.ty, owner, name, unsigned_char)?
                };
                *c.value.borrow_mut() = next;
            }
        }
        Ok(value)
    }
    /// `n` bytes of the memory a pointer points at: numbers of any element size, or structures.
    pub fn read_bytes(&self, buffer: &Value, n: usize, name: &str) -> R<Vec<f64>> {
        let mut out = Vec::with_capacity(n);
        let mut i = 0.0;
        while out.len() < n {
            let cell = self.pointer_cell(buffer.clone(), &num(i))?;
            let value = self.get(&cell)?;
            match &value {
                Value::Struct(s) => out.extend(self.value_bytes(&value, &s.ty, name)?),
                Value::Num(v) => out.extend(number_bytes(
                    *v,
                    self.element_size(&cell)?,
                    is_float_type(cell.ty().as_deref()),
                )),
                _ => {
                    return fail(format!(
                        "{name}: 숫자 배열 또는 같은 구조체끼리만 지원합니다."
                    ))
                }
            }
            i += 1.0;
        }
        out.truncate(n);
        Ok(out)
    }
    fn write_bytes(&self, buffer: &Value, bytes: &[f64], name: &str) -> R<()> {
        let (mut i, mut at) = (0.0, 0usize);
        while at < bytes.len() {
            let cell = self.pointer_cell(buffer.clone(), &num(i))?;
            let size = self.element_size(&cell)?;
            let Value::Num(old) = self.get(&cell)? else {
                return fail(format!(
                    "{name}: 숫자 배열 또는 같은 구조체끼리만 지원합니다."
                ));
            };
            let float = is_float_type(cell.ty().as_deref());
            // A last element only partly covered keeps its other bytes.
            let mut merged = number_bytes(old, size, float);
            for (k, slot) in merged.iter_mut().enumerate() {
                if at + k < bytes.len() {
                    *slot = bytes[at + k];
                }
            }
            at += size;
            self.set(&cell, num(bytes_number(&merged, size, float)))?;
            i += 1.0;
        }
        Ok(())
    }
    /// A two-dimensional array given whole to memset / memcpy / memcmp: its elements row after row.
    fn flat(&self, v: Value) -> Value {
        if !(v.is_array() || v.is_pointer()) {
            return v;
        }
        let Value::Pointer(p) = self.pointer(v.clone()) else {
            return v;
        };
        let Some(array) = &p.array else {
            return v;
        };
        let from = if p.index >= 0.0 {
            p.index as usize
        } else {
            return v;
        };
        let rows = array.cells.borrow();
        let nested = rows.get(from).is_some_and(|c| c.value.borrow().is_array());
        if !nested {
            return v;
        }
        let mut cells = Vec::new();
        for row in rows.iter().skip(from) {
            if let Value::Array(inner) = &*row.value.borrow() {
                cells.extend(inner.cells.borrow().iter().cloned());
            }
        }
        Value::Array(new_array(cells))
    }
    /// sprintf / snprintf, `<string.h>`, the text-to-number functions of `<stdlib.h>` and `<ctype.h>`; None for
    /// other names.
    pub fn string_call(&self, name: &str, args: &[Value]) -> R<Option<Value>> {
        let arg = |i: usize| args.get(i).cloned().unwrap_or(Value::Undefined);
        let (mut a, mut b, c) = (arg(0), arg(1), arg(2));
        if matches!(name, "memset" | "memcpy" | "memmove" | "memcmp") {
            a = self.flat(a);
            if name != "memset" {
                b = self.flat(b);
            }
        }
        let count = |value: &Value, name: &str| -> R<usize> {
            match value {
                Value::Num(n) if n.fract() == 0.0 && *n >= 0.0 && *n <= 65536.0 => Ok(*n as usize),
                _ => fail(format!("{name} 길이 범위: 0~65536")),
            }
        };
        let low = |v: &Value| match v {
            Value::Num(n) => crate::cparse::to_int32(*n) & 255,
            _ => 0,
        };
        let some = |v: Value| Ok(Some(v));
        match name {
            "sprintf" => {
                let text = self.format_printf(args.get(1..).unwrap_or(&[]))?;
                self.write_c_string(&a, &text)?;
                some(num(text.len() as f64))
            }
            // snprintf writes at most size-1 characters and the 0, and returns the length the whole text would have.
            "snprintf" => {
                let size = count(&b, "snprintf")?;
                let text = self.format_printf(args.get(2..).unwrap_or(&[]))?;
                if size > 0 {
                    self.write_c_string(&a, &text[..text.len().min(size - 1)])?;
                }
                some(num(text.len() as f64))
            }
            "strcpy" => {
                let text = self.c_text(&b)?;
                self.write_c_string(&a, &text)?;
                some(a)
            }
            "strncpy" => {
                let n = count(&c, "strncpy")?;
                let text = self.c_text(&b)?;
                for i in 0..n {
                    let cell = self.pointer_cell(a.clone(), &num(i as f64))?;
                    self.set(&cell, num(text.get(i).map_or(0.0, |u| f64::from(u & 255))))?;
                }
                some(a)
            }
            "strcat" => {
                let mut text = self.c_text(&a)?;
                text.extend(self.c_text(&b)?);
                self.write_c_string(&a, &text)?;
                some(a)
            }
            // memset / memcpy count bytes, a buffer here is made of elements: n bytes are n / sizeof(element) elements.
            "memset" => {
                let n = count(&c, "memset")?;
                if n == 0 {
                    return some(a);
                }
                let first = self.pointer_cell(a.clone(), &num(0.0))?;
                let value = self.get(&first)?;
                if let Value::Struct(s) = &value {
                    if !matches!(b, Value::Num(v) if v == 0.0) {
                        return fail("구조체의 memset은 0으로 채우는 것만 지원합니다.");
                    }
                    let size = self.type_size(&s.ty)? as usize;
                    if n % size != 0 {
                        return fail("memset 길이가 구조체 크기의 배수가 아닙니다.");
                    }
                    for i in 0..n / size {
                        let cell = self.pointer_cell(a.clone(), &num(i as f64))?;
                        let t = match self.get(&cell)? {
                            Value::Struct(s) => s.ty.clone(),
                            _ => Rc::from(""),
                        };
                        let scope = self.scope();
                        let fresh = self.default_value(&t, Some(&scope), 0)?;
                        self.set(&cell, fresh)?;
                    }
                    return some(a);
                }
                let size = self.element_size(&first)?;
                if n % size != 0 {
                    return fail(format!(
                        "memset 길이 {n}가 요소 크기 {size}의 배수가 아닙니다."
                    ));
                }
                let mut fill = 0.0;
                for _ in 0..size {
                    fill = fill * 256.0 + f64::from(low(&b));
                }
                let float = is_float_type(first.ty().as_deref());
                for i in 0..n / size {
                    let cell = self.pointer_cell(a.clone(), &num(i as f64))?;
                    let value = if float {
                        if b.truthy() {
                            f64::NAN
                        } else {
                            0.0
                        }
                    } else {
                        fill
                    };
                    self.set(&cell, num(value))?;
                }
                some(a)
            }
            "memcpy" | "memmove" => {
                let n = count(&c, name)?;
                if n == 0 {
                    return some(a);
                }
                let first = self.pointer_cell(a.clone(), &num(0.0))?;
                let from = self.pointer_cell(b.clone(), &num(0.0))?;
                let value = self.get(&from)?;
                let target = self.get(&first)?;
                if let (Value::Struct(v), Value::Struct(t)) = (&value, &target) {
                    if t.ty != v.ty {
                        return fail(format!("{name}: 같은 구조체끼리만 복사할 수 있습니다."));
                    }
                    let size = self.type_size(&v.ty)? as usize;
                    if n % size != 0 {
                        return fail(format!("{name} 길이가 구조체 크기의 배수가 아닙니다."));
                    }
                    let mut copies = Vec::new();
                    for i in 0..n / size {
                        let cell = self.pointer_cell(b.clone(), &num(i as f64))?;
                        copies.push(self.get(&cell)?);
                    }
                    for (i, v) in copies.into_iter().enumerate() {
                        let cell = self.pointer_cell(a.clone(), &num(i as f64))?;
                        self.set(&cell, v)?;
                    }
                    return some(a);
                }
                // A structure filled from bytes (a byte buffer, the data flash through a pointer).
                if let Value::Struct(t) = &target {
                    let size = self.type_size(&t.ty)? as usize;
                    if n % size != 0 {
                        return fail(format!("{name} 길이가 구조체 크기의 배수가 아닙니다."));
                    }
                    let bytes = self.read_bytes(&b, n, name)?;
                    for i in 0..n / size {
                        let cell = self.pointer_cell(a.clone(), &num(i as f64))?;
                        let t = match self.get(&cell)? {
                            Value::Struct(s) => s.ty.clone(),
                            _ => Rc::from(""),
                        };
                        let owner = cell.owner_scope();
                        let made = self.bytes_value(
                            &bytes[i * size..(i + 1) * size],
                            &t,
                            owner.as_ref(),
                            name,
                            false,
                        )?;
                        self.set(&cell, made)?;
                    }
                    return some(a);
                }
                let bytes = self.read_bytes(&b, n, name)?;
                self.write_bytes(&a, &bytes, name)?;
                some(a)
            }
            "sscanf" => self.sscanf(args).map(|n| Some(num(n))),
            // <string.h> searches: a pointer into the text, or NULL.
            "strchr" | "strrchr" | "strstr" => {
                let p = self.pointer(self.literal(a.clone())?);
                let text = self.c_text(&a)?;
                let at = if name == "strstr" {
                    let needle = self.c_text(&b)?;
                    if needle.is_empty() {
                        Some(0)
                    } else {
                        text.windows(needle.len())
                            .position(|w| w == needle.as_slice())
                    }
                } else if matches!(b, Value::Num(v) if v == 0.0) {
                    Some(text.len())
                } else {
                    let wanted = low(&b) as u16;
                    if name == "strchr" {
                        text.iter().position(|u| *u == wanted)
                    } else {
                        text.iter().rposition(|u| *u == wanted)
                    }
                };
                match (at, p) {
                    (None, _) => some(num(0.0)),
                    (Some(at), Value::Pointer(p)) => some(Value::Pointer(Pointer {
                        index: p.index + at as f64,
                        ..p
                    })),
                    (Some(_), other) => some(other),
                }
            }
            "strtol" | "strtoul" => {
                let text = self.c_text(&a)?;
                let base = match &c {
                    Value::Undefined => 10.0,
                    Value::Num(n) => *n,
                    _ => f64::NAN,
                };
                if base != 0.0 && (base.fract() != 0.0 || !(2.0..=36.0).contains(&base)) {
                    return fail(format!("{name}: 진법은 0 또는 2~36입니다."));
                }
                // `^\s*([+-]?)(0[xX])?`
                let mut at = 0;
                while unit(&text, at).is_some_and(is_space) {
                    at += 1;
                }
                let negative = unit(&text, at) == Some('-');
                if matches!(unit(&text, at), Some('+' | '-')) {
                    at += 1;
                }
                let sign_end = at;
                let prefixed =
                    unit(&text, at) == Some('0') && matches!(unit(&text, at + 1), Some('x' | 'X'));
                let radix = if base == 0.0 {
                    if prefixed {
                        16.0
                    } else if unit(&text, sign_end) == Some('0') && digit(unit(&text, sign_end + 1))
                    {
                        8.0
                    } else {
                        10.0
                    }
                } else {
                    base
                };
                let start = if prefixed && radix == 16.0 {
                    at + 2
                } else {
                    at
                };
                let (mut i, mut v) = (start, 0.0f64);
                while let Some(d) = unit(&text, i).and_then(|ch| ch.to_digit(36)) {
                    if f64::from(d) >= radix {
                        break;
                    }
                    v = v * radix + f64::from(d);
                    i += 1;
                }
                if negative {
                    v = -v;
                }
                if !matches!(b, Value::Undefined) && !matches!(b, Value::Num(n) if n == 0.0) {
                    if let Value::Pointer(p) = self.pointer(self.literal(a.clone())?) {
                        let end = Value::Pointer(Pointer {
                            index: p.index + if i == start { 0.0 } else { i as f64 },
                            ..p
                        });
                        let cell = self.pointer_cell(b.clone(), &num(0.0))?;
                        self.set(&cell, end)?;
                    }
                }
                some(num(if name == "strtol" {
                    v.clamp(-2_147_483_648.0, 2_147_483_647.0)
                } else {
                    f64::from(crate::cparse::to_int32(v.clamp(0.0, 4_294_967_295.0)) as u32)
                }))
            }
            "atof" | "strtod" | "strtof" => {
                let text = self.c_text(&a)?;
                let mut at = 0;
                while unit(&text, at).is_some_and(is_space) {
                    at += 1;
                }
                let from = at;
                if matches!(unit(&text, at), Some('+' | '-')) {
                    at += 1;
                }
                some(num(match float_end(&text, at) {
                    Some(end) => parse_number(&text[from..end]),
                    None => 0.0,
                }))
            }
            "memcmp" => {
                let n = count(&c, "memcmp")?;
                let (x, y) = (self.read_bytes(&a, n, name)?, self.read_bytes(&b, n, name)?);
                for i in 0..n {
                    if x[i] != y[i] {
                        return some(num(x[i] - y[i]));
                    }
                }
                some(num(0.0))
            }
            "isdigit" | "isalpha" | "isalnum" | "isspace" | "isupper" | "islower" | "isxdigit"
            | "ispunct" | "isprint" | "toupper" | "tolower" => {
                let Value::Num(v) = a else {
                    return fail(format!("{name}: 문자 값이 필요합니다."));
                };
                let ch = (crate::cparse::to_int32(v) & 255) as u8 as char;
                let test = match name {
                    "toupper" => {
                        return some(num(if ch.is_ascii_lowercase() { v - 32.0 } else { v }))
                    }
                    "tolower" => {
                        return some(num(if ch.is_ascii_uppercase() { v + 32.0 } else { v }))
                    }
                    "isdigit" => ch.is_ascii_digit(),
                    "isalpha" => ch.is_ascii_alphabetic(),
                    "isalnum" => ch.is_ascii_alphanumeric(),
                    "isspace" => matches!(ch, ' ' | '\t' | '\n' | '\r' | '\x0c' | '\x0b'),
                    "isupper" => ch.is_ascii_uppercase(),
                    "islower" => ch.is_ascii_lowercase(),
                    "isxdigit" => ch.is_ascii_hexdigit(),
                    "ispunct" => ch.is_ascii_punctuation(),
                    _ => (' '..='~').contains(&ch),
                };
                some(num(f64::from(u8::from((0.0..128.0).contains(&v) && test))))
            }
            _ => Ok(None),
        }
    }
    /// sscanf: %d %i %u %x %f %s %c (with * to skip, a width, h / l / ll), white space and literal characters.
    /// Answers how many values were stored; reading stops at the first part of the text that does not fit.
    fn sscanf(&self, args: &[Value]) -> R<f64> {
        let text = self.c_text(args.first().unwrap_or(&Value::Undefined))?;
        let format = self.c_text(args.get(1).unwrap_or(&Value::Undefined))?;
        let (mut at, mut arg, mut stored) = (0usize, 2usize, 0.0);
        let mut i = 0;
        while i < format.len() {
            let ch = unit(&format, i);
            if ch.is_some_and(is_space) {
                while unit(&text, at).is_some_and(is_space) {
                    at += 1;
                }
                i += 1;
                continue;
            }
            if ch != Some('%') || unit(&format, i + 1) == Some('%') {
                if ch == Some('%') {
                    i += 1;
                }
                if text.get(at) != format.get(i) || at >= text.len() {
                    return Ok(stored);
                }
                at += 1;
                i += 1;
                continue;
            }
            // `^%(\*?)(\d*)(hh|h|ll|l)?([diuxXfeEgsc])`
            let mut k = i + 1;
            let skip = unit(&format, k) == Some('*');
            if skip {
                k += 1;
            }
            let digits_from = k;
            while digit(unit(&format, k)) {
                k += 1;
            }
            let width_text = string_of(&format[digits_from..k]);
            for length in ["hh", "ll", "h", "l"] {
                if format[k..].starts_with(&text_of(length)) {
                    k += length.len();
                    break;
                }
            }
            let kind = match unit(&format, k) {
                Some(c) if "diuxXfeEgsc".contains(c) => c,
                _ => return fail("지원하지 않는 sscanf 형식입니다. d/i/u/x/f/s/c를 사용하세요."),
            };
            i = k + 1;
            let width = match width_text.parse::<usize>() {
                Ok(w) => Some(w),
                Err(_) if kind == 'c' => Some(1),
                Err(_) => None,
            };
            if kind != 'c' {
                while unit(&text, at).is_some_and(is_space) {
                    at += 1;
                }
            }
            let from = at.min(text.len());
            let rest = match width {
                Some(w) => &text[from..(from + w).min(text.len())],
                None => &text[from..],
            };
            let sign = |r: &[u16]| usize::from(matches!(unit(r, 0), Some('+' | '-')));
            let run = |r: &[u16], start: usize, test: &dyn Fn(char) -> bool| {
                let mut e = start;
                while unit(r, e).is_some_and(test) {
                    e += 1;
                }
                e
            };
            let found: Option<usize> = match kind {
                'c' => (rest.len() >= width.unwrap_or(1)).then_some(rest.len()),
                's' => Some(run(rest, 0, &|c| !is_space(c))).filter(|e| *e > 0),
                'd' | 'i' => {
                    let s = sign(rest);
                    Some(run(rest, s, &|c| c.is_ascii_digit())).filter(|e| *e > s)
                }
                'u' => Some(run(rest, 0, &|c| c.is_ascii_digit())).filter(|e| *e > 0),
                'x' | 'X' => {
                    let hex = |c: char| c.is_ascii_hexdigit();
                    let prefixed = unit(rest, 0) == Some('0')
                        && matches!(unit(rest, 1), Some('x' | 'X'))
                        && unit(rest, 2).is_some_and(hex);
                    let start = if prefixed { 2 } else { 0 };
                    Some(run(rest, start, &hex)).filter(|e| *e > start)
                }
                _ => {
                    let s = sign(rest);
                    float_end(rest, s)
                }
            };
            let Some(len) = found else {
                return Ok(stored);
            };
            let piece = &rest[..len];
            at += len;
            if skip {
                continue;
            }
            let Some(target) = args.get(arg) else {
                return fail("sscanf 형식에 필요한 인수가 부족합니다.");
            };
            arg += 1;
            match kind {
                's' => self.write_c_string(target, piece)?,
                'c' => {
                    for (j, u) in piece.iter().enumerate() {
                        let cell = self.pointer_cell(target.clone(), &num(j as f64))?;
                        self.set(&cell, num(f64::from(u & 255)))?;
                    }
                }
                _ => {
                    let value = match kind {
                        'x' | 'X' => {
                            let digits = string_of(piece);
                            let digits = digits.trim_start_matches("0x").trim_start_matches("0X");
                            digits.chars().fold(0.0, |v, c| {
                                v * 16.0 + f64::from(c.to_digit(16).unwrap_or(0))
                            })
                        }
                        'd' | 'i' | 'u' => f64::from(crate::cparse::to_int32(parse_number(piece))),
                        _ => parse_number(piece),
                    };
                    let cell = self.pointer_cell(target.clone(), &num(0.0))?;
                    self.set(&cell, num(value))?;
                }
            }
            stored += 1.0;
        }
        Ok(stored)
    }
    /// The text of a printf call: the format and its values.
    pub fn format_printf(&self, args: &[Value]) -> R<Text> {
        if args.is_empty() || args.len() > 33 {
            return fail("printf 인수는 형식 문자열과 값 32개까지 지원합니다.");
        }
        let string = |value: &Value| -> R<Text> {
            if !matches!(value, Value::Str(_) | Value::Array(_) | Value::Pointer(_)) {
                return fail("printf 문자열 또는 유효한 문자 포인터가 필요합니다.");
            }
            self.c_text(value)
        };
        let format = string(&args[0])?;
        if format.len() > 1024 {
            return fail("printf 형식 문자열은 1024자 이하로 작성하세요.");
        }
        let (mut index, mut text) = (1usize, Text::new());
        let mut i = 0;
        while i < format.len() {
            if unit(&format, i) != Some('%') {
                text.push(format[i]);
                i += 1;
                continue;
            }
            if unit(&format, i + 1) == Some('%') {
                text.push(u16::from(b'%'));
                i += 2;
                continue;
            }
            // `^%([-+ 0]*)(\d*)(?:\.(\d+))?(hh|h|ll|l|z)?([diuxXofFeEgGcs])`
            let unsupported =
                "지원하지 않는 printf 형식입니다. d/u/x/X/o/f/e/g/c/s/%%를 사용하세요.";
            let mut k = i + 1;
            let flags_from = k;
            while matches!(unit(&format, k), Some('-' | '+' | ' ' | '0')) {
                k += 1;
            }
            let flags = string_of(&format[flags_from..k]);
            let width_from = k;
            while digit(unit(&format, k)) {
                k += 1;
            }
            let width: f64 = string_of(&format[width_from..k]).parse().unwrap_or(0.0);
            let mut precision: Option<f64> = None;
            if unit(&format, k) == Some('.') && digit(unit(&format, k + 1)) {
                let from = k + 1;
                k = from;
                while digit(unit(&format, k)) {
                    k += 1;
                }
                precision = Some(string_of(&format[from..k]).parse().unwrap_or(f64::INFINITY));
            }
            let mut length = "";
            for l in ["hh", "ll", "h", "l", "z"] {
                if format[k..].starts_with(&text_of(l)) {
                    length = l;
                    k += l.len();
                    break;
                }
            }
            let kind = match unit(&format, k) {
                Some(c) if "diuxXofFeEgGcs".contains(c) => c,
                _ => return fail(unsupported),
            };
            let end = k + 1;
            // 17 significant digits tell every double apart; the digits are computed exactly.
            if width > 80.0 || precision.is_some_and(|p| p > 17.0) {
                return fail("printf 폭은 80, 정밀도는 17까지 지원합니다.");
            }
            let Some(value) = args.get(index) else {
                return fail("printf 형식에 필요한 인수가 부족합니다.");
            };
            index += 1;
            if !length.is_empty() && matches!(kind, 's' | 'c') {
                return fail("printf 와이드 문자는 지원하지 않습니다.");
            }
            let precise = precision.map(|p| p as usize);
            let mut output: Text = if kind == 's' {
                let mut s = string(value)?;
                if let Some(p) = precise {
                    s.truncate(p);
                }
                s
            } else if let (true, Some(v)) = (kind == 'f', value.num().filter(|v| !v.is_finite())) {
                // %f of NaN / ±Infinity prints nan / inf as C does (e.g. a DHT read that failed).
                text_of(if v.is_nan() {
                    "nan"
                } else if v > 0.0 {
                    "inf"
                } else {
                    "-inf"
                })
            } else {
                let v = match value {
                    Value::Num(v) if v.is_finite() => *v,
                    _ => return fail("printf 숫자 형식에는 유한한 숫자가 필요합니다."),
                };
                let whole = crate::cparse::to_int32(v);
                let (unsigned, signed) = match length {
                    "hh" => (f64::from(whole & 255), f64::from((whole << 24) >> 24)),
                    "h" => (f64::from(whole & 65535), f64::from((whole << 16) >> 16)),
                    _ => (f64::from(whole as u32), f64::from(whole)),
                };
                let two_digit_exponent = |s: String| -> String {
                    // `e([+-])(\d)$` → `e$10$2`
                    let b = s.as_bytes();
                    let n = b.len();
                    if n >= 3
                        && b[n - 3] == b'e'
                        && matches!(b[n - 2], b'+' | b'-')
                        && b[n - 1].is_ascii_digit()
                    {
                        format!("{}0{}", &s[..n - 1], &s[n - 1..])
                    } else {
                        s
                    }
                };
                let mut out = match kind {
                    'c' => String::from((whole & 255) as u8 as char),
                    'f' | 'F' => c_fixed(v, precise.unwrap_or(6)),
                    // %e: d.dddddde±dd; %g: the shorter of %e and %f for the precision, without trailing zeros.
                    'e' | 'E' => {
                        let s = two_digit_exponent(c_exponential(v, precise.unwrap_or(6)));
                        if kind == 'E' {
                            s.to_uppercase()
                        } else {
                            s
                        }
                    }
                    'g' | 'G' => {
                        let p = match precise {
                            Some(0) => 1,
                            Some(p) => p,
                            None => 6,
                        };
                        let shown = c_exponential(v, p - 1);
                        // The exponent of the rounded value: what its d.ddde±x form says.
                        let exp: i32 = if v == 0.0 {
                            0
                        } else {
                            shown
                                .rsplit('e')
                                .next()
                                .and_then(|e| e.parse().ok())
                                .unwrap_or(0)
                        };
                        let s = if exp < -4 || exp >= p as i32 {
                            two_digit_exponent(strip_mantissa_zeros(&shown))
                        } else {
                            strip_fraction_zeros(&c_fixed(v, (p as i32 - 1 - exp).max(0) as usize))
                        };
                        if kind == 'G' {
                            s.to_uppercase()
                        } else {
                            s
                        }
                    }
                    _ => {
                        let n = if matches!(kind, 'd' | 'i') {
                            signed
                        } else {
                            unsigned
                        };
                        let magnitude = n.abs() as u64;
                        let mut s = match kind {
                            'o' => format!("{magnitude:o}"),
                            'x' => format!("{magnitude:x}"),
                            'X' => format!("{magnitude:X}"),
                            _ => magnitude.to_string(),
                        };
                        if let Some(p) = precise {
                            while s.len() < p {
                                s.insert(0, '0');
                            }
                        }
                        if n < 0.0 {
                            s.insert(0, '-');
                        }
                        s
                    }
                };
                if matches!(kind, 'd' | 'i' | 'f' | 'F' | 'e' | 'E' | 'g' | 'G')
                    && !out.starts_with('-')
                {
                    if flags.contains('+') {
                        out.insert(0, '+');
                    } else if flags.contains(' ') {
                        out.insert(0, ' ');
                    }
                }
                text_of(&out)
            };
            let wide = width as usize;
            if output.len() < wide {
                let pad = wide - output.len();
                if flags.contains('-') {
                    output.extend(std::iter::repeat_n(u16::from(b' '), pad));
                } else if flags.contains('0')
                    && kind != 's'
                    && kind != 'c'
                    && (precision.is_none() || "fFeEgG".contains(kind))
                {
                    let signed = matches!(unit(&output, 0), Some('+' | ' ' | '-'));
                    let at = usize::from(signed);
                    output.splice(at..at, std::iter::repeat_n(u16::from(b'0'), pad));
                } else {
                    output.splice(0..0, std::iter::repeat_n(u16::from(b' '), pad));
                }
            }
            text.extend(output);
            i = end;
            if text.len() > 4096 {
                return fail("printf 출력은 호출당 4096자 이하입니다.");
            }
        }
        if text.len() > 4096 {
            return fail("printf 출력은 호출당 4096자 이하입니다.");
        }
        Ok(text)
    }
}
/// `(\d+\.?\d*|\.\d+)([eE][+-]?\d+)?` from `from`: where it ends, or None.
fn float_end(t: &[u16], from: usize) -> Option<usize> {
    let mut e = from;
    while digit(unit(t, e)) {
        e += 1;
    }
    if e > from {
        if unit(t, e) == Some('.') {
            e += 1;
            while digit(unit(t, e)) {
                e += 1;
            }
        }
    } else if unit(t, e) == Some('.') && digit(unit(t, e + 1)) {
        e += 1;
        while digit(unit(t, e)) {
            e += 1;
        }
    } else {
        return None;
    }
    if matches!(unit(t, e), Some('e' | 'E')) {
        let mut x = e + 1;
        if matches!(unit(t, x), Some('+' | '-')) {
            x += 1;
        }
        if digit(unit(t, x)) {
            while digit(unit(t, x)) {
                x += 1;
            }
            e = x;
        }
    }
    Some(e)
}
/// `Number(text)` for a number the scanners above have found.
fn parse_number(t: &[u16]) -> f64 {
    let s = string_of(t);
    let s = s.trim_matches(is_space);
    let s = s.strip_prefix('+').unwrap_or(s);
    s.trim_end_matches('.').parse::<f64>().unwrap_or(f64::NAN)
}
/// `\.?0+e` → `e`, at the first place it fits: the zeros at the end of a mantissa.
fn strip_mantissa_zeros(s: &str) -> String {
    let b = s.as_bytes();
    for start in 0..b.len() {
        let mut k = start;
        if b[k] == b'.' {
            k += 1;
        }
        let zeros = k;
        while k < b.len() && b[k] == b'0' {
            k += 1;
        }
        if k > zeros && k < b.len() && b[k] == b'e' {
            return format!("{}{}", &s[..start], &s[k..]);
        }
    }
    s.to_string()
}
/// `(\.\d*?)0+$` → `$1`, then a dot left at the end goes.
fn strip_fraction_zeros(s: &str) -> String {
    if !s.contains('.') {
        return s.to_string();
    }
    let trimmed = s.trim_end_matches('0');
    trimmed.strip_suffix('.').unwrap_or(trimmed).to_string()
}

// ------------------------------------------------------------------------------------- exact decimal digits
// %f / %e / %g digits as C prints them: a value exactly between two digits rounds to the even one (2.5 → "2",
// 0.25 → "0.2"), where JavaScript's toFixed picks the larger. The value is taken exactly (a double is
// mantissa / 2^shift) and rounded with integer arithmetic.
#[derive(Clone)]
struct Big(Vec<u32>);
impl Big {
    fn from(v: u64) -> Big {
        Big(vec![v as u32, (v >> 32) as u32])
    }
    fn mul_small(&mut self, by: u32) {
        let mut carry = 0u64;
        for limb in self.0.iter_mut() {
            let x = u64::from(*limb) * u64::from(by) + carry;
            *limb = x as u32;
            carry = x >> 32;
        }
        if carry != 0 {
            self.0.push(carry as u32);
        }
    }
    fn shl(&mut self, bits: u32) {
        let (words, rest) = ((bits / 32) as usize, bits % 32);
        if rest != 0 {
            let mut carry = 0u32;
            for limb in self.0.iter_mut() {
                let x = (u64::from(*limb) << rest) | u64::from(carry);
                *limb = x as u32;
                carry = (x >> 32) as u32;
            }
            if carry != 0 {
                self.0.push(carry);
            }
        }
        self.0.splice(0..0, std::iter::repeat_n(0, words));
    }
    /// Shifts right; whether a bit that was not 0 was dropped.
    fn shr(&mut self, bits: u32) -> bool {
        let (words, rest) = ((bits / 32) as usize, bits % 32);
        let dropped_words = words.min(self.0.len());
        let mut lost = self.0[..dropped_words].iter().any(|w| *w != 0);
        self.0.drain(..dropped_words);
        if rest != 0 {
            let mut carry = 0u32;
            for limb in self.0.iter_mut().rev() {
                let next = *limb << (32 - rest);
                *limb = (*limb >> rest) | carry;
                carry = next;
            }
            lost |= carry != 0;
        }
        lost
    }
    /// Divides by a small number; the remainder.
    fn div_small(&mut self, by: u32) -> u32 {
        let mut rem = 0u64;
        for limb in self.0.iter_mut().rev() {
            let x = (rem << 32) | u64::from(*limb);
            *limb = (x / u64::from(by)) as u32;
            rem = x % u64::from(by);
        }
        rem as u32
    }
    fn is_zero(&self) -> bool {
        self.0.iter().all(|w| *w == 0)
    }
    fn is_odd(&self) -> bool {
        self.0.first().is_some_and(|w| w & 1 == 1)
    }
    fn add_one(&mut self) {
        for limb in self.0.iter_mut() {
            let (x, over) = limb.overflowing_add(1);
            *limb = x;
            if !over {
                return;
            }
        }
        self.0.push(1);
    }
    fn digits(mut self) -> String {
        let mut parts = Vec::new();
        while !self.is_zero() {
            parts.push(self.div_small(1_000_000_000));
        }
        let Some(top) = parts.pop() else {
            return "0".into();
        };
        let mut out = top.to_string();
        for part in parts.into_iter().rev() {
            out.push_str(&format!("{part:09}"));
        }
        out
    }
}
/// |v| × 10^power rounded to an integer, ties to even: its digits.
fn round_scaled(v: f64, power: i32) -> String {
    round_scaled_with(v, power, true)
}
/// `tie_even` false: a tie rounds away from zero, as JavaScript's toFixed does.
fn round_scaled_with(v: f64, power: i32, tie_even: bool) -> String {
    let bits = v.abs().to_bits();
    let (e, m) = (((bits >> 52) & 0x7ff) as i32, bits & 0xf_ffff_ffff_ffff);
    let (m, shift) = if e == 0 {
        (m, 1074)
    } else {
        (m | 0x10_0000_0000_0000, 1075 - e)
    };
    // Twice the value, so that the bit below the integer says on which side of a half it lies.
    let mut n = Big::from(m);
    n.shl(1);
    for _ in 0..power.max(0) {
        n.mul_small(10);
    }
    let mut exact = true;
    if shift >= 0 {
        exact &= !n.shr(shift as u32);
    } else {
        n.shl((-shift) as u32);
    }
    for _ in 0..(-power).max(0) {
        exact &= n.div_small(10) == 0;
    }
    let half = n.is_odd();
    n.shr(1);
    if half && (!exact || !tie_even || n.is_odd()) {
        n.add_one();
    }
    n.digits()
}
/// `Number.prototype.toFixed` for a finite number below 1e21.
pub fn js_fixed(v: f64, digits: usize) -> String {
    let mut text = round_scaled_with(v, digits as i32, false);
    while text.len() < digits + 1 {
        text.insert(0, '0');
    }
    let negative = v < 0.0 && text.bytes().any(|b| b != b'0');
    let sign = if negative { "-" } else { "" };
    if digits == 0 {
        return format!("{sign}{text}");
    }
    let split = text.len() - digits;
    format!("{sign}{}.{}", &text[..split], &text[split..])
}
/// `%f` digits (`cFixed`).
pub fn c_fixed(v: f64, precision: usize) -> String {
    if !v.is_finite() {
        return if v.is_nan() {
            "NaN".into()
        } else if v > 0.0 {
            "Infinity".into()
        } else {
            "-Infinity".into()
        };
    }
    let mut digits = round_scaled(v, precision as i32);
    while digits.len() < precision + 1 {
        digits.insert(0, '0');
    }
    let sign = if v < 0.0 { "-" } else { "" };
    if precision == 0 {
        return format!("{sign}{digits}");
    }
    let split = digits.len() - precision;
    format!("{sign}{}.{}", &digits[..split], &digits[split..])
}
/// Like toExponential: "1.5e+4" (the caller pads the exponent to two digits) (`cExponential`).
pub fn c_exponential(v: f64, precision: usize) -> String {
    if !v.is_finite() {
        return if v.is_nan() {
            "NaN".into()
        } else if v > 0.0 {
            "Infinity".into()
        } else {
            "-Infinity".into()
        };
    }
    if v == 0.0 {
        return if precision == 0 {
            "0e+0".into()
        } else {
            format!("0.{}e+0", "0".repeat(precision))
        };
    }
    let mut exp = v.abs().log10().floor() as i32;
    let mut digits = round_scaled(v, precision as i32 - exp);
    // log10 can be off by one at a power of ten, and rounding can carry into a new digit (9.99 → 1.00e+1).
    for _ in 0..2 {
        if digits.len() == precision + 1 {
            break;
        }
        exp += if digits.len() > precision + 1 { 1 } else { -1 };
        digits = round_scaled(v, precision as i32 - exp);
    }
    let sign = if v < 0.0 { "-" } else { "" };
    let fraction = if precision == 0 {
        String::new()
    } else {
        format!(".{}", &digits[1..])
    };
    format!(
        "{sign}{}{fraction}e{}{}",
        &digits[..1],
        if exp < 0 { '-' } else { '+' },
        exp.abs()
    )
}

/// A number of a request: a JSON number, or one JSON cannot carry (`{"nf": "NaN"}`, see rust-core.js `sealed`).
pub fn plain_number(v: Option<&serde_json::Value>) -> f64 {
    match v {
        Some(serde_json::Value::Number(n)) => n.as_f64().unwrap_or(f64::NAN),
        Some(serde_json::Value::Object(o)) => {
            match o.get("nf").and_then(serde_json::Value::as_str) {
                Some("Infinity") => f64::INFINITY,
                Some("-Infinity") => f64::NEG_INFINITY,
                _ => f64::NAN,
            }
        }
        _ => f64::NAN,
    }
}
/// printf for values that are texts and numbers only (no program is running): the text, or the message of the error.
pub fn printf_plain(args: &serde_json::Value) -> Result<serde_json::Value, String> {
    let values: Vec<Value> = args
        .as_array()
        .map(|list| {
            list.iter()
                .map(|v| match v {
                    serde_json::Value::String(s) => Value::Str(Rc::from(s.as_str())),
                    serde_json::Value::Null => Value::Null,
                    serde_json::Value::Bool(b) => Value::Bool(*b),
                    serde_json::Value::Object(o)
                        if o.get("nf").and_then(serde_json::Value::as_str)
                            == Some("undefined") =>
                    {
                        Value::Undefined
                    }
                    other => Value::Num(plain_number(Some(other))),
                })
                .collect()
        })
        .unwrap_or_default();
    let machine = Machine::new(super::tree::Program::default(), 0);
    match machine.format_printf(&values) {
        Ok(text) => Ok(serde_json::Value::String(string_of(&text))),
        Err(super::Fault::Error(message)) => Err(message),
        Err(super::Fault::Host) => Err("printf".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn digits_round_a_tie_to_the_even_one() {
        assert_eq!(c_fixed(2.5, 0), "2");
        assert_eq!(c_fixed(3.5, 0), "4");
        assert_eq!(c_fixed(0.25, 1), "0.2");
        assert_eq!(c_fixed(0.1, 3), "0.100");
        assert_eq!(c_fixed(-1.005, 2), "-1.00");
        assert_eq!(c_fixed(1e21, 2), "1000000000000000000000.00");
        assert_eq!(c_fixed(123.456, 6), "123.456000");
        assert_eq!(c_fixed(5e-324, 3), "0.000");
        assert_eq!(c_exponential(15000.0, 1), "1.5e+4");
        assert_eq!(c_exponential(9.99, 1), "1.0e+1");
        assert_eq!(c_exponential(0.000123, 2), "1.23e-4");
        assert_eq!(c_exponential(1000.0, 0), "1e+3");
        assert_eq!(c_exponential(1.7976931348623157e308, 3), "1.798e+308");
        assert_eq!(c_exponential(0.0, 2), "0.00e+0");
        assert_eq!(strip_mantissa_zeros("1.500e+0"), "1.5e+0");
        assert_eq!(strip_mantissa_zeros("1.000e+0"), "1e+0");
        assert_eq!(strip_fraction_zeros("12.3400"), "12.34");
        assert_eq!(strip_fraction_zeros("12.000"), "12");
        assert_eq!(strip_fraction_zeros("1200"), "1200");
    }
}
