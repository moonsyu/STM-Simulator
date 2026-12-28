//! The desktop side of STM-Simulator without its window (feature 59): what `desktop/*.cjs` did in Electron's main
//! process. The app (`rust/app`) calls it from Tauri commands, the tests through `stm-desktop-rpc`.

pub mod clangd;
pub mod commands;
pub mod diagnostics;
pub mod files;
pub mod firmware_import;
pub mod gdb_mi;
pub mod installer;
pub mod jlink;
pub mod legacy_storage;
pub mod line;
pub mod native_build;
pub mod native_ide;
pub mod objects;
pub mod process;
pub mod projects;
pub mod ra_build;
pub mod sdk_index;
pub mod stlink;
pub mod transaction;
pub mod updater;
pub mod util;
pub mod workspace;
