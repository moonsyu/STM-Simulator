//! Small readers of a setting: whole numbers, choices, names and channel numbers.

use super::*;

/// `Number.isInteger(v)`.
pub(super) fn int(v: &Value) -> Option<f64> {
    v.as_f64().filter(|x| x.is_finite() && x.fract() == 0.0)
}
pub(super) fn int_in(v: &Value, low: f64, high: f64) -> bool {
    int(v).is_some_and(|x| x >= low && x <= high)
}
/// `p[key] ?? default`.
pub(crate) fn or(p: &Value, key: &str, default: Value) -> Value {
    match p.get(key) {
        Some(v) if !v.is_null() => v.clone(),
        _ => default,
    }
}
pub(super) fn is_one_of(v: &Value, list: &[&str]) -> bool {
    v.as_str().is_some_and(|s| list.contains(&s))
}
pub(super) fn is_number_of(v: &Value, list: &[f64]) -> bool {
    v.as_f64().is_some_and(|x| list.contains(&x))
}
pub(super) fn c_name(s: &str) -> bool {
    let b = s.as_bytes();
    !b.is_empty()
        && b.len() <= 41
        && (b[0].is_ascii_alphabetic() || b[0] == b'_')
        && b.iter().all(|c| c.is_ascii_alphanumeric() || *c == b'_')
}
/// `PREFIX` and one digit: the digit (`/^GPT(\d)$/`).
pub(super) fn channel_of(id: &str, prefix: &str) -> Option<u32> {
    let rest = id.strip_prefix(prefix)?;
    (rest.len() == 1)
        .then(|| rest.chars().next().and_then(|c| c.to_digit(10)))
        .flatten()
}
/// `PREFIX` and digits (`/^TRANSFER\d+$/`): the digits.
pub(super) fn digits_after<'a>(id: &'a str, prefix: &str) -> Option<&'a str> {
    id.strip_prefix(prefix)
        .filter(|rest| !rest.is_empty() && rest.bytes().all(|b| b.is_ascii_digit()))
}
pub(super) const BROKEN: &str = "Cannot read properties of undefined";
