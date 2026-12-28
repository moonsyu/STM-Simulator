//! The small checks the project check uses.

use super::*;

/// A checked copy of the noise settings of a simulation (`validateNoise` of signals.js); null is the defaults.
pub fn validate_noise(value: &Value) -> R<Value> {
    if value.is_null() {
        return Ok(json!({"enabled": false, "bitErrorRate": 0, "glitchRate": 0, "jitterNs": 0}));
    }
    if plain(Some(value)).is_none() {
        return fail("노이즈 설정을 확인하세요.");
    }
    let or = |key: &str, default: Value| match get(value, key) {
        Some(v) if !v.is_null() => v.clone(),
        _ => default,
    };
    let enabled = or("enabled", json!(false));
    if !enabled.is_boolean() {
        return fail("noise.enabled는 true/false입니다.");
    }
    let mut noise = Map::new();
    noise.insert("enabled".into(), enabled);
    for key in ["bitErrorRate", "glitchRate"] {
        let v = or(key, json!(0));
        if !finite(Some(&v)).is_some_and(|n| (0.0..=1.0).contains(&n)) {
            return fail(format!("noise.{key}: 0~1 범위의 숫자가 필요합니다."));
        }
        noise.insert(key.into(), v);
    }
    let jitter = or("jitterNs", json!(0));
    if !finite(Some(&jitter)).is_some_and(|n| (0.0..=1e6).contains(&n)) {
        return fail("noise.jitterNs: 0~1000000 ns 범위의 숫자가 필요합니다.");
    }
    noise.insert("jitterNs".into(), jitter);
    Ok(Value::Object(noise))
}
const BASE64: fn(u8) -> bool = |b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'/' | b'=');
/// An SD card's saved contents (`validCardImage` of sdcard.js): '' or `SD1:<size>:<base64>` of at most 4 MB.
pub fn valid_card_image(v: Option<&Value>) -> bool {
    let Some(s) = text(v) else { return false };
    s.is_empty()
        || s.len() <= 4 * 1024 * 1024
            && s.strip_prefix("SD1:")
                .and_then(|rest| {
                    ["64:", "128:", "256:"]
                        .iter()
                        .find_map(|size| rest.strip_prefix(size))
                })
                .is_some_and(|data| data.bytes().all(BASE64))
}
/// A camera's picture (`validCameraImage` of camera.js): '' or an image data URL of at most 1.5 MB.
pub fn valid_camera_image(v: Option<&Value>) -> bool {
    let Some(s) = text(v) else { return false };
    s.is_empty()
        || s.len() <= 1_500_000
            && s.strip_prefix("data:image/")
                .and_then(|rest| {
                    ["png", "jpeg", "gif", "webp", "bmp", "x-ms-bmp"]
                        .iter()
                        .find_map(|kind| {
                            rest.strip_prefix(kind)
                                .and_then(|r| r.strip_prefix(";base64,"))
                        })
                })
                .is_some_and(|data| !data.is_empty() && data.bytes().all(BASE64))
}
const DATA_FLASH_SIZE: f64 = 8192.0;
const DATA_FLASH_UNIT: f64 = 4.0;
/// A checked copy of a project's saved RA data flash contents (`validateDataFlash` of ra-data-flash.js): the
/// programmed 4-byte units as `[{at, hex}]`, runs that touch joined into one. Null is none.
pub fn validate_data_flash(runs: &Value) -> R<Option<Vec<Value>>> {
    if runs.is_null() {
        return Ok(None);
    }
    let bad = || "저장된 데이터 플래시 내용이 올바르지 않습니다.".to_string();
    let list = runs
        .as_array()
        .filter(|l| l.len() as f64 <= DATA_FLASH_SIZE / DATA_FLASH_UNIT)
        .ok_or_else(bad)?;
    let mut end = 0.0;
    let mut joined: Vec<(f64, String)> = Vec::new();
    for run in list {
        let at = integer(get(run, "at"))
            .filter(|at| at % DATA_FLASH_UNIT == 0.0)
            .ok_or_else(bad)?;
        let hex = text(get(run, "hex"))
            .filter(|h| {
                !h.is_empty()
                    && h.len() % 8 == 0
                    && h.bytes()
                        .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
            })
            .ok_or_else(bad)?;
        let bytes = hex.len() as f64 / 2.0;
        if at < end || at + bytes > DATA_FLASH_SIZE {
            return Err(bad());
        }
        match joined.last_mut() {
            Some(last) if at == end => last.1.push_str(hex),
            _ => joined.push((at, hex.to_string())),
        }
        end = at + bytes;
    }
    Ok(Some(
        joined
            .into_iter()
            .map(|(at, hex)| json!({"at": out(at), "hex": hex}))
            .collect(),
    ))
}
