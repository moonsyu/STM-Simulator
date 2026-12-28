//! The tokens of a source.

use super::*;

pub(super) const TYPES: [&str; 22] = [
    "void",
    "int",
    "bool",
    "float",
    "double",
    "long",
    "short",
    "char",
    "byte",
    "String",
    "unsigned",
    "signed",
    "uint8_t",
    "uint16_t",
    "uint32_t",
    "int8_t",
    "int16_t",
    "int32_t",
    "int64_t",
    "uint64_t",
    "size_t",
    "LiquidCrystal",
];
pub(super) const QUALIFIERS: [&str; 4] = ["const", "volatile", "static", "inline"];
const INCLUDES: [&str; 6] = [
    "Arduino.h",
    "LiquidCrystal.h",
    "Wire.h",
    "SPI.h",
    "stdint.h",
    "math.h",
];
pub(super) const MORE_SPECS: [&str; 7] = [
    "long", "short", "int", "unsigned", "signed", "char", "double",
];
pub(super) fn precedence(op: &str) -> Option<u32> {
    Some(match op {
        "=" | "+=" | "-=" | "*=" | "/=" | "%=" | "&=" | "|=" | "^=" | "<<=" | ">>=" => 1,
        "||" => 3,
        "&&" => 4,
        "|" => 5,
        "^" => 6,
        "&" => 7,
        "==" | "!=" => 8,
        "<" | ">" | "<=" | ">=" => 9,
        "<<" | ">>" => 10,
        "+" | "-" => 11,
        "*" | "/" | "%" => 12,
        _ => return None,
    })
}
pub(super) fn is_identifier(t: &str) -> bool {
    let mut chars = t.chars();
    chars
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}
/// What stops the parser: a message with the place it is about (`fail` of parser.js), or a message alone (an error
/// of the tokens, of a constant's arithmetic, of the JavaScript engine itself).
pub enum Stop {
    At(String, Value),
    Plain(String),
}
pub(super) type R<T> = Result<T, Stop>;

/// White space as `\s` of a JavaScript regular expression takes it.
fn js_space(c: u16) -> bool {
    matches!(c, 9..=13 | 32 | 0xa0 | 0x1680 | 0x2000..=0x200a | 0x2028 | 0x2029 | 0x202f | 0x205f | 0x3000 | 0xfeff)
}
/// A line terminator: what `.` of a regular expression does not match.
fn js_newline(c: u16) -> bool {
    matches!(c, 10 | 13 | 0x2028 | 0x2029)
}
fn digit(c: u16) -> bool {
    (48..=57).contains(&c)
}
fn word(c: u16) -> bool {
    digit(c) || (65..=90).contains(&c) || (97..=122).contains(&c) || c == 95
}
pub(super) fn text(units: &[u16]) -> String {
    String::from_utf16_lossy(units)
}
pub(super) struct Token {
    pub(super) v: String,
    pub(super) line: f64,
}

/// The tokens of a source: `[text, line]`. `#define NAME value` becomes a constant declaration first.
pub(super) fn tokens(source: &str, hal: bool) -> Result<(Vec<Token>, f64), String> {
    let mut src: Vec<u16> = source.encode_utf16().collect();
    if src.len() > if hal { 300_000 } else { 50_000 } {
        return Err("코드 크기 한도를 넘었습니다.".into());
    }
    let (mut out, mut pos, mut line) = (Vec::new(), 0usize, 1.0f64);
    let starts = |src: &[u16], pos: usize, what: &str| {
        what.encode_utf16()
            .enumerate()
            .all(|(i, c)| src.get(pos + i) == Some(&c))
    };
    while pos < src.len() {
        let c = src[pos];
        if js_space(c) {
            let mut end = pos;
            while end < src.len() && js_space(src[end]) {
                if src[end] == 10 {
                    line += 1.0;
                }
                end += 1;
            }
            pos = end;
            continue;
        }
        if starts(&src, pos, "//") {
            pos = src[pos..]
                .iter()
                .position(|c| *c == 10)
                .map_or(src.len(), |n| pos + n);
            continue;
        }
        if starts(&src, pos, "/*") {
            let end = (pos + 2..src.len()).find(|i| starts(&src, *i, "*/"));
            let Some(end) = end else {
                return Err(format!("{line}행: 주석이 닫히지 않았습니다."));
            };
            line += src[pos..end + 2].iter().filter(|c| **c == 10).count() as f64;
            pos = end + 2;
            continue;
        }
        if c == 35 {
            // The directive: the line up to its end (a \r before the \n is not part of it).
            let mut end = src[pos..]
                .iter()
                .position(|c| *c == 10)
                .map_or(src.len(), |n| pos + n);
            if end < src.len() && end > pos && src[end - 1] == 13 {
                end -= 1;
            }
            let directive = &src[pos..end];
            if let Some(name) = include_of(directive) {
                if !INCLUDES.contains(&name.as_str()) {
                    return Err(format!("{line}행: 지원하지 않는 라이브러리 {name}"));
                }
                pos += directive.len();
                continue;
            }
            if let Some((name, value)) = define_of(directive) {
                let declaration = define_declaration(&name, &value);
                let mut next: Vec<u16> = src[..pos].to_vec();
                next.extend(declaration.encode_utf16());
                next.extend_from_slice(&src[end..]);
                src = next;
                continue;
            }
            return Err(format!("{line}행: 지원하지 않는 전처리 지시문입니다."));
        }
        let Some(length) = token_length(&src[pos..]) else {
            return Err(format!(
                "{line}행: 지원하지 않는 문자 {}",
                text(&src[pos..=pos])
            ));
        };
        out.push(Token {
            v: text(&src[pos..pos + length]),
            line,
        });
        pos += length;
        if out.len() > if hal { 60_000 } else { 20_000 } {
            return Err("코드 토큰 수가 너무 많습니다.".into());
        }
    }
    out.push(Token {
        v: "<end>".into(),
        line,
    });
    Ok((out, line))
}
fn skip_spaces(d: &[u16], mut i: usize) -> usize {
    while i < d.len() && js_space(d[i]) {
        i += 1;
    }
    i
}
/// `/^#\s*include\s*[<"]([^>"]+)[>"]\s*$/`.
fn include_of(d: &[u16]) -> Option<String> {
    let mut i = skip_spaces(d, 1);
    for c in "include".encode_utf16() {
        if d.get(i) != Some(&c) {
            return None;
        }
        i += 1;
    }
    i = skip_spaces(d, i);
    if !matches!(d.get(i), Some(60 | 34)) {
        return None;
    }
    i += 1;
    let start = i;
    while i < d.len() && d[i] != 62 && d[i] != 34 {
        i += 1;
    }
    if i == start || i >= d.len() {
        return None;
    }
    let name = text(&d[start..i]);
    (skip_spaces(d, i + 1) == d.len()).then_some(name)
}
/// `/^#\s*define\s+([A-Za-z_]\w*)\s+(.+)$/`: the name and the rest.
fn define_of(d: &[u16]) -> Option<(String, Vec<u16>)> {
    let mut i = skip_spaces(d, 1);
    for c in "define".encode_utf16() {
        if d.get(i) != Some(&c) {
            return None;
        }
        i += 1;
    }
    let after = skip_spaces(d, i);
    if after == i {
        return None;
    }
    i = after;
    let start = i;
    if !d.get(i).is_some_and(|c| word(*c) && !digit(*c)) {
        return None;
    }
    while i < d.len() && word(d[i]) {
        i += 1;
    }
    let name = text(&d[start..i]);
    // `\s+(.+)$`: the white space is taken as far as it goes while one character is left for the value; the value
    // has no line terminator in it.
    let spaces_end = skip_spaces(d, i);
    if spaces_end == i {
        return None;
    }
    let value_start = if spaces_end == d.len() {
        // Every character left is white space: the last one is the value, if two are there.
        if spaces_end - i < 2 {
            return None;
        }
        d.len() - 1
    } else {
        spaces_end
    };
    let value = &d[value_start..];
    if value.iter().any(|c| js_newline(*c)) {
        return None;
    }
    Some((name, value.to_vec()))
}
/// The declaration a `#define` stands for: a string, a double or an int constant.
fn define_declaration(name: &str, value: &[u16]) -> String {
    let (mut cut, mut quoted, mut escaped) = (value.len(), false, false);
    for (i, c) in value.iter().enumerate() {
        if escaped {
            escaped = false;
            continue;
        }
        if *c == 92 && quoted {
            escaped = true;
            continue;
        }
        if *c == 34 {
            quoted = !quoted;
        }
        if !quoted && *c == 47 && value.get(i + 1) == Some(&47) {
            cut = i;
            break;
        }
    }
    let value = &value[..cut];
    let mut trimmed = value;
    while trimmed.first().is_some_and(|c| js_space(*c)) {
        trimmed = &trimmed[1..];
    }
    while trimmed.last().is_some_and(|c| js_space(*c)) {
        trimmed = &trimmed[..trimmed.len() - 1];
    }
    let is_str = string_token(trimmed) == Some(trimmed.len());
    let prefixed =
        trimmed.len() >= 2 && trimmed[0] == 48 && matches!(trimmed[1], 120 | 88 | 98 | 66);
    let is_float = !is_str && !prefixed && looks_float(trimmed);
    let t = if is_str {
        "char *"
    } else if is_float {
        "double"
    } else {
        "int"
    };
    format!("const {t} {name} = {};", text(value))
}
/// The search of `/(?:\d+\.\d*|\.\d+)(?:[eE][+-]?\d+)?[fF]?|\d+[eE][+-]?\d+[fF]?|\d+[fF]$/`.
fn looks_float(s: &[u16]) -> bool {
    let n = s.len();
    for i in 0..n {
        if digit(s[i]) {
            let mut j = i;
            while j < n && digit(s[j]) {
                j += 1;
            }
            if j < n && s[j] == 46 {
                return true;
            }
            if j < n && matches!(s[j], 101 | 69) {
                let mut k = j + 1;
                if k < n && matches!(s[k], 43 | 45) {
                    k += 1;
                }
                if k < n && digit(s[k]) {
                    return true;
                }
            }
            if j + 1 == n && matches!(s[j], 102 | 70) {
                return true;
            }
        } else if s[i] == 46 && i + 1 < n && digit(s[i + 1]) {
            return true;
        }
    }
    false
}
/// `"(?:\\.|[^"\\\r\n])*"` at the start: its length.
fn string_token(s: &[u16]) -> Option<usize> {
    quoted_token(s, 34, false)
}
fn quoted_token(s: &[u16], quote: u16, one: bool) -> Option<usize> {
    if s.first() != Some(&quote) {
        return None;
    }
    let (mut i, mut count) = (1, 0);
    loop {
        let c = *s.get(i)?;
        if c == quote {
            return (!one || count == 1).then_some(i + 1);
        }
        if one && count == 1 {
            return None;
        }
        if c == 92 {
            // A backslash and any character but a line terminator.
            let next = *s.get(i + 1)?;
            if js_newline(next) {
                return None;
            }
            i += 2;
        } else if c == 13 || c == 10 {
            return None;
        } else {
            i += 1;
        }
        count += 1;
    }
}
/// The length of the token at the start of `s` (the alternatives in the order the expression tries them).
fn token_length(s: &[u16]) -> Option<usize> {
    let n = s.len();
    let suffix = |mut i: usize, set: &[u16]| {
        while i < n && set.contains(&s[i]) {
            i += 1;
        }
        i
    };
    const ULL: [u16; 4] = [117, 85, 108, 76];
    const ULLF: [u16; 6] = [117, 85, 108, 76, 102, 70];
    let hex = |c: u16| digit(c) || (65..=70).contains(&c) || (97..=102).contains(&c);
    if n >= 3 && s[0] == 48 && matches!(s[1], 120 | 88) && hex(s[2]) {
        let mut i = 2;
        while i < n && hex(s[i]) {
            i += 1;
        }
        return Some(suffix(i, &ULL));
    }
    if n >= 3 && s[0] == 48 && matches!(s[1], 98 | 66) && matches!(s[2], 48 | 49) {
        let mut i = 2;
        while i < n && matches!(s[i], 48 | 49) {
            i += 1;
        }
        return Some(suffix(i, &ULL));
    }
    let number = if digit(s[0]) {
        let mut i = 0;
        while i < n && digit(s[i]) {
            i += 1;
        }
        if i < n && s[i] == 46 {
            i += 1;
            while i < n && digit(s[i]) {
                i += 1;
            }
        }
        Some(i)
    } else if s[0] == 46 && n >= 2 && digit(s[1]) {
        let mut i = 1;
        while i < n && digit(s[i]) {
            i += 1;
        }
        Some(i)
    } else {
        None
    };
    if let Some(mut i) = number {
        if i < n && matches!(s[i], 101 | 69) {
            let mut k = i + 1;
            if k < n && matches!(s[k], 43 | 45) {
                k += 1;
            }
            if k < n && digit(s[k]) {
                while k < n && digit(s[k]) {
                    k += 1;
                }
                i = k;
            }
        }
        return Some(suffix(i, &ULLF));
    }
    if let Some(length) = string_token(s) {
        return Some(length);
    }
    if let Some(length) = quoted_token(s, 39, true) {
        return Some(length);
    }
    if word(s[0]) && !digit(s[0]) {
        let mut i = 1;
        while i < n && word(s[i]) {
            i += 1;
        }
        return Some(i);
    }
    let head: String = text(&s[..n.min(3)]);
    for op in ["<<=", ">>="] {
        if head.starts_with(op) {
            return Some(3);
        }
    }
    for op in [
        "->", "++", "--", "+=", "-=", "*=", "/=", "%=", "&=", "|=", "^=", "==", "!=", "<=", ">=",
        "&&", "||", "<<", ">>",
    ] {
        if head.starts_with(op) {
            return Some(2);
        }
    }
    "{}[]();,:?+-*/%<>=!.&|^~"
        .encode_utf16()
        .any(|c| c == s[0])
        .then_some(1)
}
