//! The updater with a server and a helper of its own: no network, no other process.

mod common;
use common::{refused, text, Temp};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use stm_desktop::process::Cancel;
use stm_desktop::updater::{Info, Options, Replacement, Service, Updater, LATEST};
use stm_desktop::util::{iso, now_ms, sha256, R};

fn exe(size: usize) -> Vec<u8> {
    let mut bytes = vec![7; size];
    bytes[..2].copy_from_slice(b"MZ");
    bytes
}
const REPO: &str = "https://github.com/moonsyu/STM-Simulator/releases/download";

/// What the fake server does and what was asked of it.
struct Server {
    payload: Vec<u8>,
    corrupt: bool,
    offline: AtomicBool,
    broken_helper: AtomicBool,
    clock: AtomicI64,
    read: Mutex<Vec<String>>,
    downloads: Mutex<usize>,
    applied: Mutex<Vec<(PathBuf, Info)>>,
}
struct Fake(Arc<Server>);
impl Service for Fake {
    fn read(&self, url: &str, _: &Cancel) -> R<Value> {
        self.0.read.lock().unwrap().push(url.into());
        // Two checks at the same time meet here.
        std::thread::sleep(Duration::from_millis(30));
        if self.0.offline.load(Ordering::SeqCst) {
            return Err("getaddrinfo ENOTFOUND".into());
        }
        let size = self.0.payload.len();
        if url == LATEST {
            let asset = |name: &str| json!({"name": name, "state": "uploaded", "size": size, "browser_download_url": format!("{REPO}/v0.30.0/{name}")});
            return Ok(
                json!({"tag_name": "v0.30.0", "draft": false, "prerelease": false, "assets": [asset("STM-Simulator.exe"), asset("update-manifest.json")]}),
            );
        }
        Ok(
            json!({"schemaVersion": 1, "version": "0.30.0", "filename": "STM-Simulator.exe", "bytes": size, "sha256": sha256(&self.0.payload)}),
        )
    }
    fn download(&self, _: &Info, path: &Path, _: &Cancel, on_progress: &dyn Fn(u64)) -> R<()> {
        *self.0.downloads.lock().unwrap() += 1;
        let mut data = self.0.payload.clone();
        if self.0.corrupt {
            data[2..].fill(1);
        }
        std::fs::write(path, &data).unwrap();
        on_progress(data.len() as u64);
        Ok(())
    }
    fn apply(&self, job: &Replacement) -> R<()> {
        if self.0.broken_helper.load(Ordering::SeqCst) {
            return Err("helper crashed".into());
        }
        self.0
            .applied
            .lock()
            .unwrap()
            .push((job.target.into(), job.info.clone()));
        Ok(())
    }
    fn now(&self) -> i64 {
        match self.0.clock.load(Ordering::SeqCst) {
            0 => now_ms(),
            now => now,
        }
    }
}
struct Setup {
    updater: Updater,
    server: Arc<Server>,
    target: PathBuf,
    updates: PathBuf,
    states: Arc<Mutex<Vec<String>>>,
    _folder: Temp,
}
impl Drop for Setup {
    fn drop(&mut self) {
        self.updater.close();
    }
}
fn setup(version: &str, enabled: bool, corrupt: bool) -> Setup {
    let folder = Temp::new("stm-upd");
    let (target, updates) = (folder.join("app/STM-Simulator.exe"), folder.join("updates"));
    std::fs::create_dir_all(target.parent().unwrap()).unwrap();
    std::fs::create_dir_all(&updates).unwrap();
    std::fs::write(&target, exe(16)).unwrap();
    let server = Arc::new(Server {
        payload: exe(64),
        corrupt,
        offline: AtomicBool::new(false),
        broken_helper: AtomicBool::new(false),
        clock: AtomicI64::new(0),
        read: Mutex::default(),
        downloads: Mutex::default(),
        applied: Mutex::default(),
    });
    let states: Arc<Mutex<Vec<String>>> = Arc::default();
    let heard = states.clone();
    let updater = Updater::new(Options {
        version: version.into(),
        directory: updates.clone(),
        target: enabled.then(|| target.clone()),
        service: Box::new(Fake(server.clone())),
        on_state: Box::new(move |s| {
            heard
                .lock()
                .unwrap()
                .push(s["phase"].as_str().unwrap().into())
        }),
    });
    Setup {
        updater,
        server,
        target,
        updates,
        states,
        _folder: folder,
    }
}
fn reads(s: &Setup) -> usize {
    s.server.read.lock().unwrap().len()
}
/// Waits for the check that `wake` started.
fn settled(s: &Setup, reads_wanted: usize) {
    for _ in 0..400 {
        let phase = s.updater.snapshot()["phase"].clone();
        if reads(s) == reads_wanted && phase != "checking" {
            std::thread::sleep(Duration::from_millis(30));
            return;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    panic!("the check did not end");
}

#[test]
fn a_build_that_is_not_the_distributed_app_never_asks_the_server() {
    let s = setup("0.25.2", false, false);
    assert_eq!(s.updater.snapshot()["phase"], "unsupported");
    assert_eq!(s.updater.check(false)["phase"], "unsupported");
    assert_eq!(reads(&s), 0);
}

#[test]
fn a_manual_check_offers_the_update_download_verifies_it_and_install_hands_it_over() {
    let s = setup("0.25.2", true, false);
    let (a, b) = std::thread::scope(|scope| {
        let a = scope.spawn(|| s.updater.check(false));
        std::thread::sleep(Duration::from_millis(10));
        let b = scope.spawn(|| s.updater.check(false));
        (a.join().unwrap(), b.join().unwrap())
    });
    assert_eq!(a["phase"], "available");
    assert_eq!(b["phase"], "available");
    assert_eq!(reads(&s), 2, "concurrent checks share one request pair");
    assert_eq!(a["latestVersion"], "0.30.0");
    assert_eq!(
        *s.server.downloads.lock().unwrap(),
        0,
        "manual checks do not download"
    );
    assert_eq!(s.updater.download()["phase"], "ready");
    assert!(s.updates.join("pending.exe").exists());
    assert!(s.updater.install().unwrap());
    let applied = s.server.applied.lock().unwrap().clone();
    assert_eq!(applied.len(), 1);
    assert_eq!(applied[0].0, s.target);
    assert_eq!(applied[0].1.sha256, sha256(exe(64)));
    assert_eq!(
        s.states.lock().unwrap()[..3],
        ["checking", "available", "downloading"]
    );
    assert_eq!(
        s.updater.check(false)["phase"],
        "installing",
        "no re-check while installing"
    );
}

#[test]
fn focusing_the_window_checks_again_once_ten_minutes_have_passed() {
    let s = setup("0.30.0", true, false);
    let minute = 60 * 1000;
    let pass = |ms: i64| s.server.clock.fetch_add(ms, Ordering::SeqCst);
    s.server.clock.store(1_000_000, Ordering::SeqCst);
    assert!(s.updater.wake(), "the first focus checks");
    settled(&s, 1);
    let state = s.updater.snapshot();
    assert_eq!(state["phase"], "current");
    assert_eq!(
        state["checkedAt"],
        iso(1_000_000),
        "the last check time is shown in 버전 정보"
    );
    pass(9 * minute);
    assert!(!s.updater.wake(), "not again within 10 minutes");
    pass(2 * minute);
    assert!(s.updater.wake());
    settled(&s, 2);
    s.updater.configure(&json!(false)).unwrap();
    pass(60 * minute);
    assert!(!s.updater.wake(), "off when automatic checks are off");
}

#[test]
fn a_failed_background_check_keeps_a_found_update_and_a_manual_one_reports_it() {
    let s = setup("0.25.2", true, false);
    assert_eq!(s.updater.check(false)["phase"], "available");
    s.server.offline.store(true, Ordering::SeqCst);
    let state = s.updater.check(true);
    assert_eq!(state["phase"], "available");
    let message = state["message"].as_str().unwrap();
    assert!(
        message.contains("확인하지 못했습니다") && message.contains("ENOTFOUND"),
        "{message}"
    );
    assert_eq!(state["latestVersion"], "0.30.0");
    assert_eq!(s.updater.check(false)["phase"], "error");
}

#[test]
fn an_automatic_check_downloads_but_does_not_install() {
    let s = setup("0.25.2", true, false);
    assert_eq!(s.updater.check(true)["phase"], "ready");
    assert_eq!(*s.server.downloads.lock().unwrap(), 1);
    assert!(s.server.applied.lock().unwrap().is_empty());
}

#[test]
fn a_corrupt_download_never_becomes_ready_and_leaves_the_app_untouched() {
    let s = setup("0.25.2", true, true);
    s.updater.check(false);
    let state = s.updater.download();
    assert_eq!(state["phase"], "error");
    assert!(state["message"].as_str().unwrap().contains("검증에 실패"));
    assert!(!s.updates.join("pending.exe").exists());
    assert_eq!(std::fs::read(&s.target).unwrap(), exe(16));
    let left = std::fs::read_dir(&s.updates).unwrap().flatten();
    let parts = left
        .filter(|e| e.file_name().to_string_lossy().ends_with(".part"))
        .count();
    assert_eq!(parts, 0, "partial files removed");
    refused(s.updater.install(), "먼저 업데이트 다운로드");
    assert!(s.server.applied.lock().unwrap().is_empty());
}

#[test]
fn a_verified_pending_exe_is_used_without_downloading_again() {
    let s = setup("0.25.2", true, false);
    std::fs::write(s.updates.join("pending.exe"), exe(64)).unwrap();
    s.updater.check(false);
    assert_eq!(s.updater.download()["phase"], "ready");
    assert_eq!(*s.server.downloads.lock().unwrap(), 0);
}

#[test]
fn up_to_date_and_offline_results() {
    let s = setup("0.30.0", true, false);
    assert_eq!(s.updater.check(false)["phase"], "current");
    let s = setup("0.1.0", true, false);
    s.server.offline.store(true, Ordering::SeqCst);
    let state = s.updater.check(false);
    assert_eq!(state["phase"], "error");
    assert!(state["message"].as_str().unwrap().contains("ENOTFOUND"));
}

#[test]
fn the_automatic_preference_persists_and_a_failed_install_is_reported_once() {
    let s = setup("0.25.2", true, false);
    s.updater.init().unwrap();
    refused(s.updater.configure(&json!("yes")), "설정이 올바르지");
    s.updater.configure(&json!(false)).unwrap();
    s.updater.close();
    let saved: Value = serde_json::from_str(&text(s.updates.join("settings.json"))).unwrap();
    assert_eq!(saved, json!({"automatic": false}));
    std::fs::write(
        s.updates.join("last-result.json"),
        "\u{feff}{\"ok\":false,\"message\":\"locked\"}",
    )
    .unwrap();
    let second = Updater::new(Options {
        version: "0.25.2".into(),
        directory: s.updates.clone(),
        target: Some(s.target.clone()),
        service: Box::new(Fake(s.server.clone())),
        on_state: Box::new(|_| {}),
    });
    let state = second.init().unwrap();
    assert_eq!(state["automatic"], false);
    assert_eq!(state["phase"], "error");
    assert!(!s.updates.join("last-result.json").exists());
    second.close();
}

#[test]
fn install_verifies_the_file_again_and_keeps_the_app_when_the_helper_fails() {
    let s = setup("0.25.2", true, false);
    s.updater.check(false);
    s.updater.download();
    s.server.broken_helper.store(true, Ordering::SeqCst);
    refused(s.updater.install(), "helper crashed");
    assert_eq!(s.updater.snapshot()["phase"], "ready");
    s.server.broken_helper.store(false, Ordering::SeqCst);
    std::fs::write(s.updates.join("pending.exe"), exe(65)).unwrap();
    refused(s.updater.install(), "크기");
    assert!(s.server.applied.lock().unwrap().is_empty());
}
