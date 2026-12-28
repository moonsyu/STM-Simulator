//! The boards on the USB ports and OpenOCD, which writes and debugs the NUCLEO boards through their ST-LINK.

use crate::files::{exists, names};
use crate::jlink::list_jlinks;
use crate::native_build::cube_ide_plugins;
use crate::process::{output_of, powershell};
use crate::util::{env, field, join, show, R};
use regex_lite::Regex;
use serde_json::{json, Value};
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::LazyLock;
use std::time::Duration;

/// The OpenOCD target script of an MCU family.
pub fn openocd_target(family: &str) -> &'static str {
    match family {
        "STM32F103RB" => "stm32f1x",
        _ => "stm32f4x",
    }
}
fn args(parts: &[&str]) -> Vec<String> {
    parts.iter().map(|p| p.to_string()).collect()
}
/// OpenOCD bundled with STM32CubeIDE is ST's fork: its scripts live in a separate plugin (…debug.openocd_*/resources/
/// openocd/st_scripts) and it reaches the ST-LINK through the DAP interface; the legacy hla interface/stlink.cfg loops
/// there. `serial` picks one ST-LINK when several boards are connected.
pub fn openocd_args(executable: &str, target: &str, serial: &str) -> Vec<String> {
    static BUNDLED: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i)^(.*[\\/]plugins)[\\/][^\\/]*\.externaltools\.openocd\.[^\\/]*[\\/]")
            .unwrap()
    });
    let select = if serial.is_empty() {
        Vec::new()
    } else {
        args(&["-c", &format!("adapter serial {serial}")])
    };
    let target = format!("target/{target}.cfg");
    if let Some(m) = BUNDLED.captures(executable) {
        let plugins = PathBuf::from(&m[1]);
        for name in names(&plugins).into_iter().rev() {
            let scripts = join(plugins.join(&name), "resources/openocd/st_scripts");
            if name.contains(".debug.openocd_")
                && exists(join(&scripts, "interface/stlink-dap.cfg"))
            {
                let mut out = args(&["-s", &show(scripts), "-f", "interface/stlink-dap.cfg"]);
                out.extend(select);
                out.extend(args(&[
                    "-c",
                    "transport select dapdirect_swd",
                    "-f",
                    &target,
                ]));
                return out;
            }
        }
    }
    let mut out = args(&["-f", "interface/stlink.cfg"]);
    out.extend(select);
    out.extend(args(&["-f", &target]));
    out
}
/// STM32CubeProgrammer (also inside STM32CubeIDE) lists each ST-LINK with its serial number and NUCLEO board name.
fn find_programmer() -> Option<PathBuf> {
    let programs = env("ProgramFiles").unwrap_or_else(|| "C:/Program Files".into());
    let mut candidates = vec![join(
        programs,
        "STMicroelectronics/STM32Cube/STM32CubeProgrammer/bin/STM32_Programmer_CLI.exe",
    )];
    for plugins in cube_ide_plugins() {
        for name in names(&plugins).into_iter().rev() {
            if name.contains(".cubeprogrammer.win32_") {
                candidates.push(join(
                    plugins.join(name),
                    "tools/bin/STM32_Programmer_CLI.exe",
                ));
            }
        }
    }
    candidates.into_iter().find(|c| exists(c))
}
fn is_serial(text: &str) -> bool {
    text.len() >= 8 && text.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

#[derive(Clone, Debug)]
pub struct Link {
    pub serial: String,
    /// Empty when unknown.
    pub board: String,
}
impl Link {
    fn is(&self, board: &str) -> bool {
        self.board.eq_ignore_ascii_case(board)
    }
    fn shown(&self) -> String {
        if self.board.is_empty() {
            self.serial.clone()
        } else {
            format!("{} ({})", self.serial, self.board)
        }
    }
    pub fn from_json(value: &Value) -> Link {
        Link {
            serial: field(value, "serial").into(),
            board: field(value, "board").into(),
        }
    }
}
fn shown(links: &[&Link]) -> String {
    let all: Vec<String> = links.iter().map(|l| l.shown()).collect();
    all.join(", ")
}
/// The connected ST-LINKs.
pub fn list_stlinks() -> Vec<Link> {
    if let Some(programmer) = find_programmer() {
        let out = output_of(
            &show(programmer),
            &args(&["-l", "st-link"]),
            Duration::from_secs(15),
        )
        .map(|r| r.stdout)
        .unwrap_or_default();
        if out.contains("ST-LINK SN") {
            let mut found: Vec<Link> = Vec::new();
            let mut serial = None;
            for line in out.lines() {
                let Some((name, value)) = line.split_once(':') else {
                    continue;
                };
                let value = value.trim();
                if name.contains("ST-LINK SN") && serial.is_none() {
                    serial = Some(value.to_string());
                } else if name.contains("Board Name") {
                    if let Some(serial) = serial.take() {
                        found.push(Link {
                            serial,
                            board: value.into(),
                        });
                    }
                }
            }
            return found;
        }
    }
    powershell(r"Get-PnpDevice -PresentOnly | Where-Object { $_.InstanceId -match '^USB\\VID_0483&PID_(374B|374E|374F|3752|3753|3748)\\' } | ForEach-Object { $_.InstanceId.Split('\')[-1] }")
        .into_iter()
        .filter(|s| is_serial(s))
        .map(|serial| Link { serial, board: String::new() })
        .collect()
}
/// ST-LINK virtual COM ports: "STMicroelectronics STLink Virtual COM Port (COM5)", whose parent USB device id ends with
/// the ST-LINK serial. → [(serial, port)]
fn stlink_ports() -> Vec<(String, String)> {
    static PORT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\((COM\d+)\)").unwrap());
    powershell("Get-PnpDevice -PresentOnly -Class Ports | Where-Object { $_.InstanceId -match 'VID_0483' } | ForEach-Object { $p=(Get-PnpDeviceProperty -InstanceId $_.InstanceId -KeyName DEVPKEY_Device_Parent -ErrorAction SilentlyContinue).Data; $_.FriendlyName + '|' + $p }")
        .iter()
        .filter_map(|line| {
            let (name, parent) = line.split_once('|')?;
            let serial = parent.trim().rsplit('\\').next()?;
            is_serial(serial).then_some(())?;
            Some((serial.to_string(), PORT.captures(name)?[1].to_string()))
        })
        .collect()
}
/// The connected boards for the run target list: [{serial, board, port, probe}] (board/port '' when unknown).
pub fn list_boards() -> Value {
    std::thread::scope(|scope| {
        let ports = scope.spawn(stlink_ports);
        let jlinks = scope.spawn(list_jlinks);
        let links = list_stlinks();
        let ports = ports.join().unwrap_or_default();
        let mut out: Vec<Value> = links
            .into_iter()
            .map(|l| {
                let port = ports.iter().find(|(serial, _)| *serial == l.serial);
                json!({"serial": l.serial, "board": l.board, "port": port.map_or("", |(_, p)| p), "probe": "stlink"})
            })
            .collect();
        out.extend(jlinks.join().unwrap_or_default());
        Value::Array(out)
    })
}
/// The ST-LINK serial for `board`: the one set by the user, the one whose board name matches, or the only one connected
/// when its board is unknown (empty: none is connected). A connected board of another kind is never chosen (it would be
/// written with firmware for the wrong MCU).
pub fn choose_stlink(board: &str, preferred: &str, links: &[Link]) -> R<String> {
    // A board picked in the run target list is used, unless it is known to be another kind of board.
    if !preferred.is_empty() {
        let picked = links.iter().find(|l| l.serial == preferred);
        if let Some(other) = picked.filter(|l| !l.board.is_empty() && !l.is(board)) {
            return Err(format!("선택한 보드 {}는 프로젝트 보드 {board}와 다릅니다. 같은 보드를 고르거나 프로젝트 보드를 바꾸세요.", other.board));
        }
        return Ok(preferred.into());
    }
    let matching: Vec<&Link> = links.iter().filter(|l| l.is(board)).collect();
    if let [one] = matching.as_slice() {
        return Ok(one.serial.clone());
    }
    match links {
        [] => return Ok(String::new()),
        [one] if one.board.is_empty() => return Ok(one.serial.clone()),
        _ => {}
    }
    if links.iter().all(|l| !l.board.is_empty() && !l.is(board)) {
        let names: Vec<&str> = links.iter().map(|l| l.board.as_str()).collect();
        return Err(format!("프로젝트 보드 {board}가 연결되어 있지 않습니다. 연결된 보드: {}. 보드를 연결하거나 프로젝트 보드를 바꾸세요.", names.join(", ")));
    }
    let all: Vec<&Link> = links.iter().collect();
    Err(format!("ST-LINK가 {}개 연결되어 있습니다. 보드 연결 설정에서 {board}의 ST-LINK 시리얼을 지정하세요: {}", links.len(), shown(&all)))
}
/// A board to write: its name in the circuit, its kind, and the ST-LINK set for it (or an empty serial).
pub struct Wanted {
    pub name: String,
    pub board: String,
    pub serial: String,
}
/// ST-LINK serials of several boards, in their order: a set serial is kept (and checked against the board kind), the
/// rest take the one unused ST-LINK of their kind, or the only unused one whose board is unknown. Two boards never share
/// one ST-LINK.
pub fn assign_stlinks(items: &[Wanted], links: &[Link]) -> R<Vec<String>> {
    let mut used = HashSet::new();
    for item in items.iter().filter(|i| !i.serial.is_empty()) {
        if used.contains(&item.serial) {
            return Err(format!("{}와 다른 보드에 같은 ST-LINK {}가 지정되어 있습니다. 보드마다 다른 ST-LINK를 고르세요.", item.name, item.serial));
        }
        let picked = links.iter().find(|l| l.serial == item.serial);
        if let Some(other) = picked.filter(|l| !l.board.is_empty() && !l.is(&item.board)) {
            return Err(format!(
                "{}: 지정한 ST-LINK {}는 {}에 연결되어 있습니다 (이 보드는 {}).",
                item.name, item.serial, other.board, item.board
            ));
        }
        used.insert(item.serial.clone());
    }
    let mut out = Vec::new();
    for item in items {
        if !item.serial.is_empty() {
            out.push(item.serial.clone());
            continue;
        }
        let free: Vec<&Link> = links.iter().filter(|l| !used.contains(&l.serial)).collect();
        let matching: Vec<&&Link> = free.iter().filter(|l| l.is(&item.board)).collect();
        let unknown: Vec<&&Link> = free.iter().filter(|l| l.board.is_empty()).collect();
        let serial = match (matching.as_slice(), unknown.as_slice()) {
            ([one], _) | ([], [one]) => one.serial.clone(),
            _ if free.is_empty() => return Err(format!("{}({})에 쓸 ST-LINK가 없습니다. 보드를 모두 USB로 연결하세요 (연결됨: {}개).", item.name, item.board, links.len())),
            _ => return Err(format!("{}({})의 ST-LINK를 정할 수 없습니다. 보드 속성의 \"실물 기록 ST-LINK\"에서 고르세요: {}", item.name, item.board, shown(&free))),
        };
        used.insert(serial.clone());
        out.push(serial);
    }
    Ok(out)
}
/// What an OpenOCD failure means for the person at the board, from the lines it printed (most specific first).
pub fn openocd_hint(log: &str) -> Option<&'static str> {
    static HINTS: LazyLock<Vec<(Regex, &str)>> = LazyLock::new(|| {
        [
            (r"LIBUSB_ERROR_NOT_FOUND|libusb_open\(\) failed with LIBUSB_ERROR_NOT_SUPPORTED", "ST-LINK USB 드라이버가 설치되어 있지 않습니다. 장치 관리자의 \"ST-Link Debug\"가 오류(드라이버 없음)로 보이면 ST의 ST-LINK USB 드라이버(STSW-LINK009) 또는 STM32CubeProgrammer를 관리자 권한으로 설치하고, 보드 USB를 뺐다가 다시 연결하세요."),
            (r"LIBUSB_ERROR_ACCESS|LIBUSB_ERROR_BUSY", "다른 프로그램(STM32CubeIDE, STM32CubeProgrammer, 다른 OpenOCD·디버그 세션)이 ST-LINK를 쓰고 있습니다. 그 프로그램을 닫고 다시 실행하세요."),
            (r"Couldn't bind|Address already in use|address already in use", "디버그 포트(3333)를 다른 OpenOCD나 GDB 서버가 쓰고 있습니다. 그 프로그램을 닫고 다시 실행하세요."),
            (r"[Tt]arget voltage may be too low|[Tt]arget voltage: 0\.", "ST-LINK는 연결됐지만 보드 MCU에 전원이 없습니다. 보드의 전원 점퍼(JP5)와 IDD 점퍼(JP6)를 확인하세요."),
            (r"(?i)init mode failed|unable to connect to the target|Error connecting DP|Cannot identify target|UNEXPECTED idcode", "ST-LINK는 찾았지만 MCU에 연결하지 못했습니다. 프로그램이 SWD 핀(PA13·PA14)을 다른 용도로 바꾸었거나 저전력 모드일 수 있습니다. 보드의 RESET 버튼을 누른 채 실행하고, 기록이 시작되면 버튼을 떼세요."),
            (r"(?i)no ST-?LINK|open failed|unable to open ST-?LINK", "ST-LINK를 찾지 못했습니다. 데이터 전송이 되는 USB 케이블인지, 보드의 ST-LINK 점퍼(CN2 두 개)가 끼워져 있는지 확인하고 다시 연결하세요."),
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
