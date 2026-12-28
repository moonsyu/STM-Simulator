//! Starting other programs. Every invocation uses an argument vector: source text and paths
//! never become shell code.

use crate::util::{basename, tail, R};
use std::io::Read;
use std::path::Path;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub const CANCELLED: &str = "작업을 취소했습니다.";

/// A request to stop that several workers watch.
#[derive(Clone, Default)]
pub struct Cancel(Arc<AtomicBool>);
impl Cancel {
    pub fn cancel(&self) {
        self.0.store(true, Ordering::SeqCst);
    }
    pub fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::SeqCst)
    }
    pub fn check(&self) -> R<()> {
        if self.is_cancelled() {
            Err(CANCELLED.into())
        } else {
            Ok(())
        }
    }
}

/// A program that does not open a console window, with its own folder first on the PATH.
fn command(executable: &str, args: &[String], cwd: Option<&Path>) -> Command {
    let mut command = Command::new(executable);
    command.args(args);
    let folder = Path::new(executable)
        .parent()
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_default();
    let path = std::env::var("PATH").unwrap_or_default();
    command.env("PATH", format!("{folder};{path}"));
    if let Some(cwd) = cwd {
        command.current_dir(cwd);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    command
}

/// Turns bytes into text as they come: a character cut in two waits for its other half.
#[derive(Default)]
pub struct Utf8 {
    rest: Vec<u8>,
}
impl Utf8 {
    pub fn push(&mut self, bytes: &[u8]) -> String {
        self.rest.extend_from_slice(bytes);
        let mut out = String::new();
        loop {
            match std::str::from_utf8(&self.rest) {
                Ok(text) => {
                    out.push_str(text);
                    self.rest.clear();
                    return out;
                }
                Err(error) => {
                    let good = error.valid_up_to();
                    out.push_str(&String::from_utf8_lossy(&self.rest[..good]));
                    match error.error_len() {
                        Some(bad) => {
                            out.push('\u{fffd}');
                            self.rest.drain(..good + bad);
                        }
                        None => {
                            self.rest.drain(..good);
                            return out;
                        }
                    }
                }
            }
        }
    }
    pub fn end(&mut self) -> String {
        let out = String::from_utf8_lossy(&self.rest).into_owned();
        self.rest.clear();
        out
    }
}

pub enum Output {
    Out(Vec<u8>),
    Err(Vec<u8>),
    /// The program ended and all it wrote has been given; its exit code.
    Closed(Option<i32>),
}
/// A running program. What it writes comes through the receiver `start` gives.
#[derive(Clone)]
pub struct Process {
    pub pid: u32,
    stdin: Arc<Mutex<Option<ChildStdin>>>,
    done: Arc<AtomicBool>,
}
impl Process {
    pub fn start(
        executable: &str,
        args: &[String],
        cwd: Option<&Path>,
    ) -> std::io::Result<(Process, Receiver<Output>)> {
        let mut child: Child = command(executable, args, cwd)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;
        let (send, receive) = channel();
        let mut readers = Vec::new();
        fn pump(
            mut from: impl Read + Send + 'static,
            send: std::sync::mpsc::Sender<Output>,
            wrap: fn(Vec<u8>) -> Output,
        ) -> std::thread::JoinHandle<()> {
            std::thread::spawn(move || {
                let mut buffer = vec![0; 65_536];
                while let Ok(n) = from.read(&mut buffer) {
                    if n == 0 || send.send(wrap(buffer[..n].to_vec())).is_err() {
                        break;
                    }
                }
            })
        }
        if let Some(out) = child.stdout.take() {
            readers.push(pump(out, send.clone(), Output::Out));
        }
        if let Some(err) = child.stderr.take() {
            readers.push(pump(err, send.clone(), Output::Err));
        }
        let process = Process {
            pid: child.id(),
            stdin: Arc::new(Mutex::new(child.stdin.take())),
            done: Arc::default(),
        };
        let done = process.done.clone();
        std::thread::spawn(move || {
            let code = child.wait().ok().and_then(|status| status.code());
            done.store(true, Ordering::SeqCst);
            for reader in readers {
                let _ = reader.join();
            }
            let _ = send.send(Output::Closed(code));
        });
        Ok((process, receive))
    }
    pub fn write(&self, data: &[u8]) -> R<()> {
        use std::io::Write;
        let mut stdin = self.stdin.lock().unwrap_or_else(|e| e.into_inner());
        let pipe = stdin.as_mut().ok_or("프로그램이 이미 끝났습니다.")?;
        pipe.write_all(data)
            .and_then(|()| pipe.flush())
            .map_err(|e| e.to_string())
    }
    pub fn close_input(&self) {
        self.stdin.lock().unwrap_or_else(|e| e.into_inner()).take();
    }
    pub fn is_done(&self) -> bool {
        self.done.load(Ordering::SeqCst)
    }
    /// Ends the program and everything it started.
    pub fn terminate(&self) {
        if self.is_done() {
            return;
        }
        let root = std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".into());
        let killer = format!("{root}\\System32\\taskkill.exe");
        let args = ["/pid", &self.pid.to_string(), "/t", "/f"].map(String::from);
        let _ = command(&killer, &args, None)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
        for _ in 0..100 {
            if self.is_done() {
                return;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    }
}

pub struct Finished {
    pub code: Option<i32>,
    pub stdout: String,
    pub stderr: String,
}
pub struct Run<'a> {
    pub cwd: Option<&'a Path>,
    pub cancel: Option<&'a Cancel>,
    pub timeout: Duration,
}
impl Default for Run<'_> {
    fn default() -> Self {
        Run {
            cwd: None,
            cancel: None,
            timeout: Duration::from_secs(180),
        }
    }
}
/// Runs a program to its end; `on_output` gets each piece of text it writes (stdout and stderr).
pub fn execute(
    executable: &str,
    args: &[String],
    run: &Run,
    on_output: &mut dyn FnMut(&str),
) -> R<Finished> {
    if let Some(cancel) = run.cancel {
        cancel.check()?;
    }
    let (process, output) = Process::start(executable, args, run.cwd)
        .map_err(|e| format!("{} 실행 실패: {e}", basename(executable)))?;
    process.close_input();
    let until = Instant::now() + run.timeout;
    let (mut out, mut err) = (Utf8::default(), Utf8::default());
    let (mut stdout, mut stderr) = (String::new(), String::new());
    let mut stopped = None;
    loop {
        let (text, kept) = match output.recv_timeout(Duration::from_millis(50)) {
            Ok(Output::Out(bytes)) => (out.push(&bytes), &mut stdout),
            Ok(Output::Err(bytes)) => (err.push(&bytes), &mut stderr),
            Ok(Output::Closed(code)) => {
                stdout.push_str(&out.end());
                stderr.push_str(&err.end());
                return match stopped {
                    Some(message) => Err(message),
                    None => Ok(Finished {
                        code,
                        stdout,
                        stderr,
                    }),
                };
            }
            Err(RecvTimeoutError::Disconnected) => return Err(CANCELLED.into()),
            Err(RecvTimeoutError::Timeout) => (String::new(), &mut stdout),
        };
        if !text.is_empty() {
            kept.push_str(&text);
            tail(kept, 2_000_000);
            on_output(&text);
        }
        if stopped.is_none() {
            if run.cancel.is_some_and(Cancel::is_cancelled) {
                stopped = Some(CANCELLED.to_string());
            } else if Instant::now() > until {
                stopped = Some("도구 응답 시간이 초과되었습니다.".to_string());
            }
            if stopped.is_some() {
                process.terminate();
            }
        }
    }
}
/// `execute` with no one watching the output.
pub fn output_of(executable: &str, args: &[String], timeout: Duration) -> R<Finished> {
    let run = Run {
        timeout,
        ..Run::default()
    };
    execute(executable, args, &run, &mut |_| {})
}
/// What a PowerShell command writes, line by line; none when it fails.
pub fn powershell(script: &str) -> Vec<String> {
    let root = std::env::var("SystemRoot").unwrap_or_else(|_| "C:/Windows".into());
    let exe = format!("{root}\\System32\\WindowsPowerShell\\v1.0\\powershell.exe");
    let args = ["-NoProfile", "-NonInteractive", "-Command", script].map(String::from);
    output_of(&exe, &args, Duration::from_secs(15))
        .map(|r| r.stdout.lines().map(|l| l.trim().to_string()).collect())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_character_cut_in_two_is_joined() {
        let mut decoder = Utf8::default();
        let bytes = "가나".as_bytes();
        assert_eq!(decoder.push(&bytes[..4]), "가");
        assert_eq!(decoder.push(&bytes[4..]), "나");
        assert_eq!(decoder.push(b"a\xffb"), "a\u{fffd}b");
    }
}
