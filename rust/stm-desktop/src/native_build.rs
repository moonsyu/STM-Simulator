//! The tools of the PC and the builds made with them: ARM GCC with the STM32Cube HAL or Renesas FSP, and Windows GCC.

use crate::files::{exists, folders, is_file, names, remove, write};
use crate::jlink;
use crate::objects::Objects;
use crate::process::{execute, output_of, Cancel, Run};
use crate::ra_build::{fsp_ready, prepare_ra};
use crate::util::{
    basename, core, env, field, home, is_ascii, join, js_json, list, sha256, show, tail, uuid, R,
};
use regex_lite::Regex;
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, UNIX_EPOCH};

pub const TOOL_KEYS: [&str; 11] = [
    "armGcc",
    "armGdb",
    "cube",
    "cubeF1",
    "fsp",
    "hostGcc",
    "hostGdb",
    "clangd",
    "openocd",
    "jlink",
    "buildRoot",
];
/// key → path; an empty one is not there.
pub type Tools = Map<String, Value>;
pub fn tool<'a>(tools: &'a Tools, key: &str) -> &'a str {
    tools.get(key).and_then(Value::as_str).unwrap_or("")
}

/// The ARM build per MCU family: SDK tool key and layout, CPU flags and startup file.
pub struct Sdk {
    pub family: &'static str,
    pub key: &'static str,
    pub name: &'static str,
    pub hal: &'static str,
    pub device: &'static str,
    pub prefix: &'static str,
    cpu: &'static [&'static str],
    pub startup: &'static str,
}
pub const SDKS: [Sdk; 2] = [
    Sdk {
        family: "STM32F446RE",
        key: "cube",
        name: "STM32CubeF4",
        hal: "STM32F4xx_HAL_Driver",
        device: "STM32F4xx",
        prefix: "stm32f4xx",
        cpu: &[
            "-mcpu=cortex-m4",
            "-mthumb",
            "-mfpu=fpv4-sp-d16",
            "-mfloat-abi=hard",
            "-DSTM32F446xx",
        ],
        startup: "startup_stm32f446xx.s",
    },
    Sdk {
        family: "STM32F103RB",
        key: "cubeF1",
        name: "STM32CubeF1",
        hal: "STM32F1xx_HAL_Driver",
        device: "STM32F1xx",
        prefix: "stm32f1xx",
        cpu: &[
            "-mcpu=cortex-m3",
            "-mthumb",
            "-mfloat-abi=soft",
            "-DSTM32F103xB",
        ],
        startup: "startup_stm32f103xb.s",
    },
];
fn hal_header(root: &str, sdk: &Sdk) -> PathBuf {
    join(
        root,
        &format!("Drivers/{}/Inc/{}_hal.h", sdk.hal, sdk.prefix),
    )
}
/// Renesas RA families build with FSP (`ra_build.rs`), not an STM32Cube SDK.
pub fn is_ra(project: &Value) -> bool {
    project["mcu"]["family"] == "R7FA6E10F"
}
fn family_of(project: &Value) -> &str {
    match field(&project["mcu"], "family") {
        "" => "STM32F446RE",
        family => family,
    }
}

// ---------------------------------------------------------------- the tools

fn find_executable(name: &str, extra: &[PathBuf]) -> String {
    let path = std::env::var_os("PATH").unwrap_or_default();
    extra
        .iter()
        .cloned()
        .chain(std::env::split_paths(&path).filter(|p| !p.as_os_str().is_empty()))
        .map(|dir| dir.join(format!("{name}.exe")))
        .find(|p| exists(p))
        .map(show)
        .unwrap_or_default()
}
fn newest(names: &[String], prefix: &str) -> Option<String> {
    names
        .iter()
        .filter(|n| n.starts_with(prefix))
        .max()
        .cloned()
}
/// Where the app installs its tools.
pub fn tools_folder() -> PathBuf {
    env("LOCALAPPDATA")
        .map_or_else(home, PathBuf::from)
        .join("STM-Simulator-Tools")
}
/// The tools of this PC. A saved path that no longer exists (or was mistyped) is detected again instead of being kept.
pub fn detect_tools(current: &Tools) -> Tools {
    let mut tools = Tools::new();
    for key in TOOL_KEYS {
        let value = tool(current, key);
        let kept = !value.is_empty() && (key == "buildRoot" || exists(value));
        tools.insert(key.into(), json!(if kept { value } else { "" }));
    }
    fn set(tools: &mut Tools, key: &str, value: impl AsRef<Path>) {
        tools.insert(key.into(), json!(show(value)));
    }
    let local = tools_folder();
    let installs = names(&local);
    let mut arm: Vec<PathBuf> = newest(&installs, "xpack-arm-none-eabi-gcc-")
        .map(|n| local.join(n).join("bin"))
        .into_iter()
        .collect();
    for (key, prefix, exe) in [
        ("openocd", "xpack-openocd-", "bin/openocd.exe"),
        ("clangd", "clangd_", "bin/clangd.exe"),
    ] {
        if let Some(found) = newest(&installs, prefix).filter(|_| tool(&tools, key).is_empty()) {
            set(&mut tools, key, join(local.join(found), exe));
        }
    }
    for sdk in &SDKS {
        let root = local.join(sdk.name);
        if tool(&tools, sdk.key).is_empty() && exists(hal_header(&show(&root), sdk)) {
            set(&mut tools, sdk.key, root);
        }
    }
    let programs = env("ProgramFiles").unwrap_or_else(|| "C:/Program Files".into());
    // Bounded discovery, never crawl the user's drive.
    for parent in [
        join(programs, "Arm GNU Toolchain arm-none-eabi"),
        join("C:\\", "ST"),
        join(home(), ".local/xPacks/@xpack-dev-tools/arm-none-eabi-gcc"),
    ] {
        arm.extend(
            folders(&parent)
                .into_iter()
                .map(|n| parent.join(n).join("bin")),
        );
    }
    // STM32CubeIDE (C:/ST/STM32CubeIDE_x.y.z) bundles GNU Tools for STM32 and OpenOCD in its plugins folder.
    let mut openocd = Vec::new();
    for plugins in cube_ide_plugins() {
        for name in names(&plugins).into_iter().rev() {
            let bin = join(plugins.join(&name), "tools/bin");
            if name.contains(".gnu-tools-for-stm32.") && name.contains(".win32_") {
                arm.push(bin);
            } else if name.contains(".externaltools.openocd.win32_") {
                openocd.push(bin);
            }
        }
    }
    if let Some(folder) =
        env("ARM_GCC").and_then(|gcc| Path::new(&gcc).parent().map(Path::to_path_buf))
    {
        arm.insert(0, folder);
    }
    let host = ["C:\\msys64\\ucrt64\\bin", "C:\\msys64\\mingw64\\bin"]
        .map(PathBuf::from)
        .to_vec();
    let mut llvm = vec![PathBuf::from("C:\\Program Files\\LLVM\\bin")];
    llvm.extend(host.clone());
    for (key, name, dirs) in [
        ("armGcc", "arm-none-eabi-gcc", &arm),
        ("armGdb", "arm-none-eabi-gdb", &arm),
        ("hostGcc", "gcc", &host),
        ("hostGdb", "gdb", &host),
        ("clangd", "clangd", &llvm),
        ("openocd", "openocd", &openocd),
    ] {
        if tool(&tools, key).is_empty() {
            set(&mut tools, key, find_executable(name, dirs));
        }
    }
    // SEGGER J-Link Software (FPB-RA6E1's on-board J-Link): C:/Program Files/SEGGER/JLink*/JLink.exe.
    if tool(&tools, "jlink").is_empty() {
        set(&mut tools, "jlink", jlink::find_jlink());
    }
    // Renesas FSP: the app's install or FSP_ROOT; e² studio / RASC's FSP packs are not a source tree (not used).
    if tool(&tools, "fsp").is_empty() && fsp_ready(&show(local.join("FSP"))) {
        set(&mut tools, "fsp", local.join("FSP"));
    }
    if let Some(root) = env("FSP_ROOT").filter(|root| fsp_ready(root)) {
        set(&mut tools, "fsp", root);
    }
    // STM32CubeMX/IDE firmware packages live in ~/STM32Cube/Repository/STM32Cube_FW_F4_Vx (and _F1_).
    for sdk in &SDKS {
        if !tool(&tools, sdk.key).is_empty() {
            continue;
        }
        let series = &sdk.family[5..7];
        let parent = join(home(), "STM32Cube/Repository");
        let found = names(&parent)
            .into_iter()
            .rev()
            .filter(|n| n.starts_with(&format!("STM32Cube_FW_{series}_")))
            .map(|n| parent.join(n))
            .find(|root| exists(hal_header(&show(root), sdk)));
        if let Some(root) = found {
            set(&mut tools, sdk.key, root);
        }
        if let Some(root) = env(&format!("STM32CUBE_{series}_ROOT")) {
            set(&mut tools, sdk.key, root);
        }
    }
    tools
}
/// The plugins folder of every STM32CubeIDE in C:/ST.
pub fn cube_ide_plugins() -> Vec<PathBuf> {
    folders("C:\\ST")
        .into_iter()
        .filter(|n| n.to_lowercase().starts_with("stm32cubeide"))
        .map(|n| join("C:\\ST", &format!("{n}/STM32CubeIDE/plugins")))
        .collect()
}
pub fn validate_tools(value: &Value) -> R<Tools> {
    let given = value.as_object().ok_or("개발 도구 설정을 확인하세요.")?;
    let mut out = Tools::new();
    for key in TOOL_KEYS {
        let path = match given.get(key) {
            None | Some(Value::Null) => "",
            Some(Value::String(path))
                if path.len() <= 2048
                    && !path.contains(['\r', '\n', '\0'])
                    && (path.is_empty() || Path::new(path).is_absolute()) =>
            {
                path
            }
            Some(_) => return Err("도구는 절대 경로로 지정하세요.".into()),
        };
        out.insert(key.into(), json!(path));
    }
    Ok(out)
}
fn probe(tools: &Tools, key: &str) -> R<(bool, String)> {
    let path = tool(tools, key);
    let ok = |message: &str| Ok((true, message.to_string()));
    match key {
        _ if path.is_empty() => Ok((false, "설정되지 않음".into())),
        "buildRoot" if !is_ascii(path) => Err("영문 경로를 선택하세요.".into()),
        "buildRoot" => ok(path),
        "jlink" if !exists(jlink::gdb_server_of(path)) => {
            Err("같은 폴더에 JLinkGDBServerCL.exe가 없습니다.".into())
        }
        "jlink" => ok("SEGGER J-Link Commander / GDB Server"),
        "fsp" if !fsp_ready(path) => {
            Err("Renesas FSP의 ra/fsp/src/bsp 폴더를 찾을 수 없습니다.".into())
        }
        "fsp" => ok("Renesas FSP BSP / 드라이버"),
        "cube" | "cubeF1" => {
            let sdk = SDKS.iter().find(|s| s.key == key).ok_or("SDK")?;
            if !exists(hal_header(path, sdk)) {
                return Err(format!("{} Drivers 폴더를 찾을 수 없습니다.", sdk.name));
            }
            Ok((true, format!("{} HAL / CMSIS", sdk.name)))
        }
        _ => {
            let r = output_of(path, &["--version".into()], Duration::from_secs(8))?;
            let text = if r.stdout.is_empty() {
                r.stderr
            } else {
                r.stdout
            };
            Ok((
                r.code == Some(0),
                text.split('\n').next().unwrap_or("").to_string(),
            ))
        }
    }
}
/// What each tool answers: key → {ok, message}. The programs are asked at the same time.
pub fn probe_tools(tools: &Tools) -> Value {
    let answers: Vec<Value> = std::thread::scope(|scope| {
        TOOL_KEYS
            .map(|key| {
                scope.spawn(move || probe(tools, key).unwrap_or_else(|message| (false, message)))
            })
            .into_iter()
            .map(|asked| {
                let (ok, message) = asked.join().unwrap_or((false, String::new()));
                json!({"ok": ok, "message": message})
            })
            .collect()
    });
    TOOL_KEYS
        .iter()
        .map(|k| k.to_string())
        .zip(answers)
        .collect::<Map<_, _>>()
        .into()
}

// ---------------------------------------------------------------- a build

/// What the compiler and the linker reported, as the 문제 list shows it. Linker errors with a source location
/// ("main.c:12:(.text.main+0x8): undefined reference to `foo'") are listed too.
pub fn diagnostics_from(text: &str) -> Vec<Value> {
    static LINK: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"^(.+?):(\d+):(?:\([^)]*\):)?\s*((?:undefined reference to|multiple definition of) [^;]*)").unwrap()
    });
    static COMPILE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"^(.+?):(\d+):(\d+):\s*(fatal error|error|warning|note):\s*(.*)$").unwrap()
    });
    let number = |text: &str| text.parse::<u64>().unwrap_or(0);
    text.lines()
        .filter_map(|line| {
            if let Some(m) = LINK.captures(line) {
                return Some(json!({"file": basename(&m[1]), "line": number(&m[2]), "column": 1, "severity": "error", "message": format!("링크: {}", &m[3]), "path": &m[1]}));
            }
            let m = COMPILE.captures(line)?;
            let severity = match &m[4] {
                "warning" => "warning",
                "note" => "info",
                _ => "error",
            };
            Some(json!({"file": basename(&m[1]), "line": number(&m[2]), "column": number(&m[3]), "severity": severity, "message": &m[5], "path": &m[1]}))
        })
        .collect()
}
/// What a build depends on: the same for the same sources, settings and configuration.
pub fn fingerprint(project: &Value, config: &Value) -> String {
    let parts = json!([
        project["code"],
        project["firmware"],
        project["mcu"],
        project["ide"]["native"]["optimization"],
        config
    ]);
    sha256(js_json(&parts, 0))
}
/// Feature 54: the optimisation level of the build configuration, chosen in 편집 → 설정 → 빌드 수준 and stored in the
/// project. Both configurations use -O0 unless the project says otherwise; only a level of CubeIDE's list reaches the
/// compiler.
pub fn optimization_flag(project: &Value, configuration: &str) -> String {
    match project["ide"]["native"]["optimization"][configuration].as_str() {
        Some(level @ ("-O0" | "-Og" | "-O1" | "-O2" | "-O3" | "-Os" | "-Ofast")) => level.into(),
        _ => "-O0".into(),
    }
}
/// What `stm-core` reads of a project for the files a build adds (`part` of src/build-environment.js).
pub fn build_part(project: &Value) -> Value {
    let files: Vec<Value> = list(&project["firmware"], "files")
        .iter()
        .map(|f| json!({"name": f["name"], "text": f["text"]}))
        .collect();
    json!({"code": project["code"], "firmware": {"files": files}, "mcu": project["mcu"]})
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Unit {
    pub directory: String,
    pub file: String,
    pub arguments: Vec<String>,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Plan {
    pub directory: String,
    pub ra: bool,
    pub units: Vec<Unit>,
    pub gcc: String,
    pub linker: String,
    pub flags: Vec<String>,
    pub link_flags: Vec<String>,
    pub target: String,
    pub configuration: String,
    pub elf: String,
    pub files: Vec<String>,
}
impl Plan {
    /// RA builds compile the main source as src/hal_entry.c; the editor knows it as main.c.
    fn editor_names(&self, mut found: Vec<Value>) -> Vec<Value> {
        for d in found.iter_mut().filter(|_| self.ra) {
            let path = field(d, "path").replace('\\', "/");
            if d["file"] == "hal_entry.c" && path.ends_with("/src/hal_entry.c") {
                d["file"] = json!("main.c");
            }
        }
        found
    }
}
pub struct Request<'a> {
    pub project: &'a Value,
    pub tools: &'a Tools,
    pub root: &'a Path,
    pub target: &'a str,
    pub configuration: &'a str,
}
/// Another program of the same toolchain: gcc → g++, objcopy, size.
fn sibling(gcc: &str, name: &str) -> String {
    let (stem, exe) = match gcc.strip_suffix(".exe") {
        Some(stem) => (stem, ".exe"),
        None => (gcc, ""),
    };
    format!("{}{name}{exe}", stem.strip_suffix("gcc").unwrap_or(stem))
}
fn is_cpp(name: &str) -> bool {
    name.ends_with(".cpp") || name.ends_with(".cc")
}
pub struct Source {
    pub name: String,
    pub text: String,
}
fn sources_of(value: &[Value]) -> Vec<Source> {
    value
        .iter()
        .map(|f| Source {
            name: field(f, "name").into(),
            text: field(f, "text").into(),
        })
        .collect()
}

/// Writes the sources of a build into a new folder of `root` and says how to compile them.
pub fn prepare_build(request: &Request) -> R<Plan> {
    let Request {
        project,
        tools,
        root,
        target,
        configuration,
    } = *request;
    let arm = target == "arm";
    let ra = arm && is_ra(project);
    let sdk = SDKS.iter().find(|s| s.family == family_of(project));
    if arm && !ra && sdk.is_none() {
        return Err(format!(
            "{} ARM 빌드는 지원하지 않습니다.",
            family_of(project)
        ));
    }
    let sdk_key = if ra { "fsp" } else { sdk.map_or("", |s| s.key) };
    for key in if arm {
        vec!["armGcc", sdk_key]
    } else {
        vec!["hostGcc"]
    } {
        if !is_ascii(tool(tools, key)) {
            return Err("Windows GCC와 SDK는 영문 경로에 설치하세요. 프로젝트 폴더는 한글 경로를 사용할 수 있습니다.".into());
        }
    }
    if !is_ascii(&show(root)) {
        return Err("GCC 빌드 작업 경로에 한글이 있습니다. 개발 도구 설정에서 영문 경로의 빌드 작업 폴더를 선택하세요.".into());
    }
    if !["arm", "host"].contains(&target) || !["Debug", "Release"].contains(&configuration) {
        return Err("빌드 대상을 확인하세요.".into());
    }
    let gcc = tool(tools, if arm { "armGcc" } else { "hostGcc" }).to_string();
    if gcc.is_empty() || !exists(&gcc) {
        let kind = if arm { "ARM" } else { "Windows" };
        return Err(format!("{kind} GCC 경로를 개발 도구 설정에서 지정하세요."));
    }
    let mode = field(&project["firmware"], "mode");
    if arm && !ra && mode != "hal" {
        return Err("ARM 빌드는 HAL 프로젝트를 사용하세요.".into());
    }
    if ra && mode != "fsp" {
        return Err("Renesas RA 빌드는 FSP 프로젝트를 사용하세요.".into());
    }
    let directory = join(root, &uuid());
    fs::create_dir_all(&directory).map_err(|e| e.to_string())?;
    // Project files keep their folders (Core/Src/app.c, as in a CubeIDE project); main.c sits in firmware.mainFolder.
    static SOURCE_PATH: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"^(?:[A-Za-z0-9_][A-Za-z0-9_.-]{0,40}/){0,6}[A-Za-z0-9_][A-Za-z0-9_.-]{0,70}\.(c|h|cpp|hpp|cc|s|ld)$").unwrap()
    });
    let main_folder = Some(field(&project["firmware"], "mainFolder"))
        .filter(|f| !f.is_empty() && SOURCE_PATH.is_match(&format!("{f}/main.c")))
        .map_or(String::new(), |f| format!("{f}/"));
    let mut files = vec![Source {
        name: format!("{main_folder}main.c"),
        text: field(project, "code").into(),
    }];
    files.extend(sources_of(list(&project["firmware"], "files")));
    // CubeMX's per-peripheral pairs (gpio.c/.h, i2c.c/.h, usart.c/.h …) when a source includes them and the project has
    // no file of that name: written from the Pinout settings.
    if arm && !ra {
        let mut request = build_part(project);
        request["firmware"]["mode"] = json!(mode);
        files.extend(sources_of(
            core("generated_sources", json!([request]))?
                .as_array()
                .map_or(&[][..], Vec::as_slice),
        ));
    }
    // An RA project's main source is FSP's src/hal_entry.c (ra_gen/main.c calls hal_entry()); the others go to src/.
    let place = |name: &str| {
        if !ra {
            join(&directory, name)
        } else if basename(name) == "main.c" {
            join(
                directory.join("src"),
                &format!("{}hal_entry.c", name.strip_suffix("main.c").unwrap_or("")),
            )
        } else {
            join(directory.join("src"), name)
        }
    };
    // An RA project without the USB stack does not compile src/r_usb_pcdc_descriptor.c, which stays in the project after
    // the stack is removed (feature 41; the interpreter leaves the file out by its name too).
    let usb = project["mcu"]["peripherals"]["USB"]["enabled"] == true;
    let skipped = |name: &str| ra && basename(name) == "r_usb_pcdc_descriptor.c" && !usb;
    let (mut sources, mut include_folders) = (Vec::new(), Vec::<String>::new());
    for f in &files {
        if !SOURCE_PATH.is_match(&f.name) {
            return Err("소스 파일명이 올바르지 않습니다.".into());
        }
        if ra && basename(&f.name) == "hal_entry.c" {
            return Err(
                "hal_entry.c는 FSP 프로젝트의 주 소스 이름입니다. 다른 이름을 쓰세요.".into(),
            );
        }
        let to = place(&f.name);
        if f.name.contains('/') {
            let folder = show(to.parent().unwrap_or(&directory));
            if !include_folders.contains(&folder) {
                include_folders.push(folder);
            }
        }
        write(&to, &f.text)?;
        if !skipped(&f.name)
            && (f.name.ends_with(".c") || is_cpp(&f.name) || arm && f.name.ends_with(".s"))
        {
            sources.push(show(to));
        }
    }
    let has = |name: &str| files.iter().any(|f| basename(&f.name) == name);
    if has("__stm_environment.c") {
        return Err("__stm_environment.c는 내부 빌드용 파일명입니다.".into());
    }
    let here = show(&directory);
    // ARM builds keep DWARF 4 (GCC 15 defaults to 5): STM Studio's GDB reads only DWARF 2-4; the app's emulator, GDB and
    // clangd read both.
    let mut flags: Vec<String> = vec!["-g3".into()];
    if arm {
        flags.push("-gdwarf-4".into());
    }
    flags.push(optimization_flag(project, configuration));
    flags.extend(
        [
            "-ffunction-sections",
            "-fdata-sections",
            "-Wall",
            "-Wextra",
            "-Werror=implicit-function-declaration",
        ]
        .map(String::from),
    );
    flags.push(format!("-I{here}"));
    flags.extend(include_folders.iter().map(|d| format!("-I{d}")));
    let (mut link_flags, mut generated) = (Vec::new(), Vec::new());
    let mut sdk_files = HashSet::new();
    if ra {
        let used: Vec<&Source> = files.iter().filter(|f| !skipped(&f.name)).collect();
        let r = prepare_ra(project, tool(tools, "fsp"), &directory, &used)?;
        flags.splice(0..0, r.cpu);
        flags.extend(r.includes);
        sdk_files.extend(r.sdk_sources.iter().cloned());
        generated = r.sdk_sources;
        link_flags = r.link_flags;
    } else if let Some(sdk) = sdk.filter(|_| arm) {
        let cube = tool(tools, sdk.key);
        if cube.is_empty() || !exists(hal_header(cube, sdk)) {
            return Err(format!(
                "개발 도구 설정에서 {} SDK 루트 폴더를 선택하거나 필요한 도구 설치로 받으세요.",
                sdk.name
            ));
        }
        let hal = join(cube, &format!("Drivers/{}", sdk.hal));
        let device = join(cube, &format!("Drivers/CMSIS/Device/ST/{}", sdk.device));
        let cmsis = join(cube, "Drivers/CMSIS/Include");
        let p = sdk.prefix;
        flags.splice(
            0..0,
            sdk.cpu
                .iter()
                .map(|f| f.to_string())
                .chain(["-DUSE_HAL_DRIVER".to_string()]),
        );
        // A driver header kept in the project beside others of its folder: the rest of that folder comes from the SDK.
        let mut kept = Vec::new();
        for f in &files {
            let lower = f.name.to_lowercase();
            if let Some((folder, _)) = f.name.rsplit_once('/') {
                if lower.starts_with("drivers/") && lower.ends_with(".h") && !kept.contains(&folder)
                {
                    kept.push(folder);
                }
            }
        }
        for folder in kept {
            for name in names(join(cube, folder)) {
                let path = format!("{folder}/{name}");
                if name.to_lowercase().ends_with(".h") && !files.iter().any(|f| f.name == path) {
                    fs::copy(join(cube, &path), join(&directory, &path))
                        .map_err(|e| e.to_string())?;
                }
            }
        }
        for folder in [hal.join("Inc"), device.join("Include"), cmsis] {
            flags.push(format!("-I{}", show(folder)));
        }
        // Without the project's conf, the SDK template is used; its HSE_VALUE (25 MHz on F4) is not the NUCLEO's 8 MHz
        // ST-LINK clock.
        static OWN_HSE: LazyLock<Regex> =
            LazyLock::new(|| Regex::new(r"#\s*if\s*!\s*defined\s*\(\s*HSE_VALUE\s*\)").unwrap());
        let conf = format!("{p}_hal_conf.h");
        match files.iter().find(|f| basename(&f.name) == conf) {
            None => {
                fs::copy(
                    join(&hal, &format!("Inc/{p}_hal_conf_template.h")),
                    directory.join(&conf),
                )
                .map_err(|e| e.to_string())?;
                flags.push("-DHSE_VALUE=8000000U".into());
            }
            Some(own) if OWN_HSE.is_match(&own.text) => flags.push("-DHSE_VALUE=8000000U".into()),
            Some(_) => {}
        }
        if !has("main.h") {
            write(
                directory.join("main.h"),
                format!("#pragma once\n#include \"{p}_hal.h\"\nvoid Error_Handler(void);\n"),
            )?;
        }
        // Pinout labels: CubeMX writes LABEL_Pin / LABEL_GPIO_Port into main.h; -D gives them to every source, also with
        // a user main.h (same text, so no redefinition warning).
        for (pin, q) in project["mcu"]["pins"].as_object().into_iter().flatten() {
            let label = field(q, "label");
            if !label.is_empty() {
                flags.push(format!(
                    "-D{label}_Pin=GPIO_PIN_{}",
                    pin.get(2..).unwrap_or("")
                ));
                flags.push(format!(
                    "-D{label}_GPIO_Port=GPIO{}",
                    pin.get(1..2).unwrap_or("")
                ));
            }
        }
        let family = family_of(project);
        let modules = core("hal_modules", json!([]))?;
        for module in list(&modules, family) {
            let name = format!("{p}_{}.c", module.as_str().unwrap_or(""));
            if !has(&name) {
                generated.push(show(hal.join("Src").join(name)));
            }
        }
        let templates = join(&device, "Source/Templates");
        if !has(&format!("system_{p}.c")) {
            generated.push(show(templates.join(format!("system_{p}.c"))));
        }
        // The project's own startup file (Core/Startup/startup_….s, copied from the SDK and edited) replaces the SDK's.
        let own_startup = files.iter().any(|f| {
            let name = basename(&f.name).to_lowercase();
            name.starts_with("startup_") && name.ends_with(".s")
        });
        if !own_startup {
            generated.push(show(templates.join("gcc").join(sdk.startup)));
        }
        // Handlers, system calls and heap the build adds (CubeIDE's stm32xxxx_it.c / syscalls.c / sysmem.c), shared with
        // the editor's read-only views of them.
        let environment = directory.join("__stm_environment.c");
        let made = core("build_environment", json!([build_part(project)]))?;
        write(&environment, field(&made, "text"))?;
        generated.push(show(environment));
        // The linker script: the project's own .ld file, or the one the app writes.
        let script = match files.iter().find(|f| f.name.ends_with(".ld")) {
            Some(own) => place(&own.name),
            None => {
                let name = core("linker_name", json!([family]))?;
                let path = directory.join(name.as_str().unwrap_or("linker.ld"));
                write(
                    &path,
                    core("linker_script", json!([family]))?
                        .as_str()
                        .unwrap_or(""),
                )?;
                path
            }
        };
        link_flags = vec![format!("-T{}", show(script))];
        link_flags.extend(
            [
                "-nostartfiles",
                "--specs=nano.specs",
                "--specs=nosys.specs",
                "-u",
                "_printf_float",
            ]
            .map(String::from),
        );
    }
    let cpp = sibling(&gcc, "g++");
    let linker = if sources.iter().any(|f| is_cpp(f)) {
        &cpp
    } else {
        &gcc
    }
    .clone();
    // ST SDK sources (outside the build folder) are not the user's code: their warnings would only fill the 빌드 panel.
    let units: Vec<Unit> = sources
        .iter()
        .chain(&generated)
        .enumerate()
        .map(|(index, file)| {
            let cc = is_cpp(file);
            let quiet = sdk_files.contains(file) || !Path::new(file).starts_with(&directory);
            let mut arguments = vec![if cc { cpp.clone() } else { gcc.clone() }];
            arguments.extend(
                flags
                    .iter()
                    .filter(|f| {
                        !(cc && *f == "-Werror=implicit-function-declaration"
                            || quiet && (*f == "-Wall" || *f == "-Wextra"))
                    })
                    .cloned(),
            );
            arguments.extend([
                if cc { "-std=c++17" } else { "-std=c11" }.to_string(),
                "-c".into(),
                file.clone(),
                "-o".into(),
                show(directory.join(format!("unit-{index}.o"))),
            ]);
            Unit {
                directory: here.clone(),
                file: file.clone(),
                arguments,
            }
        })
        .collect();
    write(
        directory.join("compile_commands.json"),
        js_json(&json!(units), 2),
    )?;
    Ok(Plan {
        ra,
        units,
        gcc,
        linker,
        flags,
        link_flags,
        target: target.into(),
        configuration: configuration.into(),
        elf: show(directory.join(if arm { "firmware.elf" } else { "program.exe" })),
        files: files.into_iter().map(|f| f.name).collect(),
        directory: here,
    })
}

/// Why a build stopped: the message, and what the compiler reported.
#[derive(Debug, Default)]
pub struct Failure {
    pub message: String,
    pub diagnostics: Vec<Value>,
}
impl From<String> for Failure {
    fn from(message: String) -> Self {
        Failure {
            message,
            diagnostics: Vec::new(),
        }
    }
}
fn command_line(exe: &str, args: &[String]) -> String {
    let shown: Vec<String> = args
        .iter()
        .map(|a| {
            if a.contains(char::is_whitespace) {
                json!(a).to_string()
            } else {
                a.clone()
            }
        })
        .collect();
    format!("> {} {}\n", basename(exe), shown.join(" "))
}

struct Building<'a> {
    plan: &'a Plan,
    cancel: &'a Cancel,
    output: String,
    on_output: &'a mut dyn FnMut(&str),
}
impl<'a> Building<'a> {
    fn write(&mut self, text: &str) {
        self.output.push_str(text);
        tail(&mut self.output, 2_000_000);
        (self.on_output)(text);
    }
    fn found(&self) -> Vec<Value> {
        self.plan.editor_names(diagnostics_from(&self.output))
    }
    fn failure(&self, code: Option<i32>) -> Failure {
        let diagnostics = self.found();
        let first = diagnostics
            .iter()
            .find(|d| d["severity"] == "error")
            .map_or(String::new(), |d| {
                format!(
                    " · {}:{}: {}",
                    field(d, "file"),
                    d["line"],
                    field(d, "message")
                )
            });
        let code = code.map_or("null".to_string(), |c| c.to_string());
        Failure {
            message: format!("컴파일 또는 링크 실패 (종료 코드 {code}){first}"),
            diagnostics,
        }
    }
    fn options(&self) -> Run<'a> {
        Run {
            cwd: Some(Path::new(&self.plan.directory)),
            cancel: Some(self.cancel),
            ..Run::default()
        }
    }
    fn run(&mut self, exe: &str, args: &[String]) -> Result<String, Failure> {
        self.write(&command_line(exe, args));
        let options = self.options();
        let done = execute(exe, args, &options, &mut |text| self.write(text))?;
        if done.code == Some(0) {
            Ok(done.stdout)
        } else {
            Err(self.failure(done.code))
        }
    }
    /// The toolchain's libgcc.a is built with DWARF 5 line/debug info; link a copy without debug sections (searched
    /// before the default one through -L) so every unit of firmware.elf is DWARF 4 and STM Studio's GDB can load it.
    /// Stripping the 10 MB library took ~3 s of every build: the copy is kept per library (path, size, time) in the temp
    /// folder. It is written under a unique name and renamed, so parallel builds never read half a file.
    fn plain_libgcc(&self) -> R<Option<String>> {
        let plan = self.plan;
        let mut args: Vec<String> = plan
            .flags
            .iter()
            .chain(&plan.link_flags)
            .filter(|f| {
                ["-mcpu", "-mthumb", "-mfloat-abi", "-mfpu", "-march"]
                    .iter()
                    .any(|p| f.starts_with(p))
            })
            .cloned()
            .collect();
        args.push("-print-libgcc-file-name".into());
        let lib = execute(&plan.gcc, &args, &self.options(), &mut |_| {})?
            .stdout
            .trim()
            .to_string();
        let Ok(meta) = fs::metadata(&lib) else {
            return Ok(None);
        };
        let time = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map_or(0, |d| d.as_millis());
        let full = std::path::absolute(&lib).map(show).unwrap_or(lib.clone());
        let key = &sha256(format!("{full}|{}|{time}", meta.len()))[..16];
        let folder = std::env::temp_dir().join("stm-simulator-dwarf4").join(key);
        let kept = folder.join("libgcc.a");
        if is_file(&kept) {
            return Ok(Some(show(folder)));
        }
        fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
        let part = folder.join(format!("libgcc-{}.tmp", uuid()));
        let args = ["--strip-debug".to_string(), lib, show(&part)];
        let done = execute(
            &sibling(&plan.gcc, "objcopy"),
            &args,
            &self.options(),
            &mut |_| {},
        )?;
        if done.code != Some(0) {
            remove(&part)?;
            return Ok(None);
        }
        if fs::rename(&part, &kept).is_err() {
            remove(&part)?;
        }
        Ok(Some(show(folder)))
    }
    /// Translation units compile in parallel (one process per CPU, at most 8). Each unit's output is kept and written in
    /// source order when all are done, so the 빌드 panel and its diagnostics read the same as a sequential build; the
    /// first failing unit is reported. An SDK source that is as it was in an earlier build is not compiled again
    /// (`objects.rs`).
    fn compile(&mut self) -> Result<(), Failure> {
        let (units, cancel) = (&self.plan.units, self.cancel);
        let next = AtomicUsize::new(0);
        type Compiled = R<(Option<i32>, String)>;
        let done: Mutex<Vec<Option<Compiled>>> = Mutex::new(units.iter().map(|_| None).collect());
        let workers = std::thread::available_parallelism()
            .map_or(1, usize::from)
            .min(8)
            .min(units.len())
            .max(1);
        let options = self.options();
        let (objects, compiled) = (
            Objects::new(Path::new(&self.plan.directory)),
            AtomicBool::new(false),
        );
        std::thread::scope(|scope| {
            for _ in 0..workers {
                scope.spawn(|| loop {
                    let i = next.fetch_add(1, Ordering::SeqCst);
                    if i >= units.len() || cancel.is_cancelled() {
                        break;
                    }
                    let (exe, args) = (&units[i].arguments[0], &units[i].arguments[1..]);
                    let mut text = command_line(exe, args);
                    let kept = objects.unit(&units[i].file, &units[i].arguments);
                    let ran = match &kept {
                        Some(unit) if unit.take() => Ok((Some(0), text)),
                        Some(unit) => {
                            compiled.store(true, Ordering::Relaxed);
                            let shown = text.len();
                            let args = [args, &unit.asks()].concat();
                            let ran = execute(exe, &args, &options, &mut |t| text.push_str(t));
                            let quiet = text.len() == shown;
                            unit.keep(quiet && ran.as_ref().is_ok_and(|r| r.code == Some(0)));
                            ran.map(|r| (r.code, text))
                        }
                        None => execute(exe, args, &options, &mut |t| text.push_str(t))
                            .map(|r| (r.code, text)),
                    };
                    done.lock().unwrap_or_else(|e| e.into_inner())[i] = Some(ran);
                });
            }
        });
        if compiled.into_inner() {
            objects.trim();
        }
        cancel.check()?;
        for unit in done.into_inner().unwrap_or_else(|e| e.into_inner()) {
            let (code, text) = unit.ok_or_else(|| crate::process::CANCELLED.to_string())??;
            self.write(&text);
            if code != Some(0) {
                return Err(self.failure(code));
            }
        }
        Ok(())
    }
}

/// Compiles and links a prepared build → the plan with {artifacts, diagnostics, compiler}.
pub fn build(
    plan: &Plan,
    cancel: &Cancel,
    on_output: &mut dyn FnMut(&str),
) -> Result<Value, Failure> {
    let directory = Path::new(&plan.directory);
    let arm = plan.target == "arm";
    let mut b = Building {
        plan,
        cancel,
        output: String::new(),
        on_output,
    };
    let version = b.run(&plan.gcc, &["--version".into()])?;
    b.compile()?;
    let map = show(directory.join(if arm { "firmware.map" } else { "program.map" }));
    let mut args: Vec<String> = plan
        .flags
        .iter()
        .filter(|f| !f.starts_with("-W"))
        .cloned()
        .collect();
    if arm {
        args.extend(b.plain_libgcc()?.map(|folder| format!("-L{folder}")));
    }
    args.extend(plan.link_flags.iter().cloned());
    args.extend(
        plan.units
            .iter()
            .filter_map(|u| u.arguments.last().cloned()),
    );
    args.extend([
        "-Wl,--gc-sections".into(),
        format!("-Wl,-Map={map}"),
        "-lm".into(),
        "-o".into(),
        plan.elf.clone(),
    ]);
    b.run(&plan.linker, &args)?;
    let mut artifacts = vec![
        plan.elf.clone(),
        map,
        show(directory.join("compile_commands.json")),
    ];
    if arm {
        for (format, ext) in [("binary", "bin"), ("ihex", "hex")] {
            let to = show(directory.join(format!("firmware.{ext}")));
            b.run(
                &sibling(&plan.gcc, "objcopy"),
                &["-O".into(), format.into(), plan.elf.clone(), to.clone()],
            )?;
            artifacts.push(to);
        }
        b.run(&sibling(&plan.gcc, "size"), std::slice::from_ref(&plan.elf))?;
    }
    let manifest: Vec<Value> = artifacts
        .iter()
        .map(|file| {
            let data = fs::read(file).map_err(|e| format!("{}: {e}", basename(file)))?;
            Ok(json!({"name": basename(file), "path": file, "bytes": data.len(), "sha256": sha256(data)}))
        })
        .collect::<R<_>>()?;
    let compiler = version.split('\n').next().unwrap_or("").to_string();
    let record = json!({"configuration": plan.configuration, "target": plan.target, "compiler": compiler, "artifacts": manifest});
    write(directory.join("build-result.json"), js_json(&record, 2))?;
    let mut result = json!(plan);
    result["artifacts"] = json!(manifest);
    result["diagnostics"] = json!(b.found());
    result["compiler"] = json!(compiler);
    Ok(result)
}
