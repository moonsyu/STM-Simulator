//! The page's settings of the versions before 1.64. Those ran in Electron, which kept `localStorage` in a LevelDB of the
//! user's profile; WebView2 has a storage of its own, so what is there is put into the new one, once.

use crate::files::write;
use crate::util::{join, R};
use rusty_leveldb::{LdbIterator, Options, DB};
use serde_json::{Map, Value};
use std::fs;
use std::path::{Path, PathBuf};

/// The page was opened from its file.
const ORIGIN: &[u8] = b"_file://\0";

fn marker(user_data: &Path) -> PathBuf {
    user_data.join("storage-moved")
}
/// What the page has to put into its storage; none when there was no older version or it has been done.
pub fn to_move(user_data: &Path) -> Option<Map<String, Value>> {
    let folder = join(user_data, "Local Storage/leveldb");
    if marker(user_data).exists() || !folder.is_dir() {
        return None;
    }
    read(&folder).ok()
}
/// The page has it.
pub fn moved(user_data: &Path) -> R<()> {
    write(marker(user_data), "1")
}

/// A text of Chromium's storage: a byte for its encoding (0: UTF-16, 1: Latin-1), then the characters.
fn text(bytes: &[u8]) -> Option<String> {
    let (kind, rest) = bytes.split_first()?;
    match kind {
        0 => {
            let units: Vec<u16> = rest
                .as_chunks::<2>()
                .0
                .iter()
                .map(|b| u16::from_le_bytes([b[0], b[1]]))
                .collect();
            Some(String::from_utf16_lossy(&units))
        }
        1 => Some(rest.iter().map(|b| *b as char).collect()),
        _ => None,
    }
}
fn read(folder: &Path) -> R<Map<String, Value>> {
    // Opening a LevelDB changes it: a copy is opened, and the older version's files stay as they are.
    let copy = std::env::temp_dir().join(format!("stm-storage-{}", crate::util::uuid()));
    let result = copy_of(folder, &copy).and_then(|()| entries(&copy));
    let _ = fs::remove_dir_all(&copy);
    result
}
fn copy_of(from: &Path, to: &Path) -> R<()> {
    let failed = |e: std::io::Error| e.to_string();
    fs::create_dir_all(to).map_err(failed)?;
    for entry in fs::read_dir(from).map_err(failed)?.flatten() {
        let name = entry.file_name();
        if name != "LOCK" && entry.path().is_file() {
            fs::copy(entry.path(), to.join(name)).map_err(failed)?;
        }
    }
    Ok(())
}
fn entries(folder: &Path) -> R<Map<String, Value>> {
    let options = Options {
        create_if_missing: false,
        ..Options::default()
    };
    let mut db = DB::open(folder, options).map_err(|e| e.to_string())?;
    let mut items = db.new_iter().map_err(|e| e.to_string())?;
    let mut out = Map::new();
    items.seek(ORIGIN);
    while let Some((key, value)) = items.current() {
        let Some(name) = key.strip_prefix(ORIGIN) else {
            break;
        };
        if let (Some(name), Some(value)) = (text(name), text(&value)) {
            out.insert(name, value.into());
        }
        if !items.advance() {
            break;
        }
    }
    Ok(out)
}
