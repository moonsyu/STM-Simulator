//! New versions of the app: GitHub's latest release is looked up while the app runs, its EXE is
//! downloaded and checked, and a helper script puts it in the place of the running EXE after the app has ended.

use crate::files::{read_text, remove, write};
use crate::installer::Answer;
use crate::process::Cancel;
use crate::util::{field, hex, iso, js_json, list, now_ms, show, uuid, R};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::cmp::Ordering;
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

const REPOSITORY: &str = "moonsyu/STM-Simulator";
pub const RELEASES: &str = "https://github.com/moonsyu/STM-Simulator/releases";
pub const LATEST: &str = "https://api.github.com/repos/moonsyu/STM-Simulator/releases/latest";
const LIMIT: u64 = 400 * 1024 * 1024;
/// While the app runs it looks again every 30 minutes, and when the window comes back to the front (or the PC wakes) once
/// 10 minutes have passed since the last look.
const CHECK_INTERVAL: Duration = Duration::from_secs(30 * 60);
const WAKE_INTERVAL: i64 = 10 * 60 * 1000;

fn numbers(version: &str) -> R<Vec<u32>> {
    let parts: Vec<&str> = version.split('.').collect();
    let good = parts.len() == 3
        && parts.iter().all(|p| {
            (1..=6).contains(&p.len())
                && p.bytes().all(|b| b.is_ascii_digit())
                && (*p == "0" || !p.starts_with('0'))
        });
    if !good {
        return Err("정식 버전 번호가 올바르지 않습니다.".into());
    }
    Ok(parts.iter().filter_map(|p| p.parse().ok()).collect())
}
pub fn compare_versions(a: &str, b: &str) -> R<Ordering> {
    Ok(numbers(a)?.cmp(&numbers(b)?))
}

/// The host and path of an address the updater may use.
pub fn allowed_url(url: &str) -> R<()> {
    let refused = "허용하지 않는 업데이트 주소입니다.";
    let rest = url.strip_prefix("https://").ok_or(refused)?;
    let end = rest.find(['/', '?', '#', '\\']).unwrap_or(rest.len());
    let (host, path) = rest.split_at(end);
    if host.contains(['@', ':']) {
        return Err(refused.into());
    }
    let path = path.split(['?', '#']).next().unwrap_or("");
    // A path that climbs out of the folder it names is not that folder.
    let climbs = path.contains('\\')
        || path
            .split('/')
            .any(|p| [".", ".."].contains(&p.to_lowercase().replace("%2e", ".").as_str()));
    let allowed = match host.to_lowercase().as_str() {
        "api.github.com" => path == format!("/repos/{REPOSITORY}/releases/latest"),
        "github.com" => path.starts_with(&format!("/{REPOSITORY}/releases/download/")),
        "release-assets.githubusercontent.com" | "objects.githubusercontent.com" => true,
        _ => false,
    };
    if allowed && !climbs {
        Ok(())
    } else {
        Err("공식 GitHub 배포 주소만 사용할 수 있습니다.".into())
    }
}
/// A GET over Windows' own TLS. `redirects`: how many are followed.
pub fn request(url: &str, redirects: u32) -> R<Answer> {
    let (status, _, length, body) = get(url, redirects)?;
    Ok(Answer {
        status,
        length,
        body,
    })
}
type Raw = (u16, Option<String>, u64, Box<dyn Read + Send>);
fn get(url: &str, redirects: u32) -> R<Raw> {
    use ureq::tls::{TlsConfig, TlsProvider};
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .max_redirects(redirects)
        .max_redirects_will_error(redirects > 0)
        .http_status_as_error(false)
        .timeout_connect(Some(Duration::from_secs(30)))
        .timeout_recv_response(Some(Duration::from_secs(30)))
        .user_agent("STM-Simulator-Updater")
        .tls_config(
            TlsConfig::builder()
                .provider(TlsProvider::NativeTls)
                .build(),
        )
        .build()
        .into();
    let mut request = agent.get(url);
    if url.starts_with("https://api.github.com/") {
        request = request
            .header("Accept", "application/vnd.github+json")
            .header("X-GitHub-Api-Version", "2022-11-28");
    }
    let answer = request.call().map_err(|e| match e {
        ureq::Error::Timeout(_) => "업데이트 서버 응답 시간이 초과되었습니다.".to_string(),
        e => e.to_string(),
    })?;
    let text = |name: &str| {
        let value = answer.headers().get(name)?.to_str().ok()?;
        Some(value.to_string())
    };
    let location = text("location");
    let length = text("content-length")
        .and_then(|n| n.parse().ok())
        .unwrap_or(0);
    let status = answer.status().as_u16();
    Ok((
        status,
        location,
        length,
        Box::new(answer.into_body().into_reader()),
    ))
}
/// An answer of GitHub: every address on the way is one the updater may use.
fn official(url: &str) -> R<Box<dyn Read + Send>> {
    let mut url = url.to_string();
    for _ in 0..=5 {
        allowed_url(&url)?;
        let (status, location, _, body) = get(&url, 0)?;
        match status {
            200 => return Ok(body),
            301 | 302 | 303 | 307 | 308 => {
                let next = location.unwrap_or_default();
                url = if next.starts_with('/') {
                    let host = url.split('/').nth(2).unwrap_or("");
                    format!("https://{host}{next}")
                } else {
                    next
                };
            }
            403 | 429 => {
                return Err("GitHub 요청 한도에 도달했습니다. 잠시 후 다시 확인하세요.".into())
            }
            _ => {
                return Err(format!(
                    "업데이트 서버에 연결하지 못했습니다 (HTTP {status})."
                ))
            }
        }
    }
    Err("업데이트 다운로드의 리디렉션이 너무 많습니다.".into())
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Info {
    pub version: String,
    pub filename: String,
    pub bytes: u64,
    pub url: String,
    pub manifest_url: String,
    /// Empty until the manifest was read.
    pub sha256: String,
}
/// The newer version a release offers, or none.
pub fn release_info(release: &Value, current: &str) -> R<Option<Info>> {
    if release["draft"] == true || release["prerelease"] == true {
        return Err("정식 릴리스만 업데이트할 수 있습니다.".into());
    }
    let tag = field(release, "tag_name");
    let version = tag.strip_prefix('v').unwrap_or(tag);
    if compare_versions(version, current)? != Ordering::Greater {
        return Ok(None);
    }
    // Prefer the fixed name; retain support for already published versioned assets.
    // A present but incomplete fixed-name upload must fail rather than fall back.
    let assets = list(release, "assets");
    let filename = if assets.iter().any(|a| a["name"] == "STM-Simulator.exe") {
        "STM-Simulator.exe".to_string()
    } else {
        format!("STM-Simulator-{version}-win-x64.exe")
    };
    let find = |name: &str| -> R<(&Value, String)> {
        let rows: Vec<&Value> = assets
            .iter()
            .filter(|a| a["name"] == name && a["state"] == "uploaded")
            .collect();
        let [asset] = rows.as_slice() else {
            return Err("릴리스 파일 게시가 완료되지 않았습니다. 잠시 후 다시 확인하세요.".into());
        };
        let expected = format!("https://github.com/{REPOSITORY}/releases/download/{tag}/{name}");
        if asset["browser_download_url"] != expected.as_str() {
            return Err("릴리스 파일 주소가 올바르지 않습니다.".into());
        }
        Ok((asset, expected))
    };
    let (exe, url) = find(&filename)?;
    let (_, manifest_url) = find("update-manifest.json")?;
    let bytes = exe["size"].as_u64().filter(|n| (2..=LIMIT).contains(n));
    let bytes = bytes.ok_or("실행 파일 크기가 올바르지 않습니다.")?;
    Ok(Some(Info {
        version: version.into(),
        filename,
        bytes,
        url,
        manifest_url,
        sha256: String::new(),
    }))
}
pub fn validate_manifest(manifest: &Value, info: Info) -> R<Info> {
    let hash = field(manifest, "sha256").to_lowercase();
    let good = manifest["schemaVersion"].as_f64() == Some(1.0)
        && manifest["version"] == info.version.as_str()
        && manifest["filename"] == info.filename.as_str()
        && manifest["bytes"].as_u64() == Some(info.bytes)
        && hash.len() == 64
        && hash.bytes().all(|b| b.is_ascii_hexdigit());
    if !good {
        return Err("업데이트 검증 정보가 릴리스와 일치하지 않습니다.".into());
    }
    Ok(Info {
        sha256: hash,
        ..info
    })
}
/// Whether a file is the EXE of the release: a plain file of its size and hash.
pub fn verify_file(path: &Path, info: &Info) -> R<()> {
    let meta = fs::symlink_metadata(path).map_err(|e| e.to_string())?;
    if !meta.is_file() || meta.len() != info.bytes {
        return Err("업데이트 파일 크기가 일치하지 않습니다.".into());
    }
    let mut file = fs::File::open(path).map_err(|e| e.to_string())?;
    let (mut hash, mut buffer, mut head) = (Sha256::new(), vec![0; 1 << 20], Vec::new());
    loop {
        let n = file.read(&mut buffer).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        if head.len() < 2 {
            head.extend_from_slice(&buffer[..n.min(2)]);
        }
        hash.update(&buffer[..n]);
    }
    if !head.starts_with(b"MZ") || hex(&hash.finalize()) != info.sha256 {
        return Err("업데이트 파일 검증에 실패했습니다. 다시 다운로드해 주세요.".into());
    }
    Ok(())
}

/// What the helper needs to replace the EXE.
pub struct Replacement<'a> {
    pub directory: &'a Path,
    pub source: &'a Path,
    pub target: &'a Path,
    pub info: &'a Info,
    /// The process whose end the helper waits for.
    pub pid: u32,
}
/// Starts the helper that replaces the EXE once the app has ended. The app stays open unless the helper has validated and
/// staged the replacement.
pub fn launch_helper(job: &Replacement) -> R<()> {
    let folder = job.directory.join(format!("apply-{}", &uuid()[..8]));
    write(
        folder.join("apply.ps1"),
        include_str!("../../../desktop/apply-update.ps1"),
    )?;
    let starter = folder.join("start.ps1");
    write(&starter, include_str!("../../../desktop/start-update.ps1"))?;
    let (ready, cancel) = (folder.join("ready"), folder.join("cancel"));
    let result = job.directory.join("last-result.json");
    remove(&result)?;
    let config = folder.join("job.json");
    let text = json!({"source": show(job.source), "target": show(job.target), "sha256": job.info.sha256, "bytes": job.info.bytes, "pid": job.pid, "token": uuid(), "result": show(&result), "ready": show(&ready), "cancel": show(&cancel)});
    write(&config, js_json(&text, 0))?;
    let root = std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".into());
    // File-based argv keeps paths out of executable command text and avoids deeply nested encoded commands.
    let mut command = Command::new(format!(
        "{root}\\System32\\WindowsPowerShell\\v1.0\\powershell.exe"
    ));
    command
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-File",
        ])
        .arg(&starter)
        .arg("-ConfigPath")
        .arg(&config)
        .current_dir(job.directory)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000);
    }
    let mut child = command.spawn().map_err(|e| e.to_string())?;
    for _ in 0..150 {
        if ready.exists() {
            return Ok(());
        }
        let failure = read_text(&result)
            .ok()
            .and_then(|t| serde_json::from_str::<Value>(t.trim_start_matches('\u{feff}')).ok());
        if let Some(failure) = failure.filter(|f| f["ok"] != true) {
            return Err(format!(
                "교체 도우미가 파일을 준비하지 못했습니다: {}",
                field(&failure, "message")
            ));
        }
        if let Some(status) = child
            .try_wait()
            .map_err(|e| e.to_string())?
            .filter(|s| !s.success())
        {
            let code = status.code().unwrap_or(-1);
            return Err(format!("업데이트 도우미를 실행하지 못했습니다 ({code}). updates/helper-error.log를 확인하세요."));
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    let _ = write(&cancel, "cancel");
    Err("업데이트 도우미 준비 시간이 초과되었습니다. 앱은 종료하지 않았습니다.".into())
}

/// Where versions come from and how one is put in place, so a test needs neither the network nor another process.
pub trait Service: Send + Sync {
    fn read(&self, url: &str, _cancel: &Cancel) -> R<Value> {
        let mut text = Vec::new();
        let limit = 2 * 1024 * 1024;
        official(url)?
            .take(limit + 1)
            .read_to_end(&mut text)
            .map_err(|e| e.to_string())?;
        if text.len() as u64 > limit {
            return Err("업데이트 정보가 너무 큽니다.".into());
        }
        serde_json::from_slice(&text).map_err(|e| e.to_string())
    }
    fn download(
        &self,
        info: &Info,
        path: &Path,
        cancel: &Cancel,
        on_progress: &dyn Fn(u64),
    ) -> R<()> {
        let mut body = official(&info.url)?;
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(path)
            .map_err(|e| e.to_string())?;
        let (mut bytes, mut told, mut buffer) = (0, Instant::now(), vec![0; 65_536]);
        loop {
            cancel.check()?;
            let n = body.read(&mut buffer).map_err(|e| e.to_string())?;
            if n == 0 {
                break;
            }
            bytes += n as u64;
            if bytes > info.bytes {
                return Err("다운로드 파일이 예상 크기를 초과했습니다.".into());
            }
            file.write_all(&buffer[..n]).map_err(|e| e.to_string())?;
            if told.elapsed() > Duration::from_millis(200) {
                on_progress(bytes);
                told = Instant::now();
            }
        }
        drop(file);
        verify_file(path, info)?;
        on_progress(bytes);
        Ok(())
    }
    fn apply(&self, job: &Replacement) -> R<()> {
        launch_helper(job)
    }
    fn now(&self) -> i64 {
        now_ms()
    }
}
pub struct GitHub;
impl Service for GitHub {}

pub struct Options {
    pub version: String,
    /// `updates` in the app's data folder.
    pub directory: PathBuf,
    /// The EXE to replace; none when this is not the distributed app.
    pub target: Option<PathBuf>,
    pub service: Box<dyn Service>,
    /// Hears every change of the state.
    pub on_state: Box<dyn Fn(Value) + Send + Sync>,
}
struct Kept {
    state: Value,
    automatic: bool,
    info: Option<Info>,
    /// A check or a download is under way.
    pending: bool,
    cancel: Cancel,
    last_check: i64,
    closed: bool,
    next: Option<Instant>,
}
struct Inner {
    options: Options,
    kept: Mutex<Kept>,
    finished: Condvar,
    timer: Condvar,
}
#[derive(Clone)]
pub struct Updater(Arc<Inner>);
impl Updater {
    pub fn new(options: Options) -> Self {
        let enabled = options.target.is_some();
        let message = if enabled {
            "새 버전을 자동으로 확인합니다."
        } else {
            "자동 업데이트는 Windows 포터블 배포 EXE에서 사용할 수 있습니다."
        };
        let state = json!({"phase": if enabled { "idle" } else { "unsupported" }, "currentVersion": options.version, "automatic": true, "message": message});
        Updater(Arc::new(Inner {
            options,
            kept: Mutex::new(Kept {
                state,
                automatic: true,
                info: None,
                pending: false,
                cancel: Cancel::default(),
                last_check: 0,
                closed: false,
                next: None,
            }),
            finished: Condvar::new(),
            timer: Condvar::new(),
        }))
    }
    fn kept(&self) -> MutexGuard<'_, Kept> {
        self.0.kept.lock().unwrap_or_else(|e| e.into_inner())
    }
    fn enabled(&self) -> bool {
        self.0.options.target.is_some()
    }
    fn file(&self, name: &str) -> PathBuf {
        self.0.options.directory.join(name)
    }
    pub fn snapshot(&self) -> Value {
        let kept = self.kept();
        let mut state = kept.state.clone();
        state["automatic"] = json!(kept.automatic);
        state
    }
    pub fn set(&self, phase: &str, extra: Value) -> Value {
        {
            let mut kept = self.kept();
            kept.state["phase"] = json!(phase);
            for (key, value) in extra.as_object().into_iter().flatten() {
                kept.state[key.as_str()] = value.clone();
            }
        }
        let state = self.snapshot();
        (self.0.options.on_state)(state.clone());
        state
    }
    fn phase(&self) -> String {
        field(&self.kept().state, "phase").to_string()
    }
    /// Reads the settings and what became of the last update, and starts looking for versions.
    pub fn init(&self) -> R<Value> {
        fs::create_dir_all(&self.0.options.directory).map_err(|e| e.to_string())?;
        let read = |name: &str| -> Option<Value> {
            let text = read_text(self.file(name)).ok()?;
            serde_json::from_str(text.trim_start_matches('\u{feff}')).ok()
        };
        if let Some(saved) = read("settings.json") {
            self.kept().automatic = saved["automatic"] != false;
        }
        if let Some(result) = read("last-result.json") {
            if result["ok"] == false {
                self.set("error", json!({"message": "이전 업데이트를 적용하지 못했습니다. 파일 권한과 EXE 폴더의 백업 파일을 확인하세요."}));
            }
            let _ = remove(self.file("last-result.json"));
        }
        if self.enabled() {
            let updater = self.clone();
            std::thread::spawn(move || updater.keep_time());
        }
        self.schedule(Duration::from_secs(8));
        Ok(self.snapshot())
    }
    /// Checks when it is time, until the app closes.
    fn keep_time(&self) {
        loop {
            {
                let mut kept = self.kept();
                loop {
                    if kept.closed {
                        return;
                    }
                    let wait = kept.next.map_or(CHECK_INTERVAL, |at| {
                        at.saturating_duration_since(Instant::now())
                    });
                    if wait.is_zero() {
                        break;
                    }
                    kept = self
                        .0
                        .timer
                        .wait_timeout(kept, wait)
                        .unwrap_or_else(|e| e.into_inner())
                        .0;
                }
                kept.next = None;
            }
            self.check(true);
            self.schedule(CHECK_INTERVAL);
        }
    }
    fn schedule(&self, delay: Duration) {
        let mut kept = self.kept();
        let on = !kept.closed && self.enabled() && kept.automatic;
        kept.next = on.then(|| Instant::now() + delay);
        self.0.timer.notify_all();
    }
    /// The window was focused or the PC resumed: check now if the last check is old enough.
    pub fn wake(&self) -> bool {
        {
            let kept = self.kept();
            let recent = self.0.options.service.now() - kept.last_check < WAKE_INTERVAL;
            if kept.closed || !self.enabled() || !kept.automatic || kept.pending || recent {
                return false;
            }
        }
        let updater = self.clone();
        std::thread::spawn(move || {
            updater.check(true);
            updater.schedule(CHECK_INTERVAL);
        });
        true
    }
    pub fn configure(&self, automatic: &Value) -> R<Value> {
        let automatic = automatic
            .as_bool()
            .ok_or("업데이트 설정이 올바르지 않습니다.")?;
        write(
            self.file("settings.json"),
            json!({"automatic": automatic}).to_string(),
        )?;
        self.kept().automatic = automatic;
        self.schedule(Duration::from_secs(1));
        let state = self.snapshot();
        (self.0.options.on_state)(state.clone());
        Ok(state)
    }
    /// Begins work that only one may do at a time; when it is under way already, waits for its end and gives none.
    fn begin(&self) -> Option<Cancel> {
        let mut kept = self.kept();
        if kept.pending {
            while kept.pending {
                kept = self
                    .0
                    .finished
                    .wait(kept)
                    .unwrap_or_else(|e| e.into_inner());
            }
            return None;
        }
        let settled = ["ready", "installing"].contains(&field(&kept.state, "phase"));
        if kept.closed || !self.enabled() || settled {
            return None;
        }
        kept.pending = true;
        kept.cancel = Cancel::default();
        Some(kept.cancel.clone())
    }
    fn end(&self) {
        self.kept().pending = false;
        self.0.finished.notify_all();
    }
    /// Looks for a new version; `auto`: and downloads it when updates are automatic.
    pub fn check(&self, auto: bool) -> Value {
        let Some(cancel) = self.begin() else {
            return self.snapshot();
        };
        let before = self.phase();
        let state = match self.do_check(auto, &cancel) {
            Ok(state) => state,
            Err(_) if self.kept().closed => self.snapshot(),
            // A background check that fails (offline, rate limit) keeps what was already known; it tries again later.
            Err(error) if auto && ["idle", "current", "available"].contains(&before.as_str()) => self.set(
                &before,
                json!({"message": format!("업데이트를 확인하지 못했습니다({error}). 잠시 후 다시 확인합니다.")}),
            ),
            Err(error) => self.set("error", json!({"message": error})),
        };
        self.end();
        state
    }
    fn do_check(&self, auto: bool, cancel: &Cancel) -> R<Value> {
        let service = &self.0.options.service;
        let now = service.now();
        self.kept().last_check = now;
        self.set("checking", json!({"message": "GitHub에서 새 버전을 확인하고 있습니다.", "progress": 0, "checkedAt": iso(now)}));
        let release = service.read(LATEST, cancel)?;
        let Some(info) = release_info(&release, &self.0.options.version)? else {
            self.kept().info = None;
            return Ok(self.set(
                "current",
                json!({"message": "최신 버전을 사용하고 있습니다.", "latestVersion": null}),
            ));
        };
        let info = validate_manifest(&service.read(&info.manifest_url, cancel)?, info)?;
        self.kept().info = Some(info.clone());
        let state = self.set("available", json!({"latestVersion": info.version, "message": format!("새 버전 {}을 사용할 수 있습니다.", info.version)}));
        if auto && self.kept().automatic {
            return self.do_download(&info, cancel);
        }
        Ok(state)
    }
    pub fn download(&self) -> Value {
        let info = self.kept().info.clone();
        let Some((info, cancel)) = info.and_then(|info| Some((info, self.begin()?))) else {
            return self.snapshot();
        };
        let state = self.do_download(&info, &cancel).unwrap_or_else(|error| {
            if self.kept().closed {
                self.snapshot()
            } else {
                self.set("error", json!({"message": error}))
            }
        });
        self.end();
        state
    }
    fn do_download(&self, info: &Info, cancel: &Cancel) -> R<Value> {
        let destination = self.file("pending.exe");
        let partial = self.file(&format!("download-{}.part", uuid()));
        self.set("downloading", json!({"progress": 0, "message": format!("버전 {}을 다운로드하고 있습니다.", info.version)}));
        let ready = || {
            self.set("ready", json!({"progress": 100, "message": format!("버전 {} 준비 완료. 재시작하면 적용됩니다.", info.version)}))
        };
        if verify_file(&destination, info).is_ok() {
            return Ok(ready());
        }
        let progress = |bytes: u64| {
            self.set(
                "downloading",
                json!({"progress": (bytes * 100 / info.bytes).min(100)}),
            );
        };
        let work = || -> R<()> {
            self.0
                .options
                .service
                .download(info, &partial, cancel, &progress)?;
            verify_file(&partial, info)?;
            remove(&destination)?;
            fs::rename(&partial, &destination).map_err(|e| e.to_string())
        };
        let done = work();
        let _ = remove(&partial);
        done.map(|()| ready())
    }
    /// Hands the downloaded version to the helper; the app has to end after this.
    pub fn install(&self) -> R<bool> {
        let info = {
            let kept = self.kept();
            let ready =
                !kept.closed && self.enabled() && !kept.pending && kept.state["phase"] == "ready";
            kept.info
                .clone()
                .filter(|_| ready)
                .ok_or("먼저 업데이트 다운로드를 완료하세요.")?
        };
        self.set(
            "installing",
            json!({"message": "작업을 저장했습니다. 업데이트를 적용합니다."}),
        );
        self.do_install(&info).map(|()| true).inspect_err(|error| {
            self.set("ready", json!({"message": format!("적용하지 못했습니다: {error} EXE 폴더의 쓰기 권한을 확인하세요.")}));
        })
    }
    fn do_install(&self, info: &Info) -> R<()> {
        let source = self.file("pending.exe");
        verify_file(&source, info)?;
        let target = self.0.options.target.as_deref().unwrap_or(Path::new(""));
        let exe = target
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("exe"));
        if !target.is_absolute() || !exe {
            return Err("포터블 EXE 경로를 확인하지 못했습니다.".into());
        }
        if !fs::symlink_metadata(target)
            .map_err(|e| e.to_string())?
            .is_file()
        {
            return Err("포터블 EXE가 실제 파일이 아닙니다.".into());
        }
        let probe = target.with_file_name(format!(".stm-update-{}.tmp", uuid()));
        fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&probe)
            .map_err(|e| e.to_string())?;
        remove(&probe)?;
        self.0.options.service.apply(&Replacement {
            directory: &self.0.options.directory,
            source: &source,
            target,
            info,
            pid: std::process::id(),
        })
    }
    pub fn close(&self) {
        let mut kept = self.kept();
        kept.closed = true;
        kept.cancel.cancel();
        self.0.timer.notify_all();
    }
}
