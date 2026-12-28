//! The virtual CAN node's lines and the frames of the two CAN models (features 40 and 65; from `src/can-bus.js` and
//! `src/emu/ra6e1/can.js`, feature 62 stage 7).

use crate::jsre::is_space;
use serde_json::{json, Value};

/// A frame as the node has it.
struct Frame {
    id: u32,
    extended: bool,
    remote: bool,
    dlc: u32,
    data: Vec<u8>,
}
/// A hexadecimal number with or without `0x`: how many digits, and its value (saturated).
fn hex(token: &str) -> Option<(usize, u64)> {
    let digits = token
        .strip_prefix("0x")
        .or_else(|| token.strip_prefix("0X"))
        .unwrap_or(token);
    let valid = !digits.is_empty() && digits.bytes().all(|c| c.is_ascii_hexdigit());
    valid.then(|| {
        (
            digits.len(),
            u64::from_str_radix(digits, 16).unwrap_or(u64::MAX),
        )
    })
}
/// A line typed for the node: hexadecimal tokens — the ID (29 bits when written with 4 or more digits or above 0x7FF),
/// then 0-8 data bytes, or R and the DLC (0-8) for a remote frame.
fn parse(line: &str) -> Option<Frame> {
    let mut tokens = line.split(is_space).filter(|t| !t.is_empty());
    let (digits, id) = hex(tokens.next()?)?;
    if digits > 8 || id > 0x1fff_ffff {
        return None;
    }
    let mut frame = Frame {
        id: id as u32,
        extended: digits >= 4 || id > 0x7ff,
        remote: false,
        dlc: 0,
        data: Vec::new(),
    };
    let rest: Vec<&str> = tokens.collect();
    if rest.first().is_some_and(|t| t.eq_ignore_ascii_case("r")) {
        let [_, dlc] = rest[..] else {
            return None;
        };
        frame.remote = true;
        frame.dlc = dlc.parse().ok().filter(|n| *n <= 8 && dlc.len() == 1)?;
        return Some(frame);
    }
    if rest.len() > 8 {
        return None;
    }
    for token in rest {
        let (digits, value) = hex(token)?;
        if digits > 2 {
            return None;
        }
        frame.data.push(value as u8);
    }
    frame.dlc = frame.data.len() as u32;
    Some(frame)
}
/// `123 [3] 01 02 03`, `1ABCDEF0 [0]`, `123 [4] R`.
fn format(f: &Frame) -> String {
    let id = if f.extended {
        format!("{:08X}", f.id)
    } else {
        format!("{:03X}", f.id)
    };
    let data: String = if f.remote {
        " R".into()
    } else {
        let shown = f.data.iter().take(f.dlc.min(8) as usize);
        shown.map(|b| format!(" {b:02X}")).collect()
    };
    format!("{id} [{}]{data}", f.dlc)
}
fn number(v: &Value, key: &str) -> u32 {
    let n = v[key]
        .as_f64()
        .or(v[key].as_bool().map(|b| f64::from(u8::from(b))));
    n.map_or(0, |n| n as i64 as u32)
}
fn frame_of(v: &Value) -> Frame {
    let data = v["data"].as_array().into_iter().flatten();
    Frame {
        id: number(v, "id"),
        extended: number(v, "extended") != 0,
        remote: number(v, "remote") != 0,
        dlc: number(v, "dlc"),
        data: data
            .map(|b| b.as_f64().unwrap_or(0.0) as i64 as u8)
            .collect(),
    }
}
fn json_of(f: &Frame) -> Value {
    json!({ "id": f.id, "extended": f.extended, "remote": f.remote, "dlc": f.dlc, "data": f.data })
}
/// A frame of the bxCAN model as the node has one.
fn plain(v: &Value) -> Frame {
    let (extended, remote, dlc) = (
        number(v, "ide") != 0,
        number(v, "rtr") != 0,
        number(v, "dlc"),
    );
    let mut data = [
        number(v, "tdlr").to_le_bytes(),
        number(v, "tdhr").to_le_bytes(),
    ]
    .concat();
    data.truncate(if remote { 0 } else { dlc.min(8) as usize });
    let standard = number(v, "stid");
    Frame {
        id: if extended {
            standard << 18 | number(v, "exid")
        } else {
            standard
        },
        extended,
        remote,
        dlc,
        data,
    }
}
/// The node's frame as the bxCAN model takes one.
fn model(f: &Frame) -> Value {
    let rtr = u32::from(f.remote) << 1;
    let tir = if f.extended {
        f.id << 3 | 4 | rtr
    } else {
        f.id << 21 | rtr
    };
    let word = |at: usize| {
        (0..4).fold(0, |w, i| {
            w | u32::from(f.data.get(at + i).copied().unwrap_or(0)) << (8 * i)
        })
    };
    json!({
        "tir": tir, "ide": u8::from(f.extended), "rtr": u8::from(f.remote), "stid": tir >> 21,
        "exid": tir >> 3 & 0x3ffff, "dlc": f.dlc, "tdlr": word(0), "tdhr": word(4),
    })
}

/// One of this module's functions by name (`src/rust-core.js` `rustFn`).
pub fn call(name: &str, args: &[Value]) -> Option<Result<Value, String>> {
    let first = args.first().unwrap_or(&Value::Null);
    Some(Ok(match name {
        "can_parse_line" => {
            parse(first.as_str().unwrap_or("")).map_or(Value::Null, |f| json_of(&f))
        }
        "can_format_frame" => json!(format(&frame_of(first))),
        "can_plain_frame" => json_of(&plain(first)),
        "can_model_frame" => model(&frame_of(first)),
        _ => return None,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_goes_to_the_model_and_back() {
        for line in ["123 1 ab", "1ABCDEF0 1 2 3 4 5 6 7 8", "7ff R 4", "0123"] {
            let f = parse(line).unwrap();
            assert_eq!(format(&plain(&model(&f))), format(&f));
        }
        assert_eq!(format(&parse("0x123 1 ab").unwrap()), "123 [2] 01 AB");
        for bad in [
            "",
            "xyz",
            "123 100",
            "20000000 1",
            "123 R",
            "123 R 9",
            "123 0x",
        ] {
            assert!(parse(bad).is_none(), "{bad}");
        }
    }
}
