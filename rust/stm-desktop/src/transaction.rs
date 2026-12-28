//! A save of several files that is either whole or not there: the new files are staged in `.stm-save` with a journal of
//! what was there before, then put in place one by one; a save that stopped half way is taken back when the folder is
//! opened next.

use crate::files::{hash_of, missing, read_plain, remove, Disk};
use crate::util::{field, join, js_json, list, sha256, R};
use base64::{engine::general_purpose::STANDARD, Engine};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::fs;
use std::path::Path;

pub const JOURNAL: &str = ".stm-save";
const PLAIN: &str = "저장 복구 대상은 일반 파일이어야 합니다.";
/// The most entries a journal has: the document, main.c and the sources of a project, before and after.
const ENTRIES: usize = 1000;

/// A file of the project: safe names in up to six folders, never out of the folder.
fn valid_name(name: &str) -> bool {
    let part = |part: &str| {
        let mut chars = part.chars();
        part.len() <= 120
            && !part.ends_with('.')
            && chars
                .next()
                .is_some_and(|c| c.is_alphanumeric() || c == '_')
            && chars.all(|c| c.is_alphanumeric() || " _.-".contains(c))
    };
    let parts: Vec<&str> = name.split('/').collect();
    parts.len() <= 7 && parts.iter().all(|p| part(p))
}
fn decoded(entry: &Value) -> R<Option<Vec<u8>>> {
    match entry.get("before") {
        Some(Value::String(text)) => STANDARD
            .decode(text)
            .map(Some)
            .map_err(|_| "저장 복구 기록이 올바르지 않습니다.".to_string()),
        _ => Ok(None),
    }
}
fn valid_entry(entry: &Value) -> bool {
    let after = match entry.get("after") {
        Some(Value::Null) => true,
        Some(Value::String(hash)) => {
            hash.len() == 64
                && hash
                    .bytes()
                    .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        }
        _ => false,
    };
    valid_name(field(entry, "name"))
        && after
        && matches!(
            entry.get("before"),
            Some(Value::Null) | Some(Value::String(_))
        )
}
fn remove_journal(directory: &Path) -> R<()> {
    let folder = directory.join(JOURNAL);
    let meta = fs::symlink_metadata(&folder).map_err(|e| e.to_string())?;
    if !meta.is_dir() {
        return Err("Invalid recovery directory".into());
    }
    remove(folder)
}

/// Takes back a save that did not finish. True when files were restored.
pub fn recover(directory: &Path, disk: &dyn Disk) -> R<bool> {
    let folder = directory.join(JOURNAL);
    match fs::symlink_metadata(&folder) {
        Err(e) if missing(&e) => return Ok(false),
        Err(e) => return Err(e.to_string()),
        Ok(meta) if !meta.is_dir() => return Err("저장 복구 폴더를 확인하세요.".into()),
        Ok(_) => {}
    }
    // No journal means preparation stopped before any project file was changed.
    let Some(raw) = read_plain(&folder.join("journal.json"), PLAIN)? else {
        remove_journal(directory)?;
        return Ok(false);
    };
    if raw.len() > 40_000_000 {
        return Err("저장 복구 기록이 너무 큽니다.".into());
    }
    let record: Value = serde_json::from_slice(&raw).map_err(|e| e.to_string())?;
    let entries = list(&record, "entries");
    if record["version"] != 1
        || !record["entries"].is_array()
        || entries.len() > ENTRIES
        || !entries.iter().all(valid_entry)
    {
        return Err("저장 복구 기록이 올바르지 않습니다.".into());
    }
    if read_plain(&folder.join("committed"), PLAIN)?.is_some() {
        remove_journal(directory)?;
        return Ok(false);
    }
    // Refuse to overwrite an external edit made after an interrupted save.
    let mut current = Vec::new();
    for entry in entries {
        let name = field(entry, "name");
        let actual = hash_of(&join(directory, name), PLAIN)?;
        let old = decoded(entry)?.map(sha256);
        if actual != old && actual.as_deref() != entry["after"].as_str() {
            return Err(format!(
                "{name}: 저장 복구 중 외부 변경을 발견했습니다. 파일을 보존한 뒤 다시 확인하세요."
            ));
        }
        current.push(actual);
    }
    for (i, entry) in entries.iter().enumerate() {
        let value = decoded(entry)?;
        if current[i] == value.as_ref().map(sha256) {
            continue;
        }
        let dest = join(directory, field(entry, "name"));
        match value {
            None => disk.unlink(&dest)?,
            Some(value) => {
                if let Some(parent) = dest.parent() {
                    fs::create_dir_all(parent).map_err(|e| e.to_string())?;
                }
                let temp = folder.join(format!("restore-{i}"));
                remove(&temp)?;
                disk.write_new(&temp, &value)?;
                disk.rename(&temp, &dest)?;
            }
        }
    }
    remove_journal(directory)?;
    Ok(true)
}

/// Writes `files` and removes the other `names`, all or nothing. `expected`: the hash of each name's file now (none
/// where there is no file); a file that is no longer that is an edit from outside, and nothing is written.
pub fn commit(
    directory: &Path,
    files: &[(String, String)],
    names: &[String],
    expected: &HashMap<String, Option<String>>,
    disk: &dyn Disk,
) -> R<()> {
    let folder = directory.join(JOURNAL);
    fs::create_dir(&folder).map_err(|e| e.to_string())?;
    let texts: HashMap<&str, &str> = files
        .iter()
        .map(|(n, t)| (n.as_str(), t.as_str()))
        .collect();
    let mut journal_written = false;
    let mut save = || -> R<()> {
        let mut entries = Vec::new();
        let mut before_hashes = Vec::new();
        for (i, name) in names.iter().enumerate() {
            let before = read_plain(&join(directory, name), PLAIN)?;
            let hash = before.as_ref().map(sha256);
            if Some(&hash) != expected.get(name) {
                return Err(format!("{name} 파일이 앱 밖에서 변경되었습니다."));
            }
            let value = texts.get(name.as_str());
            entries.push(json!({"name": name, "before": before.map(|b| STANDARD.encode(b)), "after": value.map(sha256)}));
            before_hashes.push(hash);
            if let Some(value) = value {
                disk.write_new(&folder.join(format!("next-{i}")), value.as_bytes())?;
            }
        }
        let journal = js_json(&json!({"version": 1, "entries": entries}), 0);
        disk.write_new(&folder.join("journal.tmp"), journal.as_bytes())?;
        disk.rename(&folder.join("journal.tmp"), &folder.join("journal.json"))?;
        journal_written = true;
        for (i, name) in names.iter().enumerate() {
            let dest = join(directory, name);
            if hash_of(&dest, PLAIN)? != before_hashes[i] {
                return Err(format!(
                    "{name} 파일이 저장 준비 중 앱 밖에서 변경되었습니다."
                ));
            }
            if texts.contains_key(name.as_str()) {
                if let Some(parent) = dest.parent() {
                    fs::create_dir_all(parent).map_err(|e| e.to_string())?;
                }
                disk.rename(&folder.join(format!("next-{i}")), &dest)?;
            } else {
                disk.unlink(&dest)?;
            }
        }
        disk.write_new(&folder.join("committed"), b"1")
    };
    match save() {
        Ok(()) => {
            let _ = remove_journal(directory);
            Ok(())
        }
        Err(error) => {
            let back = if journal_written {
                recover(directory, disk).map(|_| ())
            } else {
                remove_journal(directory)
            };
            Err(match back {
                Ok(()) => error,
                Err(recovery) => format!("저장에 실패했고 복구 기록을 남겼습니다. 폴더를 다시 열어 복구하세요. {recovery}"),
            })
        }
    }
}
