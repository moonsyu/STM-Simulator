//! SEGGER J-Link for the FPB-RA6E1's on-board J-Link OB: list the probes (USB VID 1366), write a
//! build with J-Link Commander (JLink.exe: connect over SWD, erase what the image covers, load firmware.hex, verify,
//! reset, go) and serve GDB with JLinkGDBServerCL.exe for source debugging (127.0.0.1:2331).
//! OpenOCD cannot do either: it has no Renesas RA flash driver, and the OB enumerates with SEGGER's USB driver.

use crate::files::{exists, folders};
use crate::process::powershell;
use crate::util::{field, show, R};
use regex_lite::Regex;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

pub const GDB_PORT: u16 = 2331;
pub const MISSING: &str = "SEGGER J-Link 소프트웨어(JLink.exe)가 없습니다. segger.com에서 J-Link Software and Documentation Pack을 설치하거나 개발 도구 설정에서 JLink.exe를 지정하세요.";

/// J-Link device name of each supported RA MCU family (SEGGER's device list).
pub fn device_of(family: &str) -> Option<&'static str> {
    (family == "R7FA6E10F").then_some("R7FA6E10F")
}
/// A folder name with its numbers comparable: JLink_V812 is after JLink_V80.
fn numeric(name: &str) -> Vec<(u64, String)> {
    let mut out = Vec::new();
    let (mut digits, mut text) = (String::new(), String::new());
    for c in name.to_lowercase().chars().chain(['\0']) {
        if c.is_ascii_digit() {
            digits.push(c);
            continue;
        }
        if !digits.is_empty() {
            out.push((
                digits.parse().unwrap_or(u64::MAX),
                std::mem::take(&mut text),
            ));
            digits.clear();
        }
        text.push(c);
    }
    out.push((0, text));
    out
}
/// JLink.exe of the newest SEGGER install (C:/Program Files/SEGGER/JLink_Vxxx or JLink), or an empty path.
pub fn find_jlink() -> String {
    for base in [
        "C:\\Program Files\\SEGGER",
        "C:\\Program Files (x86)\\SEGGER",
    ] {
        let mut found: Vec<String> = folders(base)
            .into_iter()
            .filter(|n| n.to_lowercase().starts_with("jlink"))
            .collect();
        found.sort_by_key(|name| std::cmp::Reverse(numeric(name)));
        for name in found {
            let exe = Path::new(base).join(name).join("JLink.exe");
            if exists(&exe) {
                return show(exe);
            }
        }
    }
    String::new()
}
pub fn gdb_server_of(jlink: &str) -> PathBuf {
    Path::new(jlink)
        .parent()
        .unwrap_or(Path::new(""))
        .join("JLinkGDBServerCL.exe")
}
/// Connected J-Link probes: [{serial, board, port, probe: 'jlink'}]. The app supports one J-Link board, so a probe is
/// listed as the FPB-RA6E1 (its J-Link OB reports no board name).
pub fn list_jlinks() -> Vec<Value> {
    let mut serials: Vec<String> = Vec::new();
    for line in powershell(
        r"Get-PnpDevice -PresentOnly | Where-Object { $_.InstanceId -match '^USB\\VID_1366&PID_[0-9A-F]{4}\\' } | ForEach-Object { $_.InstanceId.Split('\')[-1] }",
    ) {
        let digits = (6..=12).contains(&line.len()) && line.bytes().all(|b| b.is_ascii_digit());
        let serial = line.trim_start_matches('0').to_string();
        if digits && !serials.contains(&serial) {
            serials.push(serial);
        }
    }
    serials
        .into_iter()
        .map(|s| json!({"serial": s, "board": "FPB-RA6E1", "port": "", "probe": "jlink"}))
        .collect()
}
/// The J-Link serial to use: the one picked, else the only one connected.
pub fn choose_jlink(preferred: &str, links: &[Value]) -> R<String> {
    let serials: Vec<&str> = links.iter().map(|l| field(l, "serial")).collect();
    if !preferred.is_empty() && serials.contains(&preferred) {
        return Ok(preferred.into());
    }
    match serials.as_slice() {
        [one] => Ok(one.to_string()),
        [] => {
            Err("J-Link가 연결되어 있지 않습니다. FPB-RA6E1을 USB(J10, DEBUG)로 연결하세요.".into())
        }
        many => Err(format!(
            "J-Link가 {}개 연결되어 있습니다. 실행 대상에서 보드를 고르세요: {}",
            many.len(),
            many.join(", ")
        )),
    }
}
fn args(parts: &[&str]) -> Vec<String> {
    parts.iter().map(|p| p.to_string()).collect()
}
pub fn common_args(serial: &str, device: &str) -> Vec<String> {
    let mut out = if serial.is_empty() {
        Vec::new()
    } else {
        args(&["-USB", serial])
    };
    out.extend(args(&[
        "-device",
        device,
        "-if",
        "SWD",
        "-speed",
        "4000",
        "-autoconnect",
        "1",
        "-NoGui",
        "1",
        "-ExitOnError",
        "1",
    ]));
    out
}
/// J-Link Commander script that writes `hex`, verifies it, resets and runs the target (loadfile erases, programs and
/// verifies).
pub fn program_script(hex: &str) -> String {
    format!("r\nh\nloadfile \"{}\"\nr\ng\nqc\n", hex.replace('\\', "/"))
}
/// Arguments of JLinkGDBServerCL for the probe and MCU (only 127.0.0.1, one session).
pub fn gdb_server_args(serial: &str, device: &str) -> Vec<String> {
    let mut out = if serial.is_empty() {
        Vec::new()
    } else {
        args(&["-select", &format!("USB={serial}")])
    };
    let port = GDB_PORT.to_string();
    out.extend(args(&[
        "-device",
        device,
        "-if",
        "SWD",
        "-speed",
        "4000",
        "-port",
        &port,
        "-swoport",
        "2332",
        "-telnetport",
        "2333",
        "-localhostonly",
        "1",
        "-nogui",
        "-singlerun",
        "-noir",
    ]));
    out
}
/// What a J-Link failure means for the person at the board, from the lines it printed.
pub fn jlink_hint(log: &str) -> Option<&'static str> {
    static HINTS: LazyLock<Vec<(Regex, &str)>> = LazyLock::new(|| {
        [
            (r"(?i)Cannot connect to J-Link|No J-Link found|Connecting to J-Link via USB\.{3}FAILED", "J-Link에 연결하지 못했습니다. USB(J10, DEBUG) 케이블과 다른 프로그램(e² studio·J-Link 창)이 J-Link를 쓰고 있지 않은지 확인하세요."),
            (r"(?i)Could not connect to target|Cannot connect to target|Failed to attach", "타깃 MCU에 연결하지 못했습니다. 보드 전원과 J-Link OB 점퍼(J6/J9 기본 설정)를 확인하세요."),
            (r"(?i)Unknown device|Device .* not found", "J-Link 소프트웨어가 R7FA6E10F를 모릅니다. SEGGER J-Link 소프트웨어를 최신 판으로 설치하세요."),
            (r"(?i)Verify failed|Verification failed|Programming failed|Failed to download", "기록 또는 검증에 실패했습니다. 보드를 다시 연결하고 다시 기록하세요."),
        ]
        .into_iter()
        .map(|(pattern, hint)| (Regex::new(pattern).unwrap(), hint))
        .collect()
    });
    HINTS
        .iter()
        .find(|(pattern, _)| pattern.is_match(log))
        .map(|(_, hint)| *hint)
}
/// Whether J-Link Commander wrote the build: its exit code, and what it printed.
pub fn program_result(code: Option<i32>, log: &str) -> R<()> {
    static FAILED: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?mi)^\s*(ERROR|Error while|Failed)").unwrap());
    if code == Some(0) && (!FAILED.is_match(log) || log.contains("O.K.")) {
        return Ok(());
    }
    Err(format!(
        "J-Link 기록 실패 (종료 코드 {}). {}\n{}",
        code.map_or("null".into(), |c| c.to_string()),
        jlink_hint(log).unwrap_or("J-Link 연결을 확인하세요."),
        crate::util::last(log, 1500)
    ))
}
