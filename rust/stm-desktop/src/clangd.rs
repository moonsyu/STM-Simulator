//! The C language server of the editor.

use crate::native_build::Plan;
use crate::process::{Output, Process, Utf8};
use crate::util::{basename, field, R};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::Path;
use std::sync::mpsc::{channel, Sender};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

const METHODS: [&str; 7] = [
    "textDocument/completion",
    "textDocument/hover",
    "textDocument/definition",
    "textDocument/references",
    "textDocument/signatureHelp",
    "textDocument/documentSymbol",
    "textDocument/formatting",
];

/// `pathToFileURL(path).href`.
pub fn file_url(path: &str) -> String {
    let mut out = String::from("file:///");
    for b in path.replace('\\', "/").trim_start_matches('/').bytes() {
        if b.is_ascii_alphanumeric() || b"/:-_.~!$&'()*+,;=@".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}
/// The path of a file URL.
fn url_path(url: &str) -> Option<String> {
    let rest = url.strip_prefix("file:///")?.as_bytes();
    let (mut out, mut i) = (Vec::new(), 0);
    while i < rest.len() {
        let code = (rest[i] == b'%')
            .then(|| rest.get(i + 1..i + 3))
            .flatten()
            .and_then(|hex| u8::from_str_radix(std::str::from_utf8(hex).ok()?, 16).ok());
        out.push(code.unwrap_or(rest[i]));
        i += if code.is_some() { 3 } else { 1 };
    }
    String::from_utf8(out).ok()
}

/// Who hears of the server: ("diagnostics" | "status" | "log", value).
pub type Listener = Arc<dyn Fn(&str, Value) + Send + Sync>;
struct Document {
    name: String,
    text: String,
    version: u64,
    /// clangd has read the file with its headers once (it told what it found in it).
    read: bool,
}
#[derive(Default)]
struct Kept {
    id: u64,
    pending: HashMap<u64, Sender<R<Value>>>,
    documents: Vec<Document>,
    open: bool,
    process: Option<Process>,
    directory: String,
    /// A function every project of the target gets from the SDK's headers, until the server's index holds it.
    landmark: Option<&'static str>,
}
#[derive(Clone)]
pub struct LanguageServer {
    kept: Arc<Mutex<Kept>>,
    /// A document was read, or the server ended.
    changed: Arc<Condvar>,
    listener: Listener,
}
impl LanguageServer {
    pub fn new(listener: Listener) -> Self {
        LanguageServer {
            kept: Arc::default(),
            changed: Arc::default(),
            listener,
        }
    }
    fn kept(&self) -> MutexGuard<'_, Kept> {
        self.kept.lock().unwrap_or_else(|e| e.into_inner())
    }
    pub fn closed(&self) -> bool {
        !self.kept().open
    }
    fn emit(&self, kind: &str, value: Value) {
        (self.listener)(kind, value);
    }
    pub fn start(&self, executable: &str, plan: &Plan, files: &[Value]) -> R<()> {
        self.stop();
        let args = [
            "--background-index=false".to_string(),
            "--clang-tidy=false".into(),
            "--log=error".into(),
            format!("--compile-commands-dir={}", plan.directory),
            format!("--query-driver={}", plan.gcc),
        ];
        let (process, output) = Process::start(executable, &args, Some(Path::new(&plan.directory)))
            .map_err(|e| e.to_string())?;
        let pid = process.pid;
        {
            let mut kept = self.kept();
            kept.open = true;
            kept.process = Some(process);
            kept.directory = plan.directory.clone();
            kept.landmark = match plan.target.as_str() {
                _ if plan.ra => Some("R_BSP_SoftwareDelay"),
                "arm" => Some("HAL_Init"),
                _ => None,
            };
        }
        let server = self.clone();
        std::thread::spawn(move || {
            let (mut buffer, mut log) = (Vec::new(), Utf8::default());
            for piece in output {
                match piece {
                    Output::Out(bytes) => {
                        buffer.extend(bytes);
                        if !server.take_messages(&mut buffer) {
                            server.fail("언어 서버 메시지가 올바르지 않습니다.");
                            break;
                        }
                    }
                    Output::Err(bytes) => server.emit("log", json!(log.push(&bytes))),
                    Output::Closed(_) => break,
                }
            }
            if server.kept().process.as_ref().is_some_and(|p| p.pid == pid) {
                server.fail("clangd가 종료되었습니다.");
            }
        });
        self.request("initialize", json!({"processId": std::process::id(), "rootUri": file_url(&plan.directory), "capabilities": {"textDocument": {"completion": {"completionItem": {"snippetSupport": false}}, "hover": {"contentFormat": ["markdown", "plaintext"]}, "publishDiagnostics": {"versionSupport": true}}, "workspace": {"configuration": false}}}))?;
        self.notify("initialized", json!({}))?;
        self.update(files)?;
        self.emit("status", json!({"state": "ready"}));
        Ok(())
    }
    /// Reads the whole messages of the buffer. False when it does not hold messages.
    fn take_messages(&self, buffer: &mut Vec<u8>) -> bool {
        while let Some(end) = buffer.windows(4).position(|w| w == b"\r\n\r\n") {
            let head = String::from_utf8_lossy(&buffer[..end]).to_lowercase();
            let length = head
                .lines()
                .find_map(|l| l.strip_prefix("content-length:"))
                .and_then(|n| n.trim().parse::<usize>().ok())
                .filter(|n| *n <= 10_000_000);
            let Some(length) = length else { return false };
            if buffer.len() < end + 4 + length {
                break;
            }
            let body: Vec<u8> = buffer.drain(..end + 4 + length).skip(end + 4).collect();
            match serde_json::from_slice(&body) {
                Ok(message) => self.receive(&message),
                Err(e) => self.emit("log", json!(e.to_string())),
            }
        }
        true
    }
    fn send(&self, mut message: Value) -> R<()> {
        let process = {
            let kept = self.kept();
            kept.process
                .clone()
                .filter(|_| kept.open)
                .ok_or("clangd가 실행 중이 아닙니다.")?
        };
        message["jsonrpc"] = json!("2.0");
        let text = message.to_string();
        process.write(format!("Content-Length: {}\r\n\r\n{text}", text.len()).as_bytes())
    }
    fn notify(&self, method: &str, params: Value) -> R<()> {
        self.send(json!({"method": method, "params": params}))
    }
    fn request(&self, method: &str, params: Value) -> R<Value> {
        let (send, answer) = channel();
        let id = {
            let mut kept = self.kept();
            kept.id += 1;
            let id = kept.id;
            kept.pending.insert(id, send);
            id
        };
        let answered = self
            .send(json!({"id": id, "method": method, "params": params}))
            .and_then(|()| {
                answer
                    .recv_timeout(Duration::from_secs(15))
                    .unwrap_or_else(|_| Err("clangd 응답 시간 초과".into()))
            });
        self.kept().pending.remove(&id);
        answered
    }
    fn receive(&self, message: &Value) {
        let id = message.get("id");
        if let (Some(id), Some(_)) = (id, message.get("method")) {
            let _ = self.send(json!({"id": id, "result": null}));
        } else if let Some(id) = id.and_then(Value::as_u64) {
            let waiting = self.kept().pending.remove(&id);
            if let Some(waiting) = waiting {
                let _ = waiting.send(match message.get("error") {
                    Some(error) => Err(field(error, "message").to_string()),
                    None => Ok(message["result"].clone()),
                });
            }
        } else if message["method"] == "textDocument/publishDiagnostics" {
            let params = &message["params"];
            let Some(path) = url_path(field(params, "uri")) else {
                return;
            };
            let file = basename(&path);
            let current = self
                .kept()
                .documents
                .iter_mut()
                .find(|d| d.name == file)
                .map(|d| {
                    d.read = true;
                    d.version
                });
            self.changed.notify_all();
            let given = params["version"].as_u64();
            if current.is_some() && (given.is_none() || given == current) {
                self.emit(
                    "diagnostics",
                    json!({"file": file, "items": params["diagnostics"]}),
                );
            }
        }
    }
    fn uri(&self, file: &str) -> R<String> {
        let plain = file
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_.-".contains(&b));
        let source = file.rsplit_once('.').is_some_and(|(stem, ext)| {
            !stem.is_empty() && ["c", "h", "cpp", "hpp", "cc"].contains(&ext)
        });
        if !plain || !source {
            return Err("소스 파일명이 올바르지 않습니다.".into());
        }
        Ok(file_url(&format!("{}\\{file}", self.kept().directory)))
    }
    /// Gives the server the sources as they are in the editor ([{name, text}]).
    pub fn update(&self, files: &[Value]) -> R<()> {
        let gone: Vec<String> = self
            .kept()
            .documents
            .iter()
            .filter(|d| !files.iter().any(|f| f["name"] == d.name.as_str()))
            .map(|d| d.name.clone())
            .collect();
        for name in gone {
            self.notify(
                "textDocument/didClose",
                json!({"textDocument": {"uri": self.uri(&name)?}}),
            )?;
            self.kept().documents.retain(|d| d.name != name);
        }
        for file in files {
            let (name, text) = (field(file, "name"), field(file, "text"));
            let version = {
                let mut kept = self.kept();
                match kept.documents.iter_mut().find(|d| d.name == name) {
                    Some(d) if d.text == text => continue,
                    Some(d) => {
                        d.text = text.into();
                        d.version += 1;
                        d.version
                    }
                    None => {
                        kept.documents.push(Document {
                            name: name.into(),
                            text: text.into(),
                            version: 1,
                            read: false,
                        });
                        1
                    }
                }
            };
            let uri = self.uri(name)?;
            if version == 1 {
                let c = name.ends_with(".c") || name.ends_with(".h");
                self.notify("textDocument/didOpen", json!({"textDocument": {"uri": uri, "languageId": if c { "c" } else { "cpp" }, "version": version, "text": text}}))?;
            } else {
                self.notify("textDocument/didChange", json!({"textDocument": {"uri": uri, "version": version}, "contentChanges": [{"text": text}]}))?;
            }
        }
        Ok(())
    }
    pub fn query(&self, method: &str, file: &str, position: &Value) -> R<Value> {
        if !METHODS.contains(&method) || !self.kept().documents.iter().any(|d| d.name == file) {
            return Err("지원하지 않는 언어 서버 요청입니다.".into());
        }
        let mut params = json!({"textDocument": {"uri": self.uri(file)?}});
        if !position.is_null() {
            if position["line"].as_u64().is_none() || position["character"].as_u64().is_none() {
                return Err("소스 위치를 확인하세요.".into());
            }
            params["position"] = position.clone();
        }
        if method == "textDocument/references" {
            params["context"] = json!({"includeDeclaration": true});
        }
        if method == "textDocument/formatting" {
            params["options"] = json!({"tabSize": 2, "insertSpaces": true});
        }
        if method == "textDocument/completion" {
            self.wait_until_read(file);
            self.wait_until_indexed();
        }
        self.request(method, params)
    }
    /// Until its headers are read and their names are in its index, clangd completes with the names of the file alone
    /// and calls that list complete: a name typed in the first second after the start stayed without its suggestions.
    fn wait_until_read(&self, file: &str) {
        let unread =
            |kept: &mut Kept| kept.open && kept.documents.iter().any(|d| d.name == file && !d.read);
        let _ = self
            .changed
            .wait_timeout_while(self.kept(), Duration::from_secs(10), unread);
    }
    /// The index is filled after the file was read, and the server does not tell when: it is asked for the landmark.
    fn wait_until_indexed(&self) {
        let end = Instant::now() + Duration::from_secs(5);
        while Instant::now() < end {
            let Some(name) = self.kept().landmark else {
                return;
            };
            let Ok(found) = self.request("workspace/symbol", json!({"query": name})) else {
                return;
            };
            let holds = found
                .as_array()
                .is_some_and(|l| l.iter().any(|s| s["name"] == name));
            if holds {
                break;
            }
            std::thread::sleep(Duration::from_millis(30));
        }
        // Not there after all this time: the project does not include the SDK, and the next request need not wait.
        self.kept().landmark = None;
    }
    fn fail(&self, message: &str) {
        let pending = {
            let mut kept = self.kept();
            if !kept.open {
                return;
            }
            kept.open = false;
            kept.documents.clear();
            kept.process = None;
            std::mem::take(&mut kept.pending)
        };
        self.changed.notify_all();
        for waiting in pending.into_values() {
            let _ = waiting.send(Err(message.to_string()));
        }
        self.emit("status", json!({"state": "stopped", "message": message}));
    }
    pub fn stop(&self) {
        let process = {
            let kept = self.kept();
            if !kept.open {
                return;
            }
            kept.process.clone()
        };
        self.fail("언어 서버를 종료했습니다.");
        if let Some(process) = process {
            process.terminate();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_and_its_url() {
        let url = file_url("C:\\a b\\한.c");
        assert_eq!(url, "file:///C:/a%20b/%ED%95%9C.c");
        assert_eq!(url_path(&url).unwrap(), "C:/a b/한.c");
    }
}
