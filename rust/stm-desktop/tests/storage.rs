//! The settings of an Electron version (1.63.82 wrote tests/fixtures/electron-storage) go to the new one.

mod common;
use common::Temp;
use std::path::Path;
use stm_desktop::legacy_storage::{moved, to_move};

#[test]
fn the_settings_of_an_electron_version_are_moved_once() {
    let profile = Temp::new("stm-profile");
    assert!(to_move(&profile).is_none(), "no older version");
    let (from, to) = (
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/electron-storage"),
        profile.join("Local Storage/leveldb"),
    );
    std::fs::create_dir_all(&to).unwrap();
    for file in std::fs::read_dir(from).unwrap().flatten() {
        std::fs::copy(file.path(), to.join(file.file_name())).unwrap();
    }
    let storage = to_move(&profile).unwrap();
    assert_eq!(storage["fixture.korean"], "가나다 — 회로");
    assert_eq!(storage["fixture.latin"], "plain äöü");
    assert_eq!(storage["fixture.empty"], "");
    let large: Vec<String> =
        serde_json::from_str(storage["fixture.large"].as_str().unwrap()).unwrap();
    assert_eq!((large.len(), large[2999].as_str()), (3000, "항목 2999"));
    assert!(
        !storage.contains_key("fixture.gone"),
        "a removed one stays removed"
    );
    assert_eq!(storage["stm32lab.simEngine"], "interpreter");
    moved(&profile).unwrap();
    assert!(to_move(&profile).is_none(), "only once");
}
