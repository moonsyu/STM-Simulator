//! Installing tools from small local packages instead of the network.
#![cfg(windows)]

mod common;
use common::{refused, text, Temp};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::Path;
use std::process::Command;
use std::sync::Mutex;
use stm_desktop::installer::{
    install_release, install_sources, install_tools, Answer, From, Item, Job, Web, ITEMS,
};
use stm_desktop::process::Cancel;
use stm_desktop::util::{join, sha256, R};

struct Files(HashMap<String, Vec<u8>>);
impl Web for Files {
    fn get(&self, url: &str) -> R<Answer> {
        let body = self.0.get(url);
        let bytes = body.cloned().unwrap_or_else(|| b"missing".to_vec());
        Ok(Answer {
            status: if body.is_some() { 200 } else { 404 },
            length: bytes.len() as u64,
            body: Box::new(std::io::Cursor::new(bytes)),
        })
    }
}
/// Zips a folder with Windows' bsdtar (the installer extracts with the same tool).
fn zip(folder: &Path, out: &Path) -> Vec<u8> {
    let tar = join(std::env::var("SystemRoot").unwrap(), "System32/tar.exe");
    let done = Command::new(tar)
        .args(["-a", "-cf"])
        .arg(out)
        .arg("-C")
        .arg(folder)
        .arg(".")
        .status()
        .unwrap();
    assert!(done.success());
    std::fs::read(out).unwrap()
}
fn put(path: &Path, text: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}
fn install(files: &Files, work: impl FnOnce(&Job) -> R<()>) -> (R<()>, Vec<Value>) {
    let events = Mutex::new(Vec::new());
    let done = work(&Job {
        web: files,
        cancel: &Cancel::default(),
        on_progress: &|event| events.lock().unwrap().push(event),
    });
    (done, events.into_inner().unwrap())
}
fn is_empty(folder: &Path) -> bool {
    std::fs::read_dir(folder).unwrap().next().is_none()
}
fn folder(parent: &Path, name: &str) -> std::path::PathBuf {
    let folder = parent.join(name);
    std::fs::create_dir_all(&folder).unwrap();
    folder
}
fn item(from: From, check: &str, bytes: usize) -> Item {
    Item {
        id: "tool".into(),
        keys: vec!["tool".into()],
        label: "Tool".into(),
        bytes: bytes as u64,
        check: check.into(),
        source: "example.test".into(),
        from,
    }
}

#[test]
fn a_release_zip_is_installed_when_its_hash_matches_and_leaves_nothing_when_it_does_not() {
    let temp = Temp::new("stm-install");
    put(&join(&*temp, "src/tool-1.0/bin/tool.exe"), "MZ");
    let bytes = zip(&temp.join("src"), &temp.join("tool.zip"));
    let url = "https://example.test/tool.zip".to_string();
    let files = Files(HashMap::from([(url.clone(), bytes.clone())]));
    let release = |hash: String| {
        let from = From::Release {
            url: url.clone(),
            sha256: hash,
        };
        item(from, "tool-1.0/bin/tool.exe", bytes.len())
    };
    let root = folder(&temp, "root");
    let (done, events) = install(&files, |job| {
        install_release(&release(sha256(&bytes)), &root, job)
    });
    done.unwrap();
    assert!(join(&root, "tool-1.0/bin/tool.exe").exists());
    let phases: Vec<&Value> = events.iter().map(|e| &e["phase"]).collect();
    assert!(phases.contains(&&json!("download")) && phases.contains(&&json!("extract")));
    let other = folder(&temp, "other");
    let (done, _) = install(&files, |job| {
        install_release(&release("0".repeat(64)), &other, job)
    });
    refused(done, "SHA-256 검증 실패");
    assert!(is_empty(&other));
}

#[test]
fn an_sdk_is_assembled_from_an_archive_and_single_files_each_checked() {
    let temp = Temp::new("stm-install");
    // GitHub source archives hold a single top folder named <repo>-<commit>.
    put(&join(&*temp, "wrap/repo-abc/Inc/a.h"), "#define A 1\n");
    put(&join(&*temp, "wrap/repo-abc/README.md"), "not kept");
    let archive = zip(&temp.join("wrap"), &temp.join("repo.zip"));
    let (core, commit) = ("/* core */\n", "a".repeat(40));
    let manifest = json!({"version": "test", "sources": [
        {"repo": "st/repo", "commit": commit, "into": "Drivers/HAL", "archive": true, "files": [{"path": "Inc/a.h", "bytes": 12, "sha256": sha256("#define A 1\n")}]},
        {"repo": "st/cube", "commit": commit, "into": "", "archive": false, "files": [{"path": "Drivers/CMSIS/Include/core.h", "bytes": core.len(), "sha256": sha256(core)}]},
    ]});
    let sdk = item(
        From::Sources(manifest),
        "STM32CubeF4/Drivers/HAL/Inc/a.h",
        0,
    );
    let single =
        format!("https://raw.githubusercontent.com/st/cube/{commit}/Drivers/CMSIS/Include/core.h");
    let mut files = Files(HashMap::from([
        (
            format!("https://codeload.github.com/st/repo/zip/{commit}"),
            archive,
        ),
        (single.clone(), core.into()),
    ]));
    let root = folder(&temp, "root");
    install(&files, |job| install_sources(&sdk, &root, job))
        .0
        .unwrap();
    assert_eq!(
        text(join(&root, "STM32CubeF4/Drivers/HAL/Inc/a.h")),
        "#define A 1\n"
    );
    assert_eq!(
        text(join(&root, "STM32CubeF4/Drivers/CMSIS/Include/core.h")),
        core
    );
    assert!(
        !join(&root, "STM32CubeF4/Drivers/HAL/README.md").exists(),
        "files outside the manifest are not kept"
    );
    // A tampered file aborts the install and leaves no partial SDK.
    files.0.insert(single, b"changed".to_vec());
    let bad = folder(&temp, "bad");
    refused(
        install(&files, |job| install_sources(&sdk, &bad, job)).0,
        "core.h 검증 실패",
    );
    assert!(is_empty(&bad));
}

#[test]
fn a_tool_that_is_there_is_skipped_and_an_unknown_one_refused() {
    let temp = Temp::new("stm-install");
    put(&join(&*temp, &ITEMS[0].check), "MZ");
    // Nothing is to be downloaded: this web has no files.
    let files = Files(HashMap::new());
    let run = |ids: Value| {
        install(&files, |job| {
            install_tools(&ids, Some(temp.to_path_buf()), job).map(|_| ())
        })
    };
    let (done, events) = run(json!(["gcc"]));
    done.unwrap();
    assert_eq!(events, [json!({"id": "gcc", "phase": "skipped"})]);
    refused(run(json!(["unknown"])).0, "설치할 도구");
}
