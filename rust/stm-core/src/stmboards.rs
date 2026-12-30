//! More STM32 boards in one circuit: the names of the nets as each board sees them, the exchange of a board with the
//! main board, a new board's fields, and which parts a board drives (`src/stm32-boards.js` runs them). With them are
//! small questions of the session about nets and lines: the pins that are wired to something, the `LABEL_Pin` names
//! the sources define themselves, UART bytes as text, and the samples an I2S part hears.

use crate::devboards::{self, STM32_COMMON};
use crate::jsval::js_display;
use crate::wave;
use serde_json::{json, Map, Value};
use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

const MAX_STM32_BOARDS: usize = 4;
/// The constants of the HAL headers a program may use: the F446RE's, and what the F103RB's differ in.
static CONSTANTS: LazyLock<Value> = LazyLock::new(|| {
    serde_json::from_str(include_str!("data/hal_constants.json")).expect("hal_constants.json")
});

fn list(v: &Value) -> &[Value] {
    v.as_array().map_or(&[], Vec::as_slice)
}
fn text(v: &Value) -> &str {
    v.as_str().unwrap_or("")
}
/// `{all, f1}`: the constants of each family by name.
fn constants() -> Value {
    let all = &CONSTANTS["all"];
    let dropped: HashSet<&str> = list(&CONSTANTS["f1"]["drop"]).iter().map(text).collect();
    let mut f1: Map<String, Value> = all
        .as_object()
        .into_iter()
        .flatten()
        .filter(|(name, _)| !dropped.contains(name.as_str()))
        .map(|(name, value)| (name.clone(), value.clone()))
        .collect();
    for (name, value) in CONSTANTS["f1"]["set"].as_object().into_iter().flatten() {
        f1.insert(name.clone(), value.clone());
    }
    json!({"all": all, "f1": f1})
}
/// An endpoint after the exchange of board `id` with the main board: `board:` ↔ `devboard:<id>:`.
fn swapped(name: &str, prefix: &str) -> Option<String> {
    if let Some(rest) = name.strip_prefix("board:") {
        return Some(format!("{prefix}{rest}"));
    }
    name.strip_prefix(prefix)
        .map(|rest| format!("board:{rest}"))
}
/// What the exchange renames: the ends of each wire and of each tie (null: it stays), the holes of each part.
fn relabel(asked: &Value, id: &str) -> Value {
    let prefix = format!("devboard:{id}:");
    let swap = |v: &Value| {
        v.as_str()
            .and_then(|s| swapped(s, &prefix))
            .map_or(Value::Null, Value::String)
    };
    let ends = |all: &Value| -> Vec<Value> {
        list(all)
            .iter()
            .map(|pair| Value::Array(list(pair).iter().map(swap).collect()))
            .collect()
    };
    let parts: Vec<Value> = list(&asked["parts"])
        .iter()
        .map(|holes| {
            let Some(holes) = holes.as_object() else {
                return Value::Null;
            };
            if holes.values().all(|v| swap(v).is_null()) {
                return Value::Null;
            }
            let renamed = holes.iter().map(|(key, v)| match swap(v) {
                Value::Null => (key.clone(), v.clone()),
                new => (key.clone(), new),
            });
            Value::Object(renamed.collect())
        })
        .collect();
    json!({"wires": ends(&asked["wires"]), "parts": parts, "ties": ends(&asked["ties"])})
}
/// The name of a net of the shared circuit as STM32 board `id` sees it, and back.
fn view_name(name: &str, id: &str) -> String {
    if let Some(other) = swapped(name, &format!("devboard:{id}:")) {
        return other;
    }
    for kind in ["signal:", "drive:"] {
        if let Some(rest) = name.strip_prefix(kind) {
            if let Some(own) = rest.strip_prefix(id).and_then(|r| r.strip_prefix('.')) {
                return format!("{kind}{own}");
            }
            if !rest.contains('.') && !STM32_COMMON.contains(&rest) {
                return format!("{kind}{id}.{rest}");
            }
            return name.to_string();
        }
    }
    name.to_string()
}
/// The fields of a new STM32 board: the empty HAL project of its MCU, right of everything (`right`).
fn new_board(asked: &Value) -> Result<Value, String> {
    let model = &asked["model"];
    if model["kind"] != "stm32" {
        return Err("지원하지 않는 STM32 보드입니다.".into());
    }
    if asked["hidden"] == true {
        return Err(
            "먼저 STM32 보드를 회로에 놓으세요. 보드 보기의 보드 목록에서 고릅니다.".into(),
        );
    }
    let most = devboards::MAX_DEVBOARDS;
    if asked["boards"].as_u64().unwrap_or(0) as usize >= most {
        return Err(format!("보드는 {most}개까지 추가할 수 있습니다."));
    }
    if asked["stm32"].as_u64().unwrap_or(0) as usize + 1 >= MAX_STM32_BOARDS {
        return Err(format!(
            "STM32 보드는 한 회로에 {MAX_STM32_BOARDS}개까지 놓을 수 있습니다."
        ));
    }
    let blank = crate::project::blank_project(Some(&model["mcuFamily"]))?;
    let half = |key: &str| model[key].as_f64().unwrap_or(0.0) / 2.0;
    let right = asked["right"].as_f64().unwrap_or(0.0);
    Ok(
        json!({"type": "devboard", "model": model["id"], "name": devboards::next_name(list(&asked["names"]), text(&model["short"])),
            "x": crate::jsval::out(right + 60.0 + half("w")), "y": crate::jsval::out(48.0 + half("h")), "rotation": 0,
            "code": blank["code"], "mcu": blank["mcu"], "firmware": blank["firmware"]}),
    )
}
/// The parts a board drives: reached from its pins (`own`: the roots of their nets) through signal nets and other
/// parts, not through the supplies, and not reached from another board's pins (`other`).
fn owned(asked: &Value) -> Value {
    let supplies: HashSet<&str> = list(&asked["supplies"]).iter().map(text).collect();
    let parts: Vec<(&str, Vec<&str>)> = list(&asked["parts"])
        .iter()
        .map(|p| {
            let nets = list(&p[1]).iter().map(text);
            (
                text(&p[0]),
                nets.filter(|n| !supplies.contains(n)).collect(),
            )
        })
        .collect();
    let reach = |pins: &Value| {
        let mut nets: HashSet<&str> = list(pins).iter().map(text).collect();
        let mut seen = vec![false; parts.len()];
        loop {
            let before = seen.iter().filter(|s| **s).count();
            for (i, (_, own)) in parts.iter().enumerate() {
                if !seen[i] && own.iter().any(|n| nets.contains(n)) {
                    seen[i] = true;
                    nets.extend(own);
                }
            }
            if seen.iter().filter(|s| **s).count() == before {
                return seen;
            }
        }
    };
    let (own, other) = (reach(&asked["own"]), reach(&asked["other"]));
    let ids = parts
        .iter()
        .enumerate()
        .filter(|(i, _)| own[*i] && !other[*i]);
    json!(ids.map(|(_, (id, _))| *id).collect::<Vec<_>>())
}
/// The pins ([pin, the root of its net]) that share a net with a part, a supply or another pin, or belong to the board.
fn connected(asked: &Value) -> Value {
    let wired: HashSet<&str> = list(&asked["roots"]).iter().map(text).collect();
    let board: HashSet<&str> = list(&asked["board"]).iter().map(text).collect();
    let pins = list(&asked["pins"]);
    let mut count: HashMap<&str, u32> = HashMap::new();
    for p in pins {
        *count.entry(text(&p[1])).or_default() += 1;
    }
    let kept = pins.iter().filter(|p| {
        let root = text(&p[1]);
        wired.contains(root) || count[root] > 1 || board.contains(text(&p[0]))
    });
    json!(kept.map(|p| &p[0]).collect::<Vec<_>>())
}
/// `LABEL_Pin` and `LABEL_GPIO_Port` of the pins with a label, as CubeMX's main.h has them — unless a source file
/// defines one of the two itself.
fn label_constants(pins: &Value, sources: &[Value]) -> Value {
    let mut defined = HashSet::new();
    for line in sources
        .iter()
        .flat_map(|s| text(s).split(['\n', '\r', '\u{2028}', '\u{2029}']))
    {
        let blank = |c: char| c == ' ' || c == '\t';
        let Some(rest) = line.trim_start_matches(blank).strip_prefix('#') else {
            continue;
        };
        let Some(rest) = rest.trim_start_matches(blank).strip_prefix("define") else {
            continue;
        };
        let name = rest.trim_start_matches(blank);
        if name.len() == rest.len() {
            continue;
        }
        let end = name.find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'));
        let name = &name[..end.unwrap_or(name.len())];
        if let Some(label) = name
            .strip_suffix("_Pin")
            .or_else(|| name.strip_suffix("_GPIO_Port"))
        {
            defined.insert(label.to_string());
        }
    }
    let mut out = Map::new();
    for (pin, p) in pins.as_object().into_iter().flatten() {
        let label = text(&p["label"]);
        if label.is_empty() || defined.contains(label) || pin.len() < 3 {
            continue;
        }
        let bit = pin[2..].parse::<u32>().unwrap_or(0) & 31;
        out.insert(format!("{label}_Pin"), json!(1i32 << bit));
        out.insert(
            format!("{label}_GPIO_Port"),
            json!(format!("GPIO{}", &pin[1..2])),
        );
    }
    Value::Object(out)
}

// ---- UART bytes as text (UTF-8, as the ST-LINK port carries a Korean printf)
fn length(b: u8) -> usize {
    match b {
        0xf0..=0xf4 => 4,
        0xe0..=0xef => 3,
        0xc2..=0xdf => 2,
        _ => 0,
    }
}
/// The UTF-8 character that starts at `i`, when all of it is there and it is a valid one.
fn character(bytes: &[u8], i: usize) -> Option<&str> {
    let n = length(bytes[i]);
    let all = bytes.get(i..i + n).filter(|_| n > 0)?;
    std::str::from_utf8(all).ok().filter(|t| *t != "\u{fffd}")
}
/// One line of UART bytes (no line end) as text: a control byte, or one of no valid character, is `\xNN`; a character
/// whose last bytes have not arrived yet is left out.
fn line_text(bytes: &[u8]) -> String {
    let mut out = String::new();
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if (32..=126).contains(&b) {
            out.push(char::from(b));
            i += 1;
            continue;
        }
        if let Some(c) = character(bytes, i) {
            out.push_str(c);
            i += length(b);
            continue;
        }
        let rest = &bytes[i + 1..];
        if length(b) > 0 && rest.len() < length(b) - 1 && rest.iter().all(|b| b & 0xc0 == 0x80) {
            break;
        }
        out.push_str(&format!("\\x{b:02x}"));
        i += 1;
    }
    out
}
/// The serial monitor's text (one character for each byte, line ends included): what is valid UTF-8 is decoded, the
/// rest stays as it is.
fn monitor_text(codes: &str) -> String {
    let lines = codes.split('\n').map(|line| {
        let body = line.strip_suffix('\r');
        let bytes: Vec<u8> = body
            .unwrap_or(line)
            .chars()
            .map(|c| (u32::from(c) & 255) as u8)
            .collect();
        let mut out = String::new();
        let mut i = 0;
        while i < bytes.len() {
            if let Some(c) = character(&bytes, i) {
                out.push_str(c);
                i += length(bytes[i]);
            } else {
                out.push(char::from(bytes[i]));
                i += 1;
            }
        }
        if body.is_some() {
            out.push('\r');
        }
        out
    });
    lines.collect::<Vec<_>>().join("\n")
}

/// A byte as a host sends it with parity: the data bits are one fewer than the frame's, the parity bit is above them.
#[no_mangle]
pub extern "C" fn stm_parity_frame(byte: u32, bits: u32, odd: u32) -> u32 {
    let n = bits.wrapping_sub(1) & 31;
    let payload = byte & ((1 << n) - 1);
    payload | ((payload.count_ones() & 1) ^ (odd & 1)) << n
}
/// What an I2S part hears of 16-bit stereo words (the list): the frequency by the zero crossings and the RMS level (of
/// full scale), then the mono samples.
#[no_mangle]
pub extern "C" fn stm_i2s_heard(rate: f64) {
    let signed = |v: f64| f64::from(v as i64 as u16 as i16);
    let mono: Vec<f64> = wave::input(|raw| {
        raw.chunks_exact(2)
            .map(|pair| ((signed(pair[0]) + signed(pair[1])) / 2.0 + 0.5).floor())
            .collect()
    });
    let sign = |v: f64| if v == 0.0 { 0 } else { v.signum() as i32 };
    let crossings = mono.windows(2).filter(|w| sign(w[0]) != sign(w[1])).count();
    let count = mono.len() as f64;
    let power: f64 = mono.iter().map(|v| v * v).sum();
    wave::answer(|out| {
        out.push(rate * crossings as f64 / 2.0 / count);
        out.push((power / count).sqrt() / 32768.0);
        out.extend(mono);
    });
}

/// How many characters of what a port received the serial monitor keeps (about 2,000 lines of 50), and how many more
/// may gather before the oldest go: cutting at every byte would copy the whole text each time.
const SERIAL_KEPT: usize = 100_000;
const SERIAL_SPARE: usize = 10_000;
/// How far past the cut a line end is looked for; a longer line is cut inside.
const SERIAL_LINE: usize = 2_000;
/// Drops the oldest lines of a serial log that has grown past its limit.
pub fn keep_serial(text: &mut String) {
    // Bytes are never fewer than characters: a short text needs no count.
    if text.len() <= SERIAL_KEPT + SERIAL_SPARE {
        return;
    }
    let count = text.chars().count();
    if count <= SERIAL_KEPT + SERIAL_SPARE {
        return;
    }
    let from = text
        .char_indices()
        .nth(count - SERIAL_KEPT)
        .map_or(text.len(), |(at, _)| at);
    let line = text[from..]
        .char_indices()
        .take(SERIAL_LINE)
        .find(|(_, c)| *c == '\n')
        .map_or(0, |(at, _)| at + 1);
    text.drain(..from + line);
}

/// One of this module's functions by name, with its arguments in order.
pub fn call(name: &str, args: &[Value]) -> Option<Result<Value, String>> {
    let null = Value::Null;
    let v = |i: usize| args.get(i).unwrap_or(&null);
    let said = |i: usize| js_display(args.get(i));
    Some(Ok(match name {
        "hal_constants" => constants(),
        "stm32_relabel" => relabel(v(0), &said(1)),
        "stm32_view_name" => json!(view_name(&said(0), &said(1))),
        "stm32_new_board" => return Some(new_board(v(0))),
        "stm32_owned" => owned(v(0)),
        "connected_pins" => connected(v(0)),
        "hal_label_constants" => label_constants(v(0), list(v(1))),
        "uart_line_text" => {
            let bytes = list(v(0)).iter().map(|b| b.as_u64().unwrap_or(0) as u8);
            json!(line_text(&bytes.collect::<Vec<_>>()))
        }
        "uart_monitor_text" => json!(monitor_text(&said(0))),
        "serial_limit" => json!(SERIAL_KEPT + SERIAL_SPARE),
        "serial_keep" => {
            let mut text = said(0);
            keep_serial(&mut text);
            json!(text)
        }
        _ => return None,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_net_has_a_name_on_each_side() {
        for (shared, seen) in [
            ("board:CN7:1", "devboard:d1:CN7:1"),
            ("signal:PA5", "signal:d1.PA5"),
            ("signal:d1.PA5", "signal:PA5"),
            ("signal:d10.PA5", "signal:d10.PA5"),
            ("signal:GND", "signal:GND"),
            ("drive:PB3", "drive:d1.PB3"),
            ("part:r1:a", "part:r1:a"),
        ] {
            assert_eq!(view_name(shared, "d1"), seen);
            assert_eq!(view_name(seen, "d1"), shared);
        }
    }
    #[test]
    fn a_long_serial_log_loses_its_oldest_lines() {
        let line = |n: usize| format!("온도 {n:06}\r\n");
        let mut text: String = (0..9_000).map(line).collect();
        let whole = text.clone();
        keep_serial(&mut text);
        assert_eq!(text, whole, "99,000 characters fit");
        text.extend((9_000..10_100).map(line));
        keep_serial(&mut text);
        let count = text.chars().count();
        assert!((SERIAL_KEPT - 11..=SERIAL_KEPT).contains(&count), "{count}");
        assert!(text.starts_with("온도 ") && text.ends_with(&line(10_099)));
        let mut one = "x".repeat(SERIAL_KEPT + SERIAL_SPARE + 1);
        keep_serial(&mut one);
        assert_eq!(one.len(), SERIAL_KEPT);
    }
    #[test]
    fn bytes_are_text_as_far_as_they_are_valid() {
        assert_eq!(line_text("온도 25".as_bytes()), "온도 25");
        assert_eq!(line_text(&[0x41, 0xec, 0x98]), "A");
        assert_eq!(line_text(&[0x07, 0xff, 0x42]), "\\x07\\xffB");
        assert_eq!(
            monitor_text("a\u{ec}\u{98}\u{a8}\r\n\u{ff}"),
            "a온\r\n\u{ff}"
        );
    }
    #[test]
    fn parity_is_above_the_data_bits() {
        assert_eq!(stm_parity_frame(0x55, 8, 0), 0x55);
        assert_eq!(stm_parity_frame(0x55, 8, 1), 0xd5);
        assert_eq!(stm_parity_frame(0xff, 9, 0), 0xff);
    }
}
