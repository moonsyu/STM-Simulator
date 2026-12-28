//! A project as a folder: `project.stm32lab`, `main.c` and the sources beside it, read back when the folder is opened and
//! guarded against edits from outside while it is open.

use crate::files::{exists, hash_of, read_text, remove, write, Disk, RealDisk};
use crate::transaction;
use crate::util::{board, core, field, join, js_json, list, R};
use regex_lite::Regex;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex};

const DOCUMENT: &str = "project.stm32lab";
const MARKER: &str = "stm-project.json";
const LIMIT: usize = 12_000_000;
const NOT_OPEN: &str = "먼저 프로젝트 폴더를 생성하거나 여세요.";

/// The open folder: what each of its files was when the app last read or wrote it.
#[derive(Clone, Debug, Default)]
pub struct State {
    pub directory: PathBuf,
    /// name → hash (none: the file is not there), in the order of the project.
    pub hashes: Vec<(String, Option<String>)>,
    ioc: Option<String>,
    cmake: Vec<String>,
}
impl State {
    /// The .ioc and the CMake files the app wrote for the project.
    pub fn ioc(&self) -> Option<&str> {
        self.ioc.as_deref()
    }
    pub fn cmake(&self) -> &[String] {
        &self.cmake
    }
    pub fn hash(&self, name: &str) -> Option<&str> {
        self.hashes
            .iter()
            .find(|(n, _)| n == name)
            .and_then(|(_, h)| h.as_deref())
    }
}

pub fn safe_name(name: &str) -> bool {
    static NAME: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"^[A-Za-z0-9_가-힣][A-Za-z0-9_가-힣 .-]{0,79}$").unwrap());
    static RESERVED: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?i)^(con|prn|aux|nul|com[1-9]|lpt[1-9])(?:\.|$)").unwrap());
    NAME.is_match(name) && !name.ends_with(['.', ' ']) && !RESERVED.is_match(name)
}
/// A source kept in folders (Core/Src/app.c): every part of the path must be a safe name.
fn safe_path(name: &str) -> bool {
    name.split('/').count() <= 7 && name.split('/').all(safe_name)
}

/// Where another board's source is in the project: the component, and its file (none: its main.c).
type Place = (usize, Option<usize>);
/// The other STM32 boards' code sits beside main.c as board-<part id>-<file>. Files of ESP32 / Raspberry Pi boards an
/// older version wrote there are not project files any more and stay as they are.
fn board_sources(project: &Value) -> R<Vec<(String, Place)>> {
    let mut out = Vec::new();
    for (i, part) in list(project, "components").iter().enumerate() {
        if part["type"] != "devboard"
            || !part["code"].is_string()
            || !board(field(part, "model")).is_some_and(|b| b["vendor"] != "renesas")
        {
            continue;
        }
        let prefix = format!("board-{}-", field(part, "id"));
        out.push((format!("{prefix}main.c"), (i, None)));
        for (k, file) in list(&part["firmware"], "files").iter().enumerate() {
            out.push((format!("{prefix}{}", field(file, "name")), (i, Some(k))));
        }
    }
    Ok(out)
}
fn board_text(project: &mut Value, (part, file): Place) -> &mut Value {
    let part = &mut project["components"][part];
    match file {
        None => &mut part["code"],
        Some(k) => &mut part["firmware"]["files"][k]["text"],
    }
}
fn text_at(value: &Value) -> String {
    value.as_str().unwrap_or("").to_string()
}

/// The files a project is written as, in order.
pub fn files_for(text: &str) -> R<Vec<(String, String)>> {
    if text.len() > LIMIT {
        return Err("프로젝트 크기 제한을 넘었습니다.".into());
    }
    let mut project = core("validate_project", json!([parse(text)?]))?;
    let mut files = vec![
        (DOCUMENT.to_string(), format!("{}\n", js_json(&project, 2))),
        ("main.c".to_string(), text_at(&project["code"])),
    ];
    let mut put = |name: String, text: String| match files.iter_mut().find(|(n, _)| *n == name) {
        Some(place) => place.1 = text,
        None => files.push((name, text)),
    };
    for file in list(&project["firmware"], "files") {
        let name = field(file, "name");
        if !safe_path(name) {
            return Err("Windows에서 사용할 수 없는 소스 파일명입니다.".into());
        }
        put(name.to_string(), text_at(&file["text"]));
    }
    for (name, place) in board_sources(&project)? {
        if !safe_name(&name) || files.iter().any(|(n, _)| *n == name) {
            return Err(format!("{name}: 다른 보드의 소스 파일명을 쓸 수 없습니다."));
        }
        let text = text_at(board_text(&mut project, place));
        files.push((name, text));
    }
    Ok(files)
}
pub fn parse(text: &str) -> R<Value> {
    serde_json::from_str(text).map_err(|e| format!("JSON을 읽을 수 없습니다: {e}"))
}

/// Whether the project's board is one of Renesas: it has neither an .ioc nor a CMake project.
fn is_renesas(project: &Value) -> bool {
    board(field(project, "boardId")).is_some_and(|b| b["vendor"] == "renesas")
}
/// `iocName` of src/ioc-export.js.
fn ioc_name(name: &str) -> String {
    static OTHER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[^A-Za-z0-9_.-]+").unwrap());
    let name = OTHER.replace_all(name, "_");
    let name = name.trim_matches(['.', '_']);
    if name.is_empty() { "project" } else { name }.to_string()
}
/// Feature 71: an STM32 project's folder has the Pinout as a CubeMX file, <project name>.ioc, with the Project Manager
/// lines for an STM32CubeIDE project. The app writes it at every save and when a folder is opened; it is not read back
/// (the Pinout is in project.stm32lab), so it is no part of the files watched for outside changes. A Pinout that cannot
/// be exported (open problems) and an RA project have none.
fn ioc_for(project: &Value) -> Option<(String, String)> {
    let mode = field(&project["firmware"], "mode");
    if is_renesas(project) || !(mode.is_empty() || mode == "hal") {
        return None;
    }
    let name = ioc_name(field(project, "name"));
    let text = core("export_ioc", json!([project["mcu"], name])).ok()?;
    Some((format!("{name}.ioc"), text.as_str()?.to_string()))
}
const CMAKE: &str = "CMakeLists.txt";
const CMAKE_MARK: &str = "# STM Simulator";
/// Feature 72: the same folder is a CMake project (CLion opens it): CMakeLists.txt and, under stm-simulator/, the files
/// the app's own ARM build adds to the project's sources. They are written with the .ioc and, like it, never read back.
fn cmake_for(project: &Value) -> Option<Vec<(String, String)>> {
    if is_renesas(project) || project["firmware"]["mode"] != "hal" {
        return None;
    }
    let mut request = crate::native_build::build_part(project);
    request["target"] = json!(ioc_name(field(project, "name")));
    request["firmware"]["mode"] = project["firmware"]["mode"].clone();
    request["firmware"]["mainFolder"] = project["firmware"]["mainFolder"].clone();
    request["optimization"] = project["ide"]["native"]["optimization"]["Debug"].clone();
    let made = core("project_cmake", json!([request])).ok()?;
    let mut files = vec![(CMAKE.to_string(), text_at(&made["cmake"]))];
    for file in list(&made, "files") {
        files.push((field(file, "name").to_string(), text_at(&file["text"])));
    }
    Some(files)
}
fn write_if_changed(path: &Path, text: &str) -> R<()> {
    if read_text(path).ok().as_deref() == Some(text) {
        return Ok(());
    }
    write(path, text)
}
fn write_cmake(state: &mut State, project: &Value) -> R<()> {
    let files = cmake_for(project).unwrap_or_default();
    // Someone's own CMakeLists.txt (no first line of ours): nothing of this is written.
    if read_text(state.directory.join(CMAKE)).is_ok_and(|text| !text.starts_with(CMAKE_MARK)) {
        state.cmake.clear();
        return Ok(());
    }
    for name in &state.cmake {
        if !files.iter().any(|(n, _)| n == name) {
            remove(join(&state.directory, name))?;
        }
    }
    for (name, text) in &files {
        write_if_changed(&join(&state.directory, name), text)?;
    }
    state.cmake = files.into_iter().map(|(name, _)| name).collect();
    Ok(())
}
/// The files made from the project. The project itself is saved by now: what fails here is written at the next save.
fn write_made(state: &mut State, text: &str) {
    let Ok(project) = parse(text) else { return };
    let _ = write_cmake(state, &project);
    let ioc = ioc_for(&project);
    let name = ioc.as_ref().map(|(name, _)| name.clone());
    // The file of the name the project had before (written by the app) goes when the name changes.
    if let Some(old) = state.ioc.as_ref().filter(|old| Some(*old) != name.as_ref()) {
        if remove(join(&state.directory, old)).is_err() {
            return;
        }
    }
    if let Some((name, text)) = &ioc {
        if write_if_changed(&join(&state.directory, name), text).is_err() {
            return;
        }
    }
    state.ioc = name;
}

fn snapshot<'a>(
    directory: &Path,
    names: impl IntoIterator<Item = &'a String>,
) -> R<Vec<(String, Option<String>)>> {
    names
        .into_iter()
        .map(|name| {
            let message = format!("{name}: 일반 파일만 프로젝트 소스로 사용할 수 있습니다.");
            Ok((name.clone(), hash_of(&join(directory, name), &message)?))
        })
        .collect()
}
fn names_of(files: &[(String, String)]) -> Vec<String> {
    files.iter().map(|(name, _)| name.clone()).collect()
}

/// Work on one folder at a time: a save that is asked for while another is under way waits for it.
static BUSY: Mutex<()> = Mutex::new(());
fn alone<T>(work: impl FnOnce() -> R<T>) -> R<T> {
    let _guard = BUSY.lock().unwrap_or_else(|e| e.into_inner());
    work()
}

pub fn create(parent: &Path, name: &str, text: &str) -> R<State> {
    if !safe_name(name) {
        return Err("프로젝트 이름은 1~80자의 한글·영문·숫자·공백·밑줄·하이픈으로 입력하세요. Windows 예약 이름은 사용할 수 없습니다.".into());
    }
    let directory = parent.join(name);
    let files = files_for(text)?;
    alone(|| {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        fs::create_dir(&directory).map_err(|e| {
            if e.kind() == std::io::ErrorKind::AlreadyExists {
                "같은 이름의 폴더가 이미 있습니다. 다른 프로젝트 이름을 선택하세요.".to_string()
            } else {
                e.to_string()
            }
        })?;
        for (name, value) in &files {
            let path = join(&directory, name);
            if exists(&path) {
                return Err(format!("{name}: 파일이 이미 있습니다."));
            }
            write(path, value)?;
        }
        let marker =
            json!({"format": "stm-simulator-workspace", "version": 1, "document": DOCUMENT});
        write(directory.join(MARKER), format!("{}\n", js_json(&marker, 2)))?;
        let mut state = State {
            hashes: snapshot(&directory, &names_of(&files))?,
            directory: directory.clone(),
            ..State::default()
        };
        write_made(&mut state, text);
        Ok(state)
    })
}

/// The project of a folder, with the sources as they are on the disk now.
pub fn open(directory: &Path) -> R<(String, State)> {
    alone(|| {
        let marker = parse(&read_text(directory.join(MARKER))?)?;
        if marker["format"] != "stm-simulator-workspace" || marker["document"] != DOCUMENT {
            return Err("STM Simulator 프로젝트 폴더가 아닙니다.".into());
        }
        transaction::recover(directory, &RealDisk)?;
        let document = directory.join(DOCUMENT);
        let size = |path: &Path| {
            fs::metadata(path)
                .map(|m| m.len())
                .map_err(|e| e.to_string())
        };
        if size(&document)? > LIMIT as u64 {
            return Err("프로젝트 크기 제한을 넘었습니다.".into());
        }
        let text = read_text(&document)?;
        let files = files_for(&text)?;
        let hashes = snapshot(directory, &names_of(&files))?;
        let mut project = parse(&text)?;
        let boards = board_sources(&project)?;
        for (name, hash) in &hashes {
            if name == DOCUMENT {
                continue;
            }
            let board = boards.iter().find(|(n, _)| n == name).map(|(_, p)| *p);
            if hash.is_none() {
                // Folders saved before 1.11.0 keep the other boards' code only in project.stm32lab.
                if board.is_some() {
                    continue;
                }
                return Err(format!("{name} 소스 파일이 없습니다."));
            }
            let path = join(directory, name);
            if size(&path)? > 4_500_000 {
                return Err("소스 파일 크기 제한을 넘었습니다.".into());
            }
            let value = json!(read_text(&path)?);
            if name == "main.c" {
                project["code"] = value;
            } else if let Some(place) = board {
                *board_text(&mut project, place) = value;
            } else if let Some(file) = project["firmware"]["files"]
                .as_array_mut()
                .and_then(|files| files.iter_mut().find(|f| f["name"] == name.as_str()))
            {
                file["text"] = value;
            }
        }
        let updated = js_json(&project, 0);
        files_for(&updated)?;
        let mut state = State {
            directory: directory.to_path_buf(),
            hashes,
            ..State::default()
        };
        write_made(&mut state, &updated);
        Ok((updated, state))
    })
}

fn write_all(state: &mut State, text: &str, disk: &dyn Disk) -> R<PathBuf> {
    let files = files_for(text)?;
    transaction::recover(&state.directory, disk)?;
    let mut names: Vec<String> = state.hashes.iter().map(|(name, _)| name.clone()).collect();
    for (name, _) in &files {
        if !names.contains(name) {
            names.push(name.clone());
        }
    }
    let actual = snapshot(&state.directory, &names)?;
    for (name, hash) in &actual {
        if hash.as_deref() != state.hash(name) {
            return Err(format!("{name} 파일이 앱 밖에서 변경되었습니다. 다른 위치에 저장하거나 원본을 확인한 뒤 다시 여세요."));
        }
    }
    // A file that is neither there nor in the project any more needs no step of its own.
    names.retain(|name| {
        files.iter().any(|(n, _)| n == name) || actual.iter().any(|(n, h)| n == name && h.is_some())
    });
    let expected: HashMap<_, _> = actual.into_iter().collect();
    transaction::commit(&state.directory, &files, &names, &expected, disk)?;
    state.hashes = snapshot(&state.directory, &names_of(&files))?;
    write_made(state, text);
    Ok(state.directory.clone())
}
pub fn save(state: Option<&mut State>, text: &str) -> R<PathBuf> {
    save_on(state, text, &RealDisk)
}
pub fn save_on(state: Option<&mut State>, text: &str, disk: &dyn Disk) -> R<PathBuf> {
    let state = state.ok_or(NOT_OPEN)?;
    alone(|| write_all(state, text, disk))
}
/// The project's files whose content on disk is not what the app last read or wrote (feature 68: a file edited in
/// another program while the project is open).
pub fn changed(state: Option<&State>) -> R<Vec<String>> {
    let Some(state) = state else {
        return Ok(Vec::new());
    };
    alone(|| {
        let names: Vec<String> = state.hashes.iter().map(|(name, _)| name.clone()).collect();
        Ok(snapshot(&state.directory, &names)?
            .into_iter()
            .filter(|(name, hash)| hash.as_deref() != state.hash(name))
            .map(|(name, _)| name)
            .collect())
    })
}
/// The app's content over whatever is on disk now: the folder's present files become the base of the write.
pub fn overwrite(state: Option<&mut State>, text: &str) -> R<PathBuf> {
    let state = state.ok_or(NOT_OPEN)?;
    alone(|| {
        let mut names: Vec<String> = state.hashes.iter().map(|(name, _)| name.clone()).collect();
        for (name, _) in files_for(text)? {
            if !names.contains(&name) {
                names.push(name);
            }
        }
        transaction::recover(&state.directory, &RealDisk)?;
        state.hashes = snapshot(&state.directory, &names)?;
        write_all(state, text, &RealDisk)
    })
}
/// Waits for the save that is under way.
pub fn flush() {
    let _ = alone(|| Ok(()));
}
