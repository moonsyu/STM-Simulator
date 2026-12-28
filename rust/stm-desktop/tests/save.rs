//! A save of several files is whole or not there, whichever of its steps fails.

mod common;
use common::{refused, text, Temp};
use serde_json::{json, Value};
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use stm_desktop::files::{Disk, RealDisk};
use stm_desktop::util::{core, R};
use stm_desktop::workspace::{self, State};

fn project(code: &str, files: Value) -> String {
    let mut p = core("blank_project", json!([])).unwrap();
    p["code"] = json!(code);
    p["firmware"]["files"] = files;
    p.to_string()
}
const OLD_CODE: &str = "int main(void){return 1;}";
const NEW_CODE: &str = "int main(void){return 2;}";
fn old() -> String {
    project(
        OLD_CODE,
        json!([{"name": "old.c", "text": "int old_value = 1;"}, {"name": "shared.h", "text": "#pragma once\n"}]),
    )
}
fn new() -> String {
    project(
        NEW_CODE,
        json!([{"name": "new.c", "text": "int new_value = 2;"}, {"name": "shared.h", "text": "#pragma once\n// v2\n"}]),
    )
}
fn folder() -> (Temp, State) {
    let parent = Temp::new("stm-save");
    let state = workspace::create(&parent, "project", &old()).unwrap();
    (parent, state)
}
fn assert_old(folder: &Path) {
    assert_eq!(text(folder.join("main.c")), OLD_CODE);
    assert_eq!(text(folder.join("old.c")), "int old_value = 1;");
    assert_eq!(text(folder.join("shared.h")), "#pragma once\n");
    assert!(!folder.join("new.c").exists());
    let document: Value = serde_json::from_str(&text(folder.join("project.stm32lab"))).unwrap();
    assert_eq!(document["code"], OLD_CODE);
    assert!(!folder.join(".stm-save").exists(), "journal cleaned up");
}
fn assert_new(folder: &Path) {
    assert_eq!(text(folder.join("main.c")), NEW_CODE);
    assert_eq!(text(folder.join("new.c")), "int new_value = 2;");
    assert_eq!(text(folder.join("shared.h")), "#pragma once\n// v2\n");
    assert!(!folder.join("old.c").exists());
    let document: Value = serde_json::from_str(&text(folder.join("project.stm32lab"))).unwrap();
    let files = document["firmware"]["files"].as_array().unwrap();
    let names: Vec<&Value> = files.iter().map(|f| &f["name"]).collect();
    assert_eq!(names, ["new.c", "shared.h"]);
}
fn save_and_check(state: &mut State) {
    workspace::save(Some(state), &new()).unwrap();
    assert_new(&state.directory);
}

/// The disk with a step that fails.
#[derive(Default)]
struct Failing<'a> {
    folder: Option<&'a Path>,
    /// Fails the n-th file put in place.
    replace: usize,
    restore: bool,
    unlink: Option<&'static str>,
    stage: Option<&'static str>,
    replaced: AtomicUsize,
}
impl Disk for Failing<'_> {
    fn rename(&self, from: &Path, to: &Path) -> R<()> {
        let restoring = from
            .file_name()
            .unwrap()
            .to_string_lossy()
            .starts_with("restore-");
        if restoring && self.restore {
            return Err("power lost during rollback".into());
        }
        if to.parent() == self.folder && !restoring {
            let n = self.replaced.fetch_add(1, Ordering::SeqCst) + 1;
            if n == self.replace {
                return Err("file is locked".into());
            }
        }
        RealDisk.rename(from, to)
    }
    fn unlink(&self, path: &Path) -> R<()> {
        if self.unlink.is_some_and(|name| path.ends_with(name)) {
            return Err("delete denied".into());
        }
        RealDisk.unlink(path)
    }
    fn write_new(&self, path: &Path, data: &[u8]) -> R<()> {
        if self.stage.is_some_and(|name| path.ends_with(name)) {
            return Err("disk full".into());
        }
        RealDisk.write_new(path, data)
    }
}

#[test]
fn a_failure_replacing_the_second_file_rolls_back_and_a_retry_succeeds() {
    let (_parent, mut state) = folder();
    let directory = state.directory.clone();
    let disk = Failing {
        folder: Some(&directory),
        replace: 2,
        ..Failing::default()
    };
    refused(
        workspace::save_on(Some(&mut state), &new(), &disk),
        "file is locked",
    );
    assert!(
        disk.replaced.load(Ordering::SeqCst) >= 2,
        "one file was already replaced when the failure happened"
    );
    assert_old(&directory);
    save_and_check(&mut state);
}

#[test]
fn a_failure_deleting_an_obsolete_source_restores_everything_already_replaced() {
    let (_parent, mut state) = folder();
    let directory = state.directory.clone();
    let disk = Failing {
        unlink: Some("old.c"),
        ..Failing::default()
    };
    refused(
        workspace::save_on(Some(&mut state), &new(), &disk),
        "delete denied",
    );
    assert_old(&directory);
    save_and_check(&mut state);
}

#[test]
fn a_failure_while_staging_leaves_no_journal() {
    let (_parent, mut state) = folder();
    let directory = state.directory.clone();
    let disk = Failing {
        stage: Some("next-1"),
        ..Failing::default()
    };
    refused(
        workspace::save_on(Some(&mut state), &new(), &disk),
        "disk full",
    );
    assert_old(&directory);
}

#[test]
fn a_journal_left_by_a_crash_is_recovered_on_the_next_open() {
    let (_parent, mut state) = folder();
    let directory = state.directory.clone();
    let disk = Failing {
        folder: Some(&directory),
        replace: 3,
        restore: true,
        ..Failing::default()
    };
    refused(
        workspace::save_on(Some(&mut state), &new(), &disk),
        "복구 기록을 남겼습니다",
    );
    assert!(
        directory.join(".stm-save/journal.json").exists(),
        "journal left on disk"
    );
    assert_ne!(
        text(directory.join("project.stm32lab")),
        old(),
        "files are in a mixed state before recovery"
    );
    let (opened, mut state) = workspace::open(&directory).unwrap();
    let opened: Value = serde_json::from_str(&opened).unwrap();
    assert_eq!(opened["code"], OLD_CODE);
    assert_old(&directory);
    save_and_check(&mut state);
}

#[test]
fn recovery_does_not_overwrite_a_file_edited_after_the_crash() {
    let (_parent, mut state) = folder();
    let directory = state.directory.clone();
    let disk = Failing {
        folder: Some(&directory),
        replace: 2,
        restore: true,
        ..Failing::default()
    };
    workspace::save_on(Some(&mut state), &new(), &disk).unwrap_err();
    let journal: Value =
        serde_json::from_str(&text(directory.join(".stm-save/journal.json"))).unwrap();
    let victim = directory.join(journal["entries"][0]["name"].as_str().unwrap());
    std::fs::write(&victim, "// edited after crash").unwrap();
    refused(workspace::open(&directory), "외부 변경을 발견했습니다");
    assert_eq!(text(&victim), "// edited after crash");
}
