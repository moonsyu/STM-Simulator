//! The desktop library for programs without a window: the tests and scripts written in JavaScript (`scripts/desktop.cjs`)
//! and CI. One JSON request a line on stdin, one JSON answer a line on stdout.
//!   {id, fn, args}  →  {id, ok} or {id, error, diagnostics}; {id, text} before it for a build's output, {id, event}
//!   for an installation's progress. {id, fn: "cancel"} stops the request `id`.
//! `--call`: the whole of stdin is one request, answered and done.

use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::{BufRead, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use stm_desktop::diagnostics::Diagnostics;
use stm_desktop::files::RealDisk;
use stm_desktop::installer::{install_plan, install_tools, Https, Job};
use stm_desktop::line::Line;
use stm_desktop::native_build::{self as nb, Tools};
use stm_desktop::native_ide::NativeIde;
use stm_desktop::process::Cancel;
use stm_desktop::projects::Projects;
use stm_desktop::sdk_index::SdkIndex;
use stm_desktop::stlink::{self, Link, Wanted};
use stm_desktop::updater;
use stm_desktop::util::{field, list, show, R};
use stm_desktop::workspace::{self, State};
use stm_desktop::{gdb_mi, jlink, ra_build, transaction};

/// An open folder, and the line its requests wait in.
type Folder = Arc<(Mutex<State>, Line)>;
/// Things that live as long as the program: open folders, project lists and the SDK indexes.
#[derive(Default)]
struct Kept {
    sdk: SdkIndex,
    folders: Mutex<Vec<Folder>>,
    projects: Mutex<Vec<Arc<Projects>>>,
    diagnostics: Mutex<Vec<Arc<Diagnostics>>>,
}
struct Failed {
    message: String,
    diagnostics: Vec<Value>,
}
impl From<String> for Failed {
    fn from(message: String) -> Self {
        Failed {
            message,
            diagnostics: Vec::new(),
        }
    }
}
fn say(value: &Value) {
    let mut out = std::io::stdout().lock();
    let _ = writeln!(out, "{value}");
    let _ = out.flush();
}
fn tools_of(value: &Value) -> Tools {
    value.as_object().cloned().unwrap_or_default()
}
fn state_json(handle: usize, state: &State) -> Value {
    json!({"handle": handle, "directory": show(&state.directory), "hashes": state.hashes, "ioc": state.ioc(), "cmake": state.cmake()})
}
fn info_json(info: &updater::Info) -> Value {
    let mut out = json!({"version": info.version, "filename": info.filename, "bytes": info.bytes, "url": info.url, "manifestUrl": info.manifest_url});
    if !info.sha256.is_empty() {
        out["sha256"] = json!(info.sha256);
    }
    out
}
fn info_of(value: &Value) -> updater::Info {
    updater::Info {
        version: field(value, "version").into(),
        filename: field(value, "filename").into(),
        bytes: value["bytes"].as_u64().unwrap_or(0),
        url: field(value, "url").into(),
        manifest_url: field(value, "manifestUrl").into(),
        sha256: field(value, "sha256").into(),
    }
}
fn links_of(value: &Value) -> Vec<Link> {
    value
        .as_array()
        .into_iter()
        .flatten()
        .map(Link::from_json)
        .collect()
}
fn keep<T>(all: &Mutex<Vec<Arc<T>>>, item: T) -> usize {
    let mut all = all.lock().unwrap();
    all.push(Arc::new(item));
    all.len() - 1
}
fn kept<T>(all: &Mutex<Vec<Arc<T>>>, handle: &Value) -> R<Arc<T>> {
    let index = handle.as_u64().ok_or("no handle")? as usize;
    all.lock()
        .unwrap()
        .get(index)
        .cloned()
        .ok_or_else(|| "no such handle".into())
}

fn call(
    kept_all: &Kept,
    id: &Value,
    name: &str,
    args: &[Value],
    cancel: &Cancel,
) -> Result<Value, Failed> {
    let v = |i: usize| args.get(i).unwrap_or(&Value::Null);
    let text = |i: usize| v(i).as_str().unwrap_or("");
    let path = |i: usize| PathBuf::from(text(i));
    let wrong = |e: serde_json::Error| e.to_string();
    Ok(match name {
        "tools.keys" => json!(nb::TOOL_KEYS),
        "tools.validate" => json!(nb::validate_tools(v(0))?),
        "tools.detect" => json!(nb::detect_tools(&tools_of(v(0)))),
        "build.optimization" => json!(nb::optimization_flag(v(0), text(1))),
        "build.fingerprint" => json!(nb::fingerprint(v(0), v(1))),
        "build.diagnostics" => json!(nb::diagnostics_from(text(0))),
        "build.prepare" => {
            let request = v(0);
            let or = |key: &str, other: &'static str| match field(request, key) {
                "" => other.to_string(),
                given => given.to_string(),
            };
            let tools = tools_of(&request["tools"]);
            let plan = nb::prepare_build(&nb::Request {
                project: &request["project"],
                tools: &tools,
                root: Path::new(field(request, "root")),
                target: &or("target", "arm"),
                configuration: &or("configuration", "Debug"),
            })?;
            json!(plan)
        }
        "build.run" => {
            let plan: nb::Plan = serde_json::from_value(v(0).clone()).map_err(wrong)?;
            nb::build(&plan, cancel, &mut |text| {
                say(&json!({"id": id, "text": text}))
            })
            .map_err(|f| Failed {
                message: f.message,
                diagnostics: f.diagnostics,
            })?
        }
        "ra.prepare" => {
            let request = v(0);
            let folder = Path::new(field(request, "directory"));
            let fsp = field(&request["tools"], "fsp");
            let made = ra_build::prepare_ra(&request["project"], fsp, folder, &[])?;
            json!({"cpu": made.cpu, "includes": made.includes, "sdkSources": made.sdk_sources, "linkFlags": made.link_flags})
        }
        "folder.name" => json!(workspace::safe_name(text(0))),
        "folder.create" => {
            let state = workspace::create(&path(0), text(1), text(2))?;
            let shown = state.clone();
            state_json(
                keep(&kept_all.folders, (Mutex::new(state), Line::default())),
                &shown,
            )
        }
        "folder.open" => {
            let (text, state) = workspace::open(&path(0))?;
            let shown = state.clone();
            let handle = keep(&kept_all.folders, (Mutex::new(state), Line::default()));
            json!({"text": text, "state": state_json(handle, &shown)})
        }
        "folder.save" | "folder.overwrite" | "folder.check" => {
            if v(0).is_null() {
                return Ok(match name {
                    "folder.save" => json!(show(workspace::save(None, text(1))?)),
                    "folder.overwrite" => json!(show(workspace::overwrite(None, text(1))?)),
                    _ => json!(workspace::changed(None)?),
                });
            }
            let folder = kept(&kept_all.folders, v(0))?;
            let mut state = folder.0.lock().unwrap();
            match name {
                "folder.save" => workspace::save(Some(&mut state), text(1)).map(|_| ())?,
                "folder.overwrite" => {
                    workspace::overwrite(Some(&mut state), text(1)).map(|_| ())?
                }
                _ => return Ok(json!(workspace::changed(Some(&state))?)),
            }
            state_json(v(0).as_u64().unwrap_or(0) as usize, &state)
        }
        "folder.recover" => json!(transaction::recover(&path(0), &RealDisk)?),
        "update.compare" => json!(updater::compare_versions(text(0), text(1))? as i32),
        "update.url" => {
            updater::allowed_url(text(0))?;
            json!(true)
        }
        "update.release" => json!(updater::release_info(v(0), text(1))?
            .as_ref()
            .map(info_json)),
        "update.manifest" => info_json(&updater::validate_manifest(v(0), info_of(v(1)))?),
        "update.verify" => {
            updater::verify_file(&path(0), &info_of(v(1)))?;
            Value::Null
        }
        "update.helper" => {
            let job = v(0);
            updater::launch_helper(&updater::Replacement {
                directory: Path::new(field(job, "directory")),
                source: Path::new(field(job, "source")),
                target: Path::new(field(job, "target")),
                info: &info_of(&job["info"]),
                pid: job["pid"].as_u64().unwrap_or(0) as u32,
            })?;
            Value::Null
        }
        "jlink.device" => json!(jlink::device_of(text(0))),
        "jlink.server" => json!(show(jlink::gdb_server_of(text(0)))),
        "jlink.script" => json!(jlink::program_script(text(0))),
        "jlink.args" => json!(jlink::common_args(
            field(v(0), "serial"),
            field(v(0), "device")
        )),
        "jlink.serverArgs" => json!(jlink::gdb_server_args(
            field(v(0), "serial"),
            field(v(0), "device")
        )),
        "jlink.hint" => json!(jlink::jlink_hint(text(0))),
        "jlink.choose" => json!(jlink::choose_jlink(
            text(0),
            v(1).as_array().map_or(&[][..], Vec::as_slice)
        )?),
        "jlink.program" => {
            let job = v(0);
            let shared = id.clone();
            let ide = NativeIde::new(
                PathBuf::from(field(job, "directory")),
                Arc::new(move |event| {
                    if event["type"] == "run-output" {
                        say(&json!({"id": shared, "text": event["text"]}));
                    }
                }),
            );
            let folder = Path::new(field(job, "directory"));
            ide.program_jlink(
                field(job, "jlink"),
                field(job, "hex"),
                field(job, "serial"),
                field(job, "device"),
                folder,
            )?;
            Value::Null
        }
        "openocd.args" => {
            let target = match field(v(1), "target") {
                "" => "stm32f4x",
                target => target,
            };
            json!(stlink::openocd_args(text(0), target, field(v(1), "serial")))
        }
        "openocd.hint" => json!(stlink::openocd_hint(text(0))),
        "stlink.choose" => json!(stlink::choose_stlink(text(0), text(1), &links_of(v(2)))?),
        "stlink.assign" => {
            let items: Vec<Wanted> = v(0)
                .as_array()
                .into_iter()
                .flatten()
                .map(|item| Wanted {
                    name: field(item, "name").into(),
                    board: field(item, "boardName").into(),
                    serial: field(item, "serial").into(),
                })
                .collect();
            json!(stlink::assign_stlinks(&items, &links_of(v(1)))?)
        }
        "sdk.definition" => kept_all.sdk.definition(text(0), &tools_of(v(1)), text(2))?,
        "sdk.names" => kept_all.sdk.names(text(0), &tools_of(v(1)), text(2))?,
        "sdk.members" => kept_all.sdk.members(text(0), &tools_of(v(1)), text(2))?,
        "sdk.file" => kept_all.sdk.file(text(0), &tools_of(v(1)), text(2))?,
        "sdk.relative" => kept_all.sdk.relative(text(0), &tools_of(v(1)), text(2))?,
        "install.plan" => install_plan(&tools_of(v(0))),
        "install.run" => {
            let on_progress = |event: Value| say(&json!({"id": id, "event": event}));
            let root = v(1).as_str().map(PathBuf::from);
            let job = Job {
                web: &Https,
                cancel,
                on_progress: &on_progress,
            };
            json!(show(install_tools(v(0), root, &job)?))
        }
        "projects.new" => json!(keep(
            &kept_all.projects,
            Projects::new(&path(0), v(1).as_str().map(PathBuf::from))
        )),
        "projects.parent" => json!(kept(&kept_all.projects, v(0))?.parent()),
        "projects.setParent" => {
            kept(&kept_all.projects, v(0))?.set_parent(text(1))?;
            Value::Null
        }
        "projects.knownParent" => json!(kept(&kept_all.projects, v(0))?.known_parent(text(1))),
        "projects.importFolder" => json!(kept(&kept_all.projects, v(0))?.import_folder()),
        "projects.setImportFolder" => {
            kept(&kept_all.projects, v(0))?.set_import_folder(text(1))?;
            Value::Null
        }
        "projects.defaults" => kept(&kept_all.projects, v(0))?.defaults(),
        "projects.recent" => kept(&kept_all.projects, v(0))?.recent(),
        "projects.has" => json!(kept(&kept_all.projects, v(0))?.has(text(1))),
        "projects.record" => {
            kept(&kept_all.projects, v(0))?.record(text(1), v(2))?;
            Value::Null
        }
        "projects.forget" => {
            kept(&kept_all.projects, v(0))?.forget(text(1))?;
            Value::Null
        }
        "log.new" => json!(keep(
            &kept_all.diagnostics,
            Diagnostics::new(&path(0), text(1), v(2)["maxBytes"].as_u64())
        )),
        "log.record" => kept(&kept_all.diagnostics, v(0))?.record(v(1))?,
        "ide.configure" => json!(NativeIde::new(path(0), Arc::new(|_| {})).configure(v(1))?),
        "gdb.parse" => json!(gdb_mi::parse_record(text(0))?),
        "gdb.quote" => json!(gdb_mi::quote(text(0))),
        other => return Err(format!("no function {other}").into()),
    })
}
fn answer(kept: &Kept, request: &Value, cancel: &Cancel) -> Value {
    let id = &request["id"];
    match call(
        kept,
        id,
        field(request, "fn"),
        list(request, "args"),
        cancel,
    ) {
        Ok(value) => json!({"id": id, "ok": value}),
        Err(failed) => {
            json!({"id": id, "error": failed.message, "diagnostics": failed.diagnostics})
        }
    }
}

fn main() {
    let everything = Arc::new(Kept::default());
    if std::env::args().any(|a| a == "--call") {
        let mut text = String::new();
        let _ = std::io::stdin().read_to_string(&mut text);
        let request = serde_json::from_str(&text).unwrap_or_default();
        return say(&answer(&everything, &request, &Cancel::default()));
    }
    let running: Arc<Mutex<HashMap<String, Cancel>>> = Arc::default();
    // Requests on folders, lists and logs keep their order.
    let order = Line::default();
    for line in std::io::stdin().lock().lines() {
        let Ok(line) = line else { break };
        let Ok(request) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        let id = request["id"].to_string();
        if request["fn"] == "cancel" {
            if let Some(cancel) = running.lock().unwrap().get(&id) {
                cancel.cancel();
            }
            continue;
        }
        let cancel = Cancel::default();
        running.lock().unwrap().insert(id.clone(), cancel.clone());
        let name = field(&request, "fn");
        let ordered = ["folder.", "projects.", "log."]
            .iter()
            .any(|p| name.starts_with(p));
        let ticket = ordered.then(|| order.take());
        let (everything, running) = (everything.clone(), running.clone());
        std::thread::spawn(move || {
            if let Some(ticket) = &ticket {
                ticket.wait();
            }
            let answer = answer(&everything, &request, &cancel);
            drop(ticket);
            running.lock().unwrap().remove(&id);
            say(&answer);
        });
    }
}
