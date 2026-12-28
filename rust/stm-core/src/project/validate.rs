//! The check of a whole project.

use super::*;

fn stlink_serial(value: Option<&Value>, name: &str) -> R<Option<Value>> {
    let Some(value) = value else { return Ok(None) };
    let fine = value.as_str().is_some_and(|s| {
        (8..=40).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
    });
    if fine {
        Ok(Some(value.clone()))
    } else {
        fail(format!("{name}: ST-LINK 시리얼을 확인하세요."))
    }
}
/// A scale a part or a surface may have: the value as it came.
fn scale(value: &Value) -> R<Value> {
    crate::geom::valid_scale(Some(value)).map(|_| value.clone())
}
/// The ranges of a catalog part's settings by its family: what the editor lets a user set.
fn family_ranges(family: &str, kind: &str) -> Vec<(String, f64, f64)> {
    let own: &[(&str, f64, f64)] = match family {
        "resistor" => &[("value", 1.0, 1e7)],
        "potentiometer" => &[("value", 1.0, 1e7), ("position", 0.0, 100.0)],
        "capacitor" => &[("value", 0.001, 100_000.0)],
        "slide" if kind.contains("dp3t") => &[("position", 0.0, 2.0)],
        "slide" => &[("position", 0.0, 1.0)],
        "temperature" => &[("temperature", -40.0, 125.0)],
        "ultrasonic" => &[("distance", 2.0, 400.0)],
        "dc_supply" => &[("voltage", 6.0, 24.0)],
        "uart" | "rs485" => &[("baud", 300.0, 2_000_000.0)],
        "dht11" => &[("temperature", 0.0, 50.0), ("humidity", 20.0, 90.0)],
        "dht22" => &[("temperature", -40.0, 80.0), ("humidity", 0.0, 100.0)],
        _ => &[],
    };
    let mut ranges: Vec<(String, f64, f64)> = own
        .iter()
        .map(|(k, low, high)| ((*k).to_string(), *low, *high))
        .collect();
    for (key, low, high) in device_ranges(family) {
        match ranges.iter_mut().find(|r| r.0 == key) {
            Some(r) => (r.1, r.2) = (low, high),
            None => ranges.push((key, low, high)),
        }
    }
    ranges
}
/// `DEVICE_RANGES[kind]` as (setting, least, most).
fn device_ranges(kind: &str) -> Vec<(String, f64, f64)> {
    crate::devdefs::tables()["DEVICE_RANGES"]
        .get(kind)
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
        .map(|(key, range)| {
            (
                key.clone(),
                range[0].as_f64().unwrap_or(f64::NAN),
                range[1].as_f64().unwrap_or(f64::NAN),
            )
        })
        .collect()
}
/// `DEVICE_ADDRESSES[kind]`.
fn device_addresses(kind: &str) -> Option<Vec<f64>> {
    crate::devdefs::tables()["DEVICE_ADDRESSES"]
        .get(kind)
        .and_then(Value::as_array)
        .map(|list| list.iter().filter_map(Value::as_f64).collect())
}
/// The fields of an STM32 board component checked as the project it becomes when edited (code, mcu, firmware …).
fn stm32_software(p: &Value, version: &Value, name: &str) -> R<Vec<(&'static str, Value)>> {
    if !get(p, "rotation")
        .and_then(num)
        .is_some_and(|r| QUARTERS.contains(&r))
    {
        return fail(format!("{name}: STM32 보드는 90° 단위로 회전합니다."));
    }
    let mut asked = Map::new();
    asked.insert("format".into(), json!(FORMAT));
    asked.insert("version".into(), version.clone());
    asked.insert("name".into(), json!("board"));
    asked.insert("code".into(), raw(get(p, "code")));
    asked.insert("components".into(), json!([]));
    asked.insert("wires".into(), json!([]));
    asked.insert("boardId".into(), raw(get(p, "model")));
    asked.insert("mcu".into(), raw(get(p, "mcu")));
    asked.insert("firmware".into(), raw(get(p, "firmware")));
    for key in ["ide", "deviceDocs"] {
        if let Some(v) = get(p, key) {
            asked.insert(key.into(), v.clone());
        }
    }
    let own = validate_project(&Value::Object(asked))?;
    let mut fields = vec![
        ("model", raw(get(p, "model"))),
        ("code", own["code"].clone()),
    ];
    if let Some(serial) = stlink_serial(get(p, "stlink"), name)? {
        fields.push(("stlink", serial));
    }
    for key in ["mcu", "firmware", "deviceDocs"] {
        if let Some(v) = own.get(key) {
            fields.push((key, v.clone()));
        }
    }
    if let Some(ide) = own.get("ide") {
        let mut kept = Map::new();
        for key in ["breakpoints", "watches", "plots"] {
            if let Some(v) = ide.get(key) {
                kept.insert(key.into(), v.clone());
            }
        }
        fields.push(("ide", Value::Object(kept)));
    }
    for key in ["scale", "scaleX", "scaleY"] {
        if let Some(v) = get(p, key) {
            fields.push((key, scale(v)?));
        }
    }
    Ok(fields)
}

/// What a wire end or a leg can be attached to in one circuit: a header pin of the main board (unless it is hidden),
/// a breadboard hole, a pin of another board.
pub(super) struct Anchors<'a> {
    pub(super) components: &'a [Value],
    board_hidden: bool,
    breadboard_hidden: bool,
}
impl Anchors<'_> {
    pub(super) fn has(&self, id: Option<&Value>) -> bool {
        let Some(id) = text(id) else { return false };
        (!self.board_hidden && BOARD_PINS.contains_key(id))
            || crate::place::hole_exists(id, self.components, self.breadboard_hidden)
            || self.on_board_part(id)
    }
    fn on_board_part(&self, id: &str) -> bool {
        let Some((owner, key)) = id
            .strip_prefix("devboard:")
            .and_then(|rest| rest.split_once(':'))
            .filter(|(owner, _)| !owner.is_empty())
        else {
            return false;
        };
        self.components
            .iter()
            .find(|p| text(get(p, "id")) == Some(owner) && text(get(p, "type")) == Some("devboard"))
            .and_then(|p| model_of(get(p, "model")))
            .is_some_and(|keys| keys.contains(key))
    }
    /// Where a version 1 file's anchor is: a header pin on the board's own drawing, or a hole.
    fn place(&self, id: &str) -> R<(f64, f64)> {
        BOARD_PINS
            .get(id)
            .copied()
            .or_else(|| crate::place::hole_place(id, self.components))
            .ok_or_else(|| BROKEN.to_string())
    }
}

fn component(p: &Value, version: &Value, anchors: &Anchors, ids: &mut HashSet<String>) -> R<Value> {
    if p.is_null() || there(Some(p)).is_none() {
        return fail(BROKEN);
    }
    let v1 = version.as_f64() == Some(1.0);
    let id = text(get(p, "id")).filter(|s| safe(s) && !ids.contains(*s));
    let Some(id) = id else {
        return fail("부품 ID가 중복되거나 올바르지 않습니다.");
    };
    ids.insert(id.to_string());
    let kind = text(get(p, "type")).filter(|k| {
        KINDS.0.contains(*k) || KINDS.1.contains(*k) || *k == "breadboard" || *k == "devboard"
    });
    let name = text(get(p, "name")).filter(|n| units(n) <= 80);
    let (Some(kind), Some(name)) = (kind, name) else {
        return fail("지원하지 않는 부품입니다.");
    };
    let placed = (
        finite(get(p, "x")),
        finite(get(p, "y")),
        finite(get(p, "rotation")),
    );
    let turn = match placed {
        (Some(_), Some(_), Some(r)) if v1 && (r == 0.0 || r == 1.0) => out(r * 90.0),
        (Some(_), Some(_), Some(r)) if !v1 && (0.0..360.0).contains(&r) => raw(get(p, "rotation")),
        _ => return fail("부품 좌표 또는 회전 각도가 올바르지 않습니다."),
    };
    let mut q = Map::new();
    for key in ["id", "name", "type", "x", "y"] {
        q.insert(key.into(), raw(get(p, key)));
    }
    q.insert("rotation".into(), turn);
    if kind == "breadboard" {
        if let Some(variant) = get(p, "variant") {
            if variant.as_str() != Some("full") {
                return fail("지원하지 않는 빵판 종류입니다.");
            }
            q.insert("variant".into(), json!("full"));
        }
    }
    if kind == "devboard" {
        if model_of(get(p, "model")).is_none() {
            return fail(format!("{name}: 지원하지 않는 보드입니다."));
        }
        // Another STM32 board keeps the software of a whole project: main.c, pin settings, sources, Docs, debug
        // points.
        for (key, value) in stm32_software(p, version, name)? {
            q.insert(key.into(), value);
        }
        return Ok(Value::Object(q));
    }
    for key in ["scale", "scaleX", "scaleY"] {
        if let Some(v) = get(p, key) {
            q.insert(key.into(), scale(v)?);
        }
    }
    if let Some(skew) = get(p, "skewX") {
        if !finite(Some(skew)).is_some_and(|s| s.abs() < 90.0) {
            return fail("장치 변형 정보를 확인하세요.");
        }
        q.insert("skewX".into(), skew.clone());
    }
    if let Some(def) = crate::catalog::all()["CATALOG_DEFS"].get(kind) {
        for (key, value) in def["defaults"].as_object().into_iter().flatten() {
            let input = get(p, key).filter(|v| !v.is_null()).unwrap_or(value);
            let bad = match value {
                Value::Number(_) => !finite(Some(input)).is_some_and(|n| n.abs() <= 1e7),
                Value::String(_) => !input.is_string(),
                _ => false,
            };
            if bad {
                return fail(format!("{name}: {key} 값을 확인하세요."));
            }
            q.insert(key.clone(), input.clone());
        }
        let family = crate::catalog::entry(kind)
            .and_then(|v| v.get("family"))
            .and_then(Value::as_str)
            .unwrap_or("");
        for (key, low, high) in family_ranges(family, kind) {
            let v = to_num(q.get(&key));
            if v < low || v > high {
                return fail(format!(
                    "{name}: {key} 범위는 {}~{}입니다.",
                    js_number(low),
                    js_number(high)
                ));
            }
        }
        if family == "slide" && integer(q.get("position")).is_none() {
            return fail("스위치 위치는 정수입니다.");
        }
        if family == "i2c" && !integer(q.get("address")).is_some_and(|a| (8.0..=119.0).contains(&a))
        {
            return fail("I2C 주소를 확인하세요.");
        }
        if let Some(allowed) = device_addresses(family) {
            if !q
                .get("address")
                .and_then(num)
                .is_some_and(|a| allowed.contains(&a))
            {
                return fail(format!("{name}: 지원하지 않는 I2C 주소입니다."));
            }
        }
        if family == "led" && !text(q.get("color")).is_some_and(|c| LED_COLORS.contains(&c)) {
            return fail("LED 색상을 확인하세요.");
        }
        if family == "sd"
            && !(q
                .get("sizeMB")
                .and_then(num)
                .is_some_and(|s| [64.0, 128.0, 256.0].contains(&s))
                && valid_card_image(there(q.get("cardImage"))))
        {
            return fail(format!(
                "{name}: SD 카드 용량(64/128/256 MB) 또는 카드 이미지(4 MB 이하)를 확인하세요."
            ));
        }
        if family == "dcmi"
            && !(text(q.get("pattern"))
                .is_some_and(|k| ["colorbars", "gradient", "ball", "image"].contains(&k))
                && valid_camera_image(there(q.get("image"))))
        {
            return fail(format!(
                "{name}: 카메라 패턴 또는 이미지(data URL, 1.5 MB 이하)를 확인하세요."
            ));
        }
    }
    if KINDS.0.contains(kind) {
        let span = get(p, "span")
            .filter(|v| !v.is_null())
            .cloned()
            .unwrap_or(json!(70));
        if !finite(Some(&span)).is_some_and(|s| (4.0..=1000.0).contains(&s)) {
            return fail("부품 다리 간격이 올바르지 않습니다.");
        }
        q.insert("span".into(), span);
        for key in ["attachA", "attachB"] {
            if let Some(anchor) = get(p, key).filter(|v| !v.is_null()) {
                if !anchors.has(Some(anchor)) {
                    return fail("존재하지 않는 부품 연결점입니다.");
                }
                q.insert(key.into(), anchor.clone());
            }
        }
        let (a, b) = (text(q.get("attachA")), text(q.get("attachB")));
        if a.is_some() && a == b {
            return fail("두 다리를 같은 구멍에 꽂을 수 없습니다.");
        }
        if let (true, Some(a), Some(b)) = (v1, a, b) {
            let (a, b) = (anchors.place(a)?, anchors.place(b)?);
            let (dx, dy) = (b.0 - a.0, b.1 - a.1);
            q.insert("x".into(), out((a.0 + b.0) / 2.0));
            q.insert("y".into(), out((a.1 + b.1) / 2.0));
            q.insert("span".into(), out(crate::jsmath::hypot(dx, dy)));
            let angle = crate::jsmath::atan2(dy, dx) * 180.0 / std::f64::consts::PI;
            q.insert(
                "rotation".into(),
                out(crate::parts::stm_normalize_angle(angle)),
            );
        }
    } else {
        let map: Vec<(String, &Value)> = if v1 {
            [("a", "attachA"), ("b", "attachB")]
                .iter()
                .filter_map(|(key, field)| {
                    get(p, field)
                        .filter(|v| truthy(v))
                        .map(|v| ((*key).to_string(), v))
                })
                .collect()
        } else {
            match get(p, "attachments").filter(|v| truthy(v)) {
                None => Vec::new(),
                Some(map) if plain(Some(map)).is_some() => entries(map),
                Some(_) => return fail("부품 핀 연결 정보가 올바르지 않습니다."),
            }
        };
        let keys = terminal_keys(kind);
        let mut used: Vec<&str> = Vec::new();
        let mut clean = Map::new();
        for (key, anchor) in map {
            let anchor = there(Some(anchor));
            let free = text(anchor).is_some_and(|s| !used.contains(&s));
            if !keys.contains(&key) || !anchors.has(anchor) || !free {
                return fail("다핀 부품 연결점이 중복되거나 올바르지 않습니다.");
            }
            used.extend(text(anchor));
            clean.insert(key, raw(anchor));
        }
        if !clean.is_empty() {
            q.insert("attachments".into(), Value::Object(clean));
        }
    }
    // The basic parts: their settings are checked one by one.
    let color = text(get(p, "color")).filter(|c| LED_COLORS.contains(c));
    if kind == "resistor" {
        if !finite(get(p, "value")).is_some_and(|v| (1.0..=10_000_000.0).contains(&v)) {
            return fail("저항 범위는 1 Ω~10 MΩ입니다.");
        }
        q.insert("value".into(), raw(get(p, "value")));
    }
    if kind == "led" {
        if color.is_none() {
            return fail("LED 색상이 올바르지 않습니다.");
        }
        q.insert("color".into(), raw(get(p, "color")));
    }
    let mut number = |key: &str, low: f64, high: f64| -> R<()> {
        if !finite(get(p, key)).is_some_and(|v| v >= low && v <= high) {
            return fail(format!(
                "{name}: {key} 범위는 {}~{}입니다.",
                js_number(low),
                js_number(high)
            ));
        }
        q.insert(key.into(), raw(get(p, key)));
        Ok(())
    };
    match kind {
        "dc_supply" => number("voltage", 6.0, 24.0)?,
        "capacitor" => number("value", 0.001, 100_000.0)?,
        "potentiometer" => {
            number("value", 1.0, 1e7)?;
            number("position", 0.0, 100.0)?;
        }
        "slide" => {
            if !get(p, "position")
                .and_then(num)
                .is_some_and(|v| v == 0.0 || v == 1.0)
            {
                return fail("스위치 위치가 올바르지 않습니다.");
            }
            number("position", 0.0, 1.0)?;
        }
        "temperature" => number("temperature", -40.0, 125.0)?,
        "ultrasonic" => number("distance", 2.0, 400.0)?,
        "uart" => {
            number("baud", 300.0, 2_000_000.0)?;
            if integer(get(p, "baud")).is_none() {
                return fail("UART 속도는 정수여야 합니다.");
            }
        }
        "i2c" => {
            number("address", 8.0, 119.0)?;
            if integer(get(p, "address")).is_none() {
                return fail("I²C 주소는 정수여야 합니다.");
            }
        }
        _ => {}
    }
    for (key, low, high) in device_ranges(kind) {
        number(&key, low, high)?;
        let whole = key == "switch" || key == "motion" || (kind == "encoder" && key == "position");
        if whole && integer(get(p, &key)).is_none() {
            return fail(format!("{name}: 정수 값을 입력하세요."));
        }
    }
    if let Some(allowed) = device_addresses(kind) {
        if !get(p, "address")
            .and_then(num)
            .is_some_and(|a| allowed.contains(&a))
        {
            return fail(format!("{name}: 지원하지 않는 I²C 주소입니다."));
        }
        q.insert("address".into(), raw(get(p, "address")));
    }
    Ok(Value::Object(q))
}

/// `/^part:([^:]+):([a-d]|p\d+)$/`: (part id, terminal key).
fn part_end(id: &str) -> Option<(&str, &str)> {
    let (owner, key) = id.strip_prefix("part:")?.split_once(':')?;
    let shaped = matches!(key, "a" | "b" | "c" | "d")
        || key
            .strip_prefix('p')
            .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()));
    (!owner.is_empty() && shaped).then_some((owner, key))
}
pub(super) fn wire(
    w: &Value,
    anchors: &Anchors,
    components: &[Value],
    ids: &mut HashSet<String>,
) -> R<Value> {
    if w.is_null() || there(Some(w)).is_none() {
        return fail(BROKEN);
    }
    let end = |id: Option<&Value>| {
        // The expression read the end as a text, as JavaScript does (a list of one text reads as that text).
        let shown = show(id);
        anchors.has(id)
            || part_end(&shown).is_some_and(|(owner, key)| {
                components
                    .iter()
                    .find(|p| p["id"].as_str() == Some(owner))
                    .is_some_and(|p| {
                        terminal_keys(p["type"].as_str().unwrap_or(""))
                            .iter()
                            .any(|k| k == key)
                    })
            })
    };
    let (id, from, to, color) = (get(w, "id"), get(w, "from"), get(w, "to"), get(w, "color"));
    let shown = show(color);
    let coloured = shown.len() == 7
        && shown.starts_with('#')
        && shown[1..].bytes().all(|b| b.is_ascii_hexdigit());
    if !safe_id(id)
        || text(id).is_some_and(|s| ids.contains(s))
        || !end(from)
        || !end(to)
        || same(from, to)
        || !coloured
    {
        return fail("배선 정보가 올바르지 않습니다.");
    }
    let mut q = Map::new();
    for (key, value) in [("id", id), ("from", from), ("to", to), ("color", color)] {
        q.insert(key.into(), raw(value));
    }
    if let Some(points) = get(w, "points") {
        let fine = points.as_array().filter(|list| {
            list.len() <= 32
                && list.iter().all(|p| {
                    truthy(p) && finite(get(p, "x")).is_some() && finite(get(p, "y")).is_some()
                })
        });
        let Some(list) = fine else {
            return fail("배선 꺾임점은 유효한 좌표로 32개까지 지원합니다.");
        };
        q.insert(
            "points".into(),
            list.iter()
                .map(|p| json!({"x": p["x"], "y": p["y"]}))
                .collect(),
        );
    }
    ids.extend(text(id).map(String::from));
    Ok(Value::Object(q))
}

pub(super) fn surfaces(given: &Value) -> R<Value> {
    const SIZE: &str = "보드 크기 설정을 확인하세요.";
    if plain(Some(given)).is_none() {
        return fail(SIZE);
    }
    let mut clean = Map::new();
    for key in ["board", "breadboard"] {
        let Some(source) = get(given, key) else {
            continue;
        };
        if plain(Some(source)).is_none() {
            return fail(SIZE);
        }
        let mut surface = Map::new();
        if let Some(hidden) = get(source, "hidden") {
            if !hidden.is_boolean() {
                return fail("장치 표시 설정을 확인하세요.");
            }
            surface.insert("hidden".into(), hidden.clone());
        }
        for field in ["scale", "scaleX", "scaleY"] {
            if let Some(v) = get(source, field) {
                surface.insert(field.into(), scale(v)?);
            }
        }
        for field in ["x", "y"] {
            if let Some(v) = get(source, field) {
                if finite(Some(v)).is_none() {
                    return fail("보드 위치를 확인하세요.");
                }
                surface.insert(field.into(), v.clone());
            }
        }
        if key == "board" {
            // The main board's turn in quarter turns (absent = 0°, as in every file saved before 1.48.0).
            if let Some(turn) = get(source, "rotation") {
                let Some(r) = num(turn).filter(|r| QUARTERS.contains(r)) else {
                    return fail("보드 회전 각도를 확인하세요 (0, 90, 180, 270).");
                };
                if r != 0.0 {
                    surface.insert("rotation".into(), turn.clone());
                }
            }
            // The main STM32 board's name (STM32-1) and ST-LINK serial, kept with it when another board is edited.
            if let Some(name) = get(source, "name") {
                if !name
                    .as_str()
                    .is_some_and(|n| !trim(n).is_empty() && units(n) <= 80)
                {
                    return fail("보드 이름을 확인하세요.");
                }
                surface.insert("name".into(), name.clone());
            }
            if let Some(serial) = stlink_serial(get(source, "stlink"), "보드")? {
                surface.insert("stlink".into(), serial);
            }
        }
        clean.insert(key.into(), Value::Object(surface));
    }
    Ok(Value::Object(clean))
}

js_re!(SOURCE, SOURCE_PATH);
/// (the checked sources, their names) of a project's `firmware`.
pub(super) fn firmware(given: Option<&Value>, code: &str, mcu: Option<&Value>) -> R<Value> {
    let mode = given
        .filter(|f| truthy(f))
        .and_then(|f| text(get(f, "mode")))
        .filter(|m| ["sketch", "hal", "fsp"].contains(m));
    let files = given
        .and_then(|f| get(f, "files"))
        .and_then(Value::as_array)
        .filter(|l| l.len() <= MAX_SOURCE_FILES);
    let (Some(given), Some(mode), Some(files)) = (given, mode, files) else {
        return fail("펌웨어 소스 설정이 올바르지 않습니다.");
    };
    let mut names: Vec<String> = Vec::new();
    let (mut size, mut sdk_size) = (units(code), 0);
    let mut clean = Vec::with_capacity(files.len());
    // Feature 45: a file that started as a generated one (origin 'gen') or an STM32Cube SDK file (origin 'sdk', of:
    // its path in the SDK) is an edited copy of it. Edited SDK files (HAL, CMSIS) have their own 4 MB beside the 1 MB.
    for f in files {
        let name = text(get(f, "name")).filter(|n| {
            SOURCE.is_match(n) && {
                let taken: Vec<&str> = names.iter().map(String::as_str).collect();
                name_clash(&taken, n).is_empty()
            }
        });
        let (Some(name), Some(body)) = (name.filter(|_| truthy(f)), text(get(f, "text"))) else {
            return fail("소스 파일 이름/내용을 확인하세요.");
        };
        names.push(name.to_lowercase());
        let origin = get(f, "origin");
        let from = text(origin).filter(|o| *o == "gen" || *o == "sdk");
        if origin.is_some() && from.is_none() {
            return fail(format!("{name}: 파일 출처를 확인하세요."));
        }
        let of = get(f, "of");
        if of.is_some()
            && !(from == Some("sdk")
                && text(of).is_some_and(|path| {
                    (1..=200).contains(&path.len())
                        && path.bytes().all(|b| {
                            b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b'/' | b'-')
                        })
                        && !path.split('/').any(|part| part == "..")
                }))
        {
            return fail(format!("{name}: SDK 파일 경로를 확인하세요."));
        }
        // base: the generated text an edited generated file started from (the baseline when it is generated again).
        let base = get(f, "base");
        if base.is_some()
            && !(from == Some("gen") && text(base).is_some_and(|b| units(b) <= 300_000))
        {
            return fail(format!("{name}: 생성 원본을 확인하세요."));
        }
        if from == Some("sdk") {
            sdk_size += units(body);
        } else {
            size += units(body);
        }
        let mut file = Map::new();
        file.insert("name".into(), json!(name));
        file.insert("text".into(), json!(normalize_text(body)));
        if let Some(from) = from {
            file.insert("origin".into(), json!(from));
        }
        if let Some(path) = text(of) {
            file.insert("of".into(), json!(path));
        }
        if let Some(b) = text(base) {
            file.insert("base".into(), json!(normalize_text(b)));
        }
        clean.push(Value::Object(file));
    }
    if size > MAX_SOURCE_BYTES {
        return fail("소스 전체는 1 MB 이하로 선택하세요.");
    }
    if sdk_size > 4_000_000 {
        return fail("고친 SDK 파일은 모두 합쳐 4 MB 이하로 두세요.");
    }
    // Where main.c sits in an imported CubeIDE project (Core/Src): the build puts it there so its relative includes
    // work.
    let folder = get(given, "mainFolder");
    if folder.is_some()
        && !text(folder).is_some_and(|path| SOURCE.is_match(&format!("{path}/main.c")))
    {
        return fail("main.c 폴더 경로를 확인하세요.");
    }
    if mode == "hal" && mcu.is_none() {
        return fail("HAL 프로젝트에는 핀 설정이 필요합니다.");
    }
    // FSP projects are the Renesas RA boards' only mode (and only theirs).
    let ra = is_ra(mcu.and_then(|m| get(m, "family")));
    if (mode == "fsp") != ra {
        return fail(if ra {
            "Renesas RA 보드는 FSP 프로젝트로 작성합니다."
        } else {
            "FSP 프로젝트는 Renesas RA 보드에서만 씁니다."
        });
    }
    let mut out = Map::new();
    out.insert("mode".into(), json!(mode));
    out.insert("files".into(), Value::Array(clean));
    if let Some(path) = text(folder).filter(|p| !p.is_empty()) {
        out.insert("mainFolder".into(), json!(path));
    }
    Ok(Value::Object(out))
}

pub(super) fn simulation(given: &Value) -> R<Value> {
    let step = get(given, "stepMs")
        .and_then(num)
        .filter(|s| [0.1, 0.5, 1.0, 5.0, 20.0].contains(s));
    let waveform = get(given, "pwmWaveform").filter(|w| w.is_boolean());
    let (true, Some(_), Some(waveform)) = (truthy(given) && is_object(given), step, waveform)
    else {
        return fail("시뮬레이션 시간 설정이 올바르지 않습니다.");
    };
    let mut clean = Map::new();
    clean.insert("stepMs".into(), raw(get(given, "stepMs")));
    clean.insert("pwmWaveform".into(), waveform.clone());
    if let Some(noise) = get(given, "noise") {
        clean.insert("noise".into(), validate_noise(noise)?);
    }
    // Button contact bounce (button-bounce.js): how long a press or release chatters, in ms. Absent or 0: clean
    // buttons.
    if let Some(bounce) = get(given, "bounceMs") {
        let Some(ms) = num(bounce).filter(|ms| [0.0, 2.0, 5.0, 10.0, 20.0].contains(ms)) else {
            return fail("버튼 채터링 시간이 올바르지 않습니다.");
        };
        if ms != 0.0 {
            clean.insert("bounceMs".into(), bounce.clone());
        }
    }
    Ok(Value::Object(clean))
}

/// A watch or a plotted variable: a text of at most 250 with something in it.
fn expression(v: &Value) -> bool {
    v.as_str()
        .is_some_and(|w| !trim(w).is_empty() && units(w) <= 250)
}
pub(super) fn ide(given: &Value, sources: Option<&Value>) -> R<Value> {
    let lists = (
        get(given, "breakpoints")
            .and_then(Value::as_array)
            .filter(|l| l.len() <= 1000),
        get(given, "watches")
            .and_then(Value::as_array)
            .filter(|l| l.len() <= 20),
    );
    let (true, Some(breakpoints), Some(watches)) = (truthy(given), lists.0, lists.1) else {
        return fail("디버그 설정을 확인하세요.");
    };
    let mut names: HashSet<&str> = HashSet::from(["main.c"]);
    names.extend(
        sources
            .and_then(|f| f["files"].as_array())
            .into_iter()
            .flatten()
            .filter_map(|f| f["name"].as_str()),
    );
    let stops = breakpoints.iter().all(|b| {
        truthy(b)
            && text(get(b, "file")).is_some_and(|f| names.contains(f))
            && integer(get(b, "line")).is_some_and(|l| (1.0..=50000.0).contains(&l))
    });
    if !stops || !watches.iter().all(expression) {
        return fail("중단점 또는 감시식이 올바르지 않습니다.");
    }
    let mut clean = Map::new();
    clean.insert(
        "breakpoints".into(),
        breakpoints
            .iter()
            .map(|b| json!({"file": b["file"], "line": b["line"]}))
            .collect(),
    );
    clean.insert("watches".into(), Value::Array(watches.clone()));
    if let Some(plots) = get(given, "plots") {
        let fine = plots.as_array().filter(|list| {
            list.len() <= 8
                && list.iter().all(expression)
                && list
                    .iter()
                    .filter_map(Value::as_str)
                    .collect::<HashSet<_>>()
                    .len()
                    == list.len()
        });
        let Some(list) = fine else {
            return fail("변수 그래프 목록이 올바르지 않습니다.");
        };
        clean.insert("plots".into(), Value::Array(list.clone()));
    }
    if let Some(native) = get(given, "native") {
        let target = text(get(native, "target"))
            .filter(|t| ["simulator", "emulator", "arm", "host"].contains(t));
        let configuration =
            text(get(native, "configuration")).filter(|c| ["Debug", "Release"].contains(c));
        let (true, Some(target), Some(configuration)) = (truthy(native), target, configuration)
        else {
            return fail("IDE 실행 대상 설정을 확인하세요.");
        };
        let mut run = Map::new();
        run.insert("target".into(), json!(target));
        run.insert("configuration".into(), json!(configuration));
        // Feature 54: the optimisation level of each build configuration (only what is not -O0 is stored).
        if let Some(levels) = get(native, "optimization") {
            let stored = crate::build_level::settings(&as_json(levels))?;
            if !stored.is_empty() {
                run.insert("optimization".into(), Value::Object(stored));
            }
        }
        clean.insert("native".into(), Value::Object(run));
    }
    Ok(Value::Object(clean))
}

fn id_map(v: Option<&Value>) -> R<Value> {
    plain(v)
        .filter(|o| o.len() <= 100 && o.iter().all(|(k, x)| safe(k) && safe_id(there(Some(x)))))
        .map(|o| Value::Object(o.clone()))
        .ok_or_else(|| "장치 Docs 매핑을 확인하세요.".to_string())
}
fn device_docs(given: &Value) -> R<Value> {
    const IDS: &str = "장치 Docs 식별자를 확인하세요.";
    const RECORD: &str = "장치 Docs 기록을 확인하세요.";
    let bindings = get(given, "bindings")
        .and_then(Value::as_array)
        .filter(|l| truthy(given) && l.len() <= 100);
    let Some(bindings) = bindings else {
        return fail("장치 Docs 연결 정보를 확인하세요.");
    };
    let mut keys: HashSet<&str> = HashSet::new();
    let mut clean = Vec::with_capacity(bindings.len());
    for b in bindings {
        let key = text(get(b, "key")).filter(|k| safe(k) && !keys.contains(k));
        let api = text(get(b, "api")).filter(|a| units(a) <= 100);
        let (true, Some(key), true, Some(api)) = (truthy(b), key, safe_id(get(b, "type")), api)
        else {
            return fail(IDS);
        };
        keys.insert(key);
        let mode = if text(get(b, "mode")) == Some("baremetal") {
            "baremetal"
        } else {
            "hal"
        };
        let mut binding = Map::new();
        binding.insert("key".into(), json!(key));
        binding.insert("type".into(), raw(get(b, "type")));
        binding.insert("api".into(), json!(api));
        binding.insert("mode".into(), json!(mode));
        for field in ["parts", "pins", "peripherals"] {
            binding.insert(field.into(), id_map(get(b, field))?);
        }
        // slot: stable name prefix of inserted globals; added: what Docs itself created, restored on removal.
        if let Some(slot) = get(b, "slot") {
            if !integer(Some(slot)).is_some_and(|s| (0.0..=999.0).contains(&s)) {
                return fail(IDS);
            }
            binding.insert("slot".into(), slot.clone());
        }
        if let Some(added) = get(b, "added") {
            if plain(Some(added)).is_none() {
                return fail(RECORD);
            }
            let mut record = Map::new();
            for field in ["pins", "peripherals", "nvic", "parts", "boards", "wires"] {
                let list = match get(added, field).filter(|v| !v.is_null()) {
                    None => Vec::new(),
                    Some(list) => list
                        .as_array()
                        .filter(|l| l.len() <= 500 && l.iter().all(|v| safe_id(there(Some(v)))))
                        .ok_or(RECORD)?
                        .clone(),
                };
                record.insert(field.into(), Value::Array(list));
            }
            binding.insert("added".into(), Value::Object(record));
        }
        clean.push(Value::Object(binding));
    }
    let mut docs = Map::new();
    docs.insert("bindings".into(), Value::Array(clean));
    for key in ["checksum", "headerChecksum", "inlineChecksum"] {
        if let Some(sum) = get(given, key) {
            let fine = sum.as_str().is_some_and(|s| {
                (1..=8).contains(&s.len())
                    && s.bytes()
                        .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
            });
            if !fine {
                return fail("장치 Docs 소스 정보를 확인하세요.");
            }
            docs.insert(key.into(), sum.clone());
        }
    }
    Ok(Value::Object(docs))
}

/// A clean copy of a project (version 2), or the reason it cannot be used.
pub fn validate_project(given: &Value) -> R<Value> {
    let stripped = strip_unsupported_boards(given).map(|(data, _)| data);
    let data = stripped.as_ref().unwrap_or(given);
    let migrated = migrate_zs042(data)?;
    let data = migrated.as_ref().unwrap_or(data);
    let version =
        get(data, "version").filter(|v| matches!(num(v), Some(n) if n == 1.0 || n == 2.0));
    let (true, Some(FORMAT), Some(version)) = (truthy(data), text(get(data, "format")), version)
    else {
        return fail("지원하지 않는 회로 파일 형식입니다.");
    };
    let name = text(get(data, "name")).filter(|n| units(n) <= 120);
    let code = text(get(data, "code")).filter(|c| units(c) <= 300_000);
    let (Some(name), Some(code)) = (name, code) else {
        return fail("회로 이름 또는 코드가 올바르지 않습니다.");
    };
    let parts = get(data, "components")
        .and_then(Value::as_array)
        .filter(|l| l.len() <= 100);
    let wires = get(data, "wires")
        .and_then(Value::as_array)
        .filter(|l| l.len() <= 500);
    let (Some(parts), Some(wires)) = (parts, wires) else {
        return fail("부품 100개, 배선 500개까지 지원합니다.");
    };
    let board_id = get(data, "boardId");
    if board_id.is_some() && board(board_id).is_none() {
        return fail("지원하지 않는 보드입니다.");
    }
    let of_kind = |kind: &str| {
        parts
            .iter()
            .filter(|p| text(get(p, "type")) == Some(kind))
            .count()
    };
    if of_kind("breadboard") > 8 {
        return fail("추가 빵판은 8개까지 지원합니다.");
    }
    if of_kind("devboard") > MAX_DEVBOARDS {
        return fail(format!("보드는 {MAX_DEVBOARDS}개까지 추가할 수 있습니다."));
    }
    let boards = parts
        .iter()
        .filter(|p| text(get(p, "type")) == Some("devboard") && model_of(get(p, "model")).is_some())
        .count();
    if boards > 3 {
        return fail("STM32 보드는 한 회로에 4개까지 놓을 수 있습니다.");
    }
    let shown = get(data, "surfaces");
    let hidden = |surface: &str| {
        shown
            .and_then(|s| get(s, surface))
            .and_then(|s| get(s, "hidden"))
    };
    let anchors = Anchors {
        components: parts,
        board_hidden: hidden("board") == Some(&Value::Bool(true)),
        breadboard_hidden: hidden("breadboard").is_some_and(truthy),
    };
    let mut ids = HashSet::new();
    let mut components = Vec::with_capacity(parts.len());
    for p in parts {
        components.push(component(p, version, &anchors, &mut ids)?);
    }
    let mut wire_ids = HashSet::new();
    let mut joined = Vec::with_capacity(wires.len());
    for w in wires {
        joined.push(wire(w, &anchors, &components, &mut wire_ids)?);
    }
    // Sources are kept with \n line ends (a project saved before 1.43.0 may hold a CubeIDE file with \r\n).
    let mut project = Map::new();
    project.insert("format".into(), json!(FORMAT));
    project.insert("version".into(), json!(2));
    project.insert("name".into(), json!(name));
    project.insert("code".into(), json!(normalize_text(code)));
    project.insert("components".into(), Value::Array(components));
    project.insert("wires".into(), Value::Array(joined));
    if let Some(id) = board_id {
        project.insert("boardId".into(), id.clone());
    }
    if let Some(given) = shown {
        project.insert("surfaces".into(), surfaces(given)?);
    }
    if let Some(given) = get(data, "mcu") {
        let clean = if is_ra(get(given, "family")) {
            crate::raconfig::validate_ra_mcu(given)?
        } else {
            crate::mcuconfig::validate_mcu(&as_json(given))?
        };
        let default = json!(crate::boards::DEFAULT_BOARD_ID);
        let on = board(board_id.or(Some(&default))).ok_or(BROKEN)?;
        if clean.get("family") != on.get("mcuFamily") {
            return fail(format!(
                "{} 보드에는 {} 핀 설정이 필요합니다 ({}).",
                board_text(on, "name"),
                board_text(on, "mcuFamily"),
                show(clean.get("family"))
            ));
        }
        project.insert("mcu".into(), clean);
    }
    let ra = is_ra(project.get("mcu").and_then(|m| get(m, "family")));
    // What runs left in the RA data flash (feature 39, ra-data-flash.js): the programmed 4-byte units as
    // [{at, hex}]. It is not in `mcu` (the build's input), and an earlier app version opens the file without it.
    if let (Some(runs), true) = (get(data, "dataFlash"), ra) {
        if let Some(runs) = validate_data_flash(runs)?.filter(|r| !r.is_empty()) {
            project.insert("dataFlash".into(), Value::Array(runs));
        }
    }
    if let Some(given) = get(data, "firmware") {
        let clean = firmware(Some(given), code, project.get("mcu"))?;
        project.insert("firmware".into(), clean);
    }
    if let Some(given) = get(data, "simulation") {
        project.insert("simulation".into(), simulation(given)?);
    }
    if let Some(given) = get(data, "ide") {
        let clean = ide(given, project.get("firmware"))?;
        project.insert("ide".into(), clean);
    }
    if let Some(given) = get(data, "deviceDocs") {
        project.insert("deviceDocs".into(), device_docs(given)?);
    }
    Ok(Value::Object(project))
}

/// `JSON.stringify` of a value with the keys of every object in order: what two projects are compared by.
fn stable(v: &Value, text: &mut String) {
    match v {
        Value::Object(_) if num(v).is_some() => text.push_str("null"),
        Value::Object(o) => {
            let mut keys: Vec<&String> = o
                .iter()
                .filter(|(_, x)| there(Some(x)).is_some())
                .map(|(k, _)| k)
                .collect();
            keys.sort();
            text.push('{');
            for (i, key) in keys.iter().enumerate() {
                if i > 0 {
                    text.push(',');
                }
                text.push_str(&Value::String((*key).clone()).to_string());
                text.push(':');
                stable(&o[*key], text);
            }
            text.push('}');
        }
        Value::Array(items) => {
            text.push('[');
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    text.push(',');
                }
                if there(Some(item)).is_some() {
                    stable(item, text);
                } else {
                    text.push_str("null");
                }
            }
            text.push(']');
        }
        Value::Number(n) => text.push_str(&js_number(n.as_f64().unwrap_or(f64::NAN))),
        other => text.push_str(&other.to_string()),
    }
}
/// Whether a project is more than the empty project of its board. It compares document contents, not the file-save
/// flag: saving does not make a circuit blank.
pub fn has_board_changes(project: &Value) -> R<bool> {
    let default = json!(crate::boards::DEFAULT_BOARD_ID);
    let normal = |p: &Value| -> R<String> {
        let mut q = validate_project(p)?;
        if q.get("boardId").is_none_or(Value::is_null) {
            q["boardId"] = default.clone();
        }
        if q.get("simulation").is_none_or(Value::is_null) {
            q["simulation"] = json!({"stepMs": 1, "pwmWaveform": false});
        }
        let mut text = String::new();
        stable(&q, &mut text);
        Ok(text)
    };
    let current = normal(project)?;
    let on = get(project, "boardId").filter(|id| !id.is_null());
    for base in [
        blank_project(None)?,
        start_project()?,
        project_for_board(on)?,
    ] {
        if current == normal(&base)? {
            return Ok(false);
        }
    }
    Ok(true)
}

/// One of this module's functions by name, with its arguments in order (`src/rust-core.js` `rustExact`).
pub fn call(name: &str, args: &[Value]) -> Option<Result<Value, String>> {
    let null = Value::Null;
    let a = |i: usize| there(args.get(i));
    let v = |i: usize| a(i).unwrap_or(&null);
    Some(match name {
        "blank_project" => blank_project(a(0)),
        "example_project" => example_project(),
        "start_project" => start_project(),
        "project_for_board" => project_for_board(a(0)),
        "validate_project" => validate_project(v(0)),
        // → {data, removed} when something was taken out, else {removed: null} (the project is as it was)
        "strip_unsupported_boards" => Ok(match strip_unsupported_boards(v(0)) {
            Some((data, removed)) => json!({"data": data, "removed": removed}),
            None => json!({"removed": null}),
        }),
        "removed_boards_message" => removed_boards_message(v(0)).map(|text| json!(text)),
        "has_board_changes" => has_board_changes(v(0)).map(|changed| json!(changed)),
        _ => return None,
    })
}
