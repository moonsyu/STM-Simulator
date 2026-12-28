//! Values as JavaScript sees them: what is true, how a number prints, reads and rounds, and the numbers JSON cannot
//! carry. One place for the whole crate, because the moved code has to answer as the JavaScript did.

use crate::jsre::trim;
use serde_json::{json, Value};

/// A number JSON cannot carry (NaN, the infinities) and `undefined` as an argument travel as `{"\u{1}nf": "NaN"}`
/// (`src/rust-core.js` `exact`), so a setting that is not a number is refused with the same message as before.
pub const NF: &str = "\u{1}nf";
pub fn marker(v: &Value) -> Option<&str> {
    v.as_object()
        .filter(|o| o.len() == 1)
        .and_then(|o| o.get(NF))
        .and_then(Value::as_str)
}
/// `typeof v === 'number'`: the number.
pub fn num(v: &Value) -> Option<f64> {
    match marker(v) {
        Some("NaN") => Some(f64::NAN),
        Some("Infinity") => Some(f64::INFINITY),
        Some("-Infinity") => Some(f64::NEG_INFINITY),
        Some(_) => None,
        None => v.as_f64(),
    }
}
/// Whether JavaScript takes the value as true (a NaN or an `undefined` that came as a marker is not).
pub fn truthy(v: &Value) -> bool {
    match marker(v) {
        Some("Infinity" | "-Infinity") => true,
        Some(_) => false,
        None => js_truthy(v),
    }
}
/// The value as JSON would have carried it: without the properties that are `undefined`.
pub fn without_undefined(v: &Value) -> Value {
    match v {
        Value::Object(o) if marker(v).is_none() => Value::Object(
            o.iter()
                .filter(|(_, x)| marker(x) != Some("undefined"))
                .map(|(k, x)| (k.clone(), without_undefined(x)))
                .collect(),
        ),
        Value::Array(items) => Value::Array(items.iter().map(without_undefined).collect()),
        other => other.clone(),
    }
}
/// A number for the answer: one JSON cannot carry goes as the marker.
pub fn out(v: f64) -> Value {
    if v.is_nan() {
        json!({NF: "NaN"})
    } else if v.is_infinite() {
        json!({NF: if v > 0.0 { "Infinity" } else { "-Infinity" }})
    } else {
        number(v)
    }
}
/// An argument or a property that is there (`undefined` is not).
pub fn there(v: Option<&Value>) -> Option<&Value> {
    v.filter(|x| marker(x) != Some("undefined"))
}
/// `${v}`.
pub fn show(v: Option<&Value>) -> String {
    match there(v) {
        None => "undefined".into(),
        Some(x) => match num(x) {
            Some(n) => js_number(n),
            None => js_display(Some(x)),
        },
    }
}
/// `Number(v)`: what arithmetic makes of a value.
pub fn to_num(v: Option<&Value>) -> f64 {
    match there(v) {
        None => f64::NAN,
        Some(x) => match x {
            Value::Null => 0.0,
            Value::Bool(b) => f64::from(u8::from(*b)),
            Value::String(s) => js_to_number(s),
            Value::Array(items) => match items.len() {
                0 => 0.0,
                1 => js_to_number(&js_display(Some(x))),
                _ => f64::NAN,
            },
            _ => num(x).unwrap_or(f64::NAN),
        },
    }
}
/// `Math.round`: halves go up.
pub fn js_round(v: f64) -> f64 {
    if v.fract() == -0.5 {
        v.ceil()
    } else {
        v.round()
    }
}
/// `+v.toFixed(3)` printed: three decimals, halves up, without trailing zeros.
pub fn fixed3(v: f64) -> String {
    js_number(to_fixed3(v).parse::<f64>().unwrap_or(f64::NAN))
}
/// `v.toFixed(3)`: three decimals, halves up.
pub fn to_fixed3(v: f64) -> String {
    if !v.is_finite() {
        return js_number(v);
    }
    // A double is exactly half-way between two thousandths only when it is an odd number of sixteenths.
    let sixteenths = v * 16.0;
    if sixteenths.fract() == 0.0 && (sixteenths.abs() % 2.0) == 1.0 {
        format!("{:.3}", ((v * 1000.0).floor() + 1.0) / 1000.0)
    } else {
        format!("{v:.3}")
    }
}
/// A JSON value as a JavaScript template prints it (`${value}`); a missing one prints `undefined`.
pub fn js_display(value: Option<&Value>) -> String {
    match value {
        None => "undefined".into(),
        Some(Value::Null) => "null".into(),
        Some(Value::Bool(b)) => b.to_string(),
        Some(Value::String(s)) => s.clone(),
        Some(Value::Number(n)) => js_number(n.as_f64().unwrap_or(f64::NAN)),
        Some(Value::Array(items)) => items
            .iter()
            .map(|item| {
                if item.is_null() {
                    String::new()
                } else {
                    js_display(Some(item))
                }
            })
            .collect::<Vec<_>>()
            .join(","),
        Some(Value::Object(_)) => "[object Object]".into(),
    }
}
/// A number as JavaScript prints it (`Number::toString`): the shortest digits that read back as the same number,
/// written out for exponents from -7 to 20 and with `e` beyond.
pub fn js_number(v: f64) -> String {
    if v.is_nan() {
        return "NaN".into();
    }
    if v.is_infinite() {
        return if v > 0.0 { "Infinity" } else { "-Infinity" }.into();
    }
    if v == 0.0 {
        return "0".into();
    }
    // Rust's `{:e}` gives those shortest digits: "d.ddde-7".
    let text = format!("{:e}", v.abs());
    let (mantissa, exponent) = text.split_once('e').unwrap_or((&text, "0"));
    let digits: String = mantissa.chars().filter(char::is_ascii_digit).collect();
    let point = exponent.parse::<i32>().unwrap_or(0) + 1;
    let count = digits.len() as i32;
    let body = if count <= point && point <= 21 {
        format!("{digits}{}", "0".repeat((point - count) as usize))
    } else if 0 < point && point <= 21 {
        format!(
            "{}.{}",
            &digits[..point as usize],
            &digits[point as usize..]
        )
    } else if -6 < point && point <= 0 {
        format!("0.{}{digits}", "0".repeat((-point) as usize))
    } else {
        let e = point - 1;
        let sign = if e < 0 { "-" } else { "+" };
        if count == 1 {
            format!("{digits}e{sign}{}", e.abs())
        } else {
            format!("{}.{}e{sign}{}", &digits[..1], &digits[1..], e.abs())
        }
    };
    if v < 0.0 {
        format!("-{body}")
    } else {
        body
    }
}
/// A number as JSON: a whole one without a fraction; NaN and the infinities become null.
pub fn number(v: f64) -> Value {
    if v.is_finite() && v.fract() == 0.0 && v.abs() < 9e15 {
        json!(v as i64)
    } else {
        json!(v)
    }
}
/// JavaScript's truthiness of a JSON value.
pub fn js_truthy(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().is_some_and(|v| v != 0.0 && !v.is_nan()),
        Value::String(s) => !s.is_empty(),
        _ => true,
    }
}
/// `Number(text)`: 0 for nothing but white space, NaN for what is no number.
pub fn js_to_number(text: &str) -> f64 {
    let t = trim(text);
    if t.is_empty() {
        return 0.0;
    }
    for (prefix, radix) in [("0x", 16), ("0o", 8), ("0b", 2)] {
        if let Some(digits) = t
            .get(..2)
            .filter(|p| p.eq_ignore_ascii_case(prefix))
            .map(|_| &t[2..])
        {
            return digits
                .chars()
                .try_fold(0.0, |v, c| {
                    Some(v * f64::from(radix) + f64::from(c.to_digit(radix)?))
                })
                .filter(|_| !digits.is_empty())
                .unwrap_or(f64::NAN);
        }
    }
    match t.strip_prefix(['+', '-']).unwrap_or(t) {
        "Infinity" => {
            if t.starts_with('-') {
                f64::NEG_INFINITY
            } else {
                f64::INFINITY
            }
        }
        // Rust also reads `inf` and `nan`.
        n if n.starts_with(|c: char| c.is_ascii_digit() || c == '.') => {
            t.parse().unwrap_or(f64::NAN)
        }
        _ => f64::NAN,
    }
}
/// `Math.min` / `Math.max` of two numbers: NaN when either is.
pub fn js_min(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else {
        a.min(b)
    }
}
pub fn js_max(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else {
        a.max(b)
    }
}
