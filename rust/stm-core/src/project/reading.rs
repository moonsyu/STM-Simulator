//! Readers of a project as JavaScript sees its values.

use super::*;

pub(crate) fn undefined() -> Value {
    json!({NF: "undefined"})
}
/// `v[key]`: none when the property is missing or `undefined` (and for a value that has no properties).
pub(crate) fn get<'a>(v: &'a Value, key: &str) -> Option<&'a Value> {
    there(v.get(key))
}
/// The value itself, `undefined` kept.
pub(crate) fn raw(v: Option<&Value>) -> Value {
    v.cloned().unwrap_or_else(undefined)
}
pub(crate) fn text(v: Option<&Value>) -> Option<&str> {
    v.and_then(Value::as_str)
}
/// `Number.isFinite(v)`.
pub(super) fn finite(v: Option<&Value>) -> Option<f64> {
    v.and_then(num).filter(|n| n.is_finite())
}
/// `Number.isInteger(v)`.
pub(super) fn integer(v: Option<&Value>) -> Option<f64> {
    finite(v).filter(|n| n.fract() == 0.0)
}
/// `typeof v === 'object'` of a value that is not null: an object or a list (a number that came as a marker is not).
pub(super) fn is_object(v: &Value) -> bool {
    there(Some(v)).is_some() && ((v.is_object() && num(v).is_none()) || v.is_array())
}
/// An object that is not a list.
pub(super) fn plain(v: Option<&Value>) -> Option<&Map<String, Value>> {
    there(v)
        .filter(|x| num(x).is_none())
        .and_then(Value::as_object)
}
/// `text.length`: UTF-16 code units.
pub(crate) fn units(s: &str) -> usize {
    if s.is_ascii() {
        s.len()
    } else {
        s.encode_utf16().count()
    }
}
/// `a === b` of two values of a project: lists and objects are never the same one.
pub(super) fn same(a: Option<&Value>, b: Option<&Value>) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(x), Some(y)) => match (x, y) {
            (Value::Number(_), Value::Number(_)) => x.as_f64() == y.as_f64(),
            (Value::Object(_) | Value::Array(_), _) => false,
            _ => x == y,
        },
        _ => false,
    }
}
/// `Object.entries(v)` of an object or a list.
pub(crate) fn entries(v: &Value) -> Vec<(String, &Value)> {
    match v {
        Value::Object(o) => o.iter().map(|(k, x)| (k.clone(), x)).collect(),
        Value::Array(items) => items
            .iter()
            .enumerate()
            .map(|(i, x)| (i.to_string(), x))
            .collect(),
        _ => Vec::new(),
    }
}
/// The value as `JSON.stringify` carries it: without the properties that are `undefined`, null for what is not a
/// number (the functions that were called with plain JSON before get it so).
pub(crate) fn as_json(v: &Value) -> Value {
    if there(Some(v)).is_none() {
        return Value::Null;
    }
    match v {
        Value::Object(_) if num(v).is_some() => Value::Null,
        Value::Object(o) => Value::Object(
            o.iter()
                .filter(|(_, x)| there(Some(x)).is_some())
                .map(|(k, x)| (k.clone(), as_json(x)))
                .collect(),
        ),
        Value::Array(items) => Value::Array(items.iter().map(as_json).collect()),
        other => other.clone(),
    }
}
pub(super) fn safe(s: &str) -> bool {
    (1..=64).contains(&s.len())
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}
/// An id of a part, a wire or a Docs binding: 1 – 64 letters, digits, `_` and `-`.
pub(super) fn safe_id(v: Option<&Value>) -> bool {
    text(v).is_some_and(safe)
}
pub(super) fn fail<T>(message: impl Into<String>) -> R<T> {
    Err(message.into())
}
