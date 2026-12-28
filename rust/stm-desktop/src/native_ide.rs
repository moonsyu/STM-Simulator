//! Builds, runs, debugging, the language server, the SDK sources and the terminal of the IDE:
//! one of each at a time, everything that happens told as an event {type, …}.

use crate::clangd::LanguageServer;
use crate::files::{exists, read_text, write};
use crate::gdb_mi::{GdbSession, Start};
use crate::installer::{install_plan, install_tools, Https, Job};
use crate::jlink;
use crate::native_build::{
    build, detect_tools, fingerprint, prepare_build, tool, validate_tools, Plan, Request, Tools,
};
use crate::process::{Cancel, Output, Process, Utf8};
use crate::sdk_index::SdkIndex;
use crate::stlink::{
    assign_stlinks, choose_stlink, list_stlinks, openocd_args, openocd_hint, openocd_target, Link,
    Wanted,
};
use crate::util::{core, field, js_json, last, list, project_board, sha256, show, tail, R};
use crate::workspace::parse;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

pub type Listener = Arc<dyn Fn(Value) + Send + Sync>;

#[derive(Default)]
struct Kept {
    result: Option<Value>,
    building: Option<Cancel>,
    installing: Option<Cancel>,
    program: Option<Process>,
    server: Option<Process>,
    terminal: Option<Process>,
    terminal_lines: u32,
    language_key: String,
}
struct Inner {
    directory: PathBuf,
    listener: Listener,
    kept: Mutex<Kept>,
    tools: Mutex<Option<Tools>>,
    /// Only one language server is set up at a time.
    language: Mutex<()>,
    sdk: SdkIndex,
    gdb: GdbSession,
    lsp: LanguageServer,
}
#[derive(Clone)]
pub struct NativeIde(Arc<Inner>);

/// The build a request asks for: "arm" or "host", "Debug" or "Release".
fn checked_config(value: &Value) -> R<(&str, &str)> {
    let (target, configuration) = (field(value, "target"), field(value, "configuration"));
    if !["arm", "host"].contains(&target) || !["Debug", "Release"].contains(&configuration) {
        return Err("빌드 대상과 구성을 선택하세요.".into());
    }
    Ok((target, configuration))
}
fn config_json((target, configuration): (&str, &str)) -> Value {
    json!({"target": target, "configuration": configuration})
}
fn validate(text: &Value) -> R<Value> {
    let text = text
        .as_str()
        .filter(|t| t.len() <= 12_000_000)
        .ok_or("프로젝트 크기 제한을 넘었습니다.")?;
    core("validate_project", json!([parse(text)?]))
}
fn jlink_serial(connection: &Value) -> &str {
    let serial = field(connection, "serial");
    let good = (6..=12).contains(&serial.len()) && serial.bytes().all(|b| b.is_ascii_digit());
    if good {
        serial
    } else {
        ""
    }
}
fn stlink_serial(value: &Value) -> &str {
    let serial = field(value, "serial");
    let good = (8..=40).contains(&serial.len())
        && serial
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_');
    if good {
        serial
    } else {
        ""
    }
}
fn code_text(code: Option<i32>) -> String {
    code.map_or("null".into(), |c| c.to_string())
}
/// Gives each piece of text a program writes to `on_text` until it ends → its exit code.
fn pump(output: Receiver<Output>, on_text: &mut dyn FnMut(String)) -> Option<i32> {
    let (mut out, mut err) = (Utf8::default(), Utf8::default());
    for piece in output {
        let text = match piece {
            Output::Out(bytes) => out.push(&bytes),
            Output::Err(bytes) => err.push(&bytes),
            Output::Closed(code) => return code,
        };
        if !text.is_empty() {
            on_text(text);
        }
    }
    None
}
fn strings(parts: &[&str]) -> Vec<String> {
    parts.iter().map(|p| p.to_string()).collect()
}
/// How a program that serves GDB is started, and what it says when it is ready.
struct Server<'a> {
    executable: &'a str,
    args: Vec<String>,
    ready: &'static str,
    seconds: u64,
    ended: &'static str,
    late: &'static str,
    late_log: bool,
    hint: fn(&str) -> Option<&'static str>,
}

impl NativeIde {
    /// `directory`: the app's data folder.
    pub fn new(directory: PathBuf, listener: Listener) -> Self {
        NativeIde(Arc::new_cyclic(|me: &std::sync::Weak<Inner>| {
            let send = listener.clone();
            let weak = me.clone();
            let gdb = GdbSession::new(Arc::new(move |kind, value| match kind {
                "output" => send(json!({"type": "debug-output", "text": value})),
                "breakpoints" => send(json!({"type": "breakpoints", "points": value})),
                _ => {
                    let state = field(&value, "state").to_string();
                    let mut event = json!({"type": "debug-state"});
                    for (key, item) in value.as_object().into_iter().flatten() {
                        event[key.as_str()] = item.clone();
                    }
                    send(event);
                    let Some(inner) = weak.upgrade() else { return };
                    // Not on GDB's own reading thread: ending it waits for that thread's process.
                    match state.as_str() {
                        "idle" => drop(std::thread::spawn(move || NativeIde(inner).stop_server())),
                        "exited" => drop(std::thread::spawn(move || inner.gdb.stop())),
                        _ => {}
                    }
                }
            }));
            let send = listener.clone();
            let lsp = LanguageServer::new(Arc::new(move |kind, value| {
                if kind == "log" {
                    return send(json!({"type": "language-log", "text": value}));
                }
                let mut event = json!({"type": if kind == "diagnostics" { "diagnostics" } else { "language-state" }});
                for (key, item) in value.as_object().into_iter().flatten() {
                    event[key.as_str()] = item.clone();
                }
                send(event);
            }));
            Inner {
                directory,
                listener,
                kept: Mutex::default(),
                tools: Mutex::default(),
                language: Mutex::default(),
                sdk: SdkIndex::default(),
                gdb,
                lsp,
            }
        }))
    }
    pub fn gdb(&self) -> &GdbSession {
        &self.0.gdb
    }
    pub fn lsp(&self) -> &LanguageServer {
        &self.0.lsp
    }
    fn kept(&self) -> MutexGuard<'_, Kept> {
        self.0.kept.lock().unwrap_or_else(|e| e.into_inner())
    }
    fn send(&self, event: Value) {
        (self.0.listener)(event);
    }

    // ------------------------------------------------------------ tools
    fn tools_file(&self) -> PathBuf {
        self.0.directory.join("native-tools.json")
    }
    /// What the user entered; a file that cannot be read as settings counts as none.
    fn saved(&self) -> Value {
        read_text(self.tools_file())
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_else(|| json!({}))
    }
    pub fn settings(&self) -> R<Tools> {
        let mut tools = self.0.tools.lock().unwrap_or_else(|e| e.into_inner());
        if tools.is_none() {
            *tools = Some(detect_tools(&validate_tools(&self.saved())?));
        }
        Ok(tools.clone().unwrap_or_default())
    }
    fn use_tools(&self, tools: Tools) -> Tools {
        *self.0.tools.lock().unwrap_or_else(|e| e.into_inner()) = Some(tools.clone());
        self.kept().result = None;
        tools
    }
    /// The file keeps what the user entered; empty entries are auto-detected (as at start-up), not left empty until a
    /// restart.
    pub fn configure(&self, value: &Value) -> R<Tools> {
        if self.busy() {
            return Err("빌드·실행·디버그를 종료한 뒤 도구 설정을 변경하세요.".into());
        }
        let saved = validate_tools(value)?;
        write(self.tools_file(), js_json(&json!(saved), 2))?;
        let tools = detect_tools(&saved);
        self.0.lsp.stop();
        Ok(self.use_tools(tools))
    }
    /// Missing tools for an ARM / real-board build, with download sizes (shown before anything is downloaded).
    pub fn install_plan(&self) -> R<Value> {
        Ok(install_plan(&self.settings()?))
    }
    pub fn install_tools(&self, ids: &Value) -> R<Tools> {
        let cancel = Cancel::default();
        {
            let busy = self.busy();
            let mut kept = self.kept();
            if busy || kept.installing.is_some() {
                return Err("빌드·실행·디버그 또는 설치를 마친 뒤 도구를 설치하세요.".into());
            }
            kept.installing = Some(cancel.clone());
        }
        let on_progress = |mut event: Value| {
            event["type"] = json!("tools-install");
            self.send(event);
        };
        let done = install_tools(
            ids,
            None,
            &Job {
                web: &Https,
                cancel: &cancel,
                on_progress: &on_progress,
            },
        );
        self.kept().installing = None;
        done?;
        let mut saved = self.saved();
        // Entries the user left empty (or that point at a missing file) now resolve to the installed tools.
        for (_, value) in saved.as_object_mut().into_iter().flatten() {
            if value
                .as_str()
                .is_some_and(|path| !path.is_empty() && !exists(path))
            {
                *value = json!("");
            }
        }
        Ok(self.use_tools(detect_tools(&validate_tools(&saved)?)))
    }
    pub fn cancel_install(&self) {
        if let Some(cancel) = &self.kept().installing {
            cancel.cancel();
        }
    }
    pub fn busy(&self) -> bool {
        let kept = self.kept();
        kept.building.is_some() || kept.program.is_some() || !self.0.gdb.closed()
    }

    // ------------------------------------------------------------ builds
    /// The latest successful build.
    pub fn result(&self) -> Option<Value> {
        self.kept().result.clone()
    }
    pub fn compile(&self, text: &Value, config: &Value) -> R<Value> {
        let config = checked_config(config)?;
        let busy = "현재 작업을 정지한 뒤 빌드하세요.";
        if self.busy() {
            return Err(busy.into());
        }
        let project = validate(text)?;
        let cancel = Cancel::default();
        {
            let mut kept = self.kept();
            if kept.building.is_some() {
                return Err(busy.into());
            }
            kept.result = None;
            kept.building = Some(cancel.clone());
        }
        self.send(json!({"type": "build-state", "state": "building"}));
        let work = || {
            let tools = self.settings()?;
            let plan = prepare_build(&Request {
                project: &project,
                tools: &tools,
                root: &self.work_folder(&tools, "native-builds"),
                target: config.0,
                configuration: config.1,
            })?;
            let mut result = build(&plan, &cancel, &mut |text| {
                self.send(json!({"type": "build-output", "text": text}));
            })?;
            result["fingerprint"] = json!(fingerprint(&project, &config_json(config)));
            Ok(result)
        };
        let done: Result<Value, crate::native_build::Failure> = work();
        {
            let mut kept = self.kept();
            kept.building = None;
            kept.result = done.as_ref().ok().cloned();
        }
        match done {
            Ok(result) => {
                self.send(json!({"type": "build-state", "state": "succeeded", "result": result}));
                Ok(result)
            }
            Err(failure) => {
                self.send(json!({"type": "build-state", "state": "failed", "message": failure.message, "diagnostics": failure.diagnostics}));
                Err(failure.message)
            }
        }
    }
    fn work_folder(&self, tools: &Tools, name: &str) -> PathBuf {
        match tool(tools, "buildRoot") {
            "" => self.0.directory.join(name),
            root => Path::new(root).join(name),
        }
    }
    fn ensure_build(&self, text: &Value, config: &Value) -> R<Plan> {
        let project = validate(text)?;
        let wanted = fingerprint(&project, &config_json(checked_config(config)?));
        let result = match self
            .result()
            .filter(|r| r["fingerprint"] == wanted.as_str())
        {
            Some(result) => result,
            None => self.compile(text, config)?,
        };
        serde_json::from_value(result).map_err(|e| e.to_string())
    }

    // ------------------------------------------------------------ debugging
    pub fn start_debug(&self, request: &Value) -> R<Value> {
        self.debug(request, request["entry"] != false)
    }
    fn debug(&self, request: &Value, entry: bool) -> R<Value> {
        let (text, config, connection) =
            (&request["text"], &request["config"], &request["connection"]);
        if self.busy() {
            return Err("현재 실행을 먼저 종료하세요.".into());
        }
        let plan = self.ensure_build(text, config)?;
        let tools = self.settings()?;
        if entry && config["configuration"] != "Debug" {
            return Err("소스 디버깅은 Debug 구성으로 빌드하세요.".into());
        }
        let arm = config["target"] == "arm";
        let board = arm && connection["server"] == "openocd";
        let device = if board { self.ra_device(text)? } else { None };
        // FPB-RA6E1: JLinkGDBServer on 2331 (its reset halts the core; `monitor reset halt` is OpenOCD's).
        if let Some(device) = device {
            let serial = jlink::choose_jlink(jlink_serial(connection), &jlink::list_jlinks())?;
            self.start_jlink_server(&tools, &serial, device)?;
        } else if board {
            let (target, serial) = self.board_target(text, connection)?;
            self.start_openocd(tool(&tools, "openocd"), target, &serial)?;
        }
        let jlink_endpoint = format!("127.0.0.1:{}", jlink::GDB_PORT);
        let endpoint = match (device, field(connection, "endpoint")) {
            (Some(_), _) => jlink_endpoint.as_str(),
            (None, given) if !board && !given.is_empty() => given,
            _ => "127.0.0.1:3333",
        };
        let mut files: Vec<String> = plan
            .files
            .iter()
            .map(|f| f.rsplit('/').next().unwrap_or(f).to_string())
            .collect();
        let mut aliases = Vec::new();
        if device.is_some() {
            files.push("hal_entry.c".into());
            aliases.push(("main.c".to_string(), "hal_entry.c".to_string()));
        }
        let begun = self.0.gdb.start(&Start {
            gdb: tool(&tools, if arm { "armGdb" } else { "hostGdb" }),
            elf: &plan.elf,
            cwd: Path::new(&plan.directory),
            arm,
            endpoint,
            flash: connection["flash"] == true,
            reset: board,
            reset_command: if device.is_some() {
                "monitor reset"
            } else {
                "monitor reset halt"
            },
            entry,
            breakpoints: list(request, "breakpoints"),
            files,
            aliases,
        });
        if begun.is_err() {
            self.stop_server();
        }
        begun.map(|()| json!({"directory": plan.directory}))
    }
    /// J-Link device name when the project is for a Renesas RA board (FPB-RA6E1).
    fn ra_device(&self, text: &Value) -> R<Option<&'static str>> {
        Ok(jlink::device_of(field(&validate(text)?["mcu"], "family")))
    }
    /// OpenOCD target script and ST-LINK serial of the project's board.
    fn board_target(&self, text: &Value, connection: &Value) -> R<(&'static str, String)> {
        let project = validate(text)?;
        let board = project_board(&project).ok_or("프로젝트 보드를 확인하세요.")?;
        let name = field(board, "name");
        let given = field(connection, "serial");
        if !given.is_empty() && jlink::list_jlinks().iter().any(|l| l["serial"] == given) {
            return Err(format!("선택한 실행 대상은 J-Link(FPB-RA6E1)입니다. {name}의 ST-LINK를 실행 대상에서 고르세요."));
        }
        let serial = choose_stlink(name, stlink_serial(connection), &list_stlinks())?;
        Ok((openocd_target(field(board, "mcuFamily")), serial))
    }
    fn start_jlink_server(&self, tools: &Tools, serial: &str, device: &str) -> R<()> {
        let jlink = tool(tools, "jlink");
        if jlink.is_empty() {
            return Err(jlink::MISSING.into());
        }
        if self.kept().server.is_some() {
            return Err("GDB 서버가 이미 실행 중입니다.".into());
        }
        self.start_server(Server {
            executable: &show(jlink::gdb_server_of(jlink)),
            args: jlink::gdb_server_args(serial, device),
            ready: "waiting for gdb connection",
            seconds: 20,
            ended: "J-Link GDB 서버 종료",
            late: "J-Link GDB 서버 연결 시간이 초과되었습니다. J-Link 연결을 확인하세요.",
            late_log: true,
            hint: jlink::jlink_hint,
        })
    }
    fn start_openocd(&self, executable: &str, target: &str, serial: &str) -> R<()> {
        if executable.is_empty() {
            return Err("OpenOCD 경로를 설정하세요.".into());
        }
        if self.kept().server.is_some() {
            return Err("OpenOCD가 이미 실행 중입니다.".into());
        }
        let mut args = openocd_args(executable, target, serial);
        args.extend(strings(&[
            "-c",
            "bindto 127.0.0.1",
            "-c",
            "gdb_port 3333",
            "-c",
            "tcl_port disabled",
            "-c",
            "telnet_port disabled",
        ]));
        self.start_server(Server {
            executable,
            args,
            ready: "listening on port 3333 for gdb connections",
            seconds: 15,
            ended: "OpenOCD 종료",
            late: "OpenOCD 연결 시간이 초과되었습니다. ST-LINK 연결을 확인하세요.",
            late_log: false,
            hint: openocd_hint,
        })
    }
    fn start_server(&self, server: Server) -> R<()> {
        let Server {
            ready, ended, hint, ..
        } = server;
        let (process, output) =
            Process::start(server.executable, &server.args, None).map_err(|e| e.to_string())?;
        let pid = process.pid;
        self.kept().server = Some(process);
        let (tell, told) = channel();
        let log = Arc::new(Mutex::new(String::new()));
        let (ide, shared) = (self.clone(), log.clone());
        std::thread::spawn(move || {
            let code = pump(output, &mut |text| {
                let is_ready = {
                    let mut log = shared.lock().unwrap_or_else(|e| e.into_inner());
                    log.push_str(&text);
                    tail(&mut log, 10_000);
                    log.to_lowercase().contains(ready)
                };
                ide.send(json!({"type": "debug-output", "text": text}));
                if is_ready {
                    let _ = tell.send(Ok(()));
                }
            });
            {
                let mut kept = ide.kept();
                if kept.server.as_ref().is_some_and(|s| s.pid == pid) {
                    kept.server = None;
                }
            }
            let log = shared.lock().unwrap_or_else(|e| e.into_inner());
            let hint = hint(&log).map_or(String::new(), |hint| format!(" · {hint}"));
            let _ = tell.send(Err(format!(
                "{ended}: {}{hint}\n{}",
                code_text(code),
                last(&log, 2000)
            )));
        });
        let answer = told
            .recv_timeout(Duration::from_secs(server.seconds))
            .unwrap_or_else(|_| {
                let log = log.lock().unwrap_or_else(|e| e.into_inner());
                Err(if server.late_log {
                    format!("{}\n{}", server.late, last(&log, 1500))
                } else {
                    server.late.into()
                })
            });
        if answer.is_err() {
            self.stop_server();
        }
        answer
    }
    pub fn stop_server(&self) {
        let server = self.kept().server.take();
        if let Some(server) = server {
            server.terminate();
        }
    }

    // ------------------------------------------------------------ running
    /// Runs a program to its end as the running program (정지 ends it) → its exit code and the end of its log.
    fn run_tool(
        &self,
        executable: &str,
        args: &[String],
        cwd: Option<&Path>,
        keep: usize,
    ) -> R<(Option<i32>, String)> {
        let (process, output) = Process::start(executable, args, cwd).map_err(|e| e.to_string())?;
        let pid = process.pid;
        self.kept().program = Some(process);
        let mut log = String::new();
        let code = pump(output, &mut |text| {
            log.push_str(&text);
            tail(&mut log, keep);
            self.send(json!({"type": "run-output", "text": text}));
        });
        self.program_ended(pid);
        Ok((code, log))
    }
    fn program_ended(&self, pid: u32) {
        let mut kept = self.kept();
        if kept.program.as_ref().is_some_and(|p| p.pid == pid) {
            kept.program = None;
        }
    }
    /// Run (Ctrl+F5) on the board like CubeIDE's Run: always write the current build, verify, reset, and let OpenOCD exit
    /// so no debugger keeps polling the target through the ST-LINK (its COM LED LD1 stops blinking).
    /// The connection's flash option only decides whether debugging (F10) loads the ELF or attaches to what is on the
    /// board.
    fn run_on_board(&self, text: &Value, config: &Value, connection: &Value) -> R<Value> {
        if self.busy() {
            return Err("현재 실행을 먼저 종료하세요.".into());
        }
        let plan = self.ensure_build(text, config)?;
        self.send(json!({"type": "run-state", "state": "running"}));
        let work = || -> R<Value> {
            if let Some(device) = self.ra_device(text)? {
                let tools = self.settings()?;
                let serial = jlink::choose_jlink(jlink_serial(connection), &jlink::list_jlinks())?;
                let hex = show(Path::new(&plan.directory).join("firmware.hex"));
                self.send(json!({"type": "run-output", "text": format!("J-Link {serial} · {device} · {hex}\n")}));
                self.program_jlink(
                    tool(&tools, "jlink"),
                    &hex,
                    &serial,
                    device,
                    Path::new(&plan.directory),
                )?;
            } else {
                let (target, serial) = self.board_target(text, connection)?;
                self.program(&plan, target, &serial)?;
            }
            self.send(json!({"type": "run-output", "text": "\n펌웨어를 보드에 기록·검증하고 리셋했습니다. 디버거를 분리했으므로 보드가 단독으로 실행합니다.\n"}));
            Ok(json!({"directory": plan.directory, "flashed": true}))
        };
        let done = work();
        self.send(json!({"type": "run-state", "state": "idle"}));
        done
    }
    /// Writes `hex` with J-Link Commander; its command file goes to `folder`.
    pub fn program_jlink(
        &self,
        jlink: &str,
        hex: &str,
        serial: &str,
        device: &str,
        folder: &Path,
    ) -> R<()> {
        if jlink.is_empty() {
            return Err(jlink::MISSING.into());
        }
        let script = folder.join("program.jlink");
        write(&script, jlink::program_script(hex))?;
        let mut args = jlink::common_args(serial, device);
        args.extend(["-CommandFile".to_string(), show(script)]);
        let (code, log) = self.run_tool(jlink, &args, Some(folder), 20_000)?;
        jlink::program_result(code, &log)
    }
    /// OpenOCD `program … verify reset exit` of a built ELF through one ST-LINK.
    fn program(&self, plan: &Plan, target: &str, serial: &str) -> R<()> {
        let tools = self.settings()?;
        let openocd = tool(&tools, "openocd");
        if openocd.is_empty() {
            return Err("OpenOCD 경로를 설정하세요.".into());
        }
        let mut args = openocd_args(openocd, target, serial);
        let step = format!(
            "program {{{}}} verify reset exit",
            plan.elf.replace('\\', "/")
        );
        args.extend(strings(&[
            "-c",
            "bindto 127.0.0.1",
            "-c",
            "gdb_port disabled",
            "-c",
            "tcl_port disabled",
            "-c",
            "telnet_port disabled",
            "-c",
            &step,
        ]));
        let (code, log) = self.run_tool(openocd, &args, None, 10_000)?;
        if code == Some(0) {
            return Ok(());
        }
        let hint = openocd_hint(&log).unwrap_or("ST-LINK 연결을 확인하세요.");
        Err(format!(
            "OpenOCD 기록 실패 (종료 코드 {}). {hint}\n{}",
            code_text(code),
            last(&log, 1500)
        ))
    }
    /// Every STM32 board of the circuit: built from its own view of the project and written through its own ST-LINK, one
    /// after another (the ST-LINK of each is checked before anything is built or written).
    pub fn run_on_boards(&self, request: &Value) -> R<Value> {
        self.run_on_boards_with(request, &list_stlinks)
    }
    pub fn run_on_boards_with(&self, request: &Value, links: &dyn Fn() -> Vec<Link>) -> R<Value> {
        if self.busy() {
            return Err("현재 실행을 먼저 종료하세요.".into());
        }
        let boards = list(request, "boards");
        if boards.is_empty() || boards.len() > 4 {
            return Err("기록할 STM32 보드를 확인하세요.".into());
        }
        let (mut items, mut targets) = (Vec::new(), Vec::new());
        for b in boards {
            let name = b["name"]
                .as_str()
                .filter(|n| n.encode_utf16().count() <= 80)
                .ok_or("보드 이름을 확인하세요.")?;
            let project = validate(&b["text"])?;
            let board = project_board(&project).ok_or("프로젝트 보드를 확인하세요.")?;
            items.push(Wanted {
                name: name.into(),
                board: field(board, "name").into(),
                serial: stlink_serial(b).into(),
            });
            targets.push(openocd_target(field(board, "mcuFamily")));
        }
        let serials = assign_stlinks(&items, &links())?;
        let say = |text: String| self.send(json!({"type": "run-output", "text": text}));
        self.send(json!({"type": "run-state", "state": "running"}));
        let work = || -> R<Value> {
            for (i, item) in items.iter().enumerate() {
                say(format!(
                    "\n[{}] {} · ST-LINK {} · 빌드\n",
                    item.name, item.board, serials[i]
                ));
                let built = self.compile(&boards[i]["text"], &request["config"])?;
                let plan: Plan = serde_json::from_value(built).map_err(|e| e.to_string())?;
                say(format!("[{}] 기록·검증·리셋\n", item.name));
                self.program(&plan, targets[i], &serials[i])?;
            }
            let names: Vec<&str> = items.iter().map(|i| i.name.as_str()).collect();
            say(format!("\n보드 {}개에 펌웨어를 기록했습니다: {}. 디버거를 분리했으므로 보드가 각자 실행합니다.\n", items.len(), names.join(", ")));
            Ok(json!({"flashed": items.len()}))
        };
        let done = work();
        self.send(json!({"type": "run-state", "state": "idle"}));
        done
    }
    pub fn run(&self, request: &Value) -> R<Value> {
        let (text, config, connection) =
            (&request["text"], &request["config"], &request["connection"]);
        if config["target"] == "arm" {
            return if connection["server"] == "openocd" {
                self.run_on_board(text, config, connection)
            } else {
                self.debug(request, false)
            };
        }
        if self.busy() {
            return Err("현재 실행을 먼저 종료하세요.".into());
        }
        let plan = self.ensure_build(text, config)?;
        let (process, output) = Process::start(&plan.elf, &[], Some(Path::new(&plan.directory)))
            .map_err(|e| e.to_string())?;
        let pid = process.pid;
        self.kept().program = Some(process);
        self.send(json!({"type": "run-state", "state": "running"}));
        let ide = self.clone();
        std::thread::spawn(move || {
            let code = pump(output, &mut |text| {
                ide.send(json!({"type": "run-output", "text": text}))
            });
            ide.program_ended(pid);
            ide.send(json!({"type": "run-state", "state": "exited", "code": code}));
        });
        Ok(json!({"directory": plan.directory}))
    }
    pub fn input(&self, text: &Value) -> R<()> {
        let text = text
            .as_str()
            .filter(|t| t.len() <= 32_768 && t.encode_utf16().count() <= 8192)
            .ok_or("입력이 너무 큽니다.")?;
        let program = self
            .kept()
            .program
            .clone()
            .ok_or("실행 중인 Windows 프로그램이 없습니다.")?;
        program.write(text.as_bytes())
    }
    pub fn stop(&self) {
        if let Some(cancel) = &self.kept().building {
            cancel.cancel();
        }
        self.0.gdb.stop();
        self.stop_server();
        let program = self.kept().program.take();
        if let Some(program) = program {
            program.terminate();
        }
        self.send(json!({"type": "run-state", "state": "exited"}));
    }
    pub fn close(&self) {
        self.cancel_install();
        self.stop();
        self.0.lsp.stop();
        self.close_terminal();
    }

    // ------------------------------------------------------------ the editor
    // Go to definition into the STM32Cube SDK (HAL driver / CMSIS) of the project's MCU; the files open read only.
    pub fn sdk_definition(&self, family: &str, name: &str) -> R<Value> {
        self.0.sdk.definition(family, &self.settings()?, name)
    }
    pub fn sdk_names(&self, family: &str, prefix: &str) -> R<Value> {
        self.0.sdk.names(family, &self.settings()?, prefix)
    }
    pub fn sdk_members(&self, family: &str, type_name: &str) -> R<Value> {
        self.0.sdk.members(family, &self.settings()?, type_name)
    }
    pub fn sdk_file(&self, family: &str, file: &str) -> R<Value> {
        self.0.sdk.file(family, &self.settings()?, file)
    }
    pub fn sdk_relative(&self, family: &str, absolute: &Value) -> R<Value> {
        match absolute.as_str() {
            Some(path) => self.0.sdk.relative(family, &self.settings()?, path),
            None => Ok(Value::Null),
        }
    }
    /// Starts the language server for the project, or gives it the sources as they are now.
    pub fn language(&self, text: &Value, config: &Value) -> R<Value> {
        let config = checked_config(config)?;
        let project = validate(text)?;
        let tools = self.settings()?;
        let clangd = tool(&tools, "clangd");
        if clangd.is_empty() {
            return Err("clangd 경로를 개발 도구 설정에서 지정하세요.".into());
        }
        let own = list(&project["firmware"], "files");
        let names: Vec<&Value> = own.iter().map(|f| &f["name"]).collect();
        let key = sha256(js_json(
            &json!([config_json(config), names, project["mcu"]]),
            0,
        ));
        let mut files = vec![json!({"name": "main.c", "text": project["code"]})];
        files.extend(own.iter().cloned());
        let _one = self.0.language.lock().unwrap_or_else(|e| e.into_inner());
        let ready = json!({"state": "ready"});
        let same = self.kept().language_key == key;
        if same && !self.0.lsp.closed() {
            self.0.lsp.update(&files)?;
            return Ok(ready);
        }
        self.0.lsp.stop();
        let plan = prepare_build(&Request {
            project: &project,
            tools: &tools,
            root: &self.work_folder(&tools, "language-workspaces"),
            target: config.0,
            configuration: config.1,
        })?;
        self.0.lsp.start(clangd, &plan, &files)?;
        self.kept().language_key = key;
        Ok(ready)
    }

    // ------------------------------------------------------------ the terminal
    pub fn open_terminal(&self, cwd: Option<&Path>) -> R<()> {
        if self.kept().terminal.is_some() {
            return Ok(());
        }
        let root = std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".into());
        let directory = cwd.unwrap_or(&self.0.directory).to_path_buf();
        // Switch the code page before cmd prints its first prompt so Korean paths are not garbled.
        let args = strings(&["/D", "/Q", "/K", "chcp 65001>nul"]);
        let (process, output) = Process::start(
            &format!("{root}\\System32\\cmd.exe"),
            &args,
            Some(&directory),
        )
        .map_err(|e| e.to_string())?;
        let pid = process.pid;
        self.kept().terminal = Some(process);
        self.send(json!({"type": "terminal-state", "state": "running", "cwd": show(&directory)}));
        let ide = self.clone();
        std::thread::spawn(move || {
            pump(output, &mut |text| {
                ide.send(json!({"type": "terminal-output", "text": text}))
            });
            let ended = {
                let mut kept = ide.kept();
                let mine = kept.terminal.as_ref().is_some_and(|t| t.pid == pid);
                if mine {
                    kept.terminal = None;
                }
                mine
            };
            if ended {
                ide.send(json!({"type": "terminal-state", "state": "closed"}));
            }
        });
        Ok(())
    }
    pub fn terminal_input(&self, text: &Value) -> R<()> {
        let terminal = self.kept().terminal.clone().ok_or("터미널이 시작되지 않았습니다. Windows 명령은 터미널을 시작한 뒤 입력하고, 실행 중인 시뮬레이터·보드의 UART로 보낼 문자는 직렬 모니터 탭에 입력하세요.")?;
        let text = text
            .as_str()
            .filter(|t| t.encode_utf16().count() <= 8192)
            .ok_or("명령이 너무 깁니다.")?;
        // cmd (code page 65001) cannot read multibyte UTF-8 from a pipe and exits; it does run UTF-8 batch files, so a line
        // with non-ASCII text (Korean paths, echo 가나다) goes through a one-line batch file run with `call`.
        if !text.is_ascii() {
            let line = {
                let mut kept = self.kept();
                kept.terminal_lines += 1;
                kept.terminal_lines % 8
            };
            let file = std::env::temp_dir()
                .join(format!("stm-terminal-{}-{line}.cmd", std::process::id()));
            write(&file, format!("{text}\r\n"))?;
            return terminal.write(format!("call \"{}\"\r\n", show(file)).as_bytes());
        }
        terminal.write(format!("{text}\r\n").as_bytes())
    }
    pub fn close_terminal(&self) {
        let terminal = self.kept().terminal.take();
        if let Some(terminal) = terminal {
            terminal.terminate();
        }
        if self.kept().terminal.is_none() {
            self.send(json!({"type": "terminal-state", "state": "closed"}));
        }
    }
}
