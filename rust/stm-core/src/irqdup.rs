//! The handlers a project's sources define that CubeIDE writes too (`src/irq-duplicates.js` before the move;
//! feature 62 stage 6).
//!
//! CubeIDE writes the handler of every enabled NVIC line (and SysTick_Handler) into Core/Src/stm32xxxx_it.c. The
//! simulator builds a project's own handler instead of that one, so main.c may define USART2_IRQHandler and still
//! run — but the same main.c in a CubeIDE project fails to link ("multiple definition of `USART2_IRQHandler'").

use crate::cprep::eval_condition;
use crate::jsre::{self, is_space};
use serde_json::{json, Value};
use std::collections::HashMap;

fn is_word(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}
/// Comments and the contents of string / character literals blanked, keeping every UTF-16 unit in its place.
fn blanked(text: &[u16]) -> Vec<u16> {
    const NL: u16 = b'\n' as u16;
    const SPACE: u16 = b' ' as u16;
    let n = text.len();
    let at = |i: usize| text.get(i).copied();
    let mut out = Vec::with_capacity(n);
    let mut i = 0;
    while i < n {
        let (c, d) = (text[i], at(i + 1));
        if c == u16::from(b'/') && d == Some(u16::from(b'*')) {
            let end = (i + 2..n.saturating_sub(1))
                .find(|&k| text[k] == u16::from(b'*') && text[k + 1] == u16::from(b'/'));
            let stop = end.map_or(n, |e| e + 2);
            out.extend(
                text[i..stop]
                    .iter()
                    .map(|&u| if u == NL { NL } else { SPACE }),
            );
            i = stop;
        } else if c == u16::from(b'/') && d == Some(u16::from(b'/')) {
            let stop = (i..n).find(|&k| text[k] == NL).unwrap_or(n);
            out.extend(std::iter::repeat_n(SPACE, stop - i));
            i = stop;
        } else if c == u16::from(b'"') || c == u16::from(b'\'') {
            let mut j = i + 1;
            while j < n && text[j] != c && text[j] != NL {
                if text[j] == u16::from(b'\\') {
                    j += 1;
                }
                j += 1;
            }
            out.push(c);
            out.extend(std::iter::repeat_n(SPACE, (j.min(n)).saturating_sub(i + 1)));
            if at(j) == Some(c) {
                out.push(c);
                i = j + 1;
            } else {
                i = j;
            }
        } else {
            out.push(c);
            i += 1;
        }
    }
    out
}
struct Block {
    known: bool,
    live: bool,
    taken: bool,
}
/// `^[ \t]*#[ \t]*(if|ifdef|ifndef|elif|else|endif|define)\b(.*)$`.
fn directive(line: &str) -> Option<(&str, &str)> {
    let blank = |c: char| c == ' ' || c == '\t';
    let rest = line.trim_start_matches(blank).strip_prefix('#')?;
    let rest = rest.trim_start_matches(blank);
    let end = rest.find(|c: char| !is_word(c)).unwrap_or(rest.len());
    let (op, arg) = rest.split_at(end);
    let known = matches!(
        op,
        "if" | "ifdef" | "ifndef" | "elif" | "else" | "endif" | "define"
    );
    (known && !arg.contains(['\r', '\u{2028}', '\u{2029}'])).then_some((op, arg))
}
/// Whether a condition holds, when that can be told: it is 0 / 1 or uses only macros this file defines.
fn decide(op: &str, arg: &str, defs: &HashMap<String, String>) -> Option<bool> {
    if op != "if" {
        return defs.contains_key(jsre::trim(arg)).then_some(op == "ifdef");
    }
    // Every run of word characters that starts at a letter or _ (as /[A-Za-z_]\w*/g finds them).
    let chars: Vec<char> = arg.chars().collect();
    let mut k = 0;
    while k < chars.len() {
        if chars[k].is_ascii_alphabetic() || chars[k] == '_' {
            let start = k;
            while k < chars.len() && is_word(chars[k]) {
                k += 1;
            }
            let name: String = chars[start..k].iter().collect();
            if name != "defined" && !defs.contains_key(&name) {
                return None;
            }
        } else {
            k += 1;
        }
    }
    eval_condition(arg, defs).ok()
}
/// The text with comments and literals blanked and the lines of a conditional block that is off emptied; a line with
/// a directive is emptied too. A condition that depends on other headers is taken as on.
pub fn live_text(text: &str) -> String {
    let units: Vec<u16> = text.encode_utf16().collect();
    let out = String::from_utf16_lossy(&blanked(&units));
    let mut stack: Vec<Block> = Vec::new();
    let mut defs: HashMap<String, String> = HashMap::new();
    let mut lines = Vec::new();
    for line in out.split('\n') {
        let on = stack.iter().all(|s| s.live);
        let Some((op, arg)) = directive(line) else {
            lines.push(if on { line } else { "" });
            continue;
        };
        lines.push("");
        match op {
            "define" => {
                // `^\s*(\w+)(?!\()\s*(.*)$`: a name right before a parenthesis gives up its last character.
                let rest = arg.trim_start_matches(is_space);
                let mut end = rest.find(|c: char| !is_word(c)).unwrap_or(rest.len());
                if rest[end..].starts_with('(') {
                    end = end.saturating_sub(1);
                }
                if end > 0 && on {
                    defs.insert(
                        rest[..end].to_string(),
                        jsre::trim(&rest[end..]).to_string(),
                    );
                }
            }
            "if" | "ifdef" | "ifndef" => {
                let yes = if on {
                    decide(op, arg, &defs)
                } else {
                    Some(false)
                };
                stack.push(Block {
                    known: yes.is_some(),
                    live: yes != Some(false),
                    taken: yes == Some(true),
                });
            }
            "endif" => {
                stack.pop();
            }
            _ => {
                let count = stack.len();
                if count == 0 {
                    continue;
                }
                let outer = stack[..count - 1].iter().all(|s| s.live);
                let top = &stack[count - 1];
                if !top.known {
                    stack[count - 1].live = true;
                } else if op == "else" {
                    let top = &mut stack[count - 1];
                    top.live = !top.taken;
                    top.taken = true;
                } else {
                    let yes = if top.taken || !outer {
                        Some(false)
                    } else {
                        decide("if", arg, &defs)
                    };
                    let top = &mut stack[count - 1];
                    match yes {
                        None => {
                            top.known = false;
                            top.live = true;
                        }
                        Some(yes) => {
                            top.live = yes;
                            top.taken = top.taken || yes;
                        }
                    }
                }
            }
        }
    }
    lines.join("\n")
}

/// The HAL callback that takes the work of a handler, for the notice.
pub fn hal_callback_for(name: &str) -> &'static str {
    if name == "SysTick_Handler" {
        return "it.c SysTick_Handler의 USER CODE BEGIN SysTick_IRQn 1 구역(또는 HAL_GetTick()으로 주기 확인)";
    }
    let id = name.strip_suffix("_IRQHandler").unwrap_or(name);
    let b = id.as_bytes();
    let digit = |i: usize| b.get(i).is_some_and(u8::is_ascii_digit);
    let after = |prefix: &str| id.starts_with(prefix) && digit(prefix.len());
    if after("TIM") {
        "HAL_TIM_PeriodElapsedCallback() (입력 캡처는 HAL_TIM_IC_CaptureCallback())"
    } else if after("USART") || after("UART") {
        "HAL_UART_RxCpltCallback() / HAL_UART_TxCpltCallback()"
    } else if id.starts_with("EXTI") {
        "HAL_GPIO_EXTI_Callback()"
    } else if id.starts_with("ADC") {
        "HAL_ADC_ConvCpltCallback()"
    } else if after("I2C") && id[4..].starts_with("_EV") {
        "HAL_I2C_MasterTxCpltCallback() / HAL_I2C_MasterRxCpltCallback()"
    } else if after("I2C") && id[4..].starts_with("_ER") {
        "HAL_I2C_ErrorCallback()"
    } else if after("SPI") {
        "HAL_SPI_TxRxCpltCallback()"
    } else if after("DMA")
        && ["_Stream", "_Channel"]
            .iter()
            .any(|kind| id[4..].starts_with(kind) && digit(4 + kind.len()))
    {
        "DMA를 쓰는 주변장치의 완료 콜백(HAL_UART_RxCpltCallback(), HAL_ADC_ConvCpltCallback() 등)"
    } else {
        match id {
            "DCMI" => "HAL_DCMI_FrameEventCallback()",
            "SDIO" => "HAL_SD_RxCpltCallback() / HAL_SD_TxCpltCallback()",
            "RTC_Alarm" => "HAL_RTC_AlarmAEventCallback()",
            "RTC_WKUP" => "HAL_RTCEx_WakeUpTimerEventCallback()",
            "RTC" => "HAL_RTCEx_RTCEventCallback()",
            "WWDG" => "HAL_WWDG_EarlyWakeupCallback()",
            _ => "HAL 콜백",
        }
    }
}
fn ends_with_no_case(name: &str, suffix: &str) -> bool {
    name.len() >= suffix.len()
        && name.is_char_boundary(name.len() - suffix.len())
        && name[name.len() - suffix.len()..].eq_ignore_ascii_case(suffix)
}
/// `[{name, file, line, itFile, callback}]`: handlers in the sources `[{name, text}]` that CubeIDE also writes into
/// it.c for the configuration `mcu`. A handler in the form the generator writes it (its CubeMX USER CODE sections)
/// is left alone, as is an imported it.c.
pub fn duplicates(mcu: &Value, files: &[Value]) -> Vec<Value> {
    let family = mcu.get("family").and_then(Value::as_str).unwrap_or("");
    let it_file = format!("{}_it.c", crate::buildenv::prefix_of(family));
    let mut names = vec![("SysTick_Handler".to_string(), "SysTick_IRQn".to_string())];
    for h in crate::csedit::irq_handlers(mcu) {
        let text = |key: &str| h.get(key).and_then(Value::as_str).unwrap_or("").to_string();
        names.push((text("name"), text("irq")));
    }
    let (mut out, mut seen) = (Vec::new(), Vec::<&str>::new());
    for f in files {
        let file = f.get("name").and_then(Value::as_str).unwrap_or("");
        if ends_with_no_case(file, "_it.c") || !ends_with_no_case(file, ".c") {
            continue;
        }
        let raw = f.get("text").and_then(Value::as_str).unwrap_or("");
        let text = live_text(raw);
        let raw_units: Vec<u16> = raw.encode_utf16().collect();
        for (name, irq) in &names {
            if seen.contains(&name.as_str()) {
                continue;
            }
            let defined = jsre::re(&format!(r"\b{name}\s*\(\s*(?:void)?\s*\)\s*\{{"));
            let Some(m) = defined.find(&text) else {
                continue;
            };
            // The place is one of the blanked text, read in the text as written (as the code before the move did).
            let from = text[..m.end()].encode_utf16().count().min(raw_units.len());
            let after = String::from_utf16_lossy(&raw_units[from..raw_units.len().min(from + 120)]);
            let generated = jsre::re(&format!(r"^\s*/\*\s*USER CODE BEGIN {irq} 0\s*\*/"));
            if generated.is_match(&after) {
                continue;
            }
            seen.push(name);
            out.push(json!({
                "name": name,
                "file": file,
                "line": text[..m.start()].matches('\n').count() + 1,
                "itFile": it_file,
                "callback": hal_callback_for(name),
            }));
        }
    }
    out
}
/// The notice of one duplicate.
pub fn message(d: &Value) -> String {
    let text = |key: &str| crate::jsval::js_display(d.get(key));
    let name = text("name");
    format!(
        "{} {}행 {name}(): 시뮬레이터에서는 동작하지만 CubeIDE는 같은 핸들러를 Core/Src/{}에 만들어 \"multiple definition\" 링크 오류가 납니다. {name}()는 지우고 {}에 처리를 쓰세요.",
        text("file"),
        text("line"),
        text("itFile"),
        text("callback")
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn comments_literals_and_blocks_that_are_off_are_blanked() {
        let text = "a /* x\ny */ b // c\n\"s//\" 'q'\n#define SIM 0\n#if SIM == 1\noff\n#else\non\n#endif\n#if OTHER\nkept\n#endif\n#if 0\ngone\n#endif";
        assert_eq!(
            live_text(text),
            "a     \n     b     \n\"   \" ' '\n\n\n\n\non\n\n\nkept\n\n\n\n"
        );
    }
    #[test]
    fn a_callback_is_named_for_each_kind_of_handler() {
        for (name, part) in [
            ("TIM2_IRQHandler", "PeriodElapsed"),
            ("TIM6_DAC_IRQHandler", "PeriodElapsed"),
            ("USART2_IRQHandler", "UART_RxCplt"),
            ("EXTI15_10_IRQHandler", "GPIO_EXTI"),
            ("I2C1_ER_IRQHandler", "I2C_Error"),
            ("DMA1_Stream5_IRQHandler", "DMA를"),
            ("RTC_Alarm_IRQHandler", "AlarmA"),
            ("SysTick_Handler", "SysTick_IRQn 1"),
            ("OTG_FS_IRQHandler", "HAL 콜백"),
        ] {
            assert!(hal_callback_for(name).contains(part), "{name}");
        }
    }
    #[test]
    fn a_handler_of_the_source_is_found_with_its_line() {
        let files = [
            json!({"name": "main.c", "text": "int a;\n/* void SysTick_Handler(void) { } */\nvoid SysTick_Handler(void)\n{\n}\n"}),
        ];
        let found = duplicates(&json!({"family": "stm32f446"}), &files);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0]["line"], 3);
        assert_eq!(found[0]["itFile"], "stm32f4xx_it.c");
        let generated = [
            json!({"name": "main.c", "text": "void SysTick_Handler(void)\n{\n  /* USER CODE BEGIN SysTick_IRQn 0 */\n}\n"}),
        ];
        assert!(duplicates(&json!({"family": "stm32f446"}), &generated).is_empty());
    }
}
