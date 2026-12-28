//! Index of the STM32Cube SDK sources a project builds with (HAL driver, CMSIS device and core headers): the definitions
//! that Ctrl+click / F12 in main.c jumps to, as CubeIDE does into its Drivers folder. Read only.
//! FPB-RA6E1: the Renesas FSP folder the app installs (ra/fsp inc·src, BSP, CMSIS device and core, ra6e1_fpb board),
//! indexed whole, as e² studio opens ra/fsp from hal_entry.c.

use crate::files::{is_file, names, read_text};
use crate::native_build::{tool, Sdk, Tools, SDKS};
use crate::util::{join, show, R};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;
use std::sync::{Arc, Mutex, OnceLock};
use stm_core::csymbols::{c_symbols, pick_definitions, struct_fields};

/// How the sources of a family are found.
enum Layout {
    Cube(&'static Sdk),
    Fsp,
}
impl Layout {
    fn of(family: &str) -> R<Layout> {
        if family == "R7FA6E10F" {
            return Ok(Layout::Fsp);
        }
        let sdk = SDKS.iter().find(|s| s.family == family);
        sdk.map(Layout::Cube)
            .ok_or_else(|| "지원하지 않는 MCU입니다.".into())
    }
    fn key(&self) -> &'static str {
        match self {
            Layout::Cube(sdk) => sdk.key,
            Layout::Fsp => "fsp",
        }
    }
    fn name(&self) -> &'static str {
        match self {
            Layout::Cube(sdk) => sdk.name,
            Layout::Fsp => "Renesas FSP",
        }
    }
    fn files(&self, root: &str) -> Vec<String> {
        let Layout::Cube(sdk) = self else {
            let mut out = Vec::new();
            for folder in ["ra", "Drivers/CMSIS/Include"] {
                walk(root, folder, &mut out);
            }
            out.sort();
            return out;
        };
        let (hal, device, p) = (
            format!("Drivers/{}", sdk.hal),
            format!("Drivers/CMSIS/Device/ST/{}", sdk.device),
            sdk.prefix,
        );
        let folder = |rel: String, keep: fn(&str) -> bool| -> Vec<String> {
            names(join(root, &rel))
                .into_iter()
                .filter(|n| keep(n))
                .map(|n| format!("{rel}/{n}"))
                .collect()
        };
        let (chip, core) = if sdk.key == "cube" {
            ("stm32f446xx.h", "core_cm4.h")
        } else {
            ("stm32f103xb.h", "core_cm3.h")
        };
        let mut out = folder(format!("{hal}/Inc"), |n| n.ends_with(".h"));
        out.extend(folder(format!("{hal}/Src"), |n| {
            n.ends_with(".c") && !n.ends_with("_template.c")
        }));
        out.extend([
            format!("{device}/Include/{p}.h"),
            format!("{device}/Include/{chip}"),
            format!("{device}/Include/system_{p}.h"),
            format!("{device}/Source/Templates/system_{p}.c"),
            format!("{device}/Source/Templates/gcc/{}", sdk.startup),
        ]);
        out.extend(
            [
                core,
                "cmsis_gcc.h",
                "cmsis_compiler.h",
                "cmsis_version.h",
                "mpu_armv7.h",
            ]
            .map(|f| format!("Drivers/CMSIS/Include/{f}")),
        );
        out.retain(|f| is_file(join(root, f)));
        out
    }
}
/// The .c and .h files below a folder. GCC builds: cmsis_gcc.h only.
fn walk(root: &str, relative: &str, out: &mut Vec<String>) {
    for name in names(join(root, relative)) {
        let path = format!("{relative}/{name}");
        let other = ["armcc", "armclang", "iccarm", "tiarmclang"]
            .iter()
            .any(|c| name.starts_with(&format!("cmsis_{c}")));
        if join(root, &path).is_dir() {
            walk(root, &path, out);
        } else if (name.ends_with(".c") || name.ends_with(".h")) && !other {
            out.push(path);
        }
    }
}

struct Entry {
    file: usize,
    line: u64,
    column: u64,
    kind: String,
    detail: String,
}
struct Index {
    files: Vec<String>,
    known: HashSet<String>,
    symbols: HashMap<String, Vec<Entry>>,
    /// Names sorted case-insensitively, for completion by prefix: (lower case, name).
    names: Vec<(String, String)>,
    members: Mutex<BTreeMap<String, Value>>,
}
impl Index {
    fn build(layout: &Layout, root: &str) -> R<Index> {
        let files = layout.files(root);
        if files.is_empty() {
            return Err("SDK 폴더에 HAL 드라이버가 없습니다.".into());
        }
        let mut symbols: HashMap<String, Vec<Entry>> = HashMap::new();
        for (file, name) in files.iter().enumerate().filter(|(_, n)| !n.ends_with(".s")) {
            for s in c_symbols(&read_text(join(root, name))?) {
                if s.kind != "include" {
                    symbols.entry(s.name.to_string()).or_default().push(Entry {
                        file,
                        line: s.line as u64,
                        column: s.column as u64,
                        kind: s.kind.to_string(),
                        detail: s.detail.to_string(),
                    });
                }
            }
        }
        let mut names: Vec<(String, String)> = symbols
            .keys()
            .map(|n| (n.to_lowercase(), n.clone()))
            .collect();
        names.sort();
        Ok(Index {
            known: files.iter().cloned().collect(),
            files,
            symbols,
            names,
            members: Mutex::default(),
        })
    }
    /// The best definitions of a name.
    fn picked(&self, name: &str) -> Vec<&Entry> {
        let Some(entries) = self.symbols.get(name) else {
            return Vec::new();
        };
        let kinds: Vec<&str> = entries.iter().map(|e| e.kind.as_str()).collect();
        pick_definitions(&kinds)
            .into_iter()
            .map(|i| &entries[i])
            .collect()
    }
}
type Slot = Arc<OnceLock<R<Arc<Index>>>>;

fn is_name(name: &str) -> bool {
    let bytes = name.as_bytes();
    (1..=128).contains(&bytes.len())
        && !bytes[0].is_ascii_digit()
        && bytes
            .iter()
            .all(|b| b.is_ascii_alphanumeric() || *b == b'_')
}
/// `a.localeCompare(b)` for identifiers: without case first, then lower case before upper case; `_` before digits
/// before letters.
fn locale_key(name: &str) -> (Vec<u8>, Vec<bool>) {
    (
        name.bytes()
            .map(|b| match b {
                b'_' => 0,
                b => b.to_ascii_lowercase(),
            })
            .collect(),
        name.bytes().map(|b| b.is_ascii_uppercase()).collect(),
    )
}

/// The indexes made so far; two questions about the same SDK share the one that is being made.
#[derive(Default)]
pub struct SdkIndex {
    cache: Mutex<HashMap<String, Slot>>,
}
impl SdkIndex {
    fn root<'a>(&self, layout: &Layout, tools: &'a Tools) -> R<&'a str> {
        match tool(tools, layout.key()) {
            "" => Err(format!("{} SDK가 없어 HAL 원본을 열 수 없습니다. 실행 및 디버그 → 개발 도구 → 필요한 도구 설치에서 받을 수 있습니다.", layout.name())),
            root => Ok(root),
        }
    }
    fn index(&self, family: &str, layout: &Layout, root: &str) -> R<Arc<Index>> {
        let key = format!("{family}|{root}");
        let lock = || self.cache.lock().unwrap_or_else(|e| e.into_inner());
        let slot = lock().entry(key.clone()).or_default().clone();
        let made = slot
            .get_or_init(|| Index::build(layout, root).map(Arc::new))
            .clone();
        if made.is_err() {
            lock().remove(&key);
        }
        made
    }
    fn open<'a>(&self, family: &str, tools: &'a Tools) -> R<(Layout, &'a str, Arc<Index>)> {
        let layout = Layout::of(family)?;
        let root = self.root(&layout, tools)?;
        let index = self.index(family, &layout, root)?;
        Ok((layout, root, index))
    }
    pub fn definition(&self, family: &str, tools: &Tools, name: &str) -> R<Value> {
        if !is_name(name) {
            return Ok(json!([]));
        }
        let (_, _, index) = self.open(family, tools)?;
        Ok(index
            .picked(name)
            .into_iter()
            .take(20)
            .map(|e| json!({"file": index.files[e.file], "line": e.line, "column": e.column, "kind": e.kind, "detail": e.detail}))
            .collect())
    }
    /// Completion (CubeIDE content assist): SDK names starting with the typed prefix, case-insensitive, functions and
    /// macros first; each with its kind and declaration text.
    pub fn names(&self, family: &str, tools: &Tools, prefix: &str) -> R<Value> {
        const LIMIT: usize = 150;
        if !is_name(prefix) || !(2..=64).contains(&prefix.len()) {
            return Ok(json!([]));
        }
        let (_, _, index) = self.open(family, tools)?;
        let lower = prefix.to_lowercase();
        let from = index.names.partition_point(|(name, _)| *name < lower);
        let mut out: Vec<(&str, &Entry)> = index.names[from..]
            .iter()
            .take_while(|(name, _)| name.starts_with(&lower))
            .filter_map(|(_, name)| Some((name.as_str(), index.picked(name).into_iter().next()?)))
            .take(LIMIT * 4)
            .collect();
        out.sort_by_cached_key(|(name, entry)| {
            let rank = match entry.kind.as_str() {
                "function" | "declaration" => 0,
                "macro" => 1,
                "enum" => 2,
                "typedef" => 3,
                "variable" => 4,
                _ => 5,
            };
            (rank, !name.starts_with(prefix), locale_key(name))
        });
        Ok(out
            .into_iter()
            .take(LIMIT)
            .map(|(name, e)| json!({"name": name, "kind": e.kind, "detail": e.detail}))
            .collect())
    }
    /// Member completion: the fields of a struct type the SDK defines (ADC_HandleTypeDef → Instance, Init, …), read from
    /// the file that holds its typedef. Kept with the index.
    pub fn members(&self, family: &str, tools: &Tools, type_name: &str) -> R<Value> {
        if !is_name(type_name) {
            return Ok(json!([]));
        }
        let (_, root, index) = self.open(family, tools)?;
        let kept = || index.members.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(fields) = kept().get(type_name) {
            return Ok(fields.clone());
        }
        let mut fields = json!([]);
        for e in index.symbols.get(type_name).into_iter().flatten() {
            if e.kind != "typedef" && e.kind != "struct" {
                continue;
            }
            let found = struct_fields(&read_text(join(root, &index.files[e.file]))?, type_name);
            if !found.is_empty() {
                fields = found
                    .into_iter()
                    .map(|f| json!({"name": f.0, "type": f.1}))
                    .collect();
                break;
            }
        }
        kept().insert(type_name.into(), fields.clone());
        Ok(fields)
    }
    pub fn file(&self, family: &str, tools: &Tools, file: &str) -> R<Value> {
        let (layout, root, index) = self.open(family, tools)?;
        if !index.known.contains(file) {
            return Err("SDK 색인에 없는 파일입니다.".into());
        }
        let text = read_text(join(root, file))?;
        Ok(json!({"file": file, "sdk": layout.name(), "text": text}))
    }
    /// A path clangd reports inside the SDK (…/Drivers/…) as an indexed file name, or null.
    pub fn relative(&self, family: &str, tools: &Tools, absolute: &str) -> R<Value> {
        let layout = Layout::of(family)?;
        let root = self.root(&layout, tools)?;
        let plain = |p: &str| show(join("", p)).to_lowercase();
        let (whole, base) = (plain(absolute), plain(root));
        let inside = Path::new(&whole).strip_prefix(&base).is_ok();
        if !inside {
            return Ok(Value::Null);
        }
        let shown = show(join("", absolute));
        let relative = shown[shown.len() - (whole.len() - base.len())..]
            .trim_start_matches('\\')
            .replace('\\', "/");
        let index = self.index(family, &layout, root)?;
        Ok(if index.known.contains(&relative) {
            json!(relative)
        } else {
            Value::Null
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_ordered_as_locale_compare_orders_them() {
        let mut names = vec!["HAL_b", "hal_a", "HAL_A", "HAL1", "HAL_1"];
        names.sort_by_cached_key(|n| locale_key(n));
        assert_eq!(names, ["HAL_1", "hal_a", "HAL_A", "HAL_b", "HAL1"]);
    }
}
