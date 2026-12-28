//! Projects saved by earlier versions.

use super::*;

/// `part:<id>:p7` … `p10` of a ZS-042 → the left pin of the same signal (p3 … p6).
fn zs042_moved(id: Option<&Value>, parts: &[Option<&Value>]) -> Value {
    let moved = text(id).and_then(|s| {
        let (owner, pin) = s.strip_prefix("part:")?.split_once(':')?;
        let n = match pin {
            "p7" => 3,
            "p8" => 4,
            "p9" => 5,
            "p10" => 6,
            _ => return None,
        };
        (!owner.is_empty() && parts.iter().any(|p| text(*p) == Some(owner)))
            .then(|| json!(format!("part:{owner}:p{n}")))
    });
    moved.unwrap_or_else(|| raw(id))
}
/// 1.27.0 ZS-042 DS3231 (ref_ds3231_zs042_10) had 4 pass-through pins p7..p10 tied to p3..p6; they were removed in
/// 1.28.0, so their wires and breadboard pins move to the left pin of the same signal. None: nothing to move.
pub(super) fn migrate_zs042(data: &Value) -> R<Option<Value>> {
    let Some(components) = get(data, "components").and_then(Value::as_array) else {
        return Ok(None);
    };
    let parts: Vec<Option<&Value>> = components
        .iter()
        .filter(|p| text(get(p, "type")) == Some(ZS042))
        .map(|p| get(p, "id"))
        .collect();
    if parts.is_empty() {
        return Ok(None);
    }
    let has = |id: Option<&Value>| parts.iter().any(|p| same(*p, id));
    let mut moved_parts = Vec::with_capacity(components.len());
    for p in components {
        if !has(get(p, "id")) {
            moved_parts.push(p.clone());
            continue;
        }
        if p.is_null() || there(Some(p)).is_none() {
            return fail(BROKEN);
        }
        let Some(attached) = get(p, "attachments").filter(|a| truthy(a) && is_object(a)) else {
            moved_parts.push(p.clone());
            continue;
        };
        let mut a = Map::new();
        for (k, v) in entries(attached) {
            let n = match k.as_str() {
                "p7" => "p3".to_string(),
                "p8" => "p4".to_string(),
                "p9" => "p5".to_string(),
                "p10" => "p6".to_string(),
                _ => k.clone(),
            };
            if !a.contains_key(&n) || n == k {
                a.insert(n, v.clone());
            }
        }
        let mut q = p.clone();
        q["attachments"] = Value::Object(a);
        moved_parts.push(q);
    }
    let wires = match get(data, "wires").and_then(Value::as_array) {
        None => raw(get(data, "wires")),
        Some(wires) => Value::Array(
            wires
                .iter()
                .filter_map(|w| {
                    if !truthy(w) {
                        return Some(w.clone());
                    }
                    // Anything else that is not an object has no ends: `undefined !== undefined` drops it.
                    let o = plain(Some(w))?;
                    let (from, to) = (
                        zs042_moved(get(w, "from"), &parts),
                        zs042_moved(get(w, "to"), &parts),
                    );
                    if same(there(Some(&from)), there(Some(&to))) {
                        return None;
                    }
                    let mut q = o.clone();
                    q.insert("from".into(), from);
                    q.insert("to".into(), to);
                    Some(Value::Object(q))
                })
                .collect(),
        ),
    };
    let mut next = data.as_object().cloned().unwrap_or_default();
    next.insert("components".into(), Value::Array(moved_parts));
    next.insert("wires".into(), wires);
    Ok(Some(Value::Object(next)))
}
/// ESP32 / Raspberry Pi boards are no longer supported (feature 49): a project saved with them opens without those
/// boards, the wires to their pins and the parts' legs plugged into their pins, and an ESP32 run target becomes the
/// simulator. → (the project without them, what went) or none when nothing was taken out.
pub fn strip_unsupported_boards(data: &Value) -> Option<(Value, Value)> {
    let components = get(data, "components").and_then(Value::as_array);
    let gone: Vec<usize> = components
        .into_iter()
        .flatten()
        .enumerate()
        .filter(|(_, p)| {
            text(get(p, "type")) == Some("devboard") && model_of(get(p, "model")).is_none()
        })
        .map(|(i, _)| i)
        .collect();
    let native = get(data, "ide").and_then(|ide| get(ide, "native"));
    let target = native.and_then(|n| text(get(n, "target"))) == Some("esp32");
    if gone.is_empty() && !target {
        return None;
    }
    let all = components.map_or(&[][..], Vec::as_slice);
    let prefixes: Vec<String> = gone
        .iter()
        .map(|i| format!("devboard:{}:", show(get(&all[*i], "id"))))
        .collect();
    let on_board =
        |id: Option<&Value>| text(id).is_some_and(|s| prefixes.iter().any(|p| s.starts_with(p)));
    let mut removed_wires = 0;
    let wires = match get(data, "wires").and_then(Value::as_array) {
        None => raw(get(data, "wires")),
        Some(wires) => {
            let kept: Vec<Value> = wires
                .iter()
                .filter(|w| {
                    !(truthy(w)
                        && is_object(w)
                        && (on_board(get(w, "from")) || on_board(get(w, "to"))))
                })
                .cloned()
                .collect();
            removed_wires = wires.len() - kept.len();
            Value::Array(kept)
        }
    };
    let mut detached = 0;
    let kept = match components {
        None => raw(get(data, "components")),
        Some(list) => Value::Array(
            list.iter()
                .enumerate()
                .filter(|(i, _)| !gone.contains(i))
                .map(|(_, p)| {
                    let Some(o) = plain(Some(p)) else {
                        return p.clone();
                    };
                    let mut q = o.clone();
                    let mut changed = false;
                    for key in ["attachA", "attachB"] {
                        if on_board(there(q.get(key))) {
                            q.shift_remove(key);
                            changed = true;
                        }
                    }
                    let plugged: Option<Vec<(String, Value)>> = there(q.get("attachments"))
                        .filter(|a| truthy(a) && is_object(a))
                        .filter(|a| entries(a).iter().any(|(_, id)| on_board(there(Some(id)))))
                        .map(|a| {
                            entries(a)
                                .into_iter()
                                .filter(|(_, id)| !on_board(there(Some(id))))
                                .map(|(k, id)| (k, id.clone()))
                                .collect()
                        });
                    if let Some(left) = plugged {
                        if left.is_empty() {
                            q.shift_remove("attachments");
                        } else {
                            q.insert(
                                "attachments".into(),
                                Value::Object(left.into_iter().collect()),
                            );
                        }
                        changed = true;
                    }
                    if changed {
                        detached += 1;
                        Value::Object(q)
                    } else {
                        p.clone()
                    }
                })
                .collect(),
        ),
    };
    let mut next = data.as_object().cloned().unwrap_or_default();
    next.insert("components".into(), kept);
    next.insert("wires".into(), wires);
    if target {
        let mut ide = get(data, "ide")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        let mut n = native
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        n.insert("target".into(), json!("simulator"));
        ide.insert("native".into(), Value::Object(n));
        next.insert("ide".into(), Value::Object(ide));
    }
    let boards: Vec<Value> = gone
        .iter()
        .map(|i| {
            let p = &all[*i];
            json!({"id": raw(get(p, "id")), "name": raw(get(p, "name")), "model": raw(get(p, "model"))})
        })
        .collect();
    Some((
        Value::Object(next),
        json!({"boards": boards, "wires": removed_wires, "attachments": detached, "target": target}),
    ))
}
/// The notice for a project opened without its ESP32 / Raspberry Pi boards (`removed` of strip_unsupported_boards).
pub fn removed_boards_message(removed: &Value) -> R<String> {
    let boards = get(removed, "boards")
        .and_then(Value::as_array)
        .ok_or(BROKEN)?;
    let mut names = Vec::with_capacity(boards.len());
    for b in boards {
        if b.is_null() || there(Some(b)).is_none() {
            return fail(BROKEN);
        }
        names.push(match get(b, "name") {
            None | Some(Value::Null) => String::new(),
            name => show(name),
        });
    }
    let count = |key: &str| {
        get(removed, key)
            .filter(|v| truthy(v))
            .map(|v| show(Some(v)))
    };
    let wires = count("wires").map_or(String::new(), |n| format!("와 그 보드에 연결된 배선 {n}개"));
    let parts = count("attachments").map_or(String::new(), |n| {
        format!(" 그 보드 핀에 직접 꽂혀 있던 부품 {n}개는 떼어 두었습니다.")
    });
    Ok(format!(
        "이 버전은 ESP32·라즈베리파이 보드를 지원하지 않습니다. 보드 {}개({}){wires}를 빼고 열었습니다. STM32·FPB-RA6E1 보드와 나머지 부품은 그대로입니다.{parts}",
        boards.len(),
        names.join(", ")
    ))
}
