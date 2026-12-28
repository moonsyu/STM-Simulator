//! The local log of what happened in the app (docs/DIAGNOSTICS.md): fixed files only, the page
//! never chooses a path or a destination.

use crate::files::{remove, write};
use crate::util::{field, iso, js_json, now_ms, sha256, uuid, R};
use serde_json::{json, Map, Value};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

const QUEUE: usize = 64;

/// Keeps display and memory evidence without repeating tens of thousands of pixels in every state event. The hash covers
/// every value, in order, before truncation.
fn compact_state(value: &Value) -> Value {
    match value {
        Value::Array(items) if items.len() > 32 && items.iter().all(Value::is_number) => {
            json!({
                "length": items.len(),
                "nonzero": items.iter().filter(|v| v.as_f64() != Some(0.0)).count(),
                "sha256": sha256(js_json(value, 0)),
                "first": items[..16],
                "last": items[items.len() - 4..],
            })
        }
        Value::Array(items) => items.iter().map(compact_state).collect(),
        Value::Object(map) => map
            .iter()
            .map(|(key, item)| (key.clone(), compact_state(item)))
            .collect::<Map<_, _>>()
            .into(),
        other => other.clone(),
    }
}
fn valid_type(kind: &str) -> bool {
    let bytes = kind.as_bytes();
    (1..=64).contains(&bytes.len())
        && bytes[0].is_ascii_lowercase()
        && bytes
            .iter()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b".-".contains(b))
}

pub struct Diagnostics {
    directory: PathBuf,
    version: String,
    session: String,
    max_bytes: u64,
    /// The hash of the project written last.
    project: Mutex<Option<String>>,
    /// The events that are being written or wait for it.
    pending: AtomicUsize,
}
/// Counts an event as pending for as long as it lives.
struct Pending<'a>(&'a AtomicUsize);
impl Drop for Pending<'_> {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}
impl Diagnostics {
    pub fn new(profile: &Path, version: &str, max_bytes: Option<u64>) -> Self {
        Diagnostics {
            directory: profile.join("diagnostics"),
            version: version.into(),
            session: uuid(),
            max_bytes: max_bytes.unwrap_or(1_000_000),
            project: Mutex::new(None),
            pending: AtomicUsize::new(0),
        }
    }
    pub fn record(&self, input: &Value) -> R<Value> {
        let kind = field(input, "type");
        if !valid_type(kind) {
            return Err("Invalid diagnostic event".into());
        }
        let empty = json!({});
        let detail = input
            .get("detail")
            .filter(|d| !d.is_null())
            .unwrap_or(&empty);
        let detail = if kind == "simulation.state" {
            compact_state(detail)
        } else {
            detail.clone()
        };
        let text = js_json(&detail, 0);
        if text.encode_utf16().count() > 65_536 || text.len() > 131_072 {
            return Err("Diagnostic event is too large".into());
        }
        let project = match input.get("project") {
            None | Some(Value::Null) => None,
            Some(Value::String(text)) if text.len() <= 2_000_000 => {
                let p: Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
                if !p["code"].is_string() || !p["components"].is_array() || !p["wires"].is_array() {
                    return Err("Invalid diagnostic project".into());
                }
                Some(text)
            }
            Some(_) => return Err("Diagnostic project is too large".into()),
        };
        let pending = Pending(&self.pending);
        if self.pending.fetch_add(1, Ordering::SeqCst) >= QUEUE {
            return Ok(json!({"ok": false, "message": "Diagnostic queue is full"}));
        }
        let mut kept = self.project.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(text) = project {
            let temporary = self.directory.join("latest-project.tmp");
            write(&temporary, text)?;
            fs::rename(&temporary, self.directory.join("latest-project.stm32lab"))
                .map_err(|e| e.to_string())?;
            *kept = Some(sha256(text));
        }
        let event = json!({"time": iso(now_ms()), "session": self.session, "version": self.version, "type": kind, "detail": detail, "projectSha256": *kept});
        let line = js_json(&event, 0) + "\n";
        fs::create_dir_all(&self.directory).map_err(|e| e.to_string())?;
        let file = self.directory.join("events.jsonl");
        let bytes = fs::metadata(&file).map_or(0, |m| m.len());
        if bytes + line.len() as u64 > self.max_bytes {
            let previous = self.directory.join("events.previous.jsonl");
            remove(&previous)?;
            if bytes > 0 {
                fs::rename(&file, &previous).map_err(|e| e.to_string())?;
            }
        }
        fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&file)
            .and_then(|mut f| f.write_all(line.as_bytes()))
            .map_err(|e| e.to_string())?;
        drop(kept);
        drop(pending);
        Ok(json!({"ok": true}))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_flood_of_events_is_refused_beyond_the_queue() {
        let folder = std::env::temp_dir().join(format!("stm-diag-{}", uuid()));
        let log = Diagnostics::new(&folder, "1.0.0", None);
        let answers: Vec<Value> = std::thread::scope(|scope| {
            let held = log.project.lock().unwrap();
            let asked: Vec<_> = (0..80)
                .map(|i| {
                    let log = &log;
                    scope.spawn(move || log.record(&json!({"type": "flood", "detail": {"i": i}})))
                })
                .collect();
            // The refused ones are answered while the others wait.
            while asked.iter().filter(|a| a.is_finished()).count() < 80 - QUEUE {
                std::thread::yield_now();
            }
            drop(held);
            asked
                .into_iter()
                .map(|a| a.join().unwrap().unwrap())
                .collect()
        });
        assert!(answers
            .iter()
            .any(|a| a["ok"] == false && field(a, "message").contains("queue is full")));
        assert_eq!(answers.iter().filter(|a| a["ok"] == true).count(), QUEUE);
        assert_eq!(log.pending.load(Ordering::SeqCst), 0);
        remove(&folder).unwrap();
    }
}
