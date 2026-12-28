//! Compiled SDK sources, kept between builds. A build compiles the whole HAL (or FSP) beside the user's files, and an
//! edit of main.c changes none of it: an object is taken again when everything that went into it is the same — the
//! compiler, its options, the source and every header it read. The user's own files are always compiled, and a unit the
//! compiler had something to say about is not kept, so the build output reads as it does without the store.

use crate::files::{remove, write};
use crate::util::{js_json, sha256, uuid, R};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

/// What the store may take on the disk, and what is left of it when it is over that (the last used stay).
const FULL: u64 = 400 << 20;
const KEPT: u64 = 250 << 20;
/// What GCC reads beside its arguments.
const ENVIRONMENT: [&str; 4] = [
    "CPATH",
    "C_INCLUDE_PATH",
    "CPLUS_INCLUDE_PATH",
    "GCC_EXEC_PREFIX",
];

/// The store as one build uses it. `directory`: the folder of the build; every build has a new one, so its files are
/// told by their place in it and their content.
pub struct Objects {
    folder: PathBuf,
    directory: PathBuf,
    /// The files of the build folder: one that is added could take the place of an SDK header.
    listing: String,
    seen: Mutex<HashMap<PathBuf, Option<String>>>,
}
impl Objects {
    pub fn new(directory: &Path) -> Objects {
        Objects::at(
            std::env::temp_dir().join("stm-simulator-objects"),
            directory,
        )
    }
    fn at(folder: PathBuf, directory: &Path) -> Objects {
        let mut files = Vec::new();
        list(directory, directory, &mut files);
        files.sort();
        Objects {
            folder,
            directory: directory.into(),
            listing: files.join("\n"),
            seen: Mutex::default(),
        }
    }
    /// The kept form of a compile, or None when it is one of the user's files.
    pub fn unit(&self, file: &str, arguments: &[String]) -> Option<Unit<'_>> {
        if Path::new(file).starts_with(&self.directory) {
            return None;
        }
        let (object, options) = arguments.split_last()?;
        let here = self.directory.to_str()?;
        let mut key = vec![self.state(Path::new(options.first()?))?];
        key.extend(options.iter().map(|a| a.replace(here, "@")));
        key.extend(ENVIRONMENT.map(|name| std::env::var(name).unwrap_or_default()));
        key.push(self.listing.clone());
        Some(Unit {
            store: self,
            key: sha256(key.join("\0")),
            object: object.into(),
        })
    }
    /// What tells one state of a file from another: the content of a file of the build, else the size and the time.
    fn state(&self, path: &Path) -> Option<String> {
        let mut seen = self.seen.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(known) = seen.get(path) {
            return known.clone();
        }
        let state = match path.strip_prefix(&self.directory) {
            Ok(own) => fs::read(path).ok().and_then(|data| {
                let timed = ["__DATE__", "__TIME__", "__TIMESTAMP__"]
                    .iter()
                    .any(|name| data.windows(name.len()).any(|w| w == name.as_bytes()));
                (!timed).then(|| format!("@{}|{}", own.display(), sha256(data)))
            }),
            Err(_) => fs::metadata(path).ok().and_then(|meta| {
                let time = meta.modified().ok()?.duration_since(UNIX_EPOCH).ok()?;
                Some(format!(
                    "{}|{}|{}",
                    path.display(),
                    meta.len(),
                    time.as_nanos()
                ))
            }),
        };
        seen.insert(path.into(), state.clone());
        state
    }
    /// Removes the objects not used for the longest time once the store is over its size.
    pub fn trim(&self) {
        self.trim_to(FULL, KEPT);
    }
    fn trim_to(&self, full: u64, kept: u64) {
        let mut files: Vec<(SystemTime, u64, PathBuf)> = fs::read_dir(&self.folder)
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|e| {
                let meta = e.metadata().ok()?;
                Some((meta.modified().ok()?, meta.len(), e.path()))
            })
            .collect();
        let mut size: u64 = files.iter().map(|f| f.1).sum();
        if size <= full {
            return;
        }
        files.sort();
        for (_, len, path) in files {
            if size <= kept {
                break;
            }
            if fs::remove_file(path).is_ok() {
                size -= len;
            }
        }
    }
}
fn list(root: &Path, folder: &Path, out: &mut Vec<String>) {
    for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.is_dir() {
            list(root, &path, out);
        } else if let Ok(own) = path.strip_prefix(root) {
            out.push(own.display().to_string());
        }
    }
}

/// One SDK source of a build.
pub struct Unit<'a> {
    store: &'a Objects,
    key: String,
    object: PathBuf,
}
impl Unit<'_> {
    fn note(&self) -> PathBuf {
        self.store.folder.join(format!("{}.json", self.key))
    }
    /// The object of a source that read these files.
    fn place(&self, read: &[Value]) -> Option<PathBuf> {
        let mut key = self.key.clone();
        for file in read {
            let file = file.as_str()?;
            let path = match file.strip_prefix("@/") {
                Some(own) => self.store.directory.join(own),
                None => file.into(),
            };
            key.push('\0');
            key.push_str(&self.store.state(&path)?);
        }
        Some(self.store.folder.join(format!("{}.o", sha256(key))))
    }
    /// Puts the kept object in the build folder; false when there is none that fits.
    pub fn take(&self) -> bool {
        let took = || {
            let note = fs::read_to_string(self.note()).ok()?;
            let read: Value = serde_json::from_str(&note).ok()?;
            let kept = self.place(read.as_array()?)?;
            fs::copy(&kept, &self.object).ok()?;
            // Used now: the oldest are removed first.
            for path in [&kept, &self.note()] {
                if let Ok(file) = fs::File::options().write(true).open(path) {
                    let _ = file.set_modified(SystemTime::now());
                }
            }
            Some(())
        };
        took().is_some()
    }
    /// What the compiler is asked beside the arguments of the unit: the files it reads.
    pub fn asks(&self) -> [String; 5] {
        let to = self.reads().display().to_string();
        ["-MD".into(), "-MF".into(), to, "-MT".into(), "unit".into()]
    }
    fn reads(&self) -> PathBuf {
        self.object.with_extension("d")
    }
    /// After the compile: keeps the object when `quiet` (it went well and nothing was written). A build goes on without
    /// the store when a file of it cannot be written.
    pub fn keep(&self, quiet: bool) {
        let reads = fs::read_to_string(self.reads());
        let _ = remove(self.reads());
        if let (true, Ok(reads)) = (quiet, reads) {
            let _ = self.put(&read_files(&reads));
        }
    }
    fn put(&self, files: &[String]) -> R<()> {
        let read: Vec<Value> = files
            .iter()
            .map(
                |file| match Path::new(file).strip_prefix(&self.store.directory) {
                    Ok(own) => json!(format!("@/{}", own.display())),
                    Err(_) => json!(file),
                },
            )
            .collect();
        let Some(place) = self.place(&read) else {
            return Ok(());
        };
        fs::create_dir_all(&self.store.folder).map_err(|e| e.to_string())?;
        // Under a name of its own first: another build never reads half a file.
        let part = self.store.folder.join(format!("{}.tmp", uuid()));
        let moved = |to: &Path| fs::rename(&part, to).map_err(|e| e.to_string());
        let done = fs::copy(&self.object, &part)
            .map_err(|e| e.to_string())
            .and_then(|_| moved(&place))
            .and_then(|()| write(&part, js_json(&json!(read), 0)))
            .and_then(|()| moved(&self.note()));
        if done.is_err() {
            remove(&part)?;
        }
        done
    }
}
/// The files of a `unit: a.c b.h \` rule GCC wrote.
fn read_files(rule: &str) -> Vec<String> {
    let rule = rule.replace("\\\r\n", " ").replace("\\\n", " ");
    let names = rule.strip_prefix("unit:").unwrap_or("");
    let (mut out, mut name) = (Vec::new(), String::new());
    let mut chars = names.chars().peekable();
    while let Some(c) = chars.next() {
        match (c, chars.peek()) {
            ('\\', Some(' ' | '#')) | ('$', Some('$')) => name.extend(chars.next()),
            (' ' | '\r' | '\n' | '\t', _) => {
                if !name.is_empty() {
                    out.push(std::mem::take(&mut name));
                }
            }
            _ => name.push(c),
        }
    }
    if !name.is_empty() {
        out.push(name);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Folder(PathBuf);
    impl Folder {
        fn new() -> Folder {
            let folder = std::env::temp_dir().join(format!("stm-objects-{}", uuid()));
            fs::create_dir_all(&folder).unwrap();
            Folder(folder)
        }
        fn write(&self, name: &str, text: &str) -> String {
            let path = self.0.join(name);
            write(&path, text).unwrap();
            path.display().to_string()
        }
    }
    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    /// A build in a new folder with these headers: whether the unit came from the store, and its object.
    fn build(top: &Folder, headers: &[(&str, &str)], option: &str, quiet: bool) -> (bool, String) {
        let folder = format!("build-{}", uuid());
        for (name, text) in headers {
            top.write(&format!("{folder}/{name}"), text);
        }
        let here = top.0.join(&folder);
        let store = Objects::at(top.0.join("store"), &here);
        let (gcc, source) = (top.0.join("gcc.exe"), top.0.join("sdk/hal.c"));
        let [gcc, source, object] =
            [&gcc, &source, &here.join("unit-0.o")].map(|p| p.display().to_string());
        let arguments = [
            &gcc,
            option,
            &format!("-I{}", here.display()),
            &source,
            &object,
        ]
        .map(|a: &str| a.to_string());
        let unit = store.unit(&source, &arguments).unwrap();
        let took = unit.take();
        if !took {
            let conf = here.join("conf.h").display().to_string();
            top.write(
                &format!("{folder}/unit-0.o"),
                &format!("{option} {}", headers[0].1),
            );
            top.write(
                &format!("{folder}/unit-0.d"),
                &format!("unit: {source} \\\r\n {conf}\r\n"),
            );
            unit.keep(quiet);
            assert!(!here.join("unit-0.d").exists());
        }
        (took, fs::read_to_string(here.join("unit-0.o")).unwrap())
    }

    #[test]
    fn an_object_is_taken_again_only_when_nothing_it_was_made_of_changed() {
        let top = Folder::new();
        top.write("gcc.exe", "gcc");
        top.write("sdk/hal.c", "int a;");
        let one = [("conf.h", "1"), ("app.h", "x")];
        assert_eq!(build(&top, &one, "-O0", true), (false, "-O0 1".into()));
        assert_eq!(build(&top, &one, "-O0", true), (true, "-O0 1".into()));
        // A header the unit does not read.
        let other = [("conf.h", "1"), ("app.h", "y")];
        assert_eq!(build(&top, &other, "-O0", true), (true, "-O0 1".into()));
        // One it reads, and back.
        let two = [("conf.h", "2"), ("app.h", "x")];
        assert_eq!(build(&top, &two, "-O0", true), (false, "-O0 2".into()));
        assert_eq!(build(&top, &one, "-O0", true), (true, "-O0 1".into()));
        // An option, a file more in the project (it could hide an SDK header), the source, the compiler.
        assert!(!build(&top, &one, "-O2", true).0);
        let more = [("conf.h", "1"), ("app.h", "x"), ("hal.h", "z")];
        assert!(!build(&top, &more, "-O0", true).0);
        top.write("sdk/hal.c", "int a, b;");
        assert!(!build(&top, &one, "-O0", true).0);
        top.write("gcc.exe", "gcc 2");
        assert!(!build(&top, &one, "-O0", true).0);
        assert!(build(&top, &one, "-O0", true).0);
    }
    #[test]
    fn what_the_compiler_wrote_about_and_what_reads_the_clock_is_not_kept() {
        let top = Folder::new();
        top.write("gcc.exe", "gcc");
        top.write("sdk/hal.c", "int a;");
        for (text, quiet) in [("1", false), ("char t[] = __TIME__;", true)] {
            assert!(!build(&top, &[("conf.h", text)], "-O0", quiet).0);
            assert!(!build(&top, &[("conf.h", text)], "-O0", quiet).0);
        }
    }
    #[test]
    fn the_users_files_are_never_kept() {
        let top = Folder::new();
        let main = top.write("build/main.c", "");
        let store = Objects::at(top.0.join("store"), &top.0.join("build"));
        assert!(store
            .unit(&main, &["gcc".into(), "main.o".into()])
            .is_none());
    }
    #[test]
    fn a_full_store_loses_the_objects_used_longest_ago() {
        let top = Folder::new();
        let store = Objects::at(top.0.join("store"), &top.0);
        for (i, name) in ["a", "b", "c"].iter().enumerate() {
            let path = top.write(&format!("store/{name}"), "0123456789");
            let time = UNIX_EPOCH + std::time::Duration::from_secs(1000 - i as u64);
            let file = fs::File::options().write(true).open(path).unwrap();
            file.set_modified(time).unwrap();
        }
        store.trim_to(30, 10);
        assert_eq!(fs::read_dir(&store.folder).unwrap().count(), 3);
        store.trim_to(29, 10);
        let left: Vec<_> = fs::read_dir(&store.folder).unwrap().flatten().collect();
        assert_eq!(left.len(), 1);
        assert_eq!(left[0].file_name(), "a");
    }
    #[test]
    fn the_rule_of_gcc_names_the_files() {
        let rule = "unit: C:\\a\\b/hal.c \\\r\n C:\\Program\\ Files\\x.h \\\n  C:/c$$/d.h\n";
        let names = ["C:\\a\\b/hal.c", "C:\\Program Files\\x.h", "C:/c$/d.h"];
        assert_eq!(read_files(rule), names);
    }
}
