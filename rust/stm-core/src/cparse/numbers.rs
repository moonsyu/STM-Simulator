//! The C number types: conversions, arithmetic and the constants of a source.

pub fn is_float(t: &str) -> bool {
    t == "float" || t == "double"
}
pub fn is_unsigned(t: &str) -> bool {
    matches!(t, "uint32_t" | "unsigned" | "size_t")
}
pub fn promote(t: &str) -> &str {
    if is_float(t) {
        t
    } else if is_unsigned(t) {
        "uint32_t"
    } else {
        "int"
    }
}
pub fn common_type<'a>(a: &'a str, b: &'a str) -> &'a str {
    let (a, b) = (promote(a), promote(b));
    if a == "double" || b == "double" {
        "double"
    } else if a == "float" || b == "float" {
        "float"
    } else if is_unsigned(a) || is_unsigned(b) {
        "uint32_t"
    } else {
        "int"
    }
}
/// `ToInt32`.
pub fn to_int32(v: f64) -> i32 {
    if !v.is_finite() {
        return 0;
    }
    (v.trunc().rem_euclid(4_294_967_296.0)) as u32 as i32
}
/// `convert(type, value)` for a number.
pub fn convert(t: &str, value: f64) -> f64 {
    if t.is_empty() {
        return value;
    }
    if is_float(t) {
        return if t == "float" {
            f64::from(value as f32)
        } else {
            value
        };
    }
    if t == "bool" {
        return if value != 0.0 && !value.is_nan() {
            1.0
        } else {
            0.0
        };
    }
    // `Math.trunc` keeps NaN and the infinities; the bit operations below make them 0.
    let v = to_int32(value.trunc());
    match t {
        "uint8_t" | "byte" => f64::from(v & 255),
        "char" | "int8_t" => f64::from((v << 24) >> 24),
        "uint16_t" => f64::from(v & 65535),
        "short" | "int16_t" => f64::from((v << 16) >> 16),
        _ if is_unsigned(t) => f64::from(v as u32),
        _ => f64::from(v),
    }
}
/// `arithmetic(op, a, b, ta, tb)`; the error is the message thrown.
pub fn arithmetic(op: &str, a: f64, b: f64, ta: &str, tb: &str) -> Result<f64, String> {
    let shift = op == "<<" || op == ">>";
    let t = if shift {
        promote(ta)
    } else {
        common_type(ta, tb)
    };
    let a = convert(t, a);
    let b = convert(if shift { promote(tb) } else { t }, b);
    if (op == "/" || op == "%") && b == 0.0 {
        return Err("0으로 나눌 수 없습니다.".into());
    }
    let flag = |on: bool| f64::from(u8::from(on));
    let float = is_float(t);
    let value = match op {
        "+" => a + b,
        "-" => a - b,
        "*" if float => a * b,
        "*" => f64::from(to_int32(a).wrapping_mul(to_int32(b))),
        "/" if float => a / b,
        "/" => (a / b).trunc(),
        "%" => a % b,
        "<<" => f64::from(to_int32(a).wrapping_shl(to_int32(b) as u32 & 31)),
        ">>" if is_unsigned(t) => f64::from((to_int32(a) as u32) >> (to_int32(b) as u32 & 31)),
        ">>" => f64::from(to_int32(a) >> (to_int32(b) as u32 & 31)),
        "&" => f64::from(to_int32(a) & to_int32(b)),
        "|" => f64::from(to_int32(a) | to_int32(b)),
        "^" => f64::from(to_int32(a) ^ to_int32(b)),
        "==" => flag(a == b),
        "!=" => flag(a != b),
        "<" => flag(a < b),
        ">" => flag(a > b),
        "<=" => flag(a <= b),
        ">=" => flag(a >= b),
        _ => f64::NAN,
    };
    if !value.is_finite() {
        return Err("숫자 연산 결과가 유효하지 않습니다.".into());
    }
    Ok(if matches!(op, "==" | "!=" | "<" | ">" | "<=" | ">=") {
        value
    } else {
        convert(t, value)
    })
}
/// `numberLiteral(raw)`: the value and its type.
pub fn number_literal(raw: &str) -> Result<(f64, &'static str), String> {
    let lower = raw.to_ascii_lowercase();
    let (hex, binary) = (lower.starts_with("0x"), lower.starts_with("0b"));
    let floating = !hex
        && !binary
        && raw
            .chars()
            .any(|c| matches!(c, '.' | 'e' | 'E' | 'f' | 'F'));
    if floating {
        let t = if raw.ends_with(['f', 'F']) {
            "float"
        } else {
            "double"
        };
        // One trailing f, F, l or L goes; what is left is read as `Number` reads it.
        let text = raw.strip_suffix(['f', 'F', 'l', 'L']).unwrap_or(raw);
        let plain = !text.is_empty()
            && text
                .chars()
                .all(|c| c.is_ascii_digit() || matches!(c, '.' | 'e' | 'E' | '+' | '-'));
        let value = if plain {
            text.parse::<f64>().unwrap_or(f64::NAN)
        } else {
            f64::NAN
        };
        if !value.is_finite() {
            return Err("숫자 형식이 잘못되었습니다.".into());
        }
        return Ok((
            if t == "float" {
                f64::from(value as f32)
            } else {
                value
            },
            t,
        ));
    }
    let digits = raw.trim_end_matches(['u', 'U', 'l', 'L']);
    let bytes = digits.as_bytes();
    let octal =
        !hex && !binary && bytes.len() >= 2 && bytes[0] == b'0' && bytes[1].is_ascii_digit();
    if octal && digits.contains(['8', '9']) {
        return Err("8진수에는 0~7만 사용할 수 있습니다.".into());
    }
    let (body, radix) = if hex || binary {
        (&digits[2..], if hex { 16.0 } else { 2.0 })
    } else if octal {
        (digits, 8.0)
    } else {
        (digits, 10.0)
    };
    // The digits as a double, as `Number` and `parseInt` accumulate them (a value past 2^53 is not exact there
    // either, and is refused below).
    let mut value = if body.is_empty() { f64::NAN } else { 0.0 };
    for c in body.chars() {
        match c.to_digit(radix as u32) {
            Some(d) => value = value * radix + f64::from(d),
            None => {
                value = f64::NAN;
                break;
            }
        }
    }
    let safe = value.is_finite() && value.fract() == 0.0 && value.abs() <= 9_007_199_254_740_991.0;
    if !safe || value > 4_294_967_295.0 {
        return Err("이 정수 상수는 지원하는 32비트 범위를 넘었습니다.".into());
    }
    let unsigned = raw.contains(['u', 'U']) || value > 2_147_483_647.0;
    Ok((value, if unsigned { "uint32_t" } else { "int" }))
}
