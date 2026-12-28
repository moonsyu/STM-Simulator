//! A folder of its own for a test, gone when the test ends.
#![allow(dead_code)]

use std::path::{Path, PathBuf};

pub struct Temp(PathBuf);
impl Temp {
    pub fn new(name: &str) -> Temp {
        let folder = std::env::temp_dir().join(format!("{name}-{}", stm_desktop::util::uuid()));
        std::fs::create_dir_all(&folder).unwrap();
        Temp(folder)
    }
}
impl std::ops::Deref for Temp {
    type Target = Path;
    fn deref(&self) -> &Path {
        &self.0
    }
}
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
pub fn text(path: impl AsRef<Path>) -> String {
    std::fs::read_to_string(path).unwrap()
}
pub fn refused<T: std::fmt::Debug>(result: Result<T, String>, part: &str) {
    let error = result.unwrap_err();
    assert!(error.contains(part), "{error} (expected: {part})");
}
