//! Where projects are made and which ones were open lately (feature 68): the start screen's list.
//!   The default parent folder is <home>/STMSimulatorProjects (as IntelliJ's IdeaProjects); a parent the user picks is
//!   remembered and is the default from then on. A new project's suggested name is the first free projectN there.
//!   The folder a circuit file (.stm32lab) was last taken from is remembered too (`importDir`).
//!   The recent list is kept in <userData>/projects.json: [{directory, name, board, openedAt}], newest first.

use crate::files::{names, read_text, write};
use crate::util::{basename, field, home, js_json, list, now_ms, show, R};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

const LIMIT: usize = 30;
pub const FOLDER: &str = "STMSimulatorProjects";

fn same(a: &str, b: &str) -> bool {
    let plain = |p: &str| {
        std::path::absolute(p)
            .map(show)
            .unwrap_or_else(|_| p.to_string())
            .trim_end_matches(['/', '\\'])
            .replace('/', "\\")
            .to_lowercase()
    };
    plain(a) == plain(b)
}
fn cut(text: &str, limit: usize) -> String {
    text.chars().take(limit).collect()
}
fn absolute(value: &Value) -> Option<String> {
    value
        .as_str()
        .filter(|p| Path::new(p).is_absolute())
        .map(Into::into)
}

#[derive(Default)]
struct Kept {
    parent: Option<String>,
    import_dir: Option<String>,
    recent: Vec<Value>,
}
pub struct Projects {
    file: PathBuf,
    fallback: String,
    kept: Mutex<Option<Kept>>,
}
impl Projects {
    /// `user_data`: the app's data folder; `default_parent`: another default folder than the user's (a test names one).
    pub fn new(user_data: &Path, default_parent: Option<PathBuf>) -> Self {
        Projects {
            file: user_data.join("projects.json"),
            fallback: show(default_parent.unwrap_or_else(|| home().join(FOLDER))),
            kept: Mutex::new(None),
        }
    }
    fn with<T>(&self, work: impl FnOnce(&mut Kept) -> T) -> T {
        let mut kept = self.kept.lock().unwrap_or_else(|e| e.into_inner());
        work(kept.get_or_insert_with(|| self.load()))
    }
    /// No list yet, or one that cannot be read: start empty.
    fn load(&self) -> Kept {
        let data: Value = read_text(&self.file)
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or(Value::Null);
        let recent = list(&data, "recent")
            .iter()
            .filter_map(|r| {
                let directory = absolute(&r["directory"])?;
                let name = r["name"].as_str().map_or_else(|| basename(&directory).to_string(), Into::into);
                Some(json!({"directory": directory, "name": cut(&name, 120), "board": cut(field(r, "board"), 60), "openedAt": r["openedAt"].as_f64().map_or(0, |v| v as i64)}))
            })
            .take(LIMIT)
            .collect();
        Kept {
            parent: absolute(&data["parent"]),
            import_dir: absolute(&data["importDir"]),
            recent,
        }
    }
    fn store(&self, kept: &Kept) -> R<()> {
        let text = js_json(
            &json!({"parent": kept.parent, "importDir": kept.import_dir, "recent": kept.recent}),
            2,
        );
        let temp = PathBuf::from(format!("{}.tmp", show(&self.file)));
        write(&temp, format!("{text}\n"))?;
        std::fs::rename(&temp, &self.file).map_err(|e| e.to_string())
    }
    /// The folder new projects go into: the one the user picked last, else the default.
    pub fn parent(&self) -> String {
        self.with(|k| k.parent.clone())
            .unwrap_or_else(|| self.fallback.clone())
    }
    pub fn set_parent(&self, directory: &str) -> R<()> {
        if !Path::new(directory).is_absolute() {
            return Err("프로젝트를 만들 폴더를 확인하세요.".into());
        }
        let parent = (!same(directory, &self.fallback)).then(|| directory.to_string());
        self.with(|k| {
            k.parent = parent;
            self.store(k)
        })
    }
    /// Whether `directory` is a parent the app offers itself (the default, or the remembered one).
    pub fn known_parent(&self, directory: &str) -> bool {
        same(directory, &self.fallback) || same(directory, &self.parent())
    }
    /// Where the "circuit file" window opens: the folder a file was last taken from, while it is still there. With none
    /// the window is given no folder, so Windows opens the one this app used last (else Documents).
    pub fn import_folder(&self) -> Option<String> {
        self.with(|k| k.import_dir.clone())
            .filter(|dir| Path::new(dir).is_dir())
    }
    pub fn set_import_folder(&self, directory: &str) -> R<()> {
        if !Path::new(directory).is_absolute() {
            return Ok(());
        }
        self.with(|k| {
            if k.import_dir.as_deref() == Some(directory) {
                return Ok(());
            }
            k.import_dir = Some(directory.to_string());
            self.store(k)
        })
    }
    /// The first name of project1, project2 … that is not there yet in `parent`.
    pub fn free_name(parent: &str) -> String {
        let taken: Vec<String> = names(parent).iter().map(|n| n.to_lowercase()).collect();
        (1..10_000)
            .map(|n| format!("project{n}"))
            .find(|name| !taken.contains(name))
            .unwrap_or_else(|| "project".into())
    }
    /// What the "new project" window starts with.
    pub fn defaults(&self) -> Value {
        let parent = self.parent();
        json!({"name": Self::free_name(&parent), "parent": parent, "separator": std::path::MAIN_SEPARATOR_STR})
    }
    /// A project ({name, board}) was made or opened: it goes to the top of the list.
    pub fn record(&self, directory: &str, info: &Value) -> R<()> {
        let name = match field(info, "name") {
            "" => basename(directory),
            name => name,
        };
        let entry = json!({"directory": directory, "name": cut(name, 120), "board": cut(field(info, "board"), 60), "openedAt": now_ms()});
        self.with(|k| {
            k.recent.retain(|r| !same(field(r, "directory"), directory));
            k.recent.insert(0, entry);
            k.recent.truncate(LIMIT);
            self.store(k)
        })
    }
    pub fn forget(&self, directory: &str) -> R<()> {
        self.with(|k| {
            k.recent.retain(|r| !same(field(r, "directory"), directory));
            self.store(k)
        })
    }
    pub fn has(&self, directory: &str) -> bool {
        self.with(|k| {
            k.recent
                .iter()
                .any(|r| same(field(r, "directory"), directory))
        })
    }
    /// The list for the start screen: each with whether its folder is still a project.
    pub fn recent(&self) -> Value {
        let rows = self.with(|k| k.recent.clone());
        rows.into_iter()
            .map(|mut row| {
                let there = Path::new(field(&row, "directory"))
                    .join("stm-project.json")
                    .is_file();
                row["exists"] = json!(there);
                row
            })
            .collect()
    }
}
