//! The ARM build of a Renesas RA project (FPB-RA6E1): the FSP project files the app generates from the project's MCU
//! settings (what RASC / e² studio writes), the user's src/hal_entry.c and other sources, and the FSP sources the project
//! uses from the FSP tool folder.

use crate::files::{exists, names, write};
use crate::native_build::Source;
use crate::util::{core, field, join, list, show, R};
use regex_lite::Regex;
use serde_json::{json, Value};
use std::path::Path;

/// FSP drivers by the header the generated or user code includes.
pub const MODULES: [&str; 21] = [
    "r_ioport",
    "r_icu",
    "r_sci_uart",
    "r_gpt",
    "r_agt",
    "r_adc",
    "r_iic_master",
    "r_spi",
    "r_sci_spi",
    "r_iic_slave",
    "r_rtc",
    "r_wdt",
    "r_iwdt",
    "r_dmac",
    "r_dtc",
    "r_elc",
    "r_lpm",
    "r_flash_hp",
    "r_can",
    "r_usb_basic",
    "r_usb_pcdc",
];
pub fn fsp_ready(root: &str) -> bool {
    !root.is_empty() && exists(join(root, "ra/fsp/src/bsp/mcu/ra6e1/bsp_feature.h"))
}
/// The .c files of a folder (and below it), in the order of their names.
fn c_sources(folder: &Path, nested: bool) -> Vec<String> {
    let mut out = Vec::new();
    for name in names(folder) {
        let path = folder.join(&name);
        if path.is_dir() {
            if nested {
                out.extend(c_sources(&path, nested));
            }
        } else if name.ends_with(".c") {
            out.push(show(path));
        }
    }
    out
}

pub struct Prepared {
    pub cpu: Vec<String>,
    pub includes: Vec<String>,
    /// FSP and the generated files are not the user's code: their warnings would only fill the 빌드 panel.
    pub sdk_sources: Vec<String>,
    pub link_flags: Vec<String>,
}
/// Writes the generated FSP files into `directory` and says what is compiled and linked with them.
pub fn prepare_ra(project: &Value, fsp: &str, directory: &Path, user: &[&Source]) -> R<Prepared> {
    if !fsp_ready(fsp) {
        return Err(
            "개발 도구 설정에서 Renesas FSP 폴더를 선택하거나 필요한 도구 설치로 받으세요.".into(),
        );
    }
    let family = field(&project["mcu"], "family");
    let tables = core("ra_tables", json!([]))?;
    let info = &tables["RA_FAMILIES"][family];
    if info.is_null() {
        return Err(format!("{family}: 지원하지 않는 RA MCU입니다."));
    }
    let generated = core("ra_generate_files", json!([project["mcu"], true]))?;
    for (name, text) in generated.as_object().into_iter().flatten() {
        write(join(directory, name), text.as_str().unwrap_or(""))?;
    }
    let bsp = join(fsp, "ra/fsp/src/bsp");
    let mcu = bsp.join("mcu").join(field(info, "group").to_lowercase());
    let board = join(fsp, "ra/board/ra6e1_fpb");
    let includes = [
        directory.to_path_buf(),
        directory.join("src"),
        join(fsp, "ra/fsp/inc"),
        join(fsp, "ra/fsp/inc/api"),
        join(fsp, "ra/fsp/inc/instances"),
        join(&bsp, "mcu/all"),
        mcu.clone(),
        join(&bsp, "cmsis/Device/RENESAS/Include"),
        join(fsp, "Drivers/CMSIS/Include"),
        join(directory, "ra_cfg/fsp_cfg"),
        join(directory, "ra_cfg/fsp_cfg/bsp"),
        directory.join("ra_gen"),
        board.clone(),
    ]
    .map(|p| format!("-I{}", show(p)))
    .to_vec();
    // Every module the generated hal_data.h or a user source includes is compiled (an unused one costs nothing after
    // --gc-sections, a missing one is a link error the user cannot fix).
    let mut text = format!(
        "{}\n{}",
        field(&generated, "ra_gen/hal_data.h"),
        field(&generated, "ra_gen/common_data.h")
    );
    for f in user {
        text.push('\n');
        text.push_str(&f.text);
    }
    let used: Vec<&str> = MODULES
        .into_iter()
        .filter(|m| {
            // hal_data.h includes r_usb_pcdc_api.h: r_usb_pcdc has no header of its own name (feature 41).
            let header = if *m == "r_usb_pcdc" {
                "r_usb_pcdc_api"
            } else {
                m
            };
            *m == "r_ioport"
                || Regex::new(&format!(r#"#\s*include\s*["<]{header}\.h[">]"#))
                    .is_ok_and(|r| r.is_match(&text))
        })
        .collect();
    let mut sdk_sources = c_sources(&join(&bsp, "mcu/all"), false);
    sdk_sources.extend(c_sources(&board, false));
    let startup = join(&bsp, "cmsis/Device/RENESAS/Source");
    sdk_sources.extend(
        [
            startup.join("startup.c"),
            startup.join("system.c"),
            mcu.join("bsp_linker.c"),
        ]
        .map(show),
    );
    for module in &used {
        let folder = join(fsp, &format!("ra/fsp/src/{module}"));
        // An FSP folder installed before 1.52.0 has only the first seven drivers: say what to do instead of a
        // missing-file error.
        if !exists(&folder) {
            return Err(format!("FSP 모듈 {module}가 설치돼 있지 않습니다. 도구 → 개발 도구 설치에서 Renesas FSP를 다시 설치하세요."));
        }
        // The USB modules keep their sources in subfolders.
        sdk_sources.extend(c_sources(&folder, module.starts_with("r_usb_")));
    }
    // ra_gen/elc_data.c (g_elc_cfg) comes with the Event Link Controller stack (feature 36).
    for name in [
        "common_data.c",
        "hal_data.c",
        "main.c",
        "pin_data.c",
        "vector_data.c",
        "elc_data.c",
    ] {
        if name != "elc_data.c" || !field(&generated, "ra_gen/elc_data.c").is_empty() {
            sdk_sources.push(show(directory.join("ra_gen").join(name)));
        }
    }
    let script = directory.join("script");
    let mut link_flags = vec![
        format!("-T{}", show(script.join("fsp.ld"))),
        format!("-L{}", show(script)),
    ];
    link_flags.extend(
        [
            "-nostartfiles",
            "--specs=nano.specs",
            "--specs=nosys.specs",
            "-u",
            "_printf_float",
        ]
        .map(String::from),
    );
    Ok(Prepared {
        cpu: list(info, "cpu")
            .iter()
            .filter_map(Value::as_str)
            .map(Into::into)
            .collect(),
        includes,
        sdk_sources,
        link_flags,
    })
}
