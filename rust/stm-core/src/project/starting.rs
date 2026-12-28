//! New projects and the parts they start with.

use super::*;

/// The settings a new project of `family` starts with.
pub fn new_project_settings(family: &str) -> R<Value> {
    let mcu = crate::family::new_project_mcu(family)
        .ok_or_else(|| format!("지원하지 않는 MCU입니다: {family}"))?;
    let mut settings = json!({
        "family": mcu.family,
        "pins": {},
        "peripherals": {},
        "nvic": {},
        "timerClockHz": mcu.timer_clock_hz,
    });
    if mcu.couple_files {
        settings["coupleFiles"] = json!(true);
    }
    Ok(settings)
}
/// An example's console: USART2 on PA2 / PA3 (the ST-LINK virtual COM port, 115200 8N1) added to the settings unless
/// they already use USART2 or one of the two pins (`consoleUart` of mcu-config.js).
pub(crate) fn console_uart(mut mcu: Value) -> R<Value> {
    let asked = json!({
        "family": mcu["family"],
        "pins": {"PA2": mcu["pins"]["PA2"], "PA3": mcu["pins"]["PA3"]},
        "peripherals": Value::Object(mcu["peripherals"].as_object().into_iter().flatten()
            .map(|(id, p)| (id.clone(), if id == "USART2" { p.clone() } else { json!(true) })).collect()),
    });
    let Some(add) = crate::ioc::console_uart(&asked)? else {
        return Ok(mcu);
    };
    if let (Some(pins), Some(more)) = (mcu["pins"].as_object_mut(), add["pins"].as_object()) {
        for (pin, setting) in more {
            pins.insert(pin.clone(), setting.clone());
        }
    }
    let ordered: Map<String, Value> = add["order"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(|id| {
            let p = if id == "USART2" {
                add["usart"].clone()
            } else {
                mcu["peripherals"][id].clone()
            };
            (id.to_string(), p)
        })
        .collect();
    mcu["peripherals"] = Value::Object(ordered);
    Ok(mcu)
}
// The generator's own UART greeting is left out: the new project's main.c says hello once, with printf.
const GREETING: [&str; 1] = [r#"uint8_t message[] = "HAL ready\r\n";"#];
const GREETING_SENT: [&str; 4] = [
    "HAL_UART_Transmit(&huart2, message, sizeof(message) - 1, 100);",
    "HAL_UART_Transmit(&huart2, message, sizeof(message)- 1, 100);",
    "HAL_UART_Transmit(&huart2, message, sizeof(message) -1, 100);",
    "HAL_UART_Transmit(&huart2, message, sizeof(message)-1, 100);",
];
/// The text without its first line that is one of `lines` (after spaces and tabs, with its line end).
fn without_line(text: &str, lines: &[&str]) -> String {
    let mut out = String::with_capacity(text.len());
    let mut found = false;
    for line in text.split_inclusive('\n') {
        let is = !found
            && line.strip_suffix('\n').is_some_and(|l| {
                let l = l.strip_suffix('\r').unwrap_or(l);
                lines.contains(&l.trim_start_matches([' ', '\t']))
            });
        if is {
            found = true;
        } else {
            out.push_str(line);
        }
    }
    out
}
fn hidden_surfaces() -> Value {
    json!({"board": {"hidden": true}, "breadboard": {"hidden": true}})
}
fn hal_blank(mcu: Value) -> R<Value> {
    let generated = crate::pfiles::generate_hal(&mcu, false, false)?;
    let quiet = without_line(&without_line(&generated, &GREETING), &GREETING_SENT);
    let hello = quiet.replacen(
        "/* USER CODE BEGIN 2 */",
        "/* USER CODE BEGIN 2 */\n  printf(\"HAL ready\\n\");",
        1,
    );
    let code = crate::cformat::format_code(&hello, 4.0, None).0;
    Ok(
        json!({"format": FORMAT, "version": 2, "name": "새 회로", "components": [], "wires": [], "surfaces": hidden_surfaces(),
            "mcu": mcu, "firmware": {"mode": "hal", "files": []}, "code": code}),
    )
}
/// An empty project of an MCU family (the default family when none is given).
pub fn blank_project(family: Option<&Value>) -> R<Value> {
    // A Renesas RA board starts as e² studio's FSP template: the board's pins (LEDs, S1) and an empty hal_entry().
    if is_ra(family) {
        return Ok(
            json!({"format": FORMAT, "version": 2, "name": "새 회로", "components": [], "wires": [], "surfaces": hidden_surfaces(),
                "mcu": crate::raconfig::default_mcu(family)?, "firmware": {"mode": "fsp", "files": []}, "code": crate::ragen::hal_entry(false)}),
        );
    }
    // A new STM32 project prints on the UART (feature 44, 2026-11-12 user decision "기본값도 UART로"): USART2 on PA2 /
    // PA3 (the ST-LINK virtual COM port, 115200 8N1) is on, and the generated _write / _read carry printf / scanf.
    let family = match family {
        None | Some(Value::Null) => DEFAULT_FAMILY,
        Some(Value::String(f)) => f,
        Some(_) => return fail("new_project_mcu: family가 필요합니다."),
    };
    hal_blank(console_uart(new_project_settings(family)?)?)
}
/// What an example circuit starts from: without the UART console (an example sets its own pins) and with the main
/// board and the built-in breadboard shown.
pub fn example_project() -> R<Value> {
    // The same for every example, so it is made once.
    static START: std::sync::LazyLock<R<Value>> = std::sync::LazyLock::new(example_start);
    START.clone()
}
fn example_start() -> R<Value> {
    let mut mcu = crate::mcuconfig::default_mcu(DEFAULT_FAMILY)?;
    mcu["pins"] = json!({});
    let mut project = hal_blank(mcu)?;
    if let Some(o) = project.as_object_mut() {
        o.shift_remove("surfaces");
    }
    Ok(project)
}
/// An empty circuit on the start board (NUCLEO-F103RB); the board itself is added from the empty-circuit guide.
pub fn start_project() -> R<Value> {
    let start = board(Some(&json!(crate::boards::START_BOARD_ID))).ok_or(BROKEN)?;
    let mut project = blank_project(start.get("mcuFamily"))?;
    project["boardId"] = start["id"].clone();
    Ok(project)
}
/// An empty project of a board, with the board shown.
pub fn project_for_board(id: Option<&Value>) -> R<Value> {
    let default = json!(crate::boards::DEFAULT_BOARD_ID);
    let id = id.unwrap_or(&default);
    let Some(chosen) = board(Some(id)) else {
        return fail("지원하지 않는 보드입니다.");
    };
    let mut project = blank_project(chosen.get("mcuFamily"))?;
    project["boardId"] = id.clone();
    project["surfaces"] = json!({"board": {"hidden": false}, "breadboard": {"hidden": true}});
    Ok(project)
}
