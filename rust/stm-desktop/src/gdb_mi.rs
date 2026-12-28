//! A GDB session over its machine interface.

use crate::process::{Output, Process, Utf8};
use crate::util::{basename, field, list, R};
use regex_lite::Regex;
use serde_json::{json, Map, Value};
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::mpsc::{channel, Sender};
use std::sync::{Arc, LazyLock, Mutex, MutexGuard};
use std::time::Duration;

pub fn quote(value: &str) -> String {
    Value::from(value).to_string()
}

/// GDB/MI has nested tuples, result lists and C strings; splitting on commas loses values.
struct Reader<'a> {
    s: &'a [char],
    i: usize,
}
impl Reader<'_> {
    fn peek(&self) -> Option<char> {
        self.s.get(self.i).copied()
    }
    fn until(&mut self, stops: &str) -> String {
        let from = self.i;
        while self.peek().is_some_and(|c| !stops.contains(c)) {
            self.i += 1;
        }
        self.s[from..self.i].iter().collect()
    }
    fn string(&mut self) -> R<String> {
        self.i += 1;
        // An octal escape is one byte of UTF-8 text.
        let mut out = Vec::new();
        while let Some(c) = self.peek() {
            self.i += 1;
            match c {
                '"' => return Ok(String::from_utf8_lossy(&out).into_owned()),
                '\\' => {
                    let e = self.peek().ok_or("Incomplete MI string")?;
                    self.i += 1;
                    if let Some(first) = e.to_digit(8) {
                        let mut code = first;
                        for _ in 0..2 {
                            let Some(digit) = self.peek().and_then(|c| c.to_digit(8)) else {
                                break;
                            };
                            code = code * 8 + digit;
                            self.i += 1;
                        }
                        out.push(code as u8);
                    } else {
                        let c = match e {
                            'n' => '\n',
                            'r' => '\r',
                            't' => '\t',
                            'b' => '\x08',
                            'f' => '\x0c',
                            'v' => '\x0b',
                            'a' => '\x07',
                            other => other,
                        };
                        out.extend(c.to_string().bytes());
                    }
                }
                c => out.extend(c.to_string().bytes()),
            }
        }
        Err("Incomplete MI string".into())
    }
    fn value(&mut self) -> R<Value> {
        match self.peek() {
            Some('"') => Ok(json!(self.string()?)),
            Some('{') => {
                self.i += 1;
                let map = self.results(Some('}'))?;
                self.i += 1;
                Ok(Value::Object(map))
            }
            Some('[') => {
                self.i += 1;
                let mut items = Vec::new();
                while self.peek().is_some_and(|c| c != ']') {
                    if self.peek().is_some_and(|c| !"\"{[".contains(c)) {
                        self.until("=,}]");
                        if self.peek() == Some('=') {
                            self.i += 1;
                        }
                    }
                    items.push(self.value()?);
                    if self.peek() != Some(',') {
                        break;
                    }
                    self.i += 1;
                }
                self.i += 1;
                Ok(Value::Array(items))
            }
            _ => Ok(json!(self.until(",}]"))),
        }
    }
    fn results(&mut self, end: Option<char>) -> R<Map<String, Value>> {
        let mut map = Map::new();
        while self.peek().is_some() && self.peek() != end {
            let key = self.until("=,}]");
            if self.peek() != Some('=') {
                break;
            }
            self.i += 1;
            let value = self.value()?;
            map.insert(key, value);
            if self.peek() != Some(',') {
                break;
            }
            self.i += 1;
        }
        Ok(map)
    }
}
/// A line of GDB as {token, type, class, …results}, or {type, text} for what it prints; none for another line.
pub fn parse_record(line: &str) -> R<Option<Value>> {
    let digits = line.bytes().take_while(u8::is_ascii_digit).count();
    let Some(kind) = line[digits..]
        .chars()
        .next()
        .filter(|c| "^*+=~@&".contains(*c))
    else {
        return Ok(None);
    };
    let rest: Vec<char> = line[digits + 1..].chars().collect();
    let mut reader = Reader { s: &rest, i: 0 };
    if "~@&".contains(kind) {
        let text = reader.string()?;
        return Ok(Some(json!({"type": kind.to_string(), "text": text})));
    }
    let class = reader.until(",");
    reader.i += 1;
    let token = line[..digits].parse::<u64>().ok();
    let mut record = Map::new();
    record.insert("token".into(), json!(token));
    record.insert("type".into(), json!(kind.to_string()));
    record.insert("class".into(), json!(class));
    record.extend(reader.results(None)?);
    Ok(Some(Value::Object(record)))
}

pub struct Start<'a> {
    pub gdb: &'a str,
    pub elf: &'a str,
    pub cwd: &'a Path,
    pub arm: bool,
    pub endpoint: &'a str,
    pub flash: bool,
    pub reset: bool,
    pub reset_command: &'a str,
    pub entry: bool,
    pub breakpoints: &'a [Value],
    /// The files whose globals are shown.
    pub files: Vec<String>,
    /// Editor file name → built file name (an FSP project's main.c is src/hal_entry.c).
    pub aliases: Vec<(String, String)>,
}
impl Default for Start<'_> {
    fn default() -> Self {
        Start {
            gdb: "",
            elf: "",
            cwd: Path::new("."),
            arm: false,
            endpoint: "127.0.0.1:3333",
            flash: false,
            reset: false,
            reset_command: "monitor reset halt",
            entry: true,
            breakpoints: &[],
            files: vec!["main.c".into()],
            aliases: Vec::new(),
        }
    }
}

/// Who hears of a session: ("state" | "output" | "breakpoints", value).
pub type Listener = Arc<dyn Fn(&str, Value) + Send + Sync>;
/// The GDB a session talks to.
pub trait Pipe: Send + Sync {
    fn write(&self, data: &[u8]) -> R<()>;
    fn terminate(&self);
    fn pid(&self) -> u32;
}
impl Pipe for Process {
    fn write(&self, data: &[u8]) -> R<()> {
        Process::write(self, data)
    }
    fn terminate(&self) {
        Process::terminate(self);
    }
    fn pid(&self) -> u32 {
        self.pid
    }
}
#[derive(Default)]
struct Kept {
    sequence: u64,
    pending: HashMap<u64, Sender<R<Value>>>,
    state: String,
    open: bool,
    process: Option<Arc<dyn Pipe>>,
    breakpoints: Vec<String>,
    files: HashSet<String>,
    aliases: Vec<(String, String)>,
}
#[derive(Clone)]
pub struct GdbSession {
    kept: Arc<Mutex<Kept>>,
    listener: Listener,
}
const ENDED: &str = "GDB 연결이 종료되었습니다.";
impl GdbSession {
    pub fn new(listener: Listener) -> Self {
        let kept = Kept {
            state: "idle".into(),
            ..Kept::default()
        };
        GdbSession {
            kept: Arc::new(Mutex::new(kept)),
            listener,
        }
    }
    fn kept(&self) -> MutexGuard<'_, Kept> {
        self.kept.lock().unwrap_or_else(|e| e.into_inner())
    }
    pub fn closed(&self) -> bool {
        !self.kept().open
    }
    pub fn state(&self) -> String {
        self.kept().state.clone()
    }
    fn emit(&self, kind: &str, value: Value) {
        (self.listener)(kind, value);
    }
    pub fn start(&self, given: &Start) -> R<()> {
        {
            let mut kept = self.kept();
            if kept.open {
                return Err("디버거가 이미 실행 중입니다.".into());
            }
            kept.open = true;
            kept.state = "starting".into();
            kept.files = given.files.iter().cloned().collect();
            kept.aliases = given.aliases.clone();
            kept.breakpoints.clear();
        }
        let args = [
            "--quiet",
            "--nx",
            "--nh",
            "--interpreter=mi2",
            "-iex",
            "set auto-load off",
        ]
        .map(String::from);
        let (process, output) = match Process::start(given.gdb, &args, Some(given.cwd)) {
            Ok(started) => started,
            Err(e) => {
                let message = e.to_string();
                self.finish(&message);
                return Err(message);
            }
        };
        let pid = process.pid;
        self.kept().process = Some(Arc::new(process));
        let session = self.clone();
        std::thread::spawn(move || {
            let (mut out, mut err, mut buffer) = (Utf8::default(), Utf8::default(), String::new());
            for piece in output {
                match piece {
                    Output::Out(bytes) => {
                        buffer.push_str(&out.push(&bytes));
                        while let Some(end) = buffer.find('\n') {
                            let line: String = buffer.drain(..=end).collect();
                            session.receive(line.trim_end_matches(['\n', '\r']));
                        }
                    }
                    Output::Err(bytes) => session.emit("output", json!(err.push(&bytes))),
                    Output::Closed(_) => break,
                }
            }
            if session
                .kept()
                .process
                .as_ref()
                .is_some_and(|p| p.pid() == pid)
            {
                session.finish(ENDED);
            }
        });
        let begun = self.begin(given);
        if begun.is_err() {
            self.stop();
        }
        begun
    }
    fn begin(&self, given: &Start) -> R<()> {
        for setting in [
            "mi-async on",
            "pagination off",
            "confirm off",
            "print elements 100",
            "may-call-functions off",
        ] {
            self.command(&format!("-gdb-set {setting}"))?;
        }
        self.command(&format!(
            "-file-exec-and-symbols {}",
            quote(&given.elf.replace('\\', "/"))
        ))?;
        if given.arm {
            let endpoint = given.endpoint;
            let port = endpoint
                .rsplit_once(':')
                .filter(|(host, port)| {
                    !host.is_empty()
                        && host
                            .bytes()
                            .all(|b| b.is_ascii_alphanumeric() || b".-".contains(&b))
                        && (1..=5).contains(&port.len())
                        && port.bytes().all(|b| b.is_ascii_digit())
                })
                .and_then(|(_, port)| port.parse::<u16>().ok());
            if port.is_none() {
                return Err("GDB 서버 주소는 host:port 형식으로 입력하세요.".into());
            }
            let reset = format!("-interpreter-exec console \"{}\"", given.reset_command);
            self.ask(&format!("-target-select extended-remote {endpoint}"), 15)?;
            if given.reset {
                self.command(&reset)?;
            }
            if given.flash {
                self.ask("-target-download", 60)?;
            }
            if given.reset {
                self.command(&reset)?;
            }
        }
        self.set_breakpoints(given.breakpoints)?;
        if given.entry {
            self.command("-break-insert -t main")?;
        }
        self.command(if given.arm {
            "-exec-continue"
        } else {
            "-exec-run"
        })?;
        Ok(())
    }
    /// A line GDB wrote.
    pub fn receive(&self, line: &str) {
        let record = match parse_record(line) {
            Ok(Some(record)) => record,
            Ok(None) if line.is_empty() || line == "(gdb) " => return,
            _ => return self.emit("output", json!(format!("{line}\n"))),
        };
        let class = field(&record, "class").to_string();
        match (field(&record, "type"), class.as_str()) {
            ("^", _) => {
                let token = record["token"].as_u64().unwrap_or(0);
                let waiting = self.kept().pending.remove(&token);
                if let Some(waiting) = waiting {
                    let answer = if class == "error" {
                        let message = field(&record, "msg");
                        Err(if message.is_empty() {
                            "GDB 오류"
                        } else {
                            message
                        }
                        .to_string())
                    } else {
                        Ok(record)
                    };
                    let _ = waiting.send(answer);
                }
            }
            ("*", "running") => {
                self.kept().state = "running".into();
                self.emit("state", json!({"state": "running"}));
            }
            ("*", "stopped") => {
                let reason = field(&record, "reason");
                let state = if reason.starts_with("exited") {
                    "exited"
                } else {
                    "paused"
                };
                {
                    let mut kept = self.kept();
                    // A board halted while GDB connects (before the program is started) is not a pause the user asked
                    // for.
                    if kept.state == "starting" && reason.is_empty() {
                        return;
                    }
                    kept.state = state.into();
                }
                let mut event = json!({"state": state});
                if !reason.is_empty() {
                    event["reason"] = json!(reason);
                }
                if let Some(frame) = record.get("frame") {
                    event["frame"] = self.editor_frame(frame);
                }
                if let Some(code) = record.get("exit-code") {
                    event["exitCode"] = code.clone();
                }
                self.emit("state", event);
            }
            _ => {
                if let Some(text) = record.get("text").filter(|t| *t != "") {
                    self.emit("output", text.clone());
                }
            }
        }
    }
    pub fn command(&self, text: &str) -> R<Value> {
        self.ask(text, 12)
    }
    fn ask(&self, text: &str, seconds: u64) -> R<Value> {
        let (send, answer) = channel();
        let (id, process) = {
            let mut kept = self.kept();
            let process = kept
                .process
                .clone()
                .filter(|_| kept.open)
                .ok_or("디버거를 먼저 시작하세요.")?;
            kept.sequence += 1;
            let id = kept.sequence;
            kept.pending.insert(id, send);
            (id, process)
        };
        let answered = process
            .write(format!("{id}{text}\n").as_bytes())
            .and_then(|()| {
                answer
                    .recv_timeout(Duration::from_secs(seconds))
                    .unwrap_or_else(|_| {
                        let name = text.split(' ').next().unwrap_or("");
                        Err(format!("GDB 응답 시간 초과: {name}"))
                    })
            });
        self.kept().pending.remove(&id);
        answered
    }
    /// A frame with the editor's file name (src/hal_entry.c of an FSP build is main.c; FSP's ra_gen/main.c keeps its
    /// name).
    fn editor_frame(&self, frame: &Value) -> Value {
        let mut frame = frame.clone();
        let full = match field(&frame, "fullname") {
            "" => field(&frame, "file"),
            full => full,
        }
        .replace('\\', "/");
        let name = match field(&frame, "file") {
            "" => &full,
            file => file,
        };
        let name = basename(name).to_string();
        let kept = self.kept();
        let editor = kept.aliases.iter().find(|(_, built)| *built == name);
        if let Some((editor, _)) = editor.filter(|_| full.contains("/src/")) {
            frame["file"] = json!(editor);
        }
        frame
    }
    pub fn set_breakpoints(&self, points: &[Value]) -> R<Value> {
        static FILE: LazyLock<Regex> = LazyLock::new(|| {
            Regex::new(
                r"^(?:[A-Za-z0-9_][A-Za-z0-9_.-]{0,40}/){0,6}[A-Za-z0-9_.-]+\.(c|h|cpp|hpp|cc)$",
            )
            .unwrap()
        });
        if points.len() > 1000 {
            return Err("중단점이 너무 많습니다.".into());
        }
        let old = std::mem::take(&mut self.kept().breakpoints);
        for id in old {
            self.command(&format!("-break-delete {id}"))?;
        }
        let mut result = Vec::new();
        for point in points {
            let file = field(point, "file");
            let line = point["line"].as_u64().filter(|line| *line > 0);
            let Some(line) = line.filter(|_| FILE.is_match(file)) else {
                return Err("중단점 위치가 올바르지 않습니다.".into());
            };
            // GDB matches a file by the tail of its path: the project's folder path (Core/Src/app.c) works as it is.
            let built = self
                .kept()
                .aliases
                .iter()
                .find(|(editor, _)| editor == file)
                .map_or_else(|| file.to_string(), |(_, built)| built.clone());
            let mut placed = point.clone();
            match self.command(&format!(
                "-break-insert -f {}",
                quote(&format!("{built}:{line}"))
            )) {
                Ok(answer) => {
                    let bkpt = &answer["bkpt"];
                    self.kept()
                        .breakpoints
                        .push(field(bkpt, "number").to_string());
                    // A pending breakpoint has line 0.
                    let actual = field(bkpt, "line").parse::<u64>().ok().filter(|l| *l > 0);
                    let actual = actual.unwrap_or(line);
                    placed["verified"] = json!(bkpt["addr"] != "<PENDING>");
                    placed["actualLine"] = json!(actual);
                }
                Err(message) => {
                    placed["verified"] = json!(false);
                    placed["message"] = json!(message);
                }
            }
            result.push(placed);
        }
        let result = Value::Array(result);
        self.emit("breakpoints", result.clone());
        Ok(result)
    }
    pub fn action(&self, action: &str) -> R<()> {
        let command = match action {
            "continue" => "-exec-continue",
            "pause" => "-exec-interrupt --all",
            "over" => "-exec-next",
            "into" => "-exec-step",
            "out" => "-exec-finish",
            _ => return Err("지원하지 않는 디버그 동작입니다.".into()),
        };
        if action != "pause" {
            self.paused("먼저 디버거를 일시정지하세요.")?;
        }
        self.command(command).map(|_| ())
    }
    fn paused(&self, message: &str) -> R<()> {
        if self.kept().state == "paused" {
            Ok(())
        } else {
            Err(message.into())
        }
    }
    /// The stack, and the variables and registers of one of its frames.
    pub fn inspect(&self, frame: &Value) -> R<Value> {
        self.paused("일시정지 상태에서 확인할 수 있습니다.")?;
        let frame = match frame {
            Value::Null => 0,
            value => value
                .as_u64()
                .filter(|f| *f <= 100)
                .ok_or("스택 프레임을 확인하세요.")?,
        };
        self.command(&format!("-stack-select-frame {frame}"))?;
        let stack = self.command("-stack-list-frames 0 30")?;
        let locals = self.command("-stack-list-variables --all-values")?;
        let names = self.command("-data-list-register-names")?;
        let values = self.command("-data-list-register-values x")?;
        let frames: Vec<Value> = list(&stack, "stack")
            .iter()
            .map(|f| self.editor_frame(f))
            .collect();
        let registers: Vec<Value> = list(&values, "register-values")
            .iter()
            .filter_map(|r| {
                let number = field(r, "number").parse::<usize>().ok()?;
                let name = names["register-names"][number].as_str()?;
                (!name.is_empty()).then(|| json!({"name": name, "value": r["value"]}))
            })
            .collect();
        Ok(
            json!({"frames": frames, "locals": list(&locals, "variables"), "globals": self.globals(), "registers": registers}),
        )
    }
    fn globals(&self) -> Vec<Value> {
        let mut out = Vec::new();
        let Ok(symbols) = self.command("-symbol-info-variables --max-results 100") else {
            return out;
        };
        for file in list(&symbols["symbols"], "debug") {
            let name = match field(file, "filename") {
                "" => field(file, "fullname"),
                name => name,
            };
            if !self.kept().files.contains(basename(name)) {
                continue;
            }
            for symbol in list(file, "symbols") {
                if out.len() >= 40 {
                    break;
                }
                let ask = format!("-data-evaluate-expression {}", quote(field(symbol, "name")));
                if let Ok(answer) = self.command(&ask) {
                    out.push(json!({"name": symbol["name"], "type": symbol["type"], "value": answer["value"]}));
                }
            }
        }
        out
    }
    pub fn evaluate(&self, expression: &Value) -> R<Value> {
        self.paused("일시정지 상태에서 감시식을 평가하세요.")?;
        let expression = expression
            .as_str()
            .filter(|e| read_only(e))
            .ok_or("읽기 전용 감시식을 입력하세요. 함수 호출·대입·증감은 사용할 수 없습니다.")?;
        let answer = self.command(&format!("-data-evaluate-expression {}", quote(expression)))?;
        Ok(answer["value"].clone())
    }
    pub fn memory(&self, address: &Value, count: &Value) -> R<Value> {
        let address = address.as_str().filter(|a| {
            let hex = a.strip_prefix("0x").or_else(|| a.strip_prefix("0X"));
            match hex {
                Some(hex) => !hex.is_empty() && hex.bytes().all(|b| b.is_ascii_hexdigit()),
                None => !a.is_empty() && a.bytes().all(|b| b.is_ascii_digit()),
            }
        });
        let count = if count.is_null() {
            Some(128)
        } else {
            count.as_u64().filter(|n| (1..=4096).contains(n))
        };
        let (Some(address), Some(count)) = (address, count) else {
            return Err("주소와 길이(1~4096)를 확인하세요.".into());
        };
        self.paused("먼저 일시정지하세요.")?;
        let answer = self.command(&format!("-data-read-memory-bytes {address} {count}"))?;
        Ok(answer["memory"].clone())
    }
    fn finish(&self, message: &str) {
        let pending = {
            let mut kept = self.kept();
            if !kept.open {
                return;
            }
            kept.open = false;
            kept.state = "idle".into();
            kept.process = None;
            std::mem::take(&mut kept.pending)
        };
        for waiting in pending.into_values() {
            let _ = waiting.send(Err(message.to_string()));
        }
        self.emit("state", json!({"state": "idle"}));
    }
    pub fn stop(&self) {
        let process = {
            let kept = self.kept();
            if !kept.open {
                return;
            }
            kept.process.clone()
        };
        if let Some(process) = process {
            process.terminate();
        }
        self.finish("디버거를 종료했습니다.");
    }
}

/// Whether a watch expression only reads: no call, no assignment, no increment.
fn read_only(expression: &str) -> bool {
    static WRITES: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"[;\r\n]|\+\+|--|(?:<<|>>|[+\-*/%&|^])=|[A-Za-z0-9_)\]]\s*\(").unwrap()
    });
    let c: Vec<char> = expression.chars().collect();
    let assigns = (0..c.len()).any(|i| {
        c[i] == '=' && (i == 0 || !"=!<>".contains(c[i - 1])) && c.get(i + 1) != Some(&'=')
    });
    !expression.trim().is_empty() && c.len() <= 250 && !assigns && !WRITES.is_match(expression)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nested_records_are_read() {
        let r = parse_record(r#"12^done,bkpt={number="1",addr="0x1",line="7"},stack=[frame={level="0",func="main"},frame={level="1"}],names=["r0","","pc"]"#)
            .unwrap()
            .unwrap();
        assert_eq!(r["token"], 12);
        assert_eq!(r["bkpt"]["line"], "7");
        assert_eq!(r["stack"][0]["func"], "main");
        assert_eq!(r["names"], json!(["r0", "", "pc"]));
        let r = parse_record(r#"~"\355\225\234 \"a\"\n""#).unwrap().unwrap();
        assert_eq!(r["text"], "한 \"a\"\n");
        assert_eq!(parse_record("(gdb) ").unwrap(), None);
        assert!(parse_record("~\"open").is_err());
    }

    #[test]
    fn a_watch_expression_only_reads() {
        for good in ["a", "a == b", "p->x + 3", "a <= 2", "arr[1] != 0", "(a)"] {
            assert!(read_only(good), "{good}");
        }
        for bad in [
            "", "a = 1", "a += 1", "a++", "f()", "a[0](1)", "a;b", "x <<= 1",
        ] {
            assert!(!read_only(bad), "{bad}");
        }
    }
}
#[cfg(test)]
#[path = "gdb_mi_tests.rs"]
mod session_tests;
