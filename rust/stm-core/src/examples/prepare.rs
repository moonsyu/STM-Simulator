//! What an example goes through before it opens as a project: its source laid out one statement per line, the UART
//! console, and its init code divided into files per peripheral (`src/hal-examples.js` before 1.63.81, feature 62).

use super::text;
use crate::couple::{add_console, couple_example, ConsolePieces};
use crate::csource::c_functions_as_javascript;
use crate::js_re;
use crate::mcuconfig::{default_mcu, validate_mcu};
use crate::pfiles::{generate_hal, generated_sources, peripheral_files};
use crate::raconfig::truthy;
use serde_json::{json, Value};

/// `expandC`: the text as the app's formatter leaves it.
pub fn expand(source: &str) -> String {
    crate::cformat::format_code(source, 4.0, None).0
}
js_re!(C_FILE, r"(?i)\.(c|h)$");
pub(crate) fn files_mut(p: &mut Value) -> impl Iterator<Item = &mut Value> {
    p.get_mut("firmware")
        .and_then(|f| f.get_mut("files"))
        .and_then(Value::as_array_mut)
        .into_iter()
        .flatten()
}
/// Example sources are composed from compact snippets; one statement per line makes them readable. Helper functions,
/// globals and #includes go into USER CODE sections (0 / 4, PV, Includes), so regenerating main.c from the Pinout or an
/// .ioc keeps them.
pub fn tidy(p: &mut Value) {
    let mut code = expand(text(p, "code"));
    // A configuration the generator cannot write: the example keeps its layout.
    if let Ok(generated) = generate_hal(&p["mcu"], false, false) {
        let generated = expand(&generated);
        code = crate::regen::adopt_outside_code(&code, &[&generated, &generated]).0;
    }
    p["code"] = json!(code);
    for file in files_mut(p) {
        if C_FILE.is_match(text(file, "name")) {
            file["text"] = json!(expand(text(file, "text")));
        }
    }
}
fn is_hal(p: &Value) -> bool {
    p["firmware"]["mode"] == "hal" && p.get("mcu").is_some_and(truthy)
}
/// Whether the sources of a project compile in the built-in interpreter.
fn compiles(p: &Value) -> bool {
    let own = p["firmware"]["files"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    let made = generated_sources(p)
        .into_iter()
        .map(|(name, text)| json!({"name": name, "text": text}));
    let files: Vec<Value> = own.into_iter().chain(made).collect();
    crate::chal::compile_hal(text(p, "code"), &files, text(&p["mcu"], "family")).is_ok()
}
js_re!(GPIO_END, r"(?m)^[ \t]*/\* USER CODE BEGIN GPIO_Init 2 \*/");
/// An example opened as a project prints on the UART (feature 44): USART2 on PA2 / PA3 (the ST-LINK virtual COM port) is
/// turned on when the example leaves it and both pins free, and the code for it is added to main.c — the handle,
/// MX_USART2_UART_Init with its two pins, the call before USER CODE 2, and _write / _read in place of the ITM
/// __io_putchar. The pieces come from the generator, but the example's code is not regenerated: several examples set up a
/// peripheral by hand beyond what the Pinout stores. An example that uses USART2 or one of the pins for something else
/// keeps its code (printf on SWV ITM port 0), and so do the recipes device Docs merge into a project: their pins are the
/// device's.
pub fn with_console(p: &Value) -> Option<Value> {
    let has = |list: &str, key: &str| p["mcu"][list].get(key).is_some_and(truthy);
    if !is_hal(p) || has("peripherals", "USART2") || has("pins", "PA2") || has("pins", "PA3") {
        return None;
    }
    let mcu = validate_mcu(&crate::project::console_uart(p["mcu"].clone()).ok()?).ok()?;
    // What the generator writes for USART2 alone: its pins (in MX_GPIO_Init), its init and the stdio functions.
    let mut alone = default_mcu(text(&mcu, "family")).ok()?;
    alone["timerClockHz"] = mcu["timerClockHz"].clone();
    alone["pins"] = json!({"PA2": mcu["pins"]["PA2"], "PA3": mcu["pins"]["PA3"]});
    alone["peripherals"] = json!({"USART2": mcu["peripherals"]["USART2"]});
    alone["nvic"] = json!({});
    let only = expand(&generate_hal(&alone, false, false).ok()?);
    let parts = c_functions_as_javascript(&only).ok()?;
    let part = |name: &str| parts.iter().find(|f| f.name == name);
    let whole = |name: &str| part(name).map(|f| &only[f.start..f.end]);
    let gpio = part("MX_GPIO_Init").map(|f| &only[f.open + 1..f.end - 1])?;
    let gpio = crate::jsre::trim_end(gpio.trim_start_matches('\n'));
    // Feature 51: with per-peripheral files usart.c and gpio.c hold the init code (the generator writes them from these
    // settings) and main.c includes usart.h.
    let coupled = mcu.get("coupleFiles").is_some_and(truthy);
    let init = whole("MX_USART2_UART_Init")?.replacen("{\n", &format!("{{\n{gpio}\n"), 1);
    let init = init.strip_prefix("static ").unwrap_or(&init);
    let pieces = ConsolePieces {
        setup: (!coupled).then_some(init),
        write: whole("_write")?,
        read: whole("_read")?,
    };
    let code = add_console(text(p, "code"), &pieces)?;
    let mut next = p.clone();
    next["code"] = json!(code);
    next["mcu"] = mcu;
    // A gpio.c the example keeps with its own body does not have the console pins: they are set up at its end.
    for f in files_mut(&mut next) {
        let own = text(f, "name").rsplit('/').next() == Some("gpio.c");
        if coupled && f["origin"] == "gen" && own {
            let body = text(f, "text");
            let at = GPIO_END.find(body)?.start();
            f["text"] = json!(format!(
                "{}  {{\n{gpio}\n  }}\n{}",
                &body[..at],
                &body[at..]
            ));
        }
    }
    compiles(&next).then_some(next)
}
/// Feature 51: an example opens with "주변장치별 .c/.h로 생성" on and its code already divided — the MX_*_Init functions and
/// handles the pairs of its Pinout settings define leave main.c for gpio.c, i2c.c …. A pair whose init the example wrote
/// by hand is stored in the project with that body (an edited generated file). None: an example that cannot be divided
/// safely, or does not build divided, stays as one file with the option off.
pub fn divided(p: &Value) -> Option<Value> {
    if !is_hal(p) || p["mcu"].get("coupleFiles").is_some_and(truthy) {
        return None;
    }
    let mut next = p.clone();
    next["mcu"]["coupleFiles"] = json!(true);
    let pairs = peripheral_files(&validate_mcu(&next["mcu"]).ok()?, false, false).ok()?;
    let out = couple_example(text(p, "code"), &pairs)?;
    let mut files = p["firmware"]["files"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    for (name, body) in &out.files {
        let (_, base) = pairs.iter().find(|(own, _)| own == name)?;
        files.push(json!({"name": format!("Core/Src/{name}"), "text": body, "origin": "gen", "base": base}));
    }
    next["code"] = json!(out.main);
    next["firmware"]["files"] = Value::Array(files);
    compiles(&next).then_some(next)
}
