//! The file operations the save of a project folder goes through, so a test can make one of them fail, and the plain
//! helpers the other modules share.

use crate::util::{sha256, R};
use std::fs;
use std::io::{ErrorKind, Write};
use std::path::Path;

/// The steps of a save that may fail while it is under way.
pub trait Disk {
    fn rename(&self, from: &Path, to: &Path) -> R<()> {
        fs::rename(from, to).map_err(|e| e.to_string())
    }
    fn unlink(&self, path: &Path) -> R<()> {
        fs::remove_file(path).map_err(|e| e.to_string())
    }
    /// A new file, on the disk before this returns.
    fn write_new(&self, path: &Path, data: &[u8]) -> R<()> {
        let write = || {
            let mut file = fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(path)?;
            file.write_all(data)?;
            file.sync_all()
        };
        write().map_err(|e: std::io::Error| e.to_string())
    }
}
/// The disk itself.
pub struct RealDisk;
impl Disk for RealDisk {}

pub fn exists(path: impl AsRef<Path>) -> bool {
    path.as_ref().exists()
}
pub fn is_file(path: impl AsRef<Path>) -> bool {
    path.as_ref().is_file()
}
/// The bytes of a plain file, or none when there is no such file. A link or a folder is refused with `message`.
pub fn read_plain(path: &Path, message: &str) -> R<Option<Vec<u8>>> {
    let meta = match fs::symlink_metadata(path) {
        Ok(meta) => meta,
        Err(e) if missing(&e) => return Ok(None),
        Err(e) => return Err(e.to_string()),
    };
    if !meta.is_file() {
        return Err(message.to_string());
    }
    fs::read(path).map(Some).map_err(|e| e.to_string())
}
/// Whether an error says that the file, or a folder on the way to it, is not there.
pub fn missing(error: &std::io::Error) -> bool {
    matches!(error.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory)
}
pub fn hash_of(path: &Path, message: &str) -> R<Option<String>> {
    Ok(read_plain(path, message)?.map(sha256))
}
/// The names in a folder; none when it cannot be read.
pub fn names(folder: impl AsRef<Path>) -> Vec<String> {
    let mut out: Vec<String> = fs::read_dir(folder)
        .map(|entries| {
            entries
                .flatten()
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default();
    out.sort();
    out
}
pub fn folders(folder: impl AsRef<Path>) -> Vec<String> {
    let folder = folder.as_ref();
    names(folder)
        .into_iter()
        .filter(|name| folder.join(name).is_dir())
        .collect()
}
pub fn write(path: impl AsRef<Path>, data: impl AsRef<[u8]>) -> R<()> {
    let path = path.as_ref();
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    fs::write(path, data).map_err(|e| e.to_string())
}
pub fn read_text(path: impl AsRef<Path>) -> R<String> {
    fs::read(path)
        .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
        .map_err(|e| e.to_string())
}
pub fn remove(path: impl AsRef<Path>) -> R<()> {
    let path = path.as_ref();
    let result = match fs::symlink_metadata(path) {
        Ok(meta) if meta.is_dir() => fs::remove_dir_all(path),
        Ok(_) => fs::remove_file(path),
        Err(e) if missing(&e) => return Ok(()),
        Err(e) => Err(e),
    };
    result.map_err(|e| e.to_string())
}
