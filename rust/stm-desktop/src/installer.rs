//! In-app installer for the tools a real-board build needs (개발 도구 → 필요한 도구 설치).
//! It mirrors scripts/setup-native-tools.ps1 without Git: release zips are checked against pinned SHA-256 values, and the
//! STM32CubeF4/F1 and Renesas FSP subsets come from GitHub at fixed commits, every kept file verified against
//! desktop/tool-manifest.json (F4), tool-manifest-f1.json (F1) and tool-manifest-fsp.json (FSP). Everything lands in
//! %LOCALAPPDATA%/STM-Simulator-Tools, which `detect_tools` reads.

use crate::files::{exists, remove, write};
use crate::native_build::{tool, tools_folder, Tools};
use crate::process::{execute, Cancel, Run};
use crate::util::{field, hex, is_ascii, join, last, list, sha256, show, R};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::LazyLock;
use std::time::Duration;

/// An answer of a web server.
pub struct Answer {
    pub status: u16,
    /// The size it says it has, or 0.
    pub length: u64,
    pub body: Box<dyn Read + Send>,
}
/// Where the files come from, so a test can use small local packages instead of the network.
pub trait Web: Sync {
    fn get(&self, url: &str) -> R<Answer>;
}
/// HTTPS, following redirects.
pub struct Https;
impl Web for Https {
    fn get(&self, url: &str) -> R<Answer> {
        crate::updater::request(url, 10)
    }
}

/// A tool the app can install: a release zip checked as a whole, or files at fixed commits checked one by one.
pub struct Item {
    pub id: String,
    pub keys: Vec<String>,
    pub label: String,
    pub bytes: u64,
    /// The file that is there when it is installed.
    pub check: String,
    pub source: String,
    pub from: From,
}
pub enum From {
    Release { url: String, sha256: String },
    Sources(Value),
}
fn release(
    id: &str,
    keys: &[&str],
    label: &str,
    bytes: u64,
    url: &str,
    sha256: &str,
    check: &str,
) -> Item {
    Item {
        id: id.into(),
        keys: keys.iter().map(|k| k.to_string()).collect(),
        label: label.into(),
        bytes,
        check: check.into(),
        source: "github.com".into(),
        from: From::Release {
            url: url.into(),
            sha256: sha256.into(),
        },
    }
}
fn sources(
    id: &str,
    label: &str,
    megabytes: u64,
    check: &str,
    source: &str,
    manifest: &str,
) -> Item {
    Item {
        id: id.into(),
        keys: vec![id.into()],
        label: label.into(),
        bytes: megabytes * 1024 * 1024,
        check: check.into(),
        source: source.into(),
        from: From::Sources(serde_json::from_str(manifest).unwrap_or_default()),
    }
}
/// The tools in install order.
pub static ITEMS: LazyLock<Vec<Item>> = LazyLock::new(|| {
    vec![
        release("gcc", &["armGcc", "armGdb"], "ARM GCC 15.2.1 · GDB 포함 (xPack)", 335_571_206,
            "https://github.com/xpack-dev-tools/arm-none-eabi-gcc-xpack/releases/download/v15.2.1-1.1/xpack-arm-none-eabi-gcc-15.2.1-1.1-win32-x64.zip",
            "bae6a3d1667697ce750c3b13d6d26d80973ecedc2cc87bf04869e83447fd93ea",
            "xpack-arm-none-eabi-gcc-15.2.1-1.1/bin/arm-none-eabi-gcc.exe"),
        sources("cube", "STM32CubeF4 v1.28.3 · HAL·CMSIS 드라이버 (NUCLEO-F446RE)", 10,
            "STM32CubeF4/Drivers/STM32F4xx_HAL_Driver/Inc/stm32f4xx_hal.h", "github.com/STMicroelectronics",
            include_str!("../../../desktop/tool-manifest.json")),
        sources("cubeF1", "STM32CubeF1 v1.8.7 · HAL·CMSIS 드라이버 (NUCLEO-F103RB)", 3,
            "STM32CubeF1/Drivers/STM32F1xx_HAL_Driver/Inc/stm32f1xx_hal.h", "github.com/STMicroelectronics",
            include_str!("../../../desktop/tool-manifest-f1.json")),
        // Renesas FSP for the RA boards (FPB-RA6E1): BSP, RA6E1 CMSIS device files, drivers and board files
        // (BSD-3-Clause).
        sources("fsp", "Renesas FSP v6.6.0 · BSP·드라이버 (FPB-RA6E1)", 8,
            "FSP/ra/fsp/src/r_spi/r_spi.c", "github.com/renesas",
            include_str!("../../../desktop/tool-manifest-fsp.json")),
        release("openocd", &["openocd"], "OpenOCD 0.12.0 · ST-LINK 연결 (xPack)", 3_225_998,
            "https://github.com/xpack-dev-tools/openocd-xpack/releases/download/v0.12.0-7/xpack-openocd-0.12.0-7-win32-x64.zip",
            "6bfd3c97135aafef8affc9af1acf34fd0e2b9ca26044506f6abd7f95b7630052",
            "xpack-openocd-0.12.0-7/bin/openocd.exe"),
        release("clangd", &["clangd"], "clangd 23.1.0 · 코드 분석", 29_690_805,
            "https://github.com/clangd/clangd/releases/download/23.1.0/clangd-windows-23.1.0.zip",
            "23412a240756a162e7b98a282f36aa2a23a88db5ce16a0cbc4fef7253768c810",
            "clangd_23.1.0/bin/clangd.exe"),
    ]
});

/// The tools that are still missing, in install order.
pub fn install_plan(tools: &Tools) -> Value {
    ITEMS
        .iter()
        .filter(|item| item.keys.iter().any(|key| tool(tools, key).is_empty()))
        .map(|i| json!({"id": i.id, "label": i.label, "bytes": i.bytes, "source": i.source}))
        .collect()
}

/// What an installation needs, and who hears of it: {id, phase: 'download'|'extract'|'verify'|'done'|'skipped',
/// received, total}.
pub struct Job<'a> {
    pub web: &'a dyn Web,
    pub cancel: &'a Cancel,
    pub on_progress: &'a dyn Fn(Value),
}
/// Writes the file at `url` to `file` and gives its SHA-256.
fn download(url: &str, file: &Path, job: &Job, on_bytes: &dyn Fn(u64, u64)) -> R<String> {
    job.cancel.check()?;
    let mut answer = job.web.get(url)?;
    if !(200..300).contains(&answer.status) {
        return Err(format!("다운로드 실패 ({}): {url}", answer.status));
    }
    let mut out = fs::File::create(file).map_err(|e| e.to_string())?;
    let (mut hash, mut received) = (Sha256::new(), 0);
    let mut buffer = vec![0; 65_536];
    loop {
        job.cancel.check()?;
        let n = answer.body.read(&mut buffer).map_err(|e| e.to_string())?;
        if n == 0 {
            return Ok(hex(&hash.finalize()));
        }
        hash.update(&buffer[..n]);
        out.write_all(&buffer[..n]).map_err(|e| e.to_string())?;
        received += n as u64;
        on_bytes(received, answer.length);
    }
}
/// Windows 10+ ships bsdtar, which reads zip archives.
fn extract(zip: &Path, into: &Path, cancel: &Cancel) -> R<()> {
    let root = std::env::var("SystemRoot").unwrap_or_else(|_| "C:/Windows".into());
    let args = ["-xf".to_string(), show(zip), "-C".into(), show(into)];
    let run = Run {
        cancel: Some(cancel),
        timeout: Duration::from_secs(1800),
        ..Run::default()
    };
    let done = execute(
        &show(join(root, "System32/tar.exe")),
        &args,
        &run,
        &mut |_| {},
    )
    .map_err(|e| format!("압축 해제 실패: {e}"))?;
    if done.code == Some(0) {
        Ok(())
    } else {
        Err(format!("압축 해제 실패: {}", last(&done.stderr, 1500)))
    }
}
fn fresh(folder: &Path) -> R<()> {
    remove(folder)?;
    fs::create_dir_all(folder).map_err(|e| e.to_string())
}
/// Puts a finished folder in the place of the old one.
fn put(stage: &Path, place: &Path) -> R<()> {
    remove(place)?;
    fs::rename(stage, place).map_err(|e| e.to_string())
}

pub fn install_release(item: &Item, root: &Path, job: &Job) -> R<()> {
    let From::Release { url, sha256 } = &item.from else {
        return Err("설치할 도구를 확인하세요.".into());
    };
    let zip = root.join(format!("{}.zip.partial", item.id));
    let stage = root.join(format!(".extract-{}", item.id));
    let work = || -> R<()> {
        let digest = download(url, &zip, job, &|received, total| {
            let total = if total > 0 { total } else { item.bytes };
            (job.on_progress)(
                json!({"id": item.id, "phase": "download", "received": received, "total": total}),
            );
        })?;
        if digest != *sha256 {
            return Err(format!(
                "{}: SHA-256 검증 실패 (받은 파일이 고정된 해시와 다릅니다)",
                item.label
            ));
        }
        (job.on_progress)(json!({"id": item.id, "phase": "extract"}));
        fresh(&stage)?;
        extract(&zip, &stage, job.cancel)?;
        if !exists(join(&stage, &item.check)) {
            return Err(format!(
                "{}: 압축 안에 {}가 없습니다.",
                item.label, item.check
            ));
        }
        let top = item.check.split('/').next().unwrap_or("");
        put(&stage.join(top), &root.join(top))
    };
    let done = work();
    remove(&zip)?;
    remove(&stage)?;
    done
}
pub fn install_sources(item: &Item, root: &Path, job: &Job) -> R<()> {
    let From::Sources(manifest) = &item.from else {
        return Err("설치할 도구를 확인하세요.".into());
    };
    let folder = item.check.split('/').next().unwrap_or("");
    let stage = root.join(format!("{folder}.partial"));
    let work_folder = root.join(format!(".extract-{}", item.id));
    let sources = list(manifest, "sources");
    let all: usize = sources.iter().map(|s| list(s, "files").len()).sum();
    let mut done = 0;
    let mut keep = |source: &Value, file: &Value, bytes: &[u8]| -> R<()> {
        let path = field(file, "path");
        if sha256(bytes) != field(file, "sha256") {
            let commit = field(source, "commit");
            return Err(format!(
                "{folder}: {path} 검증 실패 ({}@{})",
                field(source, "repo"),
                &commit[..commit.len().min(7)]
            ));
        }
        write(join(join(&stage, field(source, "into")), path), bytes)?;
        done += 1;
        (job.on_progress)(
            json!({"id": item.id, "phase": "verify", "received": done, "total": all}),
        );
        Ok(())
    };
    let mut work = || -> R<()> {
        fresh(&stage)?;
        for source in sources {
            let (repo, commit) = (field(source, "repo"), field(source, "commit"));
            if source["archive"] == true {
                let zip = root.join(format!("{}-source.zip.partial", item.id));
                fresh(&work_folder)?;
                let url = format!("https://codeload.github.com/{repo}/zip/{commit}");
                let got = download(&url, &zip, job, &|received, _| {
                    (job.on_progress)(json!({"id": item.id, "phase": "download", "received": received, "total": 0}));
                })
                .and_then(|_| extract(&zip, &work_folder, job.cancel));
                remove(&zip)?;
                got?;
                let top = crate::files::names(&work_folder)
                    .into_iter()
                    .next()
                    .unwrap_or_default();
                for file in list(source, "files") {
                    let path = field(file, "path");
                    let bytes = fs::read(join(work_folder.join(&top), path))
                        .map_err(|_| format!("{folder}: 압축 안에 {path}가 없습니다."))?;
                    keep(source, file, &bytes)?;
                }
            } else {
                for file in list(source, "files") {
                    let path = field(file, "path");
                    let url = format!("https://raw.githubusercontent.com/{repo}/{commit}/{path}");
                    keep(source, file, &fetch(&url, path, job)?)?;
                }
            }
        }
        put(&stage, &root.join(folder))
    };
    let result = work();
    remove(&stage)?;
    remove(&work_folder)?;
    result
}
/// One file at a time: a dropped connection retries that file (up to 3 tries) instead of failing the install.
fn fetch(url: &str, path: &str, job: &Job) -> R<Vec<u8>> {
    let once = || -> R<Vec<u8>> {
        job.cancel.check()?;
        let mut answer = job.web.get(url)?;
        if !(200..300).contains(&answer.status) {
            return Err(format!("다운로드 실패 ({}): {path}", answer.status));
        }
        let mut bytes = Vec::new();
        answer
            .body
            .read_to_end(&mut bytes)
            .map_err(|e| e.to_string())?;
        Ok(bytes)
    };
    let mut attempt = 1;
    loop {
        match once() {
            Err(error) if job.cancel.is_cancelled() || attempt >= 3 => return Err(error),
            Err(_) => std::thread::sleep(Duration::from_millis(500 * attempt)),
            done => return done,
        }
        attempt += 1;
    }
}

/// Installs the given ids (missing ones only) into `root`.
pub fn install_tools(ids: &Value, root: Option<PathBuf>, job: &Job) -> R<PathBuf> {
    let ids: Option<Vec<&str>> = ids
        .as_array()
        .and_then(|ids| ids.iter().map(Value::as_str).collect());
    let ids = ids
        .filter(|ids| ids.iter().all(|id| ITEMS.iter().any(|item| item.id == *id)))
        .ok_or("설치할 도구를 확인하세요.")?;
    let root = root.unwrap_or_else(tools_folder);
    if !is_ascii(&show(&root)) {
        return Err(
            "도구 설치 경로에 한글이 있습니다. 개발 도구 설치 스크립트로 영문 경로에 설치하세요."
                .into(),
        );
    }
    fs::create_dir_all(&root).map_err(|e| e.to_string())?;
    for item in ITEMS.iter().filter(|item| ids.contains(&item.id.as_str())) {
        if exists(join(&root, &item.check)) {
            (job.on_progress)(json!({"id": item.id, "phase": "skipped"}));
            continue;
        }
        match item.from {
            From::Release { .. } => install_release(item, &root, job)?,
            From::Sources(_) => install_sources(item, &root, job)?,
        }
        (job.on_progress)(json!({"id": item.id, "phase": "done"}));
    }
    Ok(root)
}
