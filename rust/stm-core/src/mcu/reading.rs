//! Readers of the settings of a project.

use super::*;

/// A JSON number that is a whole one (`Number.isInteger`).
pub(super) fn integer(value: Option<&Value>) -> Option<f64> {
    value
        .and_then(Value::as_f64)
        .filter(|v| v.is_finite() && v.fract() == 0.0)
}
/// `value ?? default`: the value unless it is missing or null.
pub(super) fn or<'a>(value: Option<&'a Value>, default: &'a Value) -> &'a Value {
    match value {
        Some(v) if !v.is_null() => v,
        _ => default,
    }
}
pub(super) fn present(value: Option<&Value>) -> Option<&Value> {
    value.filter(|v| !v.is_null())
}
pub(super) fn object<'a>(value: Option<&'a Value>, key: &str) -> Option<&'a Value> {
    value.and_then(|v| v.get(key))
}
pub(super) fn text(value: &Value, key: &str) -> String {
    value
        .get(key)
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string()
}
pub(super) fn function_of(pin: &Value) -> &str {
    pin.get("function").and_then(Value::as_str).unwrap_or("")
}
pub(super) fn pins_of(config: &Value) -> impl Iterator<Item = (&String, &Value)> {
    config
        .get("pins")
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
}
/// `{key: [raw, fallback]}` under this key stands for a number the caller reads from a .ioc value with its own
/// reader (which notes unreadable values): `src/rust-core.js` `withNumbers` puts the number in its place.
pub const NUMBER: &str = "\u{1}number";
pub(super) fn ioc_number(values: &Value, key: &str, fallback: i64) -> Value {
    json!({ NUMBER: [values.get(key).cloned().unwrap_or(Value::Null), fallback] })
}
pub(super) fn ioc_text<'a>(values: &'a Value, key: &str) -> &'a str {
    values.get(key).and_then(Value::as_str).unwrap_or("")
}
