//! Small matchers on masked source.

use super::*;

pub(super) fn skip_ws(m: &[u8], mut i: usize) -> usize {
    while i < m.len() && is_space(m[i]) {
        i += 1;
    }
    i
}

/// `\b` in front of a word character at `i`.
pub(super) fn boundary(m: &[u8], i: usize) -> bool {
    i == 0 || !is_word(m[i - 1])
}

fn word_end(m: &[u8], mut i: usize) -> usize {
    while i < m.len() && is_word(m[i]) {
        i += 1;
    }
    i
}

pub(super) fn expect(m: &[u8], i: usize, b: u8) -> Option<usize> {
    (m.get(i) == Some(&b)).then_some(i + 1)
}

/// `\s*\(\s*\)\s*;` at `i` → the end of the match.
fn empty_call_tail(m: &[u8], i: usize) -> Option<usize> {
    let j = expect(m, skip_ws(m, i), b'(')?;
    let j = expect(m, skip_ws(m, j), b')')?;
    expect(m, skip_ws(m, j), b';')
}

/// First `\bNAME\s*\(\s*\)\s*;` in `m`.
pub(super) fn find_call(m: &[u8], name: &str) -> Option<usize> {
    let n = name.as_bytes();
    (0..m.len()).find(|&i| {
        boundary(m, i) && m[i..].starts_with(n) && empty_call_tail(m, i + n.len()).is_some()
    })
}

/// `^MX_\w+_Init$`.
pub fn is_mx_init(name: &str) -> bool {
    name.len() >= 9
        && name.starts_with("MX_")
        && name.ends_with("_Init")
        && name.bytes().all(is_word)
}

/// Every `\bMX_\w+_Init\s*\(\s*\)\s*;` in `m`: the start of each.
pub(super) fn mx_init_calls(m: &[u8]) -> Vec<usize> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < m.len() {
        if boundary(m, i) && m[i..].starts_with(b"MX_") {
            let e = word_end(m, i);
            // The masked text is ASCII wherever a word is.
            if is_mx_init(std::str::from_utf8(&m[i..e]).unwrap_or("")) {
                if let Some(end) = empty_call_tail(m, e) {
                    out.push(i);
                    i = end;
                    continue;
                }
            }
            i = e.max(i + 1);
        } else {
            i += 1;
        }
    }
    out
}

/// `\s*\(\s*void\s*\)\s*;` at `i`.
fn void_prototype_tail(m: &[u8], i: usize) -> Option<usize> {
    let j = skip_ws(m, expect(m, skip_ws(m, i), b'(')?);
    if !m[j..].starts_with(b"void") {
        return None;
    }
    let j = expect(m, skip_ws(m, j + 4), b')')?;
    expect(m, skip_ws(m, j), b';')
}

/// `\bvoid\s+NAME\s*\(\s*void\s*\)\s*;` anywhere in `m`.
pub(super) fn has_prototype(m: &[u8], name: &str) -> bool {
    let n = name.as_bytes();
    (0..m.len()).any(|i| {
        if !boundary(m, i) || !m[i..].starts_with(b"void") {
            return false;
        }
        let j = skip_ws(m, i + 4);
        j > i + 4 && m[j..].starts_with(n) && void_prototype_tail(m, j + n.len()).is_some()
    })
}

/// Lines `^[ \t]*(?:static\s+)?void\s+(?:MX_\w+_Init|SystemClock_Config|Error_Handler)\s*\(\s*void\s*\)\s*;`: the
/// start of each.
pub(super) fn init_prototypes(m: &[u8]) -> Vec<usize> {
    let mut out = Vec::new();
    let mut line = 0;
    let mut resume = 0;
    while line <= m.len() {
        if line >= resume {
            if let Some(end) = init_prototype_at(m, line) {
                out.push(line);
                resume = end;
            }
        }
        match m[line.min(m.len())..].iter().position(|&b| b == b'\n') {
            Some(n) => line += n + 1,
            None => break,
        }
    }
    out
}

fn init_prototype_at(m: &[u8], line: usize) -> Option<usize> {
    let mut j = line;
    while j < m.len() && matches!(m[j], b' ' | b'\t') {
        j += 1;
    }
    if m[j..].starts_with(b"static") {
        let k = skip_ws(m, j + 6);
        if k > j + 6 {
            j = k;
        }
    }
    if !m[j..].starts_with(b"void") {
        return None;
    }
    let k = skip_ws(m, j + 4);
    if k == j + 4 {
        return None;
    }
    let e = word_end(m, k);
    let name = std::str::from_utf8(&m[k..e]).unwrap_or("");
    if !(is_mx_init(name) || name == "SystemClock_Config" || name == "Error_Handler") {
        return None;
    }
    void_prototype_tail(m, e)
}

/// `\bTYPE\s+NAME\b` anywhere in `m`.
pub(super) fn has_declaration(m: &[u8], kind: &str, name: &str) -> bool {
    let (t, n) = (kind.as_bytes(), name.as_bytes());
    (0..m.len()).any(|i| {
        if !boundary(m, i) || !m[i..].starts_with(t) {
            return false;
        }
        let j = skip_ws(m, i + t.len());
        j > i + t.len() && m[j..].starts_with(n) && !m.get(j + n.len()).is_some_and(|&b| is_word(b))
    })
}

/// `\bWORD\b`.
pub(super) fn has_word(text: &[u8], word: &str) -> bool {
    let w = word.as_bytes();
    (0..text.len()).any(|i| {
        boundary(text, i)
            && text[i..].starts_with(w)
            && !text.get(i + w.len()).is_some_and(|&b| is_word(b))
    })
}

/// The line `GPIO_InitTypeDef GPIO_InitStruct = {0};` taken out once
/// (`/^[ \t]*GPIO_InitTypeDef\s+GPIO_InitStruct\s*=\s*\{\s*0\s*\}\s*;[ \t]*\r?\n?/m`).
pub(super) fn without_gpio_declaration(body: &str) -> String {
    let s = body.as_bytes();
    let mut line = 0;
    loop {
        if let Some(end) = gpio_declaration_at(s, line) {
            return format!("{}{}", &body[..line], &body[end..]);
        }
        match s[line.min(s.len())..].iter().position(|&b| b == b'\n') {
            Some(n) => line += n + 1,
            None => return body.to_string(),
        }
    }
}

fn gpio_declaration_at(s: &[u8], line: usize) -> Option<usize> {
    let mut j = line;
    while j < s.len() && matches!(s[j], b' ' | b'\t') {
        j += 1;
    }
    if !s[j..].starts_with(b"GPIO_InitTypeDef") {
        return None;
    }
    let k = skip_ws(s, j + 16);
    if k == j + 16 || !s[k..].starts_with(b"GPIO_InitStruct") {
        return None;
    }
    let mut j = k + 15;
    for b in *b"={0};" {
        j = expect(s, skip_ws(s, j), b)?;
    }
    while j < s.len() && matches!(s[j], b' ' | b'\t') {
        j += 1;
    }
    if s.get(j) == Some(&b'\r') {
        j += 1;
    }
    if s.get(j) == Some(&b'\n') {
        j += 1;
    }
    Some(j)
}

/// The first `\bHAL_\w+_Init\s*\(\s*&\s*\w+\b` of a masked body, as text.
pub(super) fn hal_init_call(m: &[u8]) -> Option<&[u8]> {
    let mut i = 0;
    while i < m.len() {
        if boundary(m, i) && m[i..].starts_with(b"HAL_") {
            let e = word_end(m, i);
            if e - i >= 10 && m[i..e].ends_with(b"_Init") {
                if let Some(j) = expect(m, skip_ws(m, e), b'(') {
                    if let Some(j) = expect(m, skip_ws(m, j), b'&') {
                        let j = skip_ws(m, j);
                        let k = word_end(m, j);
                        if k > j {
                            return Some(&m[i..k]);
                        }
                    }
                }
            }
            i = e.max(i + 1);
        } else {
            i += 1;
        }
    }
    None
}

pub(super) fn squeeze(bytes: &[u8]) -> Vec<u8> {
    bytes.iter().copied().filter(|&b| !is_space(b)).collect()
}

/// Top-level statements of a block of C (device-code-insertion.js statements).
pub fn statements(source: &str) -> Vec<&str> {
    let mask = mask_c(source);
    let m = mask.as_bytes();
    let mut out = Vec::new();
    let (mut start, mut brace, mut paren) = (0usize, 0i64, 0i64);
    for (i, &c) in m.iter().enumerate() {
        match c {
            b'(' => paren += 1,
            b')' => paren -= 1,
            b'{' => brace += 1,
            b'}' => brace -= 1,
            _ => {}
        }
        let closes = brace == 0 && paren == 0;
        let ends = (c == b';' && closes) || (c == b'}' && closes && !continues(m, i + 1));
        if ends {
            out.push(&source[start..=i]);
            start = i + 1;
        }
    }
    if !source[start..].trim().is_empty() {
        out.push(&source[start..]);
    }
    out
}

/// `/^\s*(?:else\b|;)/` on what follows a closing brace.
fn continues(m: &[u8], from: usize) -> bool {
    let j = skip_ws(m, from);
    m.get(j) == Some(&b';')
        || (m[j.min(m.len())..].starts_with(b"else") && !m.get(j + 4).is_some_and(|&b| is_word(b)))
}

/// A statement that declares a local:
/// `/^\s*(?:(?:static|const|volatile|unsigned|signed|struct|enum)\s+)*(?!return\b|else\b|goto\b|case\b)[A-Za-z_]\w*(?:\s*\*+\s*|\s+)\**[A-Za-z_]\w*\s*(?:\[|=|;|,)/`
pub(super) fn is_declaration(m: &[u8]) -> bool {
    const QUALIFIERS: [&[u8]; 7] = [
        b"static",
        b"const",
        b"volatile",
        b"unsigned",
        b"signed",
        b"struct",
        b"enum",
    ];
    const NOT_TYPES: [&[u8]; 4] = [b"return", b"else", b"goto", b"case"];
    // Positions after 0, 1, 2 … qualifiers: the pattern may take any number of them.
    let mut starts = vec![skip_ws(m, 0)];
    loop {
        let p = *starts.last().unwrap();
        let next = QUALIFIERS.iter().find_map(|q| {
            if !m[p..].starts_with(q) {
                return None;
            }
            let j = skip_ws(m, p + q.len());
            (j > p + q.len()).then_some(j)
        });
        match next {
            Some(j) => starts.push(j),
            None => break,
        }
    }
    starts.iter().rev().any(|&p| {
        if NOT_TYPES
            .iter()
            .any(|w| m[p..].starts_with(w) && !m.get(p + w.len()).is_some_and(|&b| is_word(b)))
        {
            return false;
        }
        if !m.get(p).is_some_and(|&b| is_word_start(b)) {
            return false;
        }
        let q = word_end(m, p);
        let mut j = skip_ws(m, q);
        if m.get(j) == Some(&b'*') {
            while m.get(j) == Some(&b'*') {
                j += 1;
            }
            j = skip_ws(m, j);
        } else if j == q {
            return false;
        }
        while m.get(j) == Some(&b'*') {
            j += 1;
        }
        if !m.get(j).is_some_and(|&b| is_word_start(b)) {
            return false;
        }
        let j = skip_ws(m, word_end(m, j));
        matches!(m.get(j), Some(b'[' | b'=' | b';' | b','))
    })
}

/// Local declarations of two devices must not collide in one scope; such blocks get their own braces.
pub fn scoped(text: &str) -> String {
    if statements(text)
        .iter()
        .any(|s| is_declaration(mask_c(s).as_bytes()))
    {
        format!("{{\n{}\n}}", text.trim())
    } else {
        text.to_string()
    }
}

/// Whitespace-insensitive search: the tokens of `snippet` with any white space between them. The first match, when it
/// ends by `to`.
pub fn loose_find(source: &str, snippet: &str, from: usize, to: usize) -> Option<(usize, usize)> {
    let tokens: Vec<&[u8]> = snippet
        .split(|c: char| c.is_ascii() && is_space(c as u8))
        .filter(|t| !t.is_empty())
        .map(str::as_bytes)
        .collect();
    if tokens.is_empty() {
        return None;
    }
    let s = source.as_bytes();
    for i in from..s.len() {
        let mut j = i;
        let mut matched = true;
        for (n, token) in tokens.iter().enumerate() {
            if n > 0 {
                j = skip_ws(s, j);
            }
            if !s[j..].starts_with(token) {
                matched = false;
                break;
            }
            j += token.len();
        }
        if matched {
            return (j <= to).then_some((i, j));
        }
    }
    None
}
