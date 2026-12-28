//! What the debugger and the variable graph read of a program that stands still: its variables as text, a watch
//! expression, a variable as one number (`src/debug-tools.js` before the move, feature 62 stage 7).
//!
//! A watch expression only reads: names, operators, `[]`, `.`, `->` and casts. Its tree is made once for a text and
//! kept (it does not depend on the program), and running it leaves the counts of the run as they were.

use super::exec::{self, scope_list};
use super::tree::{self, Node};
use super::{abi, fail, Fault, Machine, Pointer, Scope, ScopeList, Value, R};
use crate::cparse;
use serde_json::Value as Json;
use std::cell::RefCell;
use std::rc::Rc;
use std::task::{Context, Poll};

/// The tree of an expression, or why it is not one.
type Parsed = Result<Rc<Node>, String>;
thread_local! {
    static PARSED: RefCell<Vec<(String, Parsed)>> = const { RefCell::new(Vec::new()) };
}
const SHOWN: usize = 16;

/// `text.trim()` leaves nothing.
fn blank(text: &str) -> bool {
    text.chars()
        .all(|c| (c.is_whitespace() && c != '\u{85}') || c == '\u{feff}')
}
fn reads_only(node: &Json) -> bool {
    const KINDS: [&str; 8] = [
        "literal",
        "name",
        "binary",
        "unary",
        "index",
        "member",
        "conditional",
        "cast",
    ];
    let word = |key: &str| node.get(key).and_then(Json::as_str).unwrap_or("");
    let Some(fields) = node.as_object() else {
        return false;
    };
    KINDS.contains(&word("type"))
        && !["++", "--"].contains(&word("op"))
        && fields
            .iter()
            .filter(|(key, v)| *key != "loc" && (v.is_object() || v.is_array()))
            .all(|(_, v)| reads_only(v))
}
fn parse(text: &str) -> Parsed {
    if blank(text) || text.encode_utf16().count() > 250 {
        return Err("감시식은 1~250자로 입력하세요.".into());
    }
    let made = cparse::call(&serde_json::json!([format!("void loop(){{ {text}; }}"), {}]));
    if let Some(message) = made.pointer("/failed/message").and_then(Json::as_str) {
        return Err(message.to_string());
    }
    let body = made
        .pointer("/program/functions/loop/body/body")
        .and_then(Json::as_array);
    let only = body.filter(|b| b.len() == 1).map(|b| &b[0]);
    let Some(expression) = only.filter(|s| s["type"] == "expression") else {
        return Err("값을 읽는 표현식만 사용할 수 있습니다.".into());
    };
    if !reads_only(&expression["expr"]) {
        return Err("감시식에서 대입·함수 호출은 사용할 수 없습니다.".into());
    }
    Ok(tree::node(&expression["expr"]))
}
fn expression(text: &str) -> R<Rc<Node>> {
    let known = PARSED.with(|p| {
        let p = p.borrow();
        p.iter().find(|(t, _)| t == text).map(|(_, n)| n.clone())
    });
    known
        .unwrap_or_else(|| {
            let made = parse(text);
            PARSED.with(|p| {
                let mut p = p.borrow_mut();
                if p.len() > 200 {
                    p.clear();
                }
                p.push((text.to_string(), made.clone()));
            });
            made
        })
        .map_err(Fault::Error)
}
/// The value of an expression in `scopes` (None: where the program is), without changing the run.
fn evaluate(m: &Rc<Machine>, node: &Rc<Node>, scopes: Option<Rc<ScopeList>>) -> R<Value> {
    let (steps, allocations) = (m.steps.get(), m.allocations.get());
    let saved = scopes.map(|s| m.scopes.replace(s));
    let waker = abi::waker();
    let mut run = exec::evaluate(m, node);
    let value = match run.as_mut().poll(&mut Context::from_waker(&waker)) {
        Poll::Ready(value) => value,
        Poll::Pending => {
            m.request.borrow_mut().take();
            fail("평가를 완료할 수 없습니다.")
        }
    };
    drop(run);
    if let Some(scopes) = saved {
        *m.scopes.borrow_mut() = scopes;
    }
    m.steps.set(steps);
    m.allocations.set(allocations);
    value
}
/// The scopes of frame `index` (0: the innermost call, as the call stack lists them); None for the innermost.
fn frame_scopes(m: &Machine, index: usize) -> Option<Rc<ScopeList>> {
    if index == 0 {
        return None;
    }
    let frames = m.frames.borrow();
    let at = frames.len().checked_sub(index + 1)?;
    Some(frames[at].scopes.clone())
}

/// The arrays and structures a value is in, by address: one inside itself is not shown again.
type Seen = Vec<*const ()>;
fn shown(m: &Machine, value: &Value, depth: u32, seen: &mut Seen) -> R<String> {
    let first = |seen: &mut Seen, at: *const ()| {
        let new = depth <= 3 && !seen.contains(&at);
        if new {
            seen.push(at);
        }
        new
    };
    let more = |n: usize| if n > SHOWN { ", …" } else { "" };
    Ok(match value {
        Value::Str(s) => serde_json::to_string(&**s).unwrap_or_default(),
        Value::Undefined | Value::Null | Value::Bool(_) | Value::Num(_) => value.text(),
        Value::Array(a) => {
            if !first(seen, Rc::as_ptr(a).cast()) {
                return Ok("…".into());
            }
            let cells: Vec<_> = a.cells.borrow().iter().take(SHOWN).cloned().collect();
            let mut parts = Vec::new();
            for cell in cells {
                let inner = kept(m, &cell)?;
                parts.push(shown(m, &inner, depth + 1, &mut seen.clone())?);
            }
            format!("[{}{}]", parts.join(", "), more(a.len()))
        }
        Value::Struct(s) => {
            if !first(seen, Rc::as_ptr(s).cast()) {
                return Ok("…".into());
            }
            let mut parts = Vec::new();
            for (name, cell) in s.fields.iter().take(SHOWN) {
                let inner = kept(m, cell)?;
                let text = shown(m, &inner, depth + 1, &mut seen.clone())?;
                parts.push(format!("{name}: {text}"));
            }
            format!("{{{}{}}}", parts.join(", "), more(s.fields.len()))
        }
        Value::Pointer(p) if depth <= 3 => match target(p) {
            Some(cell) if cell.dead() => "[수명이 끝난 포인터]".into(),
            Some(cell) => {
                let inner = kept(m, &cell)?;
                format!("→ {}", shown(m, &inner, depth + 1, seen)?)
            }
            None => "[범위 끝 포인터]".into(),
        },
        _ if depth > 3 => "…".into(),
        Value::Func(name) | Value::Library(name) => name.to_string(),
        Value::Device(d) => d.name.to_string(),
        Value::Init(_) => "initializer".into(),
        Value::Designated(_) => "designated".into(),
        // Something only the JavaScript side knows: its name there.
        _ => abi::host_fn(m, "describe", std::slice::from_ref(value))?.text(),
    })
}
fn target(p: &Pointer) -> Option<super::CellRef> {
    let index = (p.index >= 0.0 && p.index.fract() == 0.0).then_some(p.index as usize);
    p.array
        .as_ref()
        .zip(index)
        .and_then(|(a, i)| a.at(i))
        .or_else(|| p.cell.clone())
}
/// The value a cell keeps, whether or not its scope still lives.
fn kept(m: &Machine, cell: &super::CellRef) -> R<Value> {
    if cell.host.get() != 0 {
        return abi::host_cell_get(m, cell);
    }
    Ok(cell.value.borrow().clone())
}
fn display(m: &Machine, value: &Value) -> R<String> {
    shown(m, value, 0, &mut Vec::new())
}
/// Name, type and value of every cell of the scopes (an inner one hides an outer one of its name).
fn rows(m: &Machine, scopes: &[Rc<Scope>], wanted: impl Fn(&str) -> bool) -> R<Vec<Value>> {
    let mut found: Vec<(Rc<str>, super::CellRef)> = Vec::new();
    for scope in scopes {
        for (name, cell) in scope.cells.borrow().iter().filter(|(n, _)| wanted(n)) {
            match found.iter_mut().find(|(n, _)| n == name) {
                Some(slot) => slot.1 = cell.clone(),
                None => found.push((name.clone(), cell.clone())),
            }
        }
    }
    let mut out = vec![Value::Num(found.len() as f64)];
    for (name, cell) in found {
        let value = display(m, &kept(m, &cell)?)?;
        let ty = cell.ty().unwrap_or_else(|| Rc::from(""));
        out.extend([Value::Str(name), Value::Str(ty), Value::Str(value.into())]);
    }
    Ok(out)
}
/// The variables at a frame: the locals, then the globals of the project's sources, each as a count and
/// (name, type, value) for every one.
pub fn variables(m: &Machine, frame: usize) -> R<Vec<Value>> {
    let scopes = frame_scopes(m, frame).unwrap_or_else(|| m.scopes.borrow().clone());
    let locals: Vec<Rc<Scope>> = scopes.borrow().iter().skip(1).cloned().collect();
    let declared: std::collections::HashSet<Rc<str>> = m
        .program
        .globals
        .iter()
        .flat_map(|s| s.declarations.iter().map(|d| d.name.clone()))
        .filter(|n| !m.program.hidden.contains(n))
        .collect();
    let mut out = rows(m, &locals, |_| true)?;
    out.extend(rows(m, &[m.global_scope()], |n| declared.contains(n))?);
    Ok(out)
}
/// A watch expression at a frame, as text.
pub fn watch(m: &Rc<Machine>, text: &str, frame: usize) -> R<String> {
    let node = expression(text)?;
    let value = evaluate(m, &node, frame_scopes(m, frame))?;
    display(m, &value)
}
/// A global (or an expression of globals) as one number, read in the global scope wherever the program is.
pub fn plotted(m: &Rc<Machine>, text: &str) -> R<f64> {
    let node = expression(text)?;
    let value = evaluate(m, &node, Some(scope_list(vec![m.global_scope()])))?;
    match value {
        Value::Num(n) if n.is_finite() => Ok(n),
        Value::Bool(b) => Ok(f64::from(b)),
        _ => fail("숫자 하나로 읽을 수 없는 값입니다(배열·구조체는 [0]·.멤버로 고르세요)."),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_watch_expression_only_reads() {
        for text in ["a", "a[1]+2", "p->x", "(uint8_t)a", "a?b:-c", "*p"] {
            assert!(parse(text).is_ok(), "{text}: {:?}", parse(text).err());
        }
        for text in ["a=1", "a++", "--a", "f(1)", "1; a", "", "  "] {
            assert!(parse(text).is_err(), "{text}");
        }
        assert!(parse(&"x".repeat(251)).is_err());
    }
}
