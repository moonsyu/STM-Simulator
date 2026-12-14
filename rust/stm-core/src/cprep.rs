//! The preprocessor of the built-in interpreter: `prepareHalSource`, `evalCondition` and `expandMacros` of
//! `src/hal-source.js` before the move (feature 62 stage 6).
//!
//! A project's main.c and its other sources become one text the parser reads (`cparse`): comments go, `#include` of a
//! project file is put in place (once), conditional blocks are kept or dropped, object-like macros stay as `#define`
//! lines (the parser makes constants of them) and function-like macros are expanded as text. Every line of the
//! result is remembered with the file and line it came from.

use crate::csedit::{base_name, resolve_include, MAX_SOURCE_FILES, SOURCE_PATH};
use crate::jsre::{self, is_space};
use serde_json::{json, Map, Value};
use std::collections::{HashMap, HashSet};

/// What stops the preprocessor: a message with the place it is about, or a message alone.
pub enum Stop {
    At(String, String, usize),
    Plain(String),
}
fn is_word(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}
fn is_name_start(c: char) -> bool {
    c.is_ascii_alphabetic() || c == '_'
}
/// What `.` of a regular expression does not match.
fn is_newline(c: char) -> bool {
    matches!(c, '\n' | '\r' | '\u{2028}' | '\u{2029}')
}
fn utf16_len(text: &str) -> usize {
    text.encode_utf16().count()
}
fn to_int32(v: f64) -> i32 {
    crate::cparse::to_int32(v)
}

// ------------------------------------------------------------------------------------------------ #if conditions
const BAD: &str = "이 #if 조건식은 지원하지 않습니다.";
#[derive(Clone, PartialEq)]
enum Tok {
    Num(f64),
    Op(&'static str),
}
const OPS2: [&str; 8] = ["&&", "||", "==", "!=", "<=", ">=", "<<", ">>"];
const OPS1: [&str; 17] = [
    "-", "+", "*", "/", "%", "<", ">", "!", "~", "&", "|", "^", "?", ":", "(", ")", "",
];
fn scan(
    src: &str,
    depth: u32,
    defs: &HashMap<String, String>,
    out: &mut Vec<Tok>,
) -> Result<(), String> {
    if depth > 20 {
        return Err(BAD.into());
    }
    let s: Vec<char> = src.chars().collect();
    let n = s.len();
    let skip = |mut i: usize| {
        while i < n && is_space(s[i]) {
            i += 1;
        }
        i
    };
    let mut at = 0;
    while skip(at) < n {
        let mut i = skip(at);
        let c = s[i];
        if c.is_ascii_digit() {
            let start = i;
            let hex = c == '0'
                && i + 2 < n
                && matches!(s.get(i + 1), Some('x' | 'X'))
                && s.get(i + 2).is_some_and(char::is_ascii_hexdigit);
            let value = if hex {
                i += 2;
                let mut v = 0.0;
                while i < n && s[i].is_ascii_hexdigit() {
                    v = v * 16.0 + f64::from(s[i].to_digit(16).unwrap_or(0));
                    i += 1;
                }
                v
            } else {
                while i < n && s[i].is_ascii_digit() {
                    i += 1;
                }
                s[start..i]
                    .iter()
                    .collect::<String>()
                    .parse::<f64>()
                    .unwrap_or(f64::NAN)
            };
            while i < n && matches!(s[i], 'u' | 'U' | 'l' | 'L') {
                i += 1;
            }
            out.push(Tok::Num(value));
            at = i;
            continue;
        }
        if is_name_start(c) {
            let start = i;
            while i < n && is_word(s[i]) {
                i += 1;
            }
            let name: String = s[start..i].iter().collect();
            at = i;
            if name == "defined" {
                // `\s*(?:\(\s*(\w+)\s*\)|(\w+))` from here.
                let mut j = skip(at);
                let word_at = |mut k: usize| {
                    let start = k;
                    while k < n && is_word(s[k]) {
                        k += 1;
                    }
                    (k > start).then(|| (s[start..k].iter().collect::<String>(), k))
                };
                let mut found = None;
                if s.get(j) == Some(&'(') {
                    if let Some((word, end)) = word_at(skip(j + 1)) {
                        let close = skip(end);
                        if s.get(close) == Some(&')') {
                            found = Some((word, close + 1));
                        }
                    }
                }
                if found.is_none() {
                    j = skip(at);
                    found = word_at(j);
                }
                let Some((word, end)) = found else {
                    return Err(BAD.into());
                };
                at = end;
                out.push(Tok::Num(f64::from(u8::from(defs.contains_key(&word)))));
            } else {
                match defs.get(&name) {
                    None => out.push(Tok::Num(0.0)),
                    Some(value) if value.is_empty() => out.push(Tok::Num(1.0)),
                    Some(value) => {
                        out.push(Tok::Op("("));
                        scan(value, depth + 1, defs, out)?;
                        out.push(Tok::Op(")"));
                    }
                }
            }
            continue;
        }
        let two: String = s[i..n.min(i + 2)].iter().collect();
        if let Some(op) = OPS2.iter().find(|op| **op == two) {
            out.push(Tok::Op(op));
            at = i + 2;
            continue;
        }
        let one = c.to_string();
        match OPS1.iter().find(|op| !op.is_empty() && **op == one) {
            Some(op) => {
                out.push(Tok::Op(op));
                at = i + 1;
            }
            None => return Err(BAD.into()),
        }
    }
    Ok(())
}
struct Cond {
    tokens: Vec<Tok>,
    i: usize,
}
const LEVELS: [&[&str]; 10] = [
    &["||"],
    &["&&"],
    &["|"],
    &["^"],
    &["&"],
    &["==", "!="],
    &["<", ">", "<=", ">="],
    &["<<", ">>"],
    &["+", "-"],
    &["*", "/", "%"],
];
fn truth(v: f64) -> bool {
    v != 0.0 && !v.is_nan()
}
impl Cond {
    fn peek_op(&self) -> Option<&'static str> {
        match self.tokens.get(self.i) {
            Some(Tok::Op(op)) => Some(op),
            _ => None,
        }
    }
    fn take(&mut self) -> Option<Tok> {
        let t = self.tokens.get(self.i).cloned();
        self.i += 1;
        t
    }
    fn unary(&mut self) -> Result<f64, String> {
        match self.take() {
            Some(Tok::Num(v)) => Ok(v),
            Some(Tok::Op("(")) => {
                let v = self.ternary()?;
                if self.take() != Some(Tok::Op(")")) {
                    return Err(BAD.into());
                }
                Ok(v)
            }
            Some(Tok::Op("!")) => Ok(f64::from(u8::from(!truth(self.unary()?)))),
            Some(Tok::Op("-")) => Ok(-self.unary()?),
            Some(Tok::Op("+")) => self.unary(),
            Some(Tok::Op("~")) => Ok(f64::from(!to_int32(self.unary()?))),
            _ => Err(BAD.into()),
        }
    }
    fn binary(&mut self, level: usize) -> Result<f64, String> {
        if level == LEVELS.len() {
            return self.unary();
        }
        let mut a = self.binary(level + 1)?;
        while let Some(op) = self.peek_op().filter(|op| LEVELS[level].contains(op)) {
            self.i += 1;
            let b = self.binary(level + 1)?;
            a = apply(op, a, b)?;
        }
        Ok(a)
    }
    fn ternary(&mut self) -> Result<f64, String> {
        let c = self.binary(0)?;
        if self.peek_op() != Some("?") {
            return Ok(c);
        }
        self.i += 1;
        let yes = self.ternary()?;
        if self.take() != Some(Tok::Op(":")) {
            return Err(BAD.into());
        }
        let no = self.ternary()?;
        Ok(if truth(c) { yes } else { no })
    }
}
fn apply(op: &str, a: f64, b: f64) -> Result<f64, String> {
    let flag = |on: bool| f64::from(u8::from(on));
    Ok(match op {
        "||" => flag(truth(a) || truth(b)),
        "&&" => flag(truth(a) && truth(b)),
        "|" => f64::from(to_int32(a) | to_int32(b)),
        "^" => f64::from(to_int32(a) ^ to_int32(b)),
        "&" => f64::from(to_int32(a) & to_int32(b)),
        "==" => flag(a == b),
        "!=" => flag(a != b),
        "<" => flag(a < b),
        ">" => flag(a > b),
        "<=" => flag(a <= b),
        ">=" => flag(a >= b),
        "<<" => f64::from(to_int32(a).wrapping_shl(to_int32(b) as u32 & 31)),
        ">>" => f64::from(to_int32(a) >> (to_int32(b) as u32 & 31)),
        "+" => a + b,
        "-" => a - b,
        "*" => a * b,
        _ => {
            if b == 0.0 {
                return Err(BAD.into());
            }
            if op == "/" {
                (a / b).trunc()
            } else {
                a % b
            }
        }
    })
}
/// Whether an #if / #elif condition holds: defined(X) / defined X, macros (their value, an empty one counts as 1),
/// integer literals and the integer operators. A name that is not a macro is 0, as in C.
pub fn eval_condition(text: &str, defs: &HashMap<String, String>) -> Result<bool, String> {
    let mut tokens = Vec::new();
    scan(text, 0, defs, &mut tokens)?;
    let mut cond = Cond { tokens, i: 0 };
    let value = cond.ternary()?;
    if cond.i != cond.tokens.len() {
        return Err(BAD.into());
    }
    Ok(value != 0.0)
}

// -------------------------------------------------------------------------------------- function-like macros
#[derive(Clone)]
pub struct Macro {
    pub params: Vec<String>,
    pub body: String,
}
/// The end of the literal that opens at `i` (the index of its closing quote, or past the end).
fn literal_end(line: &[char], i: usize) -> usize {
    let quote = line[i];
    let mut j = i + 1;
    while j < line.len() && line[j] != quote {
        if line[j] == '\\' {
            j += 1;
        }
        j += 1;
    }
    j
}
fn slice(line: &[char], from: usize, to: usize) -> String {
    let to = to.min(line.len());
    if from >= to {
        return String::new();
    }
    line[from..to].iter().collect()
}
/// `/^\s*(\{|(do|if|for|while|switch|return)\b)/`: a statement macro is pasted as it is.
fn statement_body(body: &str) -> bool {
    let rest = body.trim_start_matches(is_space);
    if rest.starts_with('{') {
        return true;
    }
    ["do", "if", "for", "while", "switch", "return"]
        .iter()
        .any(|k| {
            rest.strip_prefix(k)
                .is_some_and(|after| !after.chars().next().is_some_and(is_word))
        })
}
/// Replaces NAME(args) of function-like macros in a code line (comments already removed; string and character
/// literals are left alone). Arguments are split at top-level commas; nested and repeated use is expanded up to 20
/// rounds.
pub fn expand_macros(line: &str, macros: &HashMap<String, Macro>) -> Result<String, String> {
    if macros.is_empty() {
        return Ok(line.to_string());
    }
    let mut line: Vec<char> = line.chars().collect();
    for _ in 0..20 {
        let (mut out, mut i, mut changed) = (String::new(), 0usize, false);
        while i < line.len() {
            let c = line[i];
            if c == '"' || c == '\'' {
                let j = literal_end(&line, i);
                out.push_str(&slice(&line, i, j + 1));
                i = j + 1;
                continue;
            }
            if !is_name_start(c) {
                out.push(c);
                i += 1;
                continue;
            }
            let mut after = i;
            while after < line.len() && is_word(line[after]) {
                after += 1;
            }
            let id: String = line[i..after].iter().collect();
            let mut open = after;
            while open < line.len() && is_space(line[open]) {
                open += 1;
            }
            let opens = line.get(open) == Some(&'(');
            // A member of the same name (s.ADD(…), p->ADD(…)) is not the macro.
            let before = out.trim_end_matches(is_space);
            let member = before.ends_with('.') || before.ends_with("->");
            let Some(mac) = macros.get(&id).filter(|_| opens && !member) else {
                out.push_str(&id);
                i = after;
                continue;
            };
            let (mut j, mut depth, mut args, mut start) = (open + 1, 1u32, Vec::new(), open + 1);
            while j < line.len() && depth > 0 {
                let ch = line[j];
                if ch == '"' || ch == '\'' {
                    j = literal_end(&line, j) + 1;
                    continue;
                }
                if ch == '(' {
                    depth += 1;
                } else if ch == ')' {
                    depth -= 1;
                    if depth == 0 {
                        break;
                    }
                } else if ch == ',' && depth == 1 {
                    args.push(slice(&line, start, j));
                    start = j + 1;
                }
                j += 1;
            }
            if depth > 0 {
                out.push_str(&id);
                i = after;
                continue;
            }
            args.push(slice(&line, start, j));
            if args.len() == 1 && jsre::trim(&args[0]).is_empty() && mac.params.is_empty() {
                args.clear();
            }
            if args.len() != mac.params.len() {
                return Err(format!(
                    "매크로 {id}의 인자는 {}개입니다.",
                    mac.params.len()
                ));
            }
            let map: HashMap<&str, &str> = mac
                .params
                .iter()
                .zip(&args)
                .map(|(p, a)| (p.as_str(), jsre::trim(a)))
                .collect();
            // Every identifier of the body that is a parameter becomes its argument.
            let body: Vec<char> = mac.body.chars().collect();
            let (mut pasted, mut k) = (String::new(), 0);
            while k < body.len() {
                if is_name_start(body[k]) {
                    let mut end = k;
                    while end < body.len() && is_word(body[end]) {
                        end += 1;
                    }
                    let word: String = body[k..end].iter().collect();
                    pasted.push_str(map.get(word.as_str()).copied().unwrap_or(&word));
                    k = end;
                } else {
                    pasted.push(body[k]);
                    k += 1;
                }
            }
            if statement_body(&mac.body) {
                out.push_str(&pasted);
            } else {
                out.push('(');
                out.push_str(&pasted);
                out.push(')');
            }
            i = j + 1;
            changed = true;
        }
        line = out.chars().collect();
        if !changed {
            return Ok(out);
        }
    }
    Err("매크로가 자기 자신을 반복해서 부릅니다.".into())
}

// ------------------------------------------------------------------------------------------- the preprocessor
struct Condition {
    parent: bool,
    yes: bool,
    had_else: bool,
}
struct Chunk {
    text: String,
    locations: Vec<(String, usize)>,
}
struct Prep<'a> {
    map: &'a Map<String, Value>,
    headers: &'a HashSet<String>,
    definitions: HashMap<String, String>,
    macros: HashMap<String, Macro>,
    stack: Vec<String>,
    included: HashSet<String>,
}
/// `^\s*#\s*(\w+)\s*(.*)$`: the directive's name and what follows it.
fn directive(clean: &str) -> Option<(String, String)> {
    let rest = clean.trim_start_matches(is_space).strip_prefix('#')?;
    let rest = rest.trim_start_matches(is_space);
    let end = rest.find(|c: char| !is_word(c)).unwrap_or(rest.len());
    if end == 0 {
        return None;
    }
    let arg = rest[end..].trim_start_matches(is_space);
    (!arg.chars().any(is_newline)).then(|| (rest[..end].to_string(), arg.to_string()))
}
/// `^[<"]([^>"]+)[>"]\s*$`.
fn include_name(arg: &str) -> Option<&str> {
    let rest = arg.strip_prefix(['<', '"'])?;
    let end = rest.find(['>', '"'])?;
    (end > 0 && rest[end + 1..].chars().all(is_space)).then(|| &rest[..end])
}
const CUBE_FILES: [&str; 13] = [
    "usart", "i2c", "spi", "tim", "adc", "can", "dac", "dma", "rtc", "iwdg", "wwdg", "sdio", "dcmi",
];
impl Prep<'_> {
    fn preprocess(&mut self, text: &str, name: &str) -> Result<Chunk, Stop> {
        if self.stack.iter().any(|n| n == name) {
            return Err(Stop::Plain(format!("순환 include: {name}")));
        }
        self.stack.push(name.to_string());
        let (mut output, mut locations): (Vec<String>, Vec<(String, usize)>) =
            (Vec::new(), Vec::new());
        let mut conditions: Vec<Condition> = Vec::new();
        let (mut active, mut in_comment) = (true, false);
        // A line ending in \ continues on the next one: joined here, and the lines taken up stay as blank lines so
        // that line numbers do not move.
        let mut lines: Vec<String> = jsre::lines(text).into_iter().map(String::from).collect();
        let continued = |line: &str| {
            line.rfind('\\')
                .filter(|at| line[at + 1..].chars().all(is_space))
        };
        for i in 0..lines.len() {
            let mut j = i;
            while j + 1 < lines.len() {
                let Some(at) = continued(&lines[i]) else {
                    break;
                };
                j += 1;
                let next = std::mem::take(&mut lines[j]);
                lines[i].truncate(at);
                lines[i].push(' ');
                lines[i].push_str(&next);
            }
        }
        for (index, line) in lines.iter().enumerate() {
            let here = index + 1;
            let fail = |message: &str| -> Stop {
                Stop::At(format!("{name}:{here}: {message}"), name.to_string(), here)
            };
            let blank = |output: &mut Vec<String>, locations: &mut Vec<(String, usize)>| {
                output.push(String::new());
                locations.push((name.to_string(), here));
            };
            // Strip comments without touching string/character literals or line numbering.
            let chars: Vec<char> = line.chars().collect();
            let (mut clean, mut quote, mut escape) = (String::new(), '\0', false);
            let mut k = 0;
            while k < chars.len() {
                let (c, next) = (chars[k], chars.get(k + 1).copied());
                if in_comment {
                    if c == '*' && next == Some('/') {
                        in_comment = false;
                        k += 1;
                    }
                } else if quote != '\0' {
                    clean.push(c);
                    if escape {
                        escape = false;
                    } else if c == '\\' {
                        escape = true;
                    } else if c == quote {
                        quote = '\0';
                    }
                } else if c == '"' || c == '\'' {
                    quote = c;
                    clean.push(c);
                } else if c == '/' && next == Some('*') {
                    in_comment = true;
                    k += 1;
                    clean.push(' ');
                } else if c == '/' && next == Some('/') {
                    break;
                } else {
                    clean.push(c);
                }
                k += 1;
            }
            let Some((op, arg)) = directive(&clean) else {
                let text = if active {
                    expand_macros(&clean, &self.macros).map_err(Stop::Plain)?
                } else {
                    String::new()
                };
                output.push(text);
                locations.push((name.to_string(), here));
                continue;
            };
            if matches!(op.as_str(), "ifdef" | "ifndef" | "if") {
                let yes = if op == "if" {
                    // A condition inside a skipped block is not evaluated.
                    if !active {
                        false
                    } else {
                        eval_condition(&arg, &self.definitions).map_err(|m| fail(&m))?
                    }
                } else {
                    self.definitions.contains_key(jsre::trim(&arg)) == (op == "ifdef")
                };
                conditions.push(Condition {
                    parent: active,
                    yes,
                    had_else: false,
                });
                active = active && yes;
                blank(&mut output, &mut locations);
                continue;
            }
            // #elif: taken when no earlier branch of this #if was; yes then records that a branch has been taken.
            if op == "elif" {
                let Some(c) = conditions.last_mut().filter(|c| !c.had_else) else {
                    return Err(fail("#elif 위치 오류"));
                };
                let mut yes = false;
                if c.parent && !c.yes {
                    yes = eval_condition(&arg, &self.definitions).map_err(|m| fail(&m))?;
                }
                active = c.parent && yes;
                if yes {
                    c.yes = true;
                }
                blank(&mut output, &mut locations);
                continue;
            }
            if op == "else" {
                let Some(c) = conditions.last_mut().filter(|c| !c.had_else) else {
                    return Err(fail("#else 위치 오류"));
                };
                c.had_else = true;
                active = c.parent && !c.yes;
                blank(&mut output, &mut locations);
                continue;
            }
            if op == "endif" {
                let Some(c) = conditions.pop() else {
                    return Err(fail("#endif 위치 오류"));
                };
                active = c.parent;
                blank(&mut output, &mut locations);
                continue;
            }
            if !active {
                blank(&mut output, &mut locations);
                continue;
            }
            if op == "include" {
                let Some(wanted) = include_name(&arg) else {
                    return Err(fail("include 형식 오류"));
                };
                // A project file by its name or path, whatever folder it is kept in.
                let names: Vec<&str> = self.map.keys().map(String::as_str).collect();
                let file = resolve_include(&names, wanted, name)
                    .unwrap_or(wanted)
                    .to_string();
                if self.included.contains(&file) {
                    blank(&mut output, &mut locations);
                } else if let Some(body) = self.map.get(&file).and_then(Value::as_str) {
                    self.included.insert(file.clone());
                    let chunk = self.preprocess(body, &file)?;
                    locations.extend(chunk.locations);
                    output.push(chunk.text);
                } else if self.headers.contains(base_name(&file)) {
                    blank(&mut output, &mut locations);
                } else {
                    let base = base_name(&file);
                    let cube = base
                        .strip_suffix(".h")
                        .is_some_and(|stem| CUBE_FILES.contains(&stem));
                    let more = if cube {
                        " — CubeMX가 주변장치별로 만드는 파일입니다. Pinout에서 해당 주변장치를 켜면 앱이 이 파일을 만들어 빌드에 넣습니다."
                    } else {
                        ""
                    };
                    return Err(fail(&format!(
                        "지원하지 않거나 선택하지 않은 헤더: {file}{more}"
                    )));
                }
            } else if op == "define" {
                // #define NAME(a, b) body — a function-like macro (no space before the parenthesis).
                let word_end = arg.find(|c: char| !is_word(c)).unwrap_or(arg.len());
                let function = (word_end > 0 && arg[word_end..].starts_with('('))
                    .then(|| {
                        arg[word_end + 1..]
                            .find(')')
                            .map(|close| word_end + 1 + close)
                    })
                    .flatten();
                if let Some(close) = function {
                    let params: Vec<String> = arg[word_end + 1..close]
                        .split(',')
                        .map(|p| jsre::trim(p).to_string())
                        .filter(|p| !p.is_empty())
                        .collect();
                    let named = |p: &String| {
                        p.chars().next().is_some_and(is_name_start) && p.chars().all(is_word)
                    };
                    if !params.iter().all(named) {
                        return Err(fail("가변 인자(...) 매크로는 지원하지 않습니다."));
                    }
                    let body = arg[close + 1..].trim_start_matches(is_space);
                    if body.contains('#') {
                        return Err(fail("매크로의 # / ## 연산자는 지원하지 않습니다."));
                    }
                    self.macros.insert(
                        arg[..word_end].to_string(),
                        Macro {
                            params,
                            body: body.to_string(),
                        },
                    );
                    blank(&mut output, &mut locations);
                    continue;
                }
                if word_end == 0 {
                    return Err(fail("#define 형식 오류"));
                }
                let (key, value) = (&arg[..word_end], jsre::trim(&arg[word_end..]));
                if let Some(old) = self.definitions.get(key) {
                    if old != value {
                        return Err(fail(&format!("매크로 재정의: {key}")));
                    }
                    blank(&mut output, &mut locations);
                    continue;
                }
                self.definitions.insert(key.to_string(), value.to_string());
                output.push(if value.is_empty() {
                    String::new()
                } else {
                    format!("#define {key} {value}")
                });
                locations.push((name.to_string(), here));
            } else if op == "pragma" && jsre::trim(&arg) == "once" {
                blank(&mut output, &mut locations);
            } else {
                return Err(fail(&format!("지원하지 않는 전처리 지시문: #{op}")));
            }
        }
        if !conditions.is_empty() || in_comment {
            return Err(Stop::Plain(format!(
                "{name}: 닫히지 않은 조건부 전처리 또는 주석"
            )));
        }
        self.stack.pop();
        Ok(Chunk {
            text: output.join("\n"),
            locations,
        })
    }
}
fn arm_only(name: &str) -> bool {
    let base = base_name(name);
    let system = base.strip_suffix(".c").is_some_and(|stem| {
        stem == "syscalls"
            || stem == "sysmem"
            || stem
                .strip_prefix("system_stm32")
                .is_some_and(|rest| !rest.is_empty() && rest.chars().all(is_word))
    });
    name.starts_with("Drivers/")
        || name.starts_with("Middlewares/")
        || system
        || name.ends_with(".s")
        || name.ends_with(".ld")
}
/// The sources of a project by name, in the order the preprocessor goes through them: the checked files, main.c
/// (in the place of a file of that name), then the header texts the project does not hold itself.
fn sources(
    source: &str,
    files: &[Value],
    extra: &Map<String, Value>,
) -> Result<Map<String, Value>, String> {
    let path = jsre::re(SOURCE_PATH);
    let mut map = Map::new();
    let mut total = utf16_len(source);
    for file in files {
        let name = file.get("name").and_then(Value::as_str);
        if name.is_some_and(arm_only) {
            continue;
        }
        let text = file.get("text").and_then(Value::as_str);
        let (Some(name), Some(text)) = (name, text) else {
            return Err("소스 파일 이름이 중복되거나 올바르지 않습니다.".into());
        };
        let source_kind = name.ends_with(".c") || name.ends_with(".h");
        if !path.is_match(name) || !source_kind || map.contains_key(name) {
            return Err("소스 파일 이름이 중복되거나 올바르지 않습니다.".into());
        }
        total += utf16_len(text);
        if total > 300_000 {
            return Err("HAL 소스 전체는 300 KB 이하로 선택하세요.".into());
        }
        map.insert(name.to_string(), json!(text));
    }
    map.insert("main.c".into(), json!(source));
    // A project file of the same base name in any folder wins, as the compiler finds it first.
    let own: HashSet<String> = map.keys().map(|k| base_name(k).to_string()).collect();
    for (name, text) in extra {
        if !own.contains(base_name(name)) {
            map.insert(name.clone(), text.clone());
        }
    }
    Ok(map)
}
/// `prepareHalSource(source, files, options)`: the text and, for each of its lines, the file and line it came from.
pub fn prepare(
    source: &str,
    files: &[Value],
    headers: &HashSet<String>,
    defines: &[(String, String)],
    extra: &Map<String, Value>,
) -> Result<(String, Vec<(String, usize)>), Stop> {
    let map = sources(source, files, extra).map_err(Stop::Plain)?;
    let mut prep = Prep {
        map: &map,
        headers,
        definitions: defines.iter().cloned().collect(),
        macros: HashMap::new(),
        stack: Vec::new(),
        included: HashSet::new(),
    };
    let mut chunks = vec![prep.preprocess(source, "main.c")?];
    for (name, text) in &map {
        if name.ends_with(".c") && name != "main.c" {
            chunks.push(prep.preprocess(text.as_str().unwrap_or(""), name)?);
        }
    }
    let text = chunks
        .iter()
        .map(|c| c.text.as_str())
        .collect::<Vec<_>>()
        .join("\n");
    Ok((text, chunks.into_iter().flat_map(|c| c.locations).collect()))
}

// --------------------------------------------------------------------------------------------------- requests
fn failed(stop: Stop) -> Value {
    match stop {
        Stop::At(message, file, line) => {
            json!({"failed": {"message": message, "location": {"file": file, "line": line}}})
        }
        Stop::Plain(message) => json!({"failed": {"message": message, "location": null}}),
    }
}
pub const LIMITS: &str = "HAL 소스 크기 또는 파일 수 한도를 넘었습니다.";
/// `[source, files, options]`: `{text, sourceMap}` or `{failed}`.
pub fn call_prepare(args: &Value) -> Value {
    let (source, files) = (
        args.get(0).and_then(Value::as_str),
        args.get(1).and_then(Value::as_array),
    );
    let (Some(source), Some(files)) = (source, files) else {
        return failed(Stop::Plain(LIMITS.into()));
    };
    if utf16_len(source) > 300_000 || files.len() > MAX_SOURCE_FILES {
        return failed(Stop::Plain(LIMITS.into()));
    }
    let options = args.get(2).unwrap_or(&Value::Null);
    let headers: HashSet<String> = options["headers"]
        .as_array()
        .map(|list| {
            list.iter()
                .filter_map(Value::as_str)
                .map(String::from)
                .collect()
        })
        .unwrap_or_default();
    let defines: Vec<(String, String)> = options["defines"]
        .as_array()
        .map(|list| {
            list.iter()
                .map(|pair| {
                    let text = |i: usize| {
                        pair.get(i)
                            .and_then(Value::as_str)
                            .unwrap_or("")
                            .to_string()
                    };
                    (text(0), text(1))
                })
                .collect()
        })
        .unwrap_or_default();
    let extra = options["virtual"].as_object().cloned().unwrap_or_default();
    match prepare(source, files, &headers, &defines, &extra) {
        Ok((text, locations)) => {
            let map: Vec<Value> = locations
                .into_iter()
                .map(|(file, line)| json!({"file": file, "line": line}))
                .collect();
            json!({"text": text, "sourceMap": map})
        }
        Err(stop) => failed(stop),
    }
}
fn pairs(v: Option<&Value>) -> Vec<(String, &Value)> {
    v.and_then(Value::as_array)
        .map(|list| {
            list.iter()
                .filter_map(|pair| Some((pair.get(0)?.as_str()?.to_string(), pair.get(1)?)))
                .collect()
        })
        .unwrap_or_default()
}
/// `[text, [[name, value] …]]`: `{value}` or `{failed}`.
pub fn call_condition(args: &Value) -> Value {
    let defs: HashMap<String, String> = pairs(args.get(1))
        .into_iter()
        .map(|(k, v)| (k, v.as_str().unwrap_or("").to_string()))
        .collect();
    match eval_condition(args.get(0).and_then(Value::as_str).unwrap_or(""), &defs) {
        Ok(value) => json!({"value": value}),
        Err(message) => failed(Stop::Plain(message)),
    }
}
/// `[line, [[name, {params, body}] …]]`: `{text}` or `{failed}`.
pub fn call_expand(args: &Value) -> Value {
    let macros: HashMap<String, Macro> = pairs(args.get(1))
        .into_iter()
        .map(|(k, v)| {
            let params = v["params"]
                .as_array()
                .map(|p| {
                    p.iter()
                        .filter_map(Value::as_str)
                        .map(String::from)
                        .collect()
                })
                .unwrap_or_default();
            (
                k,
                Macro {
                    params,
                    body: v["body"].as_str().unwrap_or("").to_string(),
                },
            )
        })
        .collect();
    match expand_macros(args.get(0).and_then(Value::as_str).unwrap_or(""), &macros) {
        Ok(text) => json!({"text": text}),
        Err(message) => failed(Stop::Plain(message)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn defs(pairs: &[(&str, &str)]) -> HashMap<String, String> {
        pairs
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect()
    }
    #[test]
    fn a_condition_reads_macros_numbers_and_defined() {
        let d = defs(&[("MODE", "2"), ("EMPTY", ""), ("WIDE", "(MODE << 4)")]);
        for (text, want) in [
            ("MODE == 2", true),
            ("defined(MODE) && !defined NOPE", true),
            ("EMPTY", true),
            ("UNKNOWN", false),
            ("WIDE == 0x20", true),
            ("MODE > 1 ? 0 : 1", false),
            ("~0 == -1", true),
            ("7 / 2 == 3 && 7 % 2 == 1", true),
            ("10UL >= 10", true),
        ] {
            assert_eq!(eval_condition(text, &d), Ok(want), "{text}");
        }
        for text in ["MODE ==", "(1", "1 / 0", "\"text\"", "MODE @ 2", "defined"] {
            assert_eq!(eval_condition(text, &d), Err(BAD.to_string()), "{text}");
        }
    }
    #[test]
    fn a_function_like_macro_is_pasted_with_its_arguments() {
        let mut macros = HashMap::new();
        let mut add = |name: &str, params: &[&str], body: &str| {
            macros.insert(
                name.to_string(),
                Macro {
                    params: params.iter().map(|p| p.to_string()).collect(),
                    body: body.to_string(),
                },
            );
        };
        add("ADD", &["a", "b"], "a + sizeof(b)");
        add("S", &["x"], "do { f(x); } while (0)");
        add("LOOP", &["a"], "LOOP(a)");
        let expand = |line: &str| expand_macros(line, &macros);
        assert_eq!(
            expand("y = ADD(f(1, 2), \"a,b\") + ADD2;").unwrap(),
            "y = (f(1, 2) + sizeof(\"a,b\")) + ADD2;"
        );
        assert_eq!(
            expand("s.ADD(1, 2); S(3);").unwrap(),
            "s.ADD(1, 2); do { f(3); } while (0);"
        );
        assert_eq!(
            expand("ADD(1)").unwrap_err(),
            "매크로 ADD의 인자는 2개입니다."
        );
        assert_eq!(
            expand("LOOP(1)").unwrap_err(),
            "매크로가 자기 자신을 반복해서 부릅니다."
        );
    }
    #[test]
    fn sources_become_one_text_with_the_place_of_every_line() {
        let files = [
            json!({"name": "app.h", "text": "#pragma once\n#define N 3 /* count */\nint f(void);"}),
        ];
        let headers: HashSet<String> = ["stdint.h".to_string()].into_iter().collect();
        let source = "#include <stdint.h>\n#include \"app.h\"\n#include \"app.h\"\n#if N > 2\nint x = N; // yes\n#else\nint x = 0;\n#endif";
        let Ok((text, map)) = prepare(source, &files, &headers, &[], &Map::new()) else {
            panic!("refused");
        };
        assert_eq!(text, "\n\n#define N 3\nint f(void);\n\n\nint x = N; \n\n\n");
        assert_eq!(map.len(), text.split('\n').count());
        assert_eq!(map[2], ("app.h".to_string(), 2));
        assert_eq!(map[6], ("main.c".to_string(), 5));
        let Err(Stop::At(message, file, line)) =
            prepare("\n#include \"nope.h\"", &[], &headers, &[], &Map::new())
        else {
            panic!("no error");
        };
        assert_eq!(
            (message.as_str(), file.as_str(), line),
            (
                "main.c:2: 지원하지 않거나 선택하지 않은 헤더: nope.h",
                "main.c",
                2
            )
        );
    }
}
