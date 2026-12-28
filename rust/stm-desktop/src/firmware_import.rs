//! Reading sources the user picked: a Cube project folder, or single files.

use crate::files::{missing, read_text};
use crate::util::{basename, show, R};
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};

const FILES: usize = 121;
const BYTES: u64 = 1_000_000;
/// The SDK (Drivers, Middlewares), build output and IDE folders are left out: the app builds with its own SDK copy.
const SKIP: [&str; 9] = [
    "drivers",
    "middlewares",
    "debug",
    "release",
    "build",
    ".git",
    ".settings",
    ".metadata",
    "node_modules",
];
const SYSTEM: [&str; 4] = [
    "syscalls.c",
    "sysmem.c",
    "system_stm32f4xx.c",
    "system_stm32f1xx.c",
];

fn plain(name: &str, limit: usize) -> bool {
    let bytes = name.as_bytes();
    (1..=limit).contains(&bytes.len())
        && (bytes[0].is_ascii_alphanumeric() || bytes[0] == b'_')
        && bytes
            .iter()
            .all(|b| b.is_ascii_alphanumeric() || b"_.-".contains(b))
}
fn ends(name: &str, endings: &[&str]) -> bool {
    name.rsplit_once('.')
        .is_some_and(|(_, e)| endings.contains(&e))
}
/// The project's own sources with their folders (Core/Src, Core/Inc, user folders).
/// The project's *_hal_conf.h is kept: its HSE_VALUE (8 MHz ST-LINK clock on a NUCLEO) drives the ARM build; the SDK
/// template says 25 MHz. Also the project's startup code (Core/Startup/startup_….s) and its linker script in the root
/// (…_FLASH.ld).
fn walk(folder: &Path, relative: &str, depth: usize, out: &mut Vec<(PathBuf, String)>) -> R<()> {
    let entries = match fs::read_dir(folder) {
        Ok(entries) => entries,
        Err(e) if missing(&e) => return Ok(()),
        Err(e) => return Err(e.to_string()),
    };
    let mut entries: Vec<_> = entries.flatten().collect();
    entries.sort_by_key(|e| e.file_name());
    for entry in entries {
        let name = entry.file_name().to_string_lossy().into_owned();
        let path = entry.path();
        let place = if relative.is_empty() {
            name.clone()
        } else {
            format!("{relative}/{name}")
        };
        let kind = entry.file_type().map_err(|e| e.to_string())?;
        if kind.is_dir() {
            if depth < 6 && !SKIP.contains(&name.to_lowercase().as_str()) && plain(&name, 41) {
                walk(&path, &place, depth + 1, out)?;
            }
            continue;
        }
        let endings: &[&str] = if relative.is_empty() {
            &["ioc", "c", "h", "ld"]
        } else {
            &["c", "h", "s"]
        };
        if kind.is_file()
            && ends(&name, endings)
            && plain(&name, 71)
            && !SYSTEM.contains(&name.as_str())
        {
            out.push((path, place));
        }
    }
    Ok(())
}
fn read_all(paths: Vec<(PathBuf, String)>, too_big: &str) -> R<Value> {
    let mut total = 0;
    let mut files = Vec::new();
    for (path, name) in paths {
        total += fs::metadata(&path).map_err(|e| e.to_string())?.len();
        if total > BYTES {
            return Err(too_big.into());
        }
        files.push(json!({"name": name, "text": read_text(&path)?}));
    }
    Ok(Value::Array(files))
}
/// The sources of a Cube project folder: [{name (with its folders), text}].
pub fn from_folder(root: &Path) -> R<Value> {
    let mut paths = Vec::new();
    walk(root, "", 0, &mut paths)?;
    if paths.len() > FILES {
        return Err(format!("소스 파일이 {}개입니다. 프로젝트 폴더의 .c/.h는 120개까지 가져옵니다(Drivers·Middlewares·빌드 폴더 제외).", paths.len()));
    }
    if paths.is_empty() {
        return Err("이 폴더에서 .ioc나 .c/.h 소스를 찾지 못했습니다.".into());
    }
    read_all(paths, "소스는 합계 1 MB 이하여야 합니다.")
}
pub fn from_files(paths: &[PathBuf]) -> R<Value> {
    if paths.is_empty() || paths.len() > FILES {
        return Err("소스 파일 1~121개를 선택하세요.".into());
    }
    let mut named = Vec::new();
    for path in paths {
        let text = show(path);
        let name = basename(&text);
        if !ends(name, &["ioc", "c", "h"]) {
            return Err(".ioc 및 .c/.h 파일만 읽을 수 있습니다.".into());
        }
        named.push((path.clone(), name.to_string()));
    }
    read_all(named, "소스는 합계 1 MB 이하로 선택하세요.")
}
