//! The page's files: the ones inside the program, or (a test profile only) the ones of a source folder, so a change of
//! the page is tested without building the program again.

use std::borrow::Cow;
use std::path::{Component, Path, PathBuf};
use tauri::utils::assets::{AssetKey, AssetsIter, CspHash};
use tauri::{Assets, Wry};

pub struct Folder(pub PathBuf);
impl Assets<Wry> for Folder {
    fn get(&self, key: &AssetKey) -> Option<Cow<'_, [u8]>> {
        let relative = Path::new(key.as_ref().trim_start_matches('/'));
        let plain = relative
            .components()
            .all(|c| matches!(c, Component::Normal(_)));
        let bytes = plain.then(|| std::fs::read(self.0.join(relative)).ok())??;
        Some(bytes.into())
    }
    fn iter(&self) -> Box<AssetsIter<'_>> {
        Box::new(std::iter::empty())
    }
    fn csp_hashes(&self, _: &AssetKey) -> Box<dyn Iterator<Item = CspHash<'_>> + '_> {
        Box::new(std::iter::empty())
    }
}
