//! Small things every module uses: the calls into `stm-core`, JSON text as JavaScript writes it, hashes and paths.

use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;
use std::time::{SystemTime, UNIX_EPOCH};

pub type R<T> = Result<T, String>;

/// What stands for `undefined` and the numbers JSON has no form for (`src/rust-core.js` `sealed`).
const NF: &str = "\u{1}nf";

fn opened(value: Value) -> Value {
    match value {
        Value::Array(items) => Value::Array(items.into_iter().map(opened).collect()),
        Value::Object(map) if map.contains_key(NF) => Value::Null,
        Value::Object(map) => Value::Object(
            map.into_iter()
                .filter(|(_, v)| v.get(NF).is_none_or(|kind| kind != "undefined"))
                .map(|(key, v)| (key, opened(v)))
                .collect(),
        ),
        other => other,
    }
}
/// A function of `stm-core` by name with its arguments in order (`rustFn`, `rustExact` of `src/rust-core.js`).
pub fn core(name: &str, args: Value) -> R<Value> {
    let answer: Value = serde_json::from_str(&stm_core::call(
        &json!({"fn": name, "args": args}).to_string(),
    ))
    .map_err(|e| e.to_string())?;
    match answer {
        Value::Object(mut map) => match map.shift_remove("error") {
            Some(error) => Err(text_of(&error)),
            None => Ok(opened(map.shift_remove("ok").unwrap_or(Value::Null))),
        },
        _ => Err("stm-core: no answer".into()),
    }
}
/// A board of the catalog (`getBoard` of src/boards.js).
pub fn board(id: &str) -> Option<&'static Value> {
    static TABLES: LazyLock<Value> =
        LazyLock::new(|| core("board_tables", json!([])).unwrap_or_default());
    list(&TABLES, "BOARD_CATALOG")
        .iter()
        .find(|b| b["id"] == id)
}
/// The board of a project: projects saved before board selection are for the NUCLEO-F446RE.
pub fn project_board(project: &Value) -> Option<&'static Value> {
    board(project["boardId"].as_str().unwrap_or("nucleo-f446re"))
}
pub fn text_of(value: &Value) -> String {
    value.as_str().map_or_else(|| value.to_string(), Into::into)
}
/// The text of a field, or an empty one.
pub fn field<'a>(value: &'a Value, key: &str) -> &'a str {
    value.get(key).and_then(Value::as_str).unwrap_or("")
}
pub fn list<'a>(value: &'a Value, key: &str) -> &'a [Value] {
    value
        .get(key)
        .and_then(Value::as_array)
        .map_or(&[], Vec::as_slice)
}

fn write_json(out: &mut String, value: &Value, indent: usize, depth: usize) {
    let line = |out: &mut String, depth: usize| {
        if indent > 0 {
            out.push('\n');
            out.extend(std::iter::repeat_n(' ', indent * depth));
        }
    };
    match value {
        Value::Number(n) if n.is_f64() => {
            out.push_str(&stm_core::jsval::js_number(n.as_f64().unwrap_or(0.0)));
        }
        Value::Array(items) if !items.is_empty() => {
            out.push('[');
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                line(out, depth + 1);
                write_json(out, item, indent, depth + 1);
            }
            line(out, depth);
            out.push(']');
        }
        Value::Object(map) if !map.is_empty() => {
            out.push('{');
            for (i, (key, item)) in map.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                line(out, depth + 1);
                out.push_str(&Value::String(key.clone()).to_string());
                out.push_str(if indent > 0 { ": " } else { ":" });
                write_json(out, item, indent, depth + 1);
            }
            line(out, depth);
            out.push('}');
        }
        other => out.push_str(&other.to_string()),
    }
}
/// `JSON.stringify(value, null, indent)`: a whole number has no `.0`.
pub fn js_json(value: &Value, indent: usize) -> String {
    let mut out = String::new();
    write_json(&mut out, value, indent, 0);
    out
}

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut out, b| {
        let _ = write!(out, "{b:02x}");
        out
    })
}
pub fn sha256(data: impl AsRef<[u8]>) -> String {
    hex(&Sha256::digest(data))
}
pub fn uuid() -> String {
    uuid::Uuid::new_v4().to_string()
}

pub fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as i64)
}
/// `new Date(ms).toISOString()`.
pub fn iso(ms: i64) -> String {
    let (days, of_day) = (ms.div_euclid(86_400_000), ms.rem_euclid(86_400_000));
    // The civil date of a day count (the year starts in March).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let (day, month) = (
        doy - (153 * mp + 2) / 5 + 1,
        if mp < 10 { mp + 3 } else { mp - 9 },
    );
    let year = yoe + era * 400 + i64::from(month <= 2);
    let (h, m, s) = (of_day / 3_600_000, of_day / 60_000 % 60, of_day / 1000 % 60);
    format!(
        "{year:04}-{month:02}-{day:02}T{h:02}:{m:02}:{s:02}.{:03}Z",
        of_day % 1000
    )
}

/// `path.join(base, relative)`: the separators of this system throughout.
pub fn join(base: impl AsRef<Path>, relative: &str) -> PathBuf {
    let mut out = base.as_ref().to_path_buf();
    out.extend(relative.split(['/', '\\']).filter(|part| !part.is_empty()));
    out
}
pub fn show(path: impl AsRef<Path>) -> String {
    path.as_ref().to_string_lossy().into_owned()
}
/// `path.basename` of a path written with either separator.
pub fn basename(path: &str) -> &str {
    path.trim_end_matches(['/', '\\'])
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or("")
}
pub fn env(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|v| !v.is_empty())
}
pub fn home() -> PathBuf {
    std::env::home_dir().unwrap_or_else(|| PathBuf::from("C:\\"))
}
pub fn is_ascii(text: &str) -> bool {
    text.is_ascii()
}
/// The last `limit` characters of a log, cut at a character.
pub fn tail(text: &mut String, limit: usize) {
    if text.len() > limit {
        let mut from = text.len() - limit;
        while !text.is_char_boundary(from) {
            from += 1;
        }
        text.drain(..from);
    }
}
pub fn last(text: &str, limit: usize) -> &str {
    let mut from = text.len().saturating_sub(limit);
    while !text.is_char_boundary(from) {
        from += 1;
    }
    &text[from..]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_is_written_as_javascript_writes_it() {
        let value = json!({"a": 1.0, "b": [], "c": {"d": [1, 2.5, "가\n"]}, "e": {}});
        assert_eq!(
            js_json(&value, 0),
            r#"{"a":1,"b":[],"c":{"d":[1,2.5,"가\n"]},"e":{}}"#
        );
        assert_eq!(
            js_json(&json!({"a": [1.0], "b": {}}), 2),
            "{\n  \"a\": [\n    1\n  ],\n  \"b\": {}\n}"
        );
    }

    #[test]
    fn times_are_iso() {
        assert_eq!(iso(0), "1970-01-01T00:00:00.000Z");
        assert_eq!(iso(1_000_000), "1970-01-01T00:16:40.000Z");
        assert_eq!(iso(1_798_416_000_123), "2026-12-28T00:00:00.123Z");
        assert_eq!(iso(951_782_400_000), "2000-02-29T00:00:00.000Z");
    }
}
