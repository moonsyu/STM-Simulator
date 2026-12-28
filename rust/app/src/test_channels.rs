//! What the E2E tests ask the program itself (tests/e2e/harness.mjs); only a test profile has these.

use crate::App;
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::Mutex;
use stm_desktop::commands::{OpenDialog, SaveDialog};
use stm_desktop::updater::{launch_helper, Info, Replacement};
use stm_desktop::util::{env, field, R};
use tauri::PhysicalSize;

/// The answers the test gave for the dialogs, and what the app asked them with.
#[derive(Default)]
pub struct Answers {
    open: Mutex<Option<Vec<PathBuf>>>,
    save: Mutex<Option<PathBuf>>,
    asked: Mutex<Vec<Value>>,
}
pub fn on() -> bool {
    env("CIRCUIT_LAB_TEST_PROFILE").is_some()
}
pub fn background() -> bool {
    on() && env("CIRCUIT_LAB_TEST_BACKGROUND").as_deref() == Some("1")
}
impl Answers {
    /// The test's answer to a dialog (none: cancelled); no window opens in a test profile.
    pub fn open(&self, dialog: &OpenDialog) -> Option<Vec<PathBuf>> {
        let mut asked = json!({"title": dialog.title, "folder": dialog.folder, "many": dialog.many, "filter": dialog.filter});
        if let Some(folder) = &dialog.default_path {
            asked["defaultPath"] = json!(folder);
        }
        self.asked.lock().unwrap().push(asked);
        self.open.lock().unwrap().clone()
    }
    pub fn save(&self, dialog: &SaveDialog) -> Option<PathBuf> {
        self.asked.lock().unwrap().push(json!({"title": dialog.title, "defaultPath": dialog.default_path, "filter": dialog.filter}));
        self.save.lock().unwrap().clone()
    }
}
fn paths(value: &Value) -> Vec<PathBuf> {
    let all = value.as_array().into_iter().flatten();
    all.filter_map(|p| p.as_str().map(PathBuf::from)).collect()
}
pub fn answer(app: &App, name: &str, args: &[Value]) -> R<Value> {
    let window = app.window().ok_or("no window")?;
    let failed = |e: tauri::Error| e.to_string();
    let scale = window.scale_factor().map_err(failed)?;
    let a = args.first().unwrap_or(&Value::Null);
    let answers = &app.answers;
    Ok(match name {
        "open" => {
            answers.asked.lock().unwrap().clear();
            *answers.open.lock().unwrap() = Some(paths(a)).filter(|p| !p.is_empty());
            Value::Null
        }
        "save" => {
            *answers.save.lock().unwrap() = a.as_str().map(PathBuf::from);
            Value::Null
        }
        "asked" => json!(*answers.asked.lock().unwrap()),
        "bounds" => {
            let size = window
                .outer_size()
                .map_err(failed)?
                .to_logical::<f64>(scale);
            json!([size.width.round(), size.height.round()])
        }
        "area" => {
            let monitor = window
                .primary_monitor()
                .map_err(failed)?
                .ok_or("no monitor")?;
            let size = monitor
                .work_area()
                .size
                .to_logical::<f64>(monitor.scale_factor());
            json!({"width": size.width.round(), "height": size.height.round()})
        }
        "size" => {
            let of = |v: &Value| (v.as_f64().unwrap_or(0.0) * scale).round() as u32;
            app.set_outer_size(PhysicalSize::new(
                of(a),
                of(args.get(1).unwrap_or(&Value::Null)),
            ));
            Value::Null
        }
        "show" => {
            let hwnd = window.hwnd().map_err(failed)?;
            crate::win::show_behind(hwnd, a.as_u64().map(|n| n as u32));
            Value::Null
        }
        // As the user's click on ✕ does.
        "close" => {
            window.close().map_err(failed)?;
            Value::Null
        }
        // The update's last step, from this process: the helper replaces the EXE once this one has ended.
        "helper" => {
            let path = |key: &str| PathBuf::from(field(a, key));
            let info = Info {
                bytes: a["info"]["bytes"].as_u64().unwrap_or(0),
                sha256: field(&a["info"], "sha256").into(),
                ..Info::default()
            };
            launch_helper(&Replacement {
                directory: &path("directory"),
                source: &path("source"),
                target: &path("target"),
                info: &info,
                pid: std::process::id(),
            })?;
            Value::Null
        }
        "windows" => {
            let mut labels: Vec<String> = app.labels();
            labels.sort();
            json!(labels)
        }
        other => return Err(format!("no test channel {other}")),
    })
}
