//! The pieces of C the device Docs take from an example: the statements of one operation, the polling form of an example
//! that has a callback, the register-level setup and operations, and the GPIO calls moved to other pins
//! (`src/device-inline-example.js`, `device-gpio-remap.js`, `device-register-setup.js` and `device-baremetal.js` before
//! 1.63.82, feature 62).

use crate::cinline::inline_statements;
use crate::csedit::{mask_c, replace_identifiers};
use crate::csource::{c_functions_as_javascript, Function};
use crate::docs_regions::statements;
use crate::js_re;
use crate::jsre;
use crate::mcu::js_display;
use crate::raconfig::{js_round, truthy};
use regex_lite::Captures;
use serde_json::{json, Map, Value};
use std::collections::HashSet;

type R<T> = Result<T, String>;

pub(crate) fn text<'a>(v: &'a Value, key: &str) -> &'a str {
    v.get(key).and_then(Value::as_str).unwrap_or("")
}
/// The entries of `v[key]` when it is an object.
pub(crate) fn entries<'a>(
    v: &'a Value,
    key: &str,
) -> impl Iterator<Item = (&'a String, &'a Value)> {
    v.get(key).and_then(Value::as_object).into_iter().flatten()
}
pub(crate) fn function_of(pin: &Value) -> &str {
    text(pin, "function")
}
/// `Number(pin.slice(2))` of a pin name (`PA5` → 5).
pub(crate) fn line_of(pin: &str) -> u32 {
    pin.get(2..).and_then(|n| n.parse().ok()).unwrap_or(0)
}
/// `GPIOA` of `PA5`.
pub(crate) fn port_of(pin: &str) -> String {
    format!("GPIO{}", pin.get(1..2).unwrap_or(""))
}
/// The functions of a source, as the JavaScript found them.
pub(crate) fn functions(source: &str) -> R<Vec<Function>> {
    c_functions_as_javascript(source)
}
pub(crate) fn body_of<'a>(source: &'a str, f: &Function) -> &'a str {
    &source[f.open + 1..f.end - 1]
}
/// Whether `name (` is in a text: `\bname\s*\(`.
pub(crate) fn names_call(source: &str, name: &str) -> bool {
    !name.is_empty()
        && source.match_indices(name).any(|(at, _)| {
            !source[..at].chars().next_back().is_some_and(jsre::is_word)
                && jsre::trim_start(&source[at + name.len()..]).starts_with('(')
        })
}

// ---------- the statements of one operation ----------

/// A helper function of an example: its name and body.
type Helper<'a> = (&'a str, &'a str);
fn calls_api(source: &str, api: &str, helpers: &[Helper], seen: &HashSet<&str>) -> bool {
    let masked = mask_c(source);
    names_call(&masked, api)
        || helpers.iter().any(|(name, body)| {
            !seen.contains(name) && names_call(&masked, name) && {
                let mut next = seen.clone();
                next.insert(name);
                calls_api(body, api, helpers, &next)
            }
        })
}
/// Keeps the preparation leading to the chosen operation (buffers, command writes, waits), but not the remaining
/// unrelated operations of the demonstration loop.
pub fn select_operation(source: &str, api: &str, helpers: &[Helper]) -> String {
    if api == "all" {
        return source.to_string();
    }
    let chunks = statements(source);
    chunks
        .iter()
        .position(|s| calls_api(s, api, helpers, &HashSet::new()))
        .map(|at| chunks[..=at].concat())
        .unwrap_or_default()
}
/// The lines indented by their brace depth, from depth `base`.
pub fn indent_c(source: &str, base: i64) -> String {
    let mut depth = base;
    let lines: Vec<String> = source
        .split('\n')
        .map(|line| {
            let line = jsre::trim(line);
            let mask = mask_c(line);
            let leading = mask.bytes().take_while(|b| *b == b'}').count() as i64;
            let own = "    ".repeat(usize::try_from(depth - leading).unwrap_or(0));
            for b in mask.bytes() {
                depth += i64::from(b == b'{') - i64::from(b == b'}');
            }
            own + line
        })
        .collect();
    lines.join("\n")
}

const LOOP_START: &str = "/* USER CODE BEGIN 3 */";
js_re!(RECEIVE_IT, r"HAL_UART_Receive_IT\(([^;]+)\);");
js_re!(TRANSMIT_IT, r"HAL_UART_Transmit_IT\(([^;]+)\);");
js_re!(COMMENT, r"/\*[\s\S]*?\*/");
fn into_loop(code: &str, added: &str) -> String {
    code.replacen(LOOP_START, &format!("{LOOP_START}\n{added}"), 1)
}
/// Docs uses polling where the standalone demo required a callback: all the behaviour an example adds is in main,
/// the UART echo included.
pub fn main_only(sample: &mut Value) -> R<()> {
    let first = text(sample, "code").to_string();
    let mut code = first.clone();
    let is_callback = |f: &Function| f.name.ends_with("Callback");
    for cb in functions(&first)?.iter().filter(|f| is_callback(f)) {
        let body = body_of(&first, cb);
        if cb.name == "HAL_UART_RxCpltCallback" {
            let main = functions(&code)?
                .iter()
                .find(|f| f.name == "main")
                .map(|f| mask_c(body_of(&code, f)))
                .unwrap_or_default();
            if let Some(m) = RECEIVE_IT.captures(&main) {
                let args: Vec<&str> = m[1].split(',').map(jsre::trim).collect();
                let body = RECEIVE_IT.replace_all(body, "");
                let body = TRANSMIT_IT.replace_all(&body, "HAL_UART_Transmit(${1}, 100);");
                code = code
                    .replacen(&m[0], "", 1)
                    .replacen("HAL_Delay(10);", "", 1);
                let receive = format!(
                    "if (HAL_UART_Receive({}, 10) == HAL_OK) {{\n{}\n}}",
                    args.join(", "),
                    replace_identifiers(&body, &json!({"huart": format!("({})", args[0])}))
                );
                code = into_loop(&code, &receive);
            }
        } else if cb.name == "HAL_GPIO_EXTI_Callback"
            && !jsre::trim(&COMMENT.replace_all(body, "")).is_empty()
        {
            let mut poll = String::new();
            for (pin, config) in
                entries(&sample["mcu"], "pins").filter(|(_, p)| function_of(p) == "GPIO_EXTI")
            {
                let n = line_of(pin);
                let (prev, current) = (format!("docsPrevious{pin}"), format!("docsCurrent{pin}"));
                let edge = match text(config, "edge") {
                    "RISING" => format!("{current} == GPIO_PIN_SET"),
                    "FALLING" => format!("{current} == GPIO_PIN_RESET"),
                    _ => "1".to_string(),
                };
                let body = replace_identifiers(
                    &body.replacen("PIR EXTI motion=", "PIR GPIO motion=", 1),
                    &json!({"GPIO_Pin": format!("GPIO_PIN_{n}")}),
                );
                poll += &format!("static int {prev} = -1;\nint {current} = HAL_GPIO_ReadPin({}, GPIO_PIN_{n});\nif ({prev} >= 0 && {prev} != {current} && {edge}) {{\n{body}\n}}\n{prev} = {current};\n", port_of(pin));
            }
            code = into_loop(&code, &poll);
        }
    }
    for f in functions(&code)?.iter().rev().filter(|f| is_callback(f)) {
        code.replace_range(f.start..f.end, "");
    }
    sample["code"] = json!(code);
    Ok(())
}

/// The statements an example adds to main.
pub struct Statements {
    pub globals: String,
    pub init: String,
    pub step: String,
    pub preview: String,
}
js_re!(
    COMMENT_OR_LITERAL,
    r#"/\*[\s\S]*?\*/|//[^\n]*|"(?:\\[^\n\r\x{2028}\x{2029}]|[^"\\])*"|'(?:\\[^\n\r\x{2028}\x{2029}]|[^'\\])*'"#
);
js_re!(INCLUDE, r"(?m)^\s*#include[^\n]*\n");
js_re!(
    PROTOTYPE,
    r"(?m)^\s*(?:static\s+)?(?:void|int)\s+\w+\([^;]*\);\s*$"
);
js_re!(HANDLE, r"(?m)^\s*\w+_HandleTypeDef\s+\w+\s*;\s*$");
js_re!(INIT_CALL, r"\bMX_\w+_Init\s*\(\s*\)\s*;");
fn section(code: &str, n: u8) -> &str {
    let (begin, end) = (
        format!("/* USER CODE BEGIN {n} */"),
        format!("/* USER CODE END {n} */"),
    );
    code.split_once(&begin)
        .and_then(|(_, rest)| rest.split_once(&end))
        .map_or("", |(body, _)| body)
}
/// Helper functions of an example expanded into the statements that call them; `prefix` names what they declare.
pub(crate) fn expand(source: &str, helpers: &str, prefix: &str) -> R<String> {
    inline_statements(source, helpers, prefix).map_err(|refused| refused.message)
}
pub fn example_statements(sample: &Value, api: &str, prefix: &str) -> R<Statements> {
    let code = text(sample, "code");
    let all = functions(code)?;
    let helpers: Vec<&Function> = all
        .iter()
        .filter(|f| {
            !matches!(
                f.name.as_str(),
                "main"
                    | "SystemClock_Config"
                    | "Error_Handler"
                    | "__io_putchar"
                    | "_write"
                    | "_read"
            ) && !f.name.starts_with("MX_")
        })
        .collect();
    let named: Vec<Helper> = helpers
        .iter()
        .map(|f| (f.name.as_str(), body_of(code, f)))
        .collect();
    let empty = |t: &str| jsre::trim(t).is_empty();
    let step = select_operation(section(code, 3), api, &named);
    let init = if api != "all" && empty(&step) {
        select_operation(section(code, 2), api, &named)
    } else {
        section(code, 2).to_string()
    };
    // A GPIO reset in MX_GPIO_Init is setup, not the requested main operation. Blink recipes use TogglePin, so an
    // explicit WritePin demonstration is provided.
    if api == "HAL_GPIO_WritePin" && empty(&step) && empty(&init) {
        let pin = entries(&sample["mcu"], "pins")
            .find(|(_, c)| function_of(c) == "GPIO_Output")
            .map(|(pin, _)| pin)
            .ok_or("WritePin 예제에 사용할 GPIO 출력 핀이 없습니다.")?;
        let operation = format!(
            "HAL_GPIO_WritePin({}, GPIO_PIN_{}, GPIO_PIN_SET);",
            port_of(pin),
            line_of(pin)
        );
        return Ok(Statements {
            globals: String::new(),
            init: String::new(),
            step: operation.clone(),
            preview: operation,
        });
    }
    let mut globals = code.to_string();
    for f in all.iter().rev() {
        globals.replace_range(f.start..f.end, "");
    }
    let globals = COMMENT_OR_LITERAL.replace_all(&globals, |m: &Captures| {
        if m[0].starts_with('/') {
            String::new()
        } else {
            m[0].to_string()
        }
    });
    let globals = INCLUDE.replace_all(&globals, "");
    let globals = PROTOTYPE.replace_all(&globals, "");
    let globals = jsre::trim(&HANDLE.replace_all(&globals, "")).to_string();
    let definitions: Vec<&str> = helpers.iter().map(|f| &code[f.start..f.end]).collect();
    let definitions = definitions.join("\n");
    let expand = |t: &str| expand(&INIT_CALL.replace_all(t, ""), &definitions, prefix);
    let setup = if api != "all" && empty(&step) && empty(&init) {
        all.iter()
            .filter(|f| f.name != "main")
            .map(|f| body_of(code, f))
            .find(|body| names_call(body, api))
            .filter(|body| !body.is_empty())
            .unwrap_or(if api == "HAL_Init" { "HAL_Init();" } else { "" })
    } else {
        ""
    };
    let first = expand(if init.is_empty() { setup } else { &init })?;
    let (init, step) = (expand(&init)?, expand(&step)?);
    let shown: Vec<&str> = [globals.as_str(), &first, &step]
        .into_iter()
        .filter(|t| !empty(t))
        .collect();
    let preview = indent_c(&shown.join("\n"), 0);
    Ok(Statements {
        globals,
        init,
        step,
        preview,
    })
}

// ---------- GPIO calls on other pins ----------

js_re!(GPIO_CALL, r"\bHAL_GPIO_(WritePin|ReadPin|TogglePin)\s*\(");
js_re!(GPIO_PORT, r"^GPIO([A-H])$");
js_re!(GPIO_MASK_REST, r"GPIO_PIN_\d+|[()|\s]");
js_re!(GPIO_PIN, r"GPIO_PIN_(\d+)");
js_re!(PARENS, r"[()\s]");
/// A GPIO mask can span ports after allocation: one evaluation of the state argument is kept and every destination pin
/// is updated, combined masks included. `save` gives the text that stands for a rewritten call.
pub fn remap_gpio_calls(
    source: &str,
    pins: &Map<String, Value>,
    mut save: impl FnMut(String) -> String,
) -> R<String> {
    let masked = mask_c(source);
    let m = masked.as_bytes();
    let mut edits: Vec<(usize, usize, String)> = Vec::new();
    let (mut from, mut index) = (0usize, 0u32);
    while let Some(found) = GPIO_CALL.captures_at(&masked, from) {
        let whole = found.get(0).unwrap();
        let op = found[1].to_string();
        let mut args: Vec<&str> = Vec::new();
        let (mut start, mut depth, mut end) = (whole.end(), 1i32, whole.end());
        while end < m.len() {
            match m[end] {
                b'(' => depth += 1,
                b')' => depth -= 1,
                _ => {}
            }
            if (m[end] == b',' && depth == 1) || depth == 0 {
                args.push(jsre::trim(&source[start..end]));
                start = end + 1;
            }
            if depth == 0 {
                break;
            }
            end += 1;
        }
        from = (end + 1).min(m.len());
        let named = PARENS.replace_all(args.first().copied().unwrap_or(""), "");
        let mask = args.get(1).copied().unwrap_or("");
        let Some(port) = GPIO_PORT.captures(&named).map(|c| c[1].to_string()) else {
            continue;
        };
        let dynamic =
            !GPIO_MASK_REST.replace_all(mask, "").is_empty() || !mask.contains("GPIO_PIN_");
        let moved = |(old, next): (&String, &Value)| {
            old.starts_with(&format!("P{port}")) && next.as_str() != Some(old)
        };
        if dynamic && !pins.iter().any(moved) {
            continue;
        }
        if dynamic && op == "ReadPin" {
            return Err("동적 GPIO 입력 마스크는 고정 핀 예제로 바꾼 뒤 재배선하세요.".into());
        }
        let suffix = loop {
            let n = index;
            index += 1;
            let used = jsre::re(&format!(r"\bdocsGpio(?:State|Mask){n}\b"));
            if !used.is_match(&masked) {
                break n;
            }
        };
        let mask_name = format!("docsGpioMask{suffix}");
        let bits: Vec<u32> = if dynamic {
            (0..16).collect()
        } else {
            GPIO_PIN
                .captures_iter(mask)
                .map(|c| c[1].parse().unwrap_or(0))
                .collect()
        };
        // The destination pins of each port, in the order they came.
        let mut groups: Vec<(String, Vec<String>)> = Vec::new();
        for n in bits {
            let old = format!("P{port}{n}");
            let pin = pins.get(&old).and_then(Value::as_str).unwrap_or(&old);
            let key = port_of(pin);
            let mut target = format!("GPIO_PIN_{}", line_of(pin));
            if dynamic {
                target = format!("(({mask_name} & GPIO_PIN_{n}) ? {target} : 0)");
            }
            let at = groups
                .iter()
                .position(|(p, _)| *p == key)
                .unwrap_or_else(|| {
                    groups.push((key, Vec::new()));
                    groups.len() - 1
                });
            if !groups[at].1.contains(&target) {
                groups[at].1.push(target);
            }
        }
        let call = |port: &str, mask: &str, state: &str| {
            let state = if op == "WritePin" {
                format!(", {state}")
            } else {
                String::new()
            };
            format!("HAL_GPIO_{op}({port}, {mask}{state})")
        };
        let given = args.get(2).copied().unwrap_or("undefined");
        let result = if groups.len() == 1 && !dynamic {
            call(&groups[0].0, &groups[0].1.join(" | "), given)
        } else if op == "ReadPin" {
            let reads: Vec<String> = groups
                .iter()
                .map(|(p, mask)| call(p, &mask.join(" | "), ""))
                .collect();
            format!("({})", reads.join(" | "))
        } else {
            let state = format!("docsGpioState{suffix}");
            let writes: Vec<String> = groups
                .iter()
                .enumerate()
                .map(|(i, (p, mask))| {
                    let mask = mask.join(" | ");
                    if !dynamic {
                        return format!("{};", call(p, &mask, &state));
                    }
                    let own = format!("docsGpioPort{suffix}_{i}");
                    format!(
                        "uint32_t {own} = {mask};\nif ({own} != 0) {};",
                        call(p, &own, &state)
                    )
                })
                .collect();
            let mut out = "do {\n".to_string();
            if dynamic {
                out += &format!("uint32_t {mask_name} = {mask};\n");
            }
            if op == "WritePin" {
                out += &format!("GPIO_PinState {state} = {given};\n");
            }
            out + &writes.join("\n") + "\n} while (0)"
        };
        edits.push((whole.start(), (end + 1).min(source.len()), save(result)));
    }
    let mut out = source.to_string();
    for (start, end, text) in edits.iter().rev() {
        out.replace_range(*start..*end, text);
    }
    Ok(out)
}

// ---------- register-level code ----------

/// What the register-level examples call.
pub const REGISTER_HELPERS: &str = include_str!("../data/docs/register-helpers.c");
js_re!(IO, r"__IO\s+");
js_re!(HELPER_CALL, r"\bBM_\w+\s*\(");
/// Register-level code as it goes into main.c: its helpers expanded in place.
pub fn expand_registers(source: &str, prefix: &str) -> R<String> {
    let source = IO.replace_all(source, "volatile ");
    if !HELPER_CALL.is_match(&source) {
        return Ok(source.into_owned());
    }
    expand(
        &source,
        &IO.replace_all(REGISTER_HELPERS, "volatile "),
        prefix,
    )
}
/// Register-level code as the Docs panel shows it.
pub fn shown_registers(source: &str) -> R<String> {
    expand(
        &IO.replace_all(source, "volatile "),
        &IO.replace_all(REGISTER_HELPERS, "volatile "),
        "example_",
    )
}
fn on(v: &Value, key: &str) -> bool {
    v.get(key).is_some_and(truthy)
}
/// `${v[key] || other}`.
fn shown_or(v: &Value, key: &str, other: &str) -> String {
    if on(v, key) {
        js_display(v.get(key))
    } else {
        other.to_string()
    }
}
/// CMSIS statements that set up the clocks, pins and peripherals of a configuration (STM32F4).
pub fn register_setup(config: &Value) -> String {
    let mut lines = vec!["SystemCoreClockUpdate();".to_string()];
    for (pin, c) in entries(config, "pins") {
        let f = function_of(c);
        if f == "Reset" || f == "Reserved" {
            continue;
        }
        let (port, n) = (port_of(pin), line_of(pin));
        let mode = if f.starts_with("ADC") || f == "Analog" {
            3
        } else if f == "GPIO_Output" {
            1
        } else if f.starts_with("GPIO") {
            0
        } else {
            2
        };
        let af = match crate::periph::serial_function(f) {
            Some(serial) => crate::periph::serial_af(serial),
            None if f.starts_with("I2C") => 4,
            None if f.starts_with("SPI") => 5,
            None if f.starts_with("TIM") => {
                crate::periph::timer_af(f.split('_').next().unwrap_or(""))
            }
            None => 0,
        };
        let pull = ["NOPULL", "PULLUP", "PULLDOWN"]
            .iter()
            .position(|p| c.get("pull").is_some_and(|own| own == p))
            .map_or(-1, |i| i as i32);
        let two = n * 2;
        lines.push(format!(
            "RCC->AHB1ENR|=RCC_AHB1ENR_{port}EN;(void)RCC->AHB1ENR;"
        ));
        lines.push(format!(
            "{port}->MODER=({port}->MODER&~(3UL<<{two}))|({mode}UL<<{two});"
        ));
        lines.push(format!(
            "{port}->PUPDR=({port}->PUPDR&~(3UL<<{two}))|({pull}UL<<{two});"
        ));
        lines.push(format!("{port}->OSPEEDR|=3UL<<{two};"));
        lines.push(if f.starts_with("I2C") {
            format!("{port}->OTYPER|=1UL<<{n};")
        } else {
            format!("{port}->OTYPER&=~(1UL<<{n});")
        });
        if mode == 1 {
            let bit = n + if on(c, "initial") { 0 } else { 16 };
            lines.push(format!("{port}->BSRR=1UL<<{bit};"));
        }
        if mode == 2 {
            let (word, at) = (n >> 3, n % 8 * 4);
            lines.push(format!(
                "{port}->AFR[{word}]=({port}->AFR[{word}]&~(15UL<<{at}))|({af}UL<<{at});"
            ));
        }
    }
    for (id, s) in entries(config, "peripherals") {
        if !on(s, "enabled") {
            continue;
        }
        if id == "ADC1" {
            lines.push("RCC->APB2ENR|=RCC_APB2ENR_ADC1EN;(void)RCC->APB2ENR;ADC->CCR=(ADC->CCR&~ADC_CCR_ADCPRE)|ADC_CCR_ADCPRE_0;ADC1->CR1=0;ADC1->CR2=ADC_CR2_ADON;ADC1->SQR1=0;".into());
        }
        if id == "I2C1" {
            lines.push("RCC->APB1ENR|=RCC_APB1ENR_I2C1EN;(void)RCC->APB1ENR;I2C1->CR1=I2C_CR1_SWRST;I2C1->CR1=0;".into());
            lines.push("I2C1->CR2=BM_pclk(0)/1000000U;I2C1->CCR=BM_pclk(0)/200000U;I2C1->TRISE=BM_pclk(0)/1000000U+1U;I2C1->CR1=I2C_CR1_PE;".into());
        }
        if id == "SPI1" {
            let clock = shown_or(s, "clock", "1000000");
            lines.push(
                "RCC->APB2ENR|=RCC_APB2ENR_SPI1EN;(void)RCC->APB2ENR;SPI1->CR1=0;SPI1->CR2=0;"
                    .into(),
            );
            lines.push(format!("{{uint32_t div=0,clock=BM_pclk(1)/2;while(clock>{clock}U&&div<7){{clock/=2;div++;}}SPI1->CR1=SPI_CR1_MSTR|SPI_CR1_SSM|SPI_CR1_SSI|(div<<3)|SPI_CR1_SPE;}}"));
        }
        if crate::periph::is_serial(id) {
            let bus = if id == "USART1" || id == "USART6" {
                2
            } else {
                1
            };
            let baud = s.get("baud").and_then(Value::as_f64).unwrap_or(f64::NAN);
            let half = crate::mcu::js_number((baud / 2.0).floor());
            let (apb2, baud) = (u8::from(bus == 2), js_display(s.get("baud")));
            lines.push(format!("RCC->APB{bus}ENR|=RCC_APB{bus}ENR_{id}EN;(void)RCC->APB{bus}ENR;{id}->CR1=0;{id}->CR2=0;{id}->CR3=0;{id}->BRR=(BM_pclk({apb2})+{half}U)/{baud}U;{id}->CR1=USART_CR1_UE|USART_CR1_TE|USART_CR1_RE;"));
        }
        if matches!(id.as_str(), "TIM2" | "TIM3" | "TIM4" | "TIM5") {
            let (psc, arr) = (js_display(s.get("prescaler")), js_display(s.get("period")));
            lines.push(format!("RCC->APB1ENR|=RCC_APB1ENR_{id}EN;(void)RCC->APB1ENR;{id}->CR1=0;{id}->PSC={psc}U;{id}->ARR={arr}U;{id}->CNT=0;"));
            let channel = format!("{id}_CH");
            for (_, p) in entries(config, "pins") {
                let Some(n) = function_of(p).strip_prefix(&channel) else {
                    continue;
                };
                let n: u32 = n.parse().unwrap_or(1);
                let (word, at) = (if n <= 2 { 1 } else { 2 }, (n - 1) % 2 * 8);
                lines.push(format!("{id}->CCMR{word}=({id}->CCMR{word}&~(255UL<<{at}))|(104UL<<{at});{id}->CCR{n}={}U;{id}->CCER|=1UL<<{};", shown_or(s, "pulse", "0"), (n - 1) * 4));
            }
            lines.push(format!(
                "{id}->EGR=TIM_EGR_UG;{id}->CR1=TIM_CR1_CEN|TIM_CR1_ARPE;"
            ));
        }
    }
    lines.join("\n")
}
fn card(id: &str, name: &str, description: &str, code: String) -> Value {
    json!({"id": id, "name": name, "description": description, "code": code})
}
/// The register operations the Docs offer for a configuration: GPIO, peripherals and delays as direct register code.
pub fn register_cards(config: &Value, kind: &str, sample: &Value) -> Vec<Value> {
    let servo = kind == "servo" || kind.starts_with("ref_servo_");
    let mut cards = Vec::new();
    let pins: Vec<(&String, &Value)> = entries(config, "pins").collect();
    let with = |wanted: &dyn Fn(&str) -> bool| pins.iter().find(|(_, v)| wanted(function_of(v)));
    if let Some((pin, _)) = with(&|f| f.starts_with("GPIO")).or(pins.first()) {
        cards.push(card(
            "gpio-read",
            "GPIOx → IDR",
            &format!(
                "{pin}의 입력 레벨을 직접 읽습니다. 출력 핀도 실제 핀 상태를 읽을 수 있습니다."
            ),
            format!(
                "uint32_t value = ({}->IDR >> {}) & 1U;\nprintf(\"{pin} IDR=%lu\\n\", value);",
                port_of(pin),
                line_of(pin)
            ),
        ));
    }
    let output = with(&|f| f == "GPIO_Output").map(|(pin, _)| (port_of(pin), line_of(pin), *pin));
    if let Some((port, n, pin)) = &output {
        cards.push(card(
            "gpio-write",
            "GPIOx → BSRR",
            &format!("{pin}을 SET/RESET합니다. 다른 핀은 유지하는 원자적 비트 기록입니다."),
            format!(
                "{port}->BSRR = 1UL << {n};\nBM_delay(100);\n{port}->BSRR = 1UL << {};",
                n + 16
            ),
        ));
    }
    if let Some((pin, v)) = with(&|f| f.starts_with("ADC1_")) {
        let channel: u32 = function_of(v)
            .get(7..)
            .and_then(|n| n.parse().ok())
            .unwrap_or(0);
        cards.push(card(
            "adc-read",
            "ADC1 → SQR3 / CR2 / SR / DR",
            &format!("{pin} 채널을 단일 변환하고 12비트 값을 읽습니다. 타임아웃이면 오류를 출력합니다."),
            format!("ADC1->SQR3 = (ADC1->SQR3 & ~31UL) | {channel}U;\nADC1->SR &= ~ADC_SR_EOC;\nADC1->CR2 |= ADC_CR2_ADON;\nBM_delay(1);\nADC1->CR2 |= ADC_CR2_SWSTART;\nuint32_t timeout = 1000000U;\nwhile (!(ADC1->SR & ADC_SR_EOC) && timeout > 0U) timeout--;\nif (timeout > 0U) printf(\"ADC=%lu\\n\", ADC1->DR & 4095U);\nelse printf(\"ADC conversion timeout\\n\");"),
        ));
    }
    for (id, setting) in entries(config, "peripherals") {
        if !on(setting, "enabled") {
            continue;
        }
        if id.starts_with("TIM") {
            cards.push(card(
                "timer-counter",
                &format!("{id} → CNT"),
                "현재 카운터를 읽습니다. 클록·PSC·ARR는 이 장치의 초기화 값을 사용합니다.",
                format!("printf(\"{id} CNT=%lu\\n\", {id}->CNT);"),
            ));
            let own = format!("{id}_CH");
            if let Some((_, v)) = with(&|f| f.starts_with(&own)) {
                let channel = function_of(v).split("_CH").nth(1).unwrap_or("");
                let num = |v: Option<&Value>| v.and_then(Value::as_f64).unwrap_or(f64::NAN);
                let (width, description) = if servo {
                    let us = num(config.get("timerClockHz"))
                        / (num(setting.get("prescaler")) + 1.0)
                        * 0.0015;
                    (
                        crate::mcu::js_number(js_round(us)) + "U",
                        "서보 채널의 펄스 폭을 1.5 ms(중앙 위치)로 설정합니다.",
                    )
                } else {
                    (
                        format!("({id}->ARR + 1U) / 2U"),
                        "해당 PWM 채널을 예제 주기의 50% 듀티로 설정합니다.",
                    )
                };
                cards.push(card("timer-compare", &format!("{id} → CCR{channel}"), description, format!("{id}->CCR{channel} = {width};\nprintf(\"{id} CCR{channel}=%lu\\n\", {id}->CCR{channel});")));
            }
        }
        if id.starts_with("USART") || id.starts_with("UART") {
            cards.push(card("uart-byte", &format!("{id} → SR / DR"), "TXE를 확인한 뒤 문자 A 한 바이트를 전송합니다. 예제와 같은 보드레이트/배선을 사용합니다.", format!("uint32_t timeout = 1000000U;\nwhile (!({id}->SR & USART_SR_TXE) && timeout > 0U) timeout--;\nif (timeout > 0U) {id}->DR = 65U;\nelse printf(\"UART TX timeout\\n\");")));
        }
        if id == "SPI1" {
            let select = |high: bool| {
                output.as_ref().map_or(String::new(), |(port, n, _)| {
                    format!("{port}->BSRR=1UL<<{};", if high { *n } else { n + 16 })
                })
            };
            cards.push(card("spi-transfer", "SPI1 → DR 송수신", "CS를 선택하고 실제 8비트 전송을 수행합니다. TXE/RXNE와 BSY를 확인하고, 수신값 또는 타임아웃을 출력합니다. 0xFF는 버스 점검용이며 장치별 명령은 HAL 예제를 참고하세요.", format!("{}\nint received=BM_spi(0xFF);\nuint32_t timeout=1000000U;while((SPI1->SR&SPI_SR_BSY)&&--timeout){{}}\n{}\nprintf(\"SPI RX=%d timeout=%lu\\n\",received,timeout==0);", select(false), select(true))));
        }
        if id == "I2C1" {
            let address = sample
                .get("components")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .find(|p| on(p, "address"))
                .and_then(|p| p["address"].as_u64())
                .unwrap_or(match kind {
                    "ref_lcd_i2c_4" => 0x3e,
                    "ref_ads1115_10" => 0x48,
                    "ref_mcp4725_6" => 0x62,
                    "ref_ds3231_8" | "ref_ds3231_zs042_10" => 0x68,
                    "ref_urm09_i2c_4" => 0x11,
                    "ref_motor_driver_hat" => 0x40,
                    "ref_ov2640_camera" => 0x30,
                    _ => 0x50,
                });
            cards.push(card("i2c-transfer", "I2C1 → START / ADDR / DR / STOP", "주소 단계 ACK를 확인하고 1바이트를 수신합니다. STM32F4의 1바이트 수신 순서에 맞춰 ACK를 끄고 ADDR 해제 직후 STOP을 설정합니다. 슬레이브의 현재 포인터에서 읽으며 다바이트 센서 측정은 HAL 예제를 사용하세요.", format!("uint32_t acknowledged=BM_i2cWrite(0x{address:x},0,0);\nint received=acknowledged?BM_i2cReadByte(0x{address:x}):-1;\nprintf(\"I2C ACK=%lu byte=%d\\n\",acknowledged,received);")));
        }
    }
    cards
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn statements_keep_if_else_and_strings_whole() {
        assert_eq!(
            statements("a(); if (x) { b(); } else { c(); } d(\"; }\");"),
            ["a();", " if (x) { b(); } else { c(); }", " d(\"; }\");"]
        );
    }

    #[test]
    fn one_operation_comes_with_what_prepares_it() {
        let source =
            "prep(); HAL_SPI_Transmit(&h, b, 1, 10); HAL_Delay(5); HAL_SPI_Receive(&h, b, 1, 10);";
        assert_eq!(select_operation(source, "all", &[]), source);
        assert_eq!(
            select_operation(source, "HAL_SPI_Transmit", &[]),
            "prep(); HAL_SPI_Transmit(&h, b, 1, 10);"
        );
        assert_eq!(select_operation(source, "HAL_I2C_Master_Transmit", &[]), "");
    }

    #[test]
    fn lines_are_indented_by_their_braces() {
        assert_eq!(
            indent_c("if (x) {\ny();\n}", 1),
            "    if (x) {\n        y();\n    }"
        );
    }

    #[test]
    fn a_register_helper_is_written_out_where_it_is_called() {
        let shown = shown_registers("BM_delay(5);").unwrap();
        assert!(!shown.contains("BM_delay(5)"), "{shown}");
        assert!(shown.contains("while"), "{shown}");
    }
}
