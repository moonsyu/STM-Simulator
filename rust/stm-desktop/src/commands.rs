//! What the page can ask of the desktop side, by name. The window itself (its
//! dialogs, its size, opening a folder or a site) is behind `Shell`.

use crate::diagnostics::Diagnostics;
use crate::files::{read_text, write};
use crate::firmware_import;
use crate::line::{Line, Ticket};
use crate::native_build::{detect_tools, probe_tools, TOOL_KEYS};
use crate::native_ide::NativeIde;
use crate::projects::Projects;
use crate::stlink::list_boards;
use crate::updater::{Updater, RELEASES};
use crate::util::{core, env, field, js_json, show, R};
use crate::workspace::{self, parse, State};
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};

/// A window for picking files or a folder.
#[derive(Clone, Debug, Default)]
pub struct OpenDialog {
    pub title: String,
    pub folder: bool,
    pub many: bool,
    pub default_path: Option<String>,
    /// (name, endings)
    pub filter: Option<(String, Vec<String>)>,
}
#[derive(Clone, Debug, Default)]
pub struct SaveDialog {
    pub title: String,
    pub default_path: String,
    pub filter: (String, Vec<String>),
}
pub trait Shell: Send + Sync {
    /// The picked paths; none when the user cancelled.
    fn open(&self, dialog: OpenDialog) -> Option<Vec<PathBuf>>;
    fn save(&self, dialog: SaveDialog) -> Option<PathBuf>;
    fn show_folder(&self, folder: &Path) -> R<()>;
    fn open_site(&self, url: &str) -> R<()>;
    /// The start screen is shown (a smaller window) or left (the working size).
    fn start_screen(&self, on: bool);
    /// Closes the app as if the user had.
    fn quit(&self);
}

pub enum Reply {
    Json(Value),
    /// A file's name (or an empty one) and its bytes.
    Bytes(String, Vec<u8>),
}
impl From<Value> for Reply {
    fn from(value: Value) -> Self {
        Reply::Json(value)
    }
}

pub struct Desk {
    pub ide: NativeIde,
    pub updater: Updater,
    pub projects: Projects,
    pub diagnostics: Diagnostics,
    pub shell: Arc<dyn Shell>,
    workspace: Mutex<Option<State>>,
    chosen_parent: Mutex<Option<String>>,
    /// Work on the open folder and the log is done in the order it was asked for.
    folder_line: Line,
    log_line: Line,
}
fn filter(name: &str, endings: &[&str]) -> (String, Vec<String>) {
    (name.into(), endings.iter().map(|e| e.to_string()).collect())
}
fn no_more_than(text: &Value, bytes: usize, message: &str) -> R<String> {
    let text = text.as_str().filter(|t| t.len() <= bytes);
    text.map(Into::into).ok_or_else(|| message.into())
}
/// The name and board of a project, for the list of recent ones.
fn info_of(text: &str) -> Value {
    let project: Value = serde_json::from_str(text).unwrap_or_default();
    json!({"name": project["name"], "board": project["boardId"]})
}
fn read_circuit(path: &Path) -> R<String> {
    if fs::metadata(path).map_err(|e| e.to_string())?.len() > 12_000_000 {
        return Err("12 MB 이하의 회로 파일만 열 수 있습니다.".into());
    }
    read_text(path)
}
fn json_of(value: impl serde::Serialize) -> R<Value> {
    serde_json::to_value(value).map_err(|e| e.to_string())
}

/// A request that has its place in line already; `Desk::answer` may run on another thread.
pub struct Request {
    channel: String,
    args: Vec<Value>,
    ticket: Option<Ticket>,
}
impl Desk {
    pub fn new(
        ide: NativeIde,
        updater: Updater,
        projects: Projects,
        diagnostics: Diagnostics,
        shell: Arc<dyn Shell>,
    ) -> Self {
        Desk {
            ide,
            updater,
            projects,
            diagnostics,
            shell,
            workspace: Mutex::default(),
            chosen_parent: Mutex::default(),
            folder_line: Line::default(),
            log_line: Line::default(),
        }
    }
    /// Takes a request in, on the thread the requests come on.
    pub fn request(&self, channel: &str, args: Vec<Value>) -> Request {
        // Not the ones that wait for the user: a dialog holds up nothing else.
        let ticket = match channel {
            "workspace:create"
            | "workspace:open-recent"
            | "workspace:check"
            | "workspace:reload"
            | "workspace:overwrite"
            | "workspace:save"
            | "workspace:clear" => Some(self.folder_line.take()),
            "diagnostics:record" => Some(self.log_line.take()),
            _ => None,
        };
        Request {
            channel: channel.into(),
            args,
            ticket,
        }
    }
    fn state(&self) -> MutexGuard<'_, Option<State>> {
        self.workspace.lock().unwrap_or_else(|e| e.into_inner())
    }
    fn chosen(&self) -> MutexGuard<'_, Option<String>> {
        self.chosen_parent.lock().unwrap_or_else(|e| e.into_inner())
    }
    pub fn answer(&self, request: Request) -> R<Reply> {
        if let Some(ticket) = &request.ticket {
            ticket.wait();
        }
        let args = &request.args;
        let v = |i: usize| args.get(i).unwrap_or(&Value::Null);
        let text = |i: usize| v(i).as_str().unwrap_or("");
        let (group, name) = request.channel.split_once(':').unwrap_or(("", ""));
        match group {
            "native" => self.native(name, v(0), v(1), v(2)),
            "update" => self.update(name, v(0)).map(Reply::Json),
            "workspace" => self.folder(name, v(0)).map(Reply::Json),
            _ => match request.channel.as_str() {
                "diagnostics:record" => self.diagnostics.record(v(0)).map(Reply::Json),
                "window:start-screen" => {
                    self.shell.start_screen(v(0) == &json!(true));
                    Ok(Value::Null.into())
                }
                "firmware:import" => self.import(v(0) == &json!(true)).map(Reply::Json),
                "firmware:open-elf" => self.open_elf(),
                "firmware:export-ioc" => self.export_ioc(text(0), text(1)).map(Reply::Json),
                "firmware:export-main" => self
                    .save_text(
                        &no_more_than(v(0), 1_200_000, "")
                            .ok()
                            .filter(|t| t.encode_utf16().count() <= 300_000)
                            .ok_or("main.c는 300,000자 이하로 저장하세요.")?,
                        "HAL main.c 저장",
                        "main.c",
                        filter("C 소스", &["c"]),
                    )
                    .map(Reply::Json),
                "project:save" => {
                    let text = no_more_than(v(0), 12_000_000, "회로 파일이 너무 큽니다.")?;
                    parse(&text)?;
                    let kind = filter("STM Simulator", &["stm32lab"]);
                    self.save_text(&text, "회로 저장", "my-circuit.stm32lab", kind)
                        .map(Reply::Json)
                }
                "project:open" => {
                    let files = self.pick_circuits(false);
                    let text = files.map(|files| read_circuit(&files[0])).transpose()?;
                    Ok(json!(text).into())
                }
                "project:open-many" => self.open_many().map(Reply::Json),
                "preferences:export" => self.export_preferences(v(0)).map(Reply::Json),
                "colorscheme:export" => self.export_colors(v(0)).map(Reply::Json),
                "waveform:export" => {
                    let wrong = "파형 데이터가 올바르지 않습니다.";
                    let text = no_more_than(v(0), 2_000_000, wrong)?;
                    if !text.starts_with("time_ms,") {
                        return Err(wrong.into());
                    }
                    let kind = filter("CSV", &["csv"]);
                    self.save_text(&text, "파형 CSV 저장", "stm-simulator-waveform.csv", kind)
                        .map(Reply::Json)
                }
                other => Err(format!("허용하지 않는 요청입니다: {other}")),
            },
        }
    }
    /// Asks where to save a text and writes it there → the path, or null when the user cancelled.
    fn save_text(
        &self,
        text: &str,
        title: &str,
        default_path: &str,
        filter: (String, Vec<String>),
    ) -> R<Value> {
        let dialog = SaveDialog {
            title: title.into(),
            default_path: default_path.into(),
            filter,
        };
        let Some(path) = self.shell.save(dialog) else {
            return Ok(Value::Null);
        };
        write(&path, text)?;
        Ok(json!(show(path)))
    }

    fn native(&self, name: &str, a: &Value, b: &Value, c: &Value) -> R<Reply> {
        let ide = &self.ide;
        let text = |v: &Value| v.as_str().unwrap_or("").to_string();
        let nothing = Value::Null;
        Ok(match name {
            "settings" => json_of(ide.settings()?)?,
            "detect" => json_of(detect_tools(&ide.settings()?))?,
            "configure" => json_of(ide.configure(a)?)?,
            "probe" => probe_tools(&ide.settings()?),
            "install-plan" => ide.install_plan()?,
            "install-tools" => json_of(ide.install_tools(a)?)?,
            "install-cancel" => {
                ide.cancel_install();
                nothing
            }
            "choose-tool" => self.choose_tool(&text(a))?,
            "build" => ide.compile(a, b)?,
            "sdk-definition" => ide.sdk_definition(&text(a), &text(b))?,
            "sdk-names" => ide.sdk_names(&text(a), &text(b))?,
            "sdk-members" => ide.sdk_members(&text(a), &text(b))?,
            "sdk-file" => ide.sdk_file(&text(a), &text(b))?,
            "sdk-relative" => ide.sdk_relative(&text(a), b)?,
            // Tests (a test profile) give the connected boards themselves, so a NUCLEO on the test machine changes
            // nothing.
            "boards" => {
                match env("CIRCUIT_LAB_TEST_PROFILE").and_then(|_| env("CIRCUIT_LAB_TEST_BOARDS")) {
                    Some(boards) => parse(&boards)?,
                    None => list_boards(),
                }
            }
            "run" => ide.run(a)?,
            "run-boards" => ide.run_on_boards(a)?,
            "debug" => ide.start_debug(a)?,
            "stop" => {
                ide.stop();
                nothing
            }
            "action" => {
                ide.gdb().action(&text(a))?;
                nothing
            }
            "inspect" => ide.gdb().inspect(a)?,
            "evaluate" => ide.gdb().evaluate(a)?,
            "memory" => ide.gdb().memory(a, b)?,
            "breakpoints" => ide
                .gdb()
                .set_breakpoints(a.as_array().map_or(&[][..], Vec::as_slice))?,
            "input" => {
                ide.input(a)?;
                nothing
            }
            "language" => ide.language(a, b)?,
            "language-stop" => {
                ide.lsp().stop();
                nothing
            }
            "language-query" => ide.lsp().query(&text(a), &text(b), c)?,
            "artifacts" => {
                let result = ide.result().ok_or("먼저 빌드를 완료하세요.")?;
                self.shell
                    .show_folder(Path::new(field(&result, "directory")))?;
                json!("")
            }
            // The firmware emulator runs the ELF of the latest successful ARM build inside the page.
            "elf" => {
                let result = ide.result().filter(|r| r["target"] == "arm");
                let result = result.ok_or("먼저 STM32 · ARM GCC 빌드를 완료하세요.")?;
                let data = fs::read(field(&result, "elf")).map_err(|e| e.to_string())?;
                if data.len() > 16_000_000 {
                    return Err("ELF 파일이 너무 큽니다.".into());
                }
                return Ok(Reply::Bytes(String::new(), data));
            }
            "terminal-open" => {
                let folder = self.state().as_ref().map(|s| s.directory.clone());
                ide.open_terminal(folder.as_deref())?;
                nothing
            }
            "terminal-input" => {
                ide.terminal_input(a)?;
                nothing
            }
            "terminal-close" => {
                ide.close_terminal();
                nothing
            }
            other => return Err(format!("허용하지 않는 요청입니다: native:{other}")),
        }
        .into())
    }
    fn choose_tool(&self, key: &str) -> R<Value> {
        if !TOOL_KEYS.contains(&key) {
            return Err("지원하지 않는 도구입니다.".into());
        }
        let title = match key {
            "cube" => "STM32CubeF4 SDK 폴더 선택",
            "cubeF1" => "STM32CubeF1 SDK 폴더 선택",
            "buildRoot" => "빌드 작업 폴더 선택",
            _ => "개발 도구 실행 파일 선택",
        };
        let folder = ["cube", "cubeF1", "fsp", "buildRoot"].contains(&key);
        let picked = self.shell.open(OpenDialog {
            title: title.into(),
            folder,
            filter: (!folder).then(|| filter("실행 파일", &["exe"])),
            ..OpenDialog::default()
        });
        Ok(json!(picked.and_then(|p| p.first().map(show))))
    }

    fn update(&self, name: &str, a: &Value) -> R<Value> {
        Ok(match name {
            "state" => self.updater.snapshot(),
            "check" => self.updater.check(false),
            "download" => self.updater.download(),
            "configure" => self.updater.configure(a)?,
            "releases" => {
                self.shell.open_site(RELEASES)?;
                Value::Null
            }
            "install" => {
                self.updater.install()?;
                self.shell.quit();
                json!(true)
            }
            other => return Err(format!("허용하지 않는 요청입니다: update:{other}")),
        })
    }

    fn folder(&self, name: &str, a: &Value) -> R<Value> {
        let text = a.as_str().unwrap_or("");
        Ok(match name {
            "choose-parent" => {
                let picked = self.pick_folder("프로젝트를 생성할 상위 폴더");
                if let Some(folder) = &picked {
                    *self.chosen() = Some(folder.clone());
                }
                json!(picked)
            }
            "create" => self.create(a)?,
            "open" => match self.pick_folder("STM Simulator 프로젝트 폴더 열기") {
                Some(folder) => {
                    let ticket = self.folder_line.take();
                    ticket.wait();
                    self.open_folder(&folder)?
                }
                None => Value::Null,
            },
            // Feature 68: the start screen. A folder is opened by its path only when it is one of the list's.
            "defaults" => self.projects.defaults(),
            "recent" => self.projects.recent(),
            "forget" => {
                self.projects.forget(text)?;
                self.projects.recent()
            }
            "open-recent" => {
                if !self.projects.has(text) {
                    return Err("최근 프로젝트 목록에 없는 폴더입니다.".into());
                }
                self.open_folder(text)?
            }
            // The files of the open folder that another program changed; the folder read again; the app's content
            // written over it.
            "check" => json!(workspace::changed(self.state().as_ref())?),
            "reload" => {
                let mut state = self.state();
                let Some(directory) = state.as_ref().map(|s| s.directory.clone()) else {
                    return Ok(Value::Null);
                };
                let (text, opened) = workspace::open(&directory)?;
                *state = Some(opened);
                json!({"text": text, "directory": show(directory)})
            }
            "overwrite" => json!(show(workspace::overwrite(self.state().as_mut(), text)?)),
            "save" => json!(show(workspace::save(self.state().as_mut(), text)?)),
            "clear" => {
                *self.state() = None;
                self.ide.close_terminal();
                Value::Null
            }
            other => return Err(format!("허용하지 않는 요청입니다: workspace:{other}")),
        })
    }
    fn pick_folder(&self, title: &str) -> Option<String> {
        let picked = self.shell.open(OpenDialog {
            title: title.into(),
            folder: true,
            default_path: Some(self.projects.parent()),
            ..OpenDialog::default()
        });
        picked.and_then(|p| p.first().map(show))
    }
    /// A project folder is made in the folder the user picked, or (with `parent`) in the default / remembered one.
    fn create(&self, request: &Value) -> R<Value> {
        let (name, text) = (field(request, "name"), field(request, "text"));
        let chosen = self.chosen().clone();
        let parent = request["parent"].as_str();
        let target = match parent {
            Some(parent)
                if chosen.as_deref() == Some(parent) || self.projects.known_parent(parent) =>
            {
                parent.to_string()
            }
            Some(_) => return Err("프로젝트를 만들 폴더를 다시 선택하세요.".into()),
            None => chosen.ok_or("저장할 상위 폴더를 먼저 선택하세요.")?,
        };
        let created = workspace::create(Path::new(&target), name, text)?;
        self.ide.close_terminal();
        let directory = show(&created.directory);
        *self.state() = Some(created);
        if parent.is_some() {
            self.projects.set_parent(&target)?;
            self.projects.record(&directory, &info_of(text))?;
        }
        Ok(json!(directory))
    }
    fn open_folder(&self, folder: &str) -> R<Value> {
        let (text, opened) = workspace::open(Path::new(folder))?;
        self.ide.close_terminal();
        *self.state() = Some(opened);
        self.projects.record(folder, &info_of(&text))?;
        Ok(json!({"text": text, "directory": folder}))
    }

    fn import(&self, folder: bool) -> R<Value> {
        let picked = self.shell.open(OpenDialog {
            title: if folder {
                "Cube 프로젝트 루트 폴더 선택"
            } else {
                ".ioc, main.c와 필요한 .c/.h 선택"
            }
            .into(),
            folder,
            many: !folder,
            filter: (!folder).then(|| filter("Cube 소스와 설정", &["ioc", "c", "h", "s", "ld"])),
            ..OpenDialog::default()
        });
        match picked {
            None => Ok(Value::Null),
            Some(paths) if folder => {
                firmware_import::from_folder(paths.first().map_or(Path::new(""), PathBuf::as_path))
            }
            Some(paths) => firmware_import::from_files(&paths),
        }
    }
    fn open_elf(&self) -> R<Reply> {
        let picked = self.shell.open(OpenDialog {
            title: "펌웨어 ELF 열기".into(),
            filter: Some(filter("ARM ELF 펌웨어", &["elf", "axf", "out"])),
            ..OpenDialog::default()
        });
        let Some(path) = picked.and_then(|p| p.into_iter().next()) else {
            return Ok(Value::Null.into());
        };
        let meta = fs::metadata(&path).map_err(|e| e.to_string())?;
        if !meta.is_file() || meta.len() > 16_000_000 {
            return Err("16 MB 이하의 ELF 파일을 선택하세요.".into());
        }
        let data = fs::read(&path).map_err(|e| e.to_string())?;
        if data.len() < 52 || !data.starts_with(b"\x7fELF") {
            return Err("ELF 형식의 펌웨어 파일이 아닙니다.".into());
        }
        let name = path
            .file_name()
            .map_or(String::new(), |n| n.to_string_lossy().into_owned());
        Ok(Reply::Bytes(name, data))
    }
    /// The Pinout settings as a CubeMX .ioc (src/ioc-export.js writes the text; it is checked to be an .ioc the app
    /// reads).
    fn export_ioc(&self, text: &str, name: &str) -> R<Value> {
        if text.encode_utf16().count() > 500_000
            || !text.starts_with("#MicroXplorer Configuration settings")
        {
            return Err(".ioc 내용을 확인하세요.".into());
        }
        core("import_ioc", json!([text]))?;
        let plain = |c: char| c.is_ascii_alphanumeric() || c == '_' || ('가'..='힣').contains(&c);
        let good = (1..=61).contains(&name.chars().count())
            && name.starts_with(plain)
            && name.chars().all(|c| plain(c) || " .-".contains(c));
        let base = if good { name } else { "project" };
        let kind = filter("STM32CubeMX 설정", &["ioc"]);
        self.save_text(text, "CubeMX .ioc로 내보내기", &format!("{base}.ioc"), kind)
    }
    /// The page has checked the settings (src/ide-preferences.js) before it sends them.
    fn export_preferences(&self, text: &Value) -> R<Value> {
        let text = no_more_than(text, 4_000_000, "IDE 설정 내보내기 요청을 확인하세요.")?;
        let preferences = parse(&text)?;
        if ![1, 2].contains(&preferences["version"].as_u64().unwrap_or(0))
            || !preferences["themes"].is_array()
        {
            return Err("IDE 설정 파일 형식을 확인하세요.".into());
        }
        let kind = filter("IDE 설정", &["json"]);
        self.save_text(
            &js_json(&preferences, 2),
            "IDE 설정 내보내기",
            "stm-ide-settings.json",
            kind,
        )
    }
    /// As above (src/colorscheme.js).
    fn export_colors(&self, text: &Value) -> R<Value> {
        let text = no_more_than(text, 500_000, "Colorscheme 내보내기 요청을 확인하세요.")?;
        let data = parse(&text)?;
        if !data["rules"].is_array() || !data["colors"].is_object() || !data["inherit"].is_boolean()
        {
            return Err("Monaco 테마 형식을 확인하세요.".into());
        }
        let name: String = data["name"]
            .as_str()
            .unwrap_or("Colorscheme")
            .chars()
            .take(50)
            .collect();
        let theme = json!({"name": name, "base": data["base"], "inherit": data["inherit"], "rules": data["rules"], "colors": data["colors"]});
        let kind = filter("Monaco colorscheme", &["json"]);
        self.save_text(
            &js_json(&theme, 2),
            "Colorscheme 내보내기",
            "colorscheme.json",
            kind,
        )
    }
    /// The circuit-file window opens in the folder a file was last taken from.
    fn pick_circuits(&self, many: bool) -> Option<Vec<PathBuf>> {
        let title = if many {
            "가져올 회로 파일 선택 (여러 개 선택 가능)"
        } else {
            "회로 불러오기"
        };
        let files = self
            .shell
            .open(OpenDialog {
                title: title.into(),
                many,
                default_path: self.projects.import_folder(),
                filter: Some(filter("STM Simulator", &["stm32lab", "json"])),
                ..OpenDialog::default()
            })
            .filter(|files| !files.is_empty())?;
        if let Some(folder) = files[0].parent() {
            let _ = self.projects.set_import_folder(&show(folder));
        }
        Some(files)
    }
    /// Several circuit files at once (the start screen): each with its file name; one that cannot be read carries the
    /// reason.
    fn open_many(&self) -> R<Value> {
        const LIMIT: usize = 50;
        let Some(files) = self.pick_circuits(true) else {
            return Ok(Value::Null);
        };
        if files.len() > LIMIT {
            return Err(format!("한 번에 {LIMIT}개까지 가져올 수 있습니다."));
        }
        Ok(files
            .iter()
            .map(|file| {
                let name = file
                    .file_name()
                    .map_or(String::new(), |n| n.to_string_lossy().into_owned());
                match read_circuit(file) {
                    Ok(text) => json!({"name": name, "text": text}),
                    Err(error) => json!({"name": name, "error": error}),
                }
            })
            .collect())
    }
    /// Ends the tools and waits for the work on files that is under way.
    pub fn close(&self) {
        self.updater.close();
        self.ide.close();
        for line in [&self.folder_line, &self.log_line] {
            line.take().wait();
        }
    }
}
