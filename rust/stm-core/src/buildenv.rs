//! The code an STM32 ARM build adds to the project's sources (CubeIDE keeps it in Core/Src): interrupt handlers
//! (stm32xxxx_it.c), newlib system calls (syscalls.c) and the heap (sysmem.c). The build compiles them as one file,
//! __stm_environment.c; the editor shows the same text split into CubeIDE's files, read only.
//!
//! Moved here from `src/build-environment.js` (feature 62).

use crate::csedit::irq_handlers;
use crate::explorer::{cube_header, hal_msp, it_header};
use crate::jsre::{is_space, is_word, trim};
use crate::mcu::{js_display, F1};
use crate::periph::{is_serial, is_timer, js_truthy, serial_handle};
use serde_json::{json, Value};

pub fn prefix_of(family: &str) -> &'static str {
    if family == F1 {
        "stm32f1xx"
    } else {
        "stm32f4xx"
    }
}
pub fn startup_of(family: &str) -> &'static str {
    if family == F1 {
        "startup_stm32f103xb.s"
    } else {
        "startup_stm32f446xx.s"
    }
}
/// The HAL modules the ARM build compiles from the SDK (CubeIDE's Drivers/<HAL>/Src).
pub fn hal_modules() -> Value {
    json!({
        "STM32F446RE": ["hal", "hal_rcc", "hal_rcc_ex", "hal_gpio", "hal_cortex", "hal_pwr", "hal_pwr_ex", "hal_flash", "hal_flash_ex", "hal_dma", "hal_dma_ex", "hal_can", "hal_i2s", "hal_i2s_ex", "hal_uart", "hal_usart", "hal_adc", "hal_adc_ex", "hal_i2c", "hal_spi", "hal_tim", "hal_tim_ex", "hal_dcmi", "hal_dcmi_ex", "hal_sd", "ll_sdmmc", "hal_iwdg", "hal_wwdg", "hal_rtc", "hal_rtc_ex", "hal_dac", "hal_dac_ex", "hal_crc"],
        "STM32F103RB": ["hal", "hal_rcc", "hal_rcc_ex", "hal_gpio", "hal_gpio_ex", "hal_cortex", "hal_pwr", "hal_flash", "hal_flash_ex", "hal_dma", "hal_can", "hal_uart", "hal_usart", "hal_adc", "hal_adc_ex", "hal_i2c", "hal_spi", "hal_tim", "hal_tim_ex", "hal_iwdg", "hal_wwdg", "hal_rtc", "hal_rtc_ex", "hal_crc"],
    })
}
/// The linker script's file name as CubeIDE names it, and the memory of the part.
fn linker(family: &str) -> (&'static str, &'static str, &'static str) {
    if family == F1 {
        ("STM32F103RBTX_FLASH.ld", "128K", "20K")
    } else {
        ("STM32F446RETX_FLASH.ld", "512K", "128K")
    }
}
pub fn linker_name(family: &str) -> &'static str {
    linker(family).0
}
/// The linker script the ARM build uses unless the project has its own .ld file.
pub fn linker_script(family: &str) -> String {
    let (_, flash, ram) = linker(family);
    format!(
        "ENTRY(Reset_Handler)
MEMORY {{ FLASH (rx) : ORIGIN = 0x08000000, LENGTH = {flash}
RAM (xrw) : ORIGIN = 0x20000000, LENGTH = {ram} }}
_estack = ORIGIN(RAM) + LENGTH(RAM);
SECTIONS {{
 .isr_vector : {{ KEEP(*(.isr_vector)) }} >FLASH
 .text : {{ *(.text*) *(.rodata*) KEEP(*(.init)) KEEP(*(.fini)) . = ALIGN(4); }} >FLASH
 .ARM.extab : {{ *(.ARM.extab*) }} >FLASH
 .ARM.exidx : {{ __exidx_start = .; *(.ARM.exidx*) __exidx_end = .; }} >FLASH
 .preinit_array : {{ PROVIDE_HIDDEN(__preinit_array_start = .); KEEP(*(.preinit_array*)) PROVIDE_HIDDEN(__preinit_array_end = .); }} >FLASH
 .init_array : {{ PROVIDE_HIDDEN(__init_array_start = .); KEEP(*(SORT(.init_array.*))) KEEP(*(.init_array)) PROVIDE_HIDDEN(__init_array_end = .); }} >FLASH
 .fini_array : {{ PROVIDE_HIDDEN(__fini_array_start = .); KEEP(*(.fini_array*)) PROVIDE_HIDDEN(__fini_array_end = .); }} >FLASH
 _sidata = LOADADDR(.data);
 .data : {{ . = ALIGN(4); _sdata = .; *(.data*) . = ALIGN(4); _edata = .; }} >RAM AT>FLASH
 .bss : {{ . = ALIGN(4); _sbss = .; __bss_start__ = .; *(.bss*) *(COMMON) . = ALIGN(8); _ebss = .; __bss_end__ = .; end = .; _end = .; }} >RAM
 .heap_stack (NOLOAD) : {{ . = ALIGN(8); . += 0x400; . += 0x1000; . = ALIGN(8); }} >RAM
}}
"
    )
}

const SBRK: &str = "extern char end, _estack;
__attribute__((weak)) void *_sbrk(ptrdiff_t increment) {
  static uintptr_t current;
  const uintptr_t base=(uintptr_t)&end, limit=(uintptr_t)&_estack-0x1000;
  if(!current) current=base;
  if((increment>0 && (uintptr_t)increment>limit-current) || (increment<0 && (uintptr_t)(-(increment+1))+1>current-base)) { errno=ENOMEM; return (void*)-1; }
  void *previous=(void*)current; current+=increment; return previous;
}";
// The remaining newlib system calls, as STM32CubeIDE's syscalls.c has them (weak: a project's own syscalls.c wins).
// Without them newlib's nosys stubs link in and every build warns "_close is not implemented".
const SYSCALLS: &str = "__attribute__((weak)) int __io_getchar(void) { return -1; }
__attribute__((weak)) int _read(int file, char *ptr, int len) { (void)file; int i=0; for(;i<len;i++){ int c=__io_getchar(); if(c<0) break; ptr[i]=(char)c; } return i; }
__attribute__((weak)) int _close(int file) { (void)file; return -1; }
__attribute__((weak)) int _fstat(int file, struct stat *st) { (void)file; st->st_mode=S_IFCHR; return 0; }
__attribute__((weak)) int _isatty(int file) { (void)file; return 1; }
__attribute__((weak)) int _lseek(int file, int ptr, int dir) { (void)file; (void)ptr; (void)dir; return 0; }
__attribute__((weak)) int _getpid(void) { return 1; }
__attribute__((weak)) int _kill(int pid, int sig) { (void)pid; (void)sig; errno=EINVAL; return -1; }";

/// `#if`, `#ifdef`, … at the start of a line: the directive and what follows it. A line with a carriage return (or
/// another line terminator) in it is not one, as the JavaScript pattern's `.` did not match those.
fn directive(line: &str) -> Option<(&str, &str)> {
    let rest = line
        .trim_start_matches([' ', '\t'])
        .strip_prefix('#')?
        .trim_start_matches([' ', '\t']);
    let end = rest.find(|c: char| !is_word(c)).unwrap_or(rest.len());
    let word = &rest[..end];
    if !["if", "ifdef", "ifndef", "elif", "else", "endif"].contains(&word) {
        return None;
    }
    let tail = &rest[end..];
    if tail.contains(['\r', '\u{2028}', '\u{2029}']) {
        return None;
    }
    Some((word, tail))
}
/// Lines inside `#if 0` (up to its #else/#elif/#endif, nesting followed) do not define anything; `#if 1 … #else`
/// drops the #else part. Other conditions are kept, both branches.
fn live_lines(text: &str) -> String {
    struct Level {
        known: bool,
        live: bool,
        taken: bool,
    }
    let mut stack: Vec<Level> = Vec::new();
    let mut out: Vec<&str> = Vec::new();
    for line in text.split('\n') {
        let Some((word, tail)) = directive(line) else {
            if stack.iter().all(|s| s.live) {
                out.push(line);
            }
            continue;
        };
        if matches!(word, "if" | "ifdef" | "ifndef") {
            let c = if word == "if" { trim(tail) } else { "" };
            stack.push(Level {
                known: c == "0" || c == "1",
                live: c != "0",
                taken: c == "1",
            });
            continue;
        }
        if word == "endif" {
            stack.pop();
        } else if let Some(top) = stack.last_mut() {
            if top.known {
                top.live = !top.taken && !top.live;
                top.taken = top.taken || top.live;
            } else {
                top.live = true;
            }
        }
    }
    out.join("\n")
}
/// The text without comments and without the lines a `#if 0` hides.
fn strip_c(text: &str) -> String {
    // Block comments: each `/* … */` becomes a space; one that is never closed stays.
    let mut blocks = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find("/*") {
        let Some(close) = rest[at + 2..].find("*/") else {
            break;
        };
        blocks.push_str(&rest[..at]);
        blocks.push(' ');
        rest = &rest[at + 2 + close + 2..];
    }
    blocks.push_str(rest);
    // Line comments: `//` up to the end of the line.
    let mut lines = String::with_capacity(blocks.len());
    let mut rest = blocks.as_str();
    while let Some(at) = rest.find("//") {
        lines.push_str(&rest[..at]);
        lines.push(' ');
        let after = &rest[at..];
        rest = &after[after.find('\n').unwrap_or(after.len())..];
    }
    lines.push_str(rest);
    live_lines(&lines)
}
/// `\bname\s*\(\s*(?:void)?\s*\)\s*\{` somewhere in the text: a definition of the function.
fn defines(text: &str, name: &str) -> bool {
    if name.is_empty() {
        return false;
    }
    let first_word = name.chars().next().is_some_and(is_word);
    let mut from = 0;
    while let Some(found) = text[from..].find(name) {
        let at = from + found;
        from = at + text[at..].chars().next().map_or(1, char::len_utf8);
        let before_word = text[..at].chars().next_back().is_some_and(is_word);
        if before_word == first_word {
            continue;
        }
        let spaces = |s: &'_ str| -> usize { s.find(|c: char| !is_space(c)).unwrap_or(s.len()) };
        let mut rest = &text[at + name.len()..];
        rest = &rest[spaces(rest)..];
        let Some(inside) = rest.strip_prefix('(') else {
            continue;
        };
        rest = &inside[spaces(inside)..];
        rest = rest.strip_prefix("void").unwrap_or(rest);
        rest = &rest[spaces(rest)..];
        let Some(after) = rest.strip_prefix(')') else {
            continue;
        };
        if after[spaces(after)..].starts_with('{') {
            return true;
        }
    }
    false
}
fn family_of(project: &Value) -> &str {
    project
        .get("mcu")
        .and_then(|m| m.get("family"))
        .and_then(Value::as_str)
        .unwrap_or("")
}
fn section(tag: &str) -> [String; 4] {
    [
        format!("/* USER CODE BEGIN {tag} */"),
        String::new(),
        format!("/* USER CODE END {tag} */"),
        String::new(),
    ]
}
const BROKEN: &str = "Cannot read properties of undefined";

/// The main.h the ARM build writes when the project has none: the HAL include, Error_Handler and the Pinout labels.
pub fn main_header(project: &Value) -> Result<String, String> {
    if project.is_null() {
        return Err(BROKEN.into());
    }
    let p = prefix_of(family_of(project));
    let mut labels: Vec<(&String, &Value)> = Vec::new();
    for (pin, q) in project
        .get("mcu")
        .and_then(|m| m.get("pins"))
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
    {
        if q.is_null() {
            return Err(BROKEN.into());
        }
        if q.get("label").is_some_and(js_truthy) {
            labels.push((pin, q));
        }
    }
    let mut out: Vec<String> = vec![
        "#pragma once".into(),
        String::new(),
        format!("#include \"{p}_hal.h\""),
        String::new(),
    ];
    for tag in ["Includes", "ET", "EC", "EM"] {
        out.extend(section(tag));
    }
    out.push("void Error_Handler(void);".into());
    out.push(String::new());
    out.extend(section("EFP"));
    if !labels.is_empty() {
        out.push("/* Pinout labels (CubeMX writes them here; the build also passes them to every source). */".into());
        for (pin, q) in labels {
            let label = js_display(q.get("label"));
            let number: String = pin.chars().skip(2).collect();
            let port = pin
                .chars()
                .nth(1)
                .map_or("undefined".to_string(), String::from);
            out.push(format!("#define {label}_Pin GPIO_PIN_{number}"));
            out.push(format!("#define {label}_GPIO_Port GPIO{port}"));
        }
        out.push(String::new());
    }
    out.extend(section("Private defines"));
    Ok(out.join("\n"))
}

/// `void NAME(void) { BODY }` taken apart.
fn handler_parts(line: &str) -> Option<(&str, &str)> {
    let rest = line.strip_prefix("void ")?;
    let end = rest.find(|c: char| !is_word(c)).unwrap_or(rest.len());
    if end == 0 {
        return None;
    }
    let body = rest[end..].strip_prefix("(void) { ")?.strip_suffix(" }")?;
    Some((&rest[..end], body))
}

/// The build's added code for a HAL project: {text} for the build and {files} as CubeIDE would name them.
pub fn build_environment(project: &Value) -> Result<Value, String> {
    if project.is_null() {
        return Err(BROKEN.into());
    }
    let family = family_of(project);
    let p = prefix_of(family);
    // (name, text) of main.c and the project's files. A file without a name has `None`.
    let code = project.get("code").and_then(Value::as_str).unwrap_or("");
    let mut files: Vec<(Option<&str>, &str)> = vec![(Some("main.c"), code)];
    for f in project
        .get("firmware")
        .and_then(|f| f.get("files"))
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        if f.is_null() {
            return Err(BROKEN.into());
        }
        files.push((
            f.get("name").and_then(Value::as_str),
            f.get("text").and_then(Value::as_str).unwrap_or(""),
        ));
    }
    // Interrupt handlers must be strong: the startup file's Default_Handler aliases are weak too, and a weak-vs-weak
    // tie leaves SysTick unhandled (HAL_Delay would hang). A handler the user's sources already define is left out,
    // so imported Cube stm32f4xx_it.c files still link. Comments and `#if 0` blocks do not count as definitions.
    let user_text = strip_c(&files.iter().map(|f| f.1).collect::<Vec<_>>().join("\n"));
    let mut stripped: Vec<Option<String>> = vec![None; files.len()];
    let mut owner = |name: &str| -> Option<&str> {
        for (i, f) in files.iter().enumerate() {
            let text = stripped[i].get_or_insert_with(|| strip_c(f.1));
            if defines(text, name) {
                return f.0;
            }
        }
        None
    };
    let handler = |name: &str, body: &str| -> Option<String> {
        if defines(&user_text, name) {
            None
        } else {
            Some(format!("void {name}(void) {{ {body} }}"))
        }
    };
    let mut it: Vec<String> = Vec::new();
    let mut skipped: Vec<(String, Option<String>)> = Vec::new();
    match handler("SysTick_Handler", "HAL_IncTick();") {
        Some(tick) => it.push(tick),
        None => skipped.push((
            "SysTick_Handler".into(),
            owner("SysTick_Handler").map(String::from),
        )),
    }
    // A synchronous USART uses a USART_HandleTypeDef named husartN (as the generated main.c does).
    let mcu = project.get("mcu").unwrap_or(&Value::Null);
    for (id, q) in mcu
        .get("peripherals")
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
    {
        if q.is_null() {
            return Err(BROKEN.into());
        }
        if !q.get("enabled").is_some_and(js_truthy) {
            continue;
        }
        if is_serial(id) {
            if q.get("mode") == Some(&json!("synchronous")) {
                it.push(format!(
                    "extern USART_HandleTypeDef husart{};",
                    id.chars().filter(char::is_ascii_digit).collect::<String>()
                ));
            } else {
                it.push(format!("extern UART_HandleTypeDef {};", serial_handle(id)));
            }
        }
        if is_timer(id) {
            it.push(format!("extern TIM_HandleTypeDef htim{};", &id[3..]));
        }
    }
    // DMA streams and every enabled NVIC line get the handler CubeMX writes into stm32xxxx_it.c, unless a source
    // defines it.
    for h in irq_handlers(mcu) {
        let name = js_display(h.get("name"));
        match handler(&name, &js_display(h.get("body"))) {
            None => {
                if h.get("body").is_some_and(js_truthy) {
                    let file = owner(&name).map(String::from);
                    skipped.push((name, file));
                }
            }
            Some(text) => {
                if let Some(e) = h.get("extern").filter(|e| js_truthy(e)) {
                    it.push(js_display(Some(e)));
                }
                it.push(text);
            }
        }
    }
    let mut syscalls: Vec<&str> = vec![
        "__attribute__((weak)) void _init(void) {}",
        "__attribute__((weak)) void _fini(void) {}",
        "__attribute__((weak)) int __io_putchar(int ch) { return ch; }",
        "__attribute__((weak)) int _write(int file, char *ptr, int len) { (void)file; for(int i=0;i<len;i++) __io_putchar(ptr[i]); return len; }",
    ];
    syscalls.push(SYSCALLS);
    let mut text: Vec<&str> = vec![
        "#include \"main.h\"",
        "#include <stddef.h>",
        "#include <stdint.h>",
        "#include <errno.h>",
        "#include <sys/stat.h>",
    ];
    text.extend(&syscalls);
    text.push(SBRK);
    text.extend(it.iter().map(String::as_str));
    let text = text.join("\n");
    // As CubeMX writes stm32xxxx_it.c: each handler between its "<IRQ> 0" and "<IRQ> 1" USER CODE sections.
    let mut view_it: Vec<String> = vec![
        cube_header(&format!("{p}_it.c"), "Interrupt Service Routines."),
        "#include \"main.h\"".into(),
        String::new(),
        "/* USER CODE BEGIN Includes */".into(),
        "/* USER CODE END Includes */".into(),
        String::new(),
    ];
    if !skipped.is_empty() {
        view_it.push("/* 프로젝트 소스에 있어 여기서는 만들지 않는 핸들러:".into());
        for (name, file) in &skipped {
            let of = file
                .as_ref()
                .filter(|f| !f.is_empty())
                .map_or(String::new(), |f| format!(" — {f}"));
            view_it.push(format!(" *   {name}(){of}"));
        }
        view_it.push(" */".into());
        view_it.push(String::new());
    }
    let mut externs: Vec<&String> = Vec::new();
    for line in it.iter().filter(|l| l.starts_with("extern ")) {
        if !externs.contains(&line) {
            externs.push(line);
        }
    }
    view_it.extend(externs.into_iter().cloned());
    view_it.extend([
        "/* USER CODE BEGIN EV */".to_string(),
        "/* USER CODE END EV */".into(),
        String::new(),
    ]);
    for line in it.iter().filter(|l| !l.starts_with("extern ")) {
        match handler_parts(line) {
            None => view_it.extend([line.clone(), String::new()]),
            Some((name, body)) => {
                let irq = format!(
                    "{}_IRQn",
                    name.strip_suffix("_IRQHandler")
                        .or_else(|| name.strip_suffix("_Handler"))
                        .unwrap_or(name)
                );
                view_it.extend([
                    format!("void {name}(void)"),
                    "{".into(),
                    format!("  /* USER CODE BEGIN {irq} 0 */"),
                    String::new(),
                    format!("  /* USER CODE END {irq} 0 */"),
                    format!("  {body}"),
                    format!("  /* USER CODE BEGIN {irq} 1 */"),
                    String::new(),
                    format!("  /* USER CODE END {irq} 1 */"),
                    "}".into(),
                    String::new(),
                ]);
            }
        }
    }
    view_it.extend([
        "/* USER CODE BEGIN 1 */".to_string(),
        "/* USER CODE END 1 */".into(),
        String::new(),
    ]);
    view_it.push(format!(
        "/* NMI_Handler, HardFault_Handler, MemManage_Handler, BusFault_Handler, UsageFault_Handler, SVC_Handler,\n * DebugMon_Handler, PendSV_Handler와 정의하지 않은 다른 IRQ는 {}의 Default_Handler(무한 반복)가 받습니다. */",
        startup_of(family)
    ));
    let mut view_syscalls: Vec<String> = vec![
        cube_header("syscalls.c", "STM32CubeIDE Minimal System calls file"),
        "#include <errno.h>".into(),
        "#include <sys/stat.h>".into(),
        String::new(),
    ];
    for l in &syscalls {
        view_syscalls.extend([l.to_string(), String::new()]);
    }
    let view_sysmem = [
        cube_header("sysmem.c", "STM32CubeIDE System Memory calls file").as_str(),
        "#include <errno.h>",
        "#include <stddef.h>",
        "#include <stdint.h>",
        "",
        SBRK,
    ]
    .join("\n");
    // main.h and the linker script are written by the build too, unless the project has its own.
    let has = |test: &dyn Fn(&str) -> bool| -> Result<bool, String> {
        for f in &files {
            let Some(name) = f.0 else {
                return Err(BROKEN.into());
            };
            if test(name.rsplit('/').next().unwrap_or(name)) {
                return Ok(true);
            }
        }
        Ok(false)
    };
    let mut out = vec![
        json!({"file": format!("Core/Src/{p}_it.c"), "text": view_it.join("\n") + "\n"}),
        json!({"file": "Core/Src/syscalls.c", "text": view_syscalls.join("\n")}),
        json!({"file": "Core/Src/sysmem.c", "text": view_sysmem + "\n"}),
    ];
    if !has(&|n| n == "main.h")? {
        out.push(json!({"file": "Core/Inc/main.h", "text": cube_header("main.h", "Header for main.c file.\nThis file contains the common defines of the application.") + "\n" + &main_header(project)?}));
    }
    if !has(&|n| n.ends_with(".ld"))? {
        let name = linker_name(family);
        out.push(json!({"file": name, "text": cube_header(name, "Linker script: FLASH and RAM sizes, the sections,\na heap of 1 KB and a stack of 4 KB.") + "\n" + &linker_script(family)}));
    }
    // What CubeIDE's Core folder also has (feature 56): the prototypes of the handlers and HAL_MspInit (USER CODE
    // sections only — the same as the HAL's weak default until something is written there; the build compiles it once
    // it is edited).
    let handler_names: Vec<String> = it
        .iter()
        .filter_map(|l| {
            let rest = l.strip_prefix("void ")?;
            let end = rest.find(|c: char| !is_word(c)).unwrap_or(rest.len());
            (end > 0 && rest[end..].starts_with("(void) {")).then(|| rest[..end].to_string())
        })
        .collect();
    if !has(&|n| n == format!("{p}_it.h"))? {
        out.push(
            json!({"file": format!("Core/Inc/{p}_it.h"), "text": it_header(p, &handler_names)}),
        );
    }
    if !has(&|n| n == format!("{p}_hal_msp.c"))? {
        out.push(json!({"file": format!("Core/Src/{p}_hal_msp.c"), "text": hal_msp(p)}));
    }
    Ok(json!({"text": text, "files": out}))
}

/// Feature 72: an STM32 HAL project folder as a CMake project (CLion and other CMake tools open the folder).
/// The answer is `{cmake, files}`: the text of `CMakeLists.txt`, and the files it needs beside the project's own, to be
/// written under `stm-simulator/` (the handlers and system calls the app's build adds, the linker script, `main.h` and
/// CubeMX's per-peripheral pairs when the project has none of its own). It follows the app's own ARM build
/// (`desktop/native-build.cjs` `prepareBuild`): the same sources of the HAL, the same flags, the same linker options.
/// The HAL and the compiler are taken from the tools the app installs (`%LOCALAPPDATA%/STM-Simulator-Tools`).
/// `project`: `{target, code, mcu, firmware: {mode, files, mainFolder}, optimization}`.
pub fn project_cmake(project: &Value) -> Result<Value, String> {
    const DIR: &str = "stm-simulator";
    let family = family_of(project);
    let f1 = family == F1;
    let p = prefix_of(family);
    let (hal, device, cube, cpu, part) = if f1 {
        (
            "STM32F1xx_HAL_Driver",
            "STM32F1xx",
            "STM32CubeF1",
            "-mcpu=cortex-m3 -mthumb -mfloat-abi=soft",
            "STM32F103xB",
        )
    } else {
        (
            "STM32F4xx_HAL_Driver",
            "STM32F4xx",
            "STM32CubeF4",
            "-mcpu=cortex-m4 -mthumb -mfpu=fpv4-sp-d16 -mfloat-abi=hard",
            "STM32F446xx",
        )
    };
    let text_of =
        |v: &Value, key: &str| v.get(key).and_then(Value::as_str).unwrap_or("").to_string();
    let base = |name: &str| name.rsplit('/').next().unwrap_or(name).to_string();
    let target = match text_of(project, "target") {
        name if name.is_empty() => "project".to_string(),
        name => name,
    };
    let firmware = project.get("firmware").unwrap_or(&Value::Null);
    let main_folder = text_of(firmware, "mainFolder");
    let main = if main_folder.is_empty() {
        "main.c".to_string()
    } else {
        format!("{main_folder}/main.c")
    };
    // The project's own files, then what is written beside them.
    let mut files: Vec<(String, String)> = vec![(main, text_of(project, "code"))];
    for f in firmware
        .get("files")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        files.push((text_of(f, "name"), text_of(f, "text")));
    }
    let own = |name: &str| files.iter().any(|(n, _)| base(n) == name);
    let mut support: Vec<(String, String)> = crate::pfiles::generated_sources(project);
    let environment = build_environment(project)?;
    support.push(("environment.c".into(), text_of(&environment, "text")));
    if !own("main.h") {
        support.push((
            "main.h".into(),
            format!("#pragma once\n#include \"{p}_hal.h\"\nvoid Error_Handler(void);\n"),
        ));
    }
    let own_ld = files
        .iter()
        .find(|(n, _)| n.ends_with(".ld"))
        .map(|(n, _)| n.clone());
    let ld = own_ld.unwrap_or_else(|| {
        support.push((linker_name(family).into(), linker_script(family)));
        format!("{DIR}/{}", linker_name(family))
    });
    let is_source = |n: &str| [".c", ".cpp", ".cc", ".s"].iter().any(|e| n.ends_with(e));
    let cxx = files
        .iter()
        .any(|(n, _)| n.ends_with(".cpp") || n.ends_with(".cc"));
    let mut user: Vec<String> = files
        .iter()
        .map(|(n, _)| n.clone())
        .filter(|n| is_source(n))
        .collect();
    user.extend(
        support
            .iter()
            .filter(|(n, _)| is_source(n))
            .map(|(n, _)| format!("{DIR}/{n}")),
    );
    // Folders of the project's files are include directories, as in the app's build.
    let mut folders: Vec<String> = Vec::new();
    for (n, _) in &files {
        if let Some((folder, _)) = n.rsplit_once('/') {
            if !folders.iter().any(|f| f == folder) {
                folders.push(folder.to_string());
            }
        }
    }
    // The SDK's sources the project does not replace.
    let mut sdk: Vec<String> = hal_modules()[family]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(|m| format!("{p}_{m}.c"))
        .filter(|name| !own(name))
        .map(|name| format!("${{STM_HAL}}/Src/{name}"))
        .collect();
    if !own(&format!("system_{p}.c")) {
        sdk.push(format!("${{STM_DEVICE}}/Source/Templates/system_{p}.c"));
    }
    let own_startup = files.iter().any(|(n, _)| {
        let b = base(n).to_lowercase();
        b.starts_with("startup_") && b.ends_with(".s")
    });
    if !own_startup {
        sdk.push(format!(
            "${{STM_DEVICE}}/Source/Templates/gcc/{}",
            startup_of(family)
        ));
    }
    // HSE_VALUE: the SDK's template says 25 MHz on the F4; the NUCLEO's ST-LINK clock is 8 MHz.
    let conf = format!("{p}_hal_conf.h");
    let own_conf = files.iter().find(|(n, _)| base(n) == conf);
    let hse = match own_conf {
        None => true,
        Some((_, text)) => text
            .chars()
            .filter(|c| !is_space(*c))
            .collect::<String>()
            .contains("#if!defined(HSE_VALUE)"),
    };
    let mut defines = vec!["USE_HAL_DRIVER".to_string(), part.to_string()];
    if hse {
        defines.push("HSE_VALUE=8000000U".into());
    }
    // Pinout labels, as CubeMX writes them into main.h.
    for (pin, q) in project
        .get("mcu")
        .and_then(|m| m.get("pins"))
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
    {
        let label = text_of(q, "label");
        if !label.is_empty() && pin.len() > 2 {
            defines.push(format!("{label}_Pin=GPIO_PIN_{}", &pin[2..]));
            defines.push(format!("{label}_GPIO_Port=GPIO{}", &pin[1..2]));
        }
    }
    let optimization = match text_of(project, "optimization") {
        level if level.starts_with("-O") && level.len() <= 6 && level[2..].chars().all(is_word) => {
            level
        }
        _ => "-O0".to_string(),
    };
    let list = |items: &[String], indent: &str| {
        items
            .iter()
            .map(|i| format!("{indent}\"{i}\""))
            .collect::<Vec<_>>()
            .join("\n")
    };
    let user_c: Vec<String> = user.iter().filter(|n| n.ends_with(".c")).cloned().collect();
    let cpu_list = cpu.replace(' ', ";");
    let mut t = String::new();
    let mut line = |s: &str| {
        t.push_str(s);
        t.push('\n');
    };
    line("# STM Simulator가 프로젝트를 저장할 때마다 다시 쓰는 파일입니다. 직접 고친 내용은 덮어씁니다.");
    line("# CLion처럼 CMake를 쓰는 도구에서 이 폴더를 프로젝트로 열면 됩니다. 소스는 앱과 같은 파일(main.c 등)입니다.");
    line("# HAL 드라이버와 ARM GCC는 앱의 \"개발 도구 → 필요한 도구 설치\"로 받은 폴더에서 찾습니다.");
    line("# 다른 위치를 쓰려면 -DSTM_SIMULATOR_TOOLS=<폴더>, -DSTM32_CUBE=<SDK 루트> 또는 -DCMAKE_C_COMPILER=<arm-none-eabi-gcc>를 주세요.");
    line("cmake_minimum_required(VERSION 3.20)");
    line("set(CMAKE_SYSTEM_NAME Generic)");
    line("set(CMAKE_SYSTEM_PROCESSOR arm)");
    line("set(CMAKE_TRY_COMPILE_TARGET_TYPE STATIC_LIBRARY)");
    line("set(CMAKE_EXPORT_COMPILE_COMMANDS ON)");
    line("");
    line("if(NOT DEFINED STM_SIMULATOR_TOOLS)");
    line("  if(DEFINED ENV{STM_SIMULATOR_TOOLS})");
    line("    file(TO_CMAKE_PATH \"$ENV{STM_SIMULATOR_TOOLS}\" STM_SIMULATOR_TOOLS)");
    line("  else()");
    line("    file(TO_CMAKE_PATH \"$ENV{LOCALAPPDATA}/STM-Simulator-Tools\" STM_SIMULATOR_TOOLS)");
    line("  endif()");
    line("endif()");
    line("if(NOT DEFINED STM32_CUBE)");
    line(&format!(
        "  set(STM32_CUBE \"${{STM_SIMULATOR_TOOLS}}/{cube}\")"
    ));
    line("endif()");
    line("if(NOT CMAKE_C_COMPILER)");
    line("  file(GLOB STM_GCC_FOLDERS \"${STM_SIMULATOR_TOOLS}/xpack-arm-none-eabi-gcc-*/bin\")");
    line("  find_program(STM_ARM_GCC arm-none-eabi-gcc HINTS ${STM_GCC_FOLDERS})");
    line("  if(NOT STM_ARM_GCC)");
    line("    message(FATAL_ERROR \"arm-none-eabi-gcc를 찾지 못했습니다. STM Simulator의 개발 도구에서 필요한 도구를 설치하거나 -DCMAKE_C_COMPILER로 지정하세요.\")");
    line("  endif()");
    line("  set(CMAKE_C_COMPILER \"${STM_ARM_GCC}\")");
    line("  set(CMAKE_ASM_COMPILER \"${STM_ARM_GCC}\")");
    if cxx {
        line("  string(REGEX REPLACE \"gcc(\\\\.exe)?$\" \"g++\\\\1\" STM_ARM_GXX \"${STM_ARM_GCC}\")");
        line("  set(CMAKE_CXX_COMPILER \"${STM_ARM_GXX}\")");
    }
    line("endif()");
    line("");
    line(&format!(
        "project({target} LANGUAGES C ASM{})",
        if cxx { " CXX" } else { "" }
    ));
    line(&format!("set(STM_HAL \"${{STM32_CUBE}}/Drivers/{hal}\")"));
    line(&format!(
        "set(STM_DEVICE \"${{STM32_CUBE}}/Drivers/CMSIS/Device/ST/{device}\")"
    ));
    line(&format!("if(NOT EXISTS \"${{STM_HAL}}/Inc/{p}_hal.h\")"));
    line(&format!("  message(FATAL_ERROR \"{cube} SDK를 찾지 못했습니다: ${{STM32_CUBE}}. STM Simulator의 개발 도구에서 필요한 도구를 설치하거나 -DSTM32_CUBE로 지정하세요.\")"));
    line("endif()");
    line("set(CMAKE_C_STANDARD 11)");
    line("set(CMAKE_C_EXTENSIONS OFF)");
    if cxx {
        line("set(CMAKE_CXX_STANDARD 17)");
        line("set(CMAKE_CXX_EXTENSIONS OFF)");
    }
    line("set(STM_GENERATED \"${CMAKE_BINARY_DIR}/stm-simulator\")");
    if own_conf.is_none() {
        line(&format!("configure_file(\"${{STM_HAL}}/Inc/{p}_hal_conf_template.h\" \"${{STM_GENERATED}}/{p}_hal_conf.h\" COPYONLY)"));
    }
    line("");
    line("# 프로젝트의 소스(앱이 덧붙이는 stm-simulator/의 파일 포함)");
    line(&format!("set(STM_USER_SOURCES\n{}\n)", list(&user, "  ")));
    line("# HAL 드라이버, 시스템 파일, 시작 코드");
    line(&format!("set(STM_SDK_SOURCES\n{}\n)", list(&sdk, "  ")));
    line("add_executable(${PROJECT_NAME} ${STM_USER_SOURCES} ${STM_SDK_SOURCES})");
    line("set_target_properties(${PROJECT_NAME} PROPERTIES SUFFIX \".elf\")");
    let mut includes = vec!["${CMAKE_SOURCE_DIR}".to_string()];
    includes.extend(folders.iter().map(|f| format!("${{CMAKE_SOURCE_DIR}}/{f}")));
    includes.push(format!("${{CMAKE_SOURCE_DIR}}/{DIR}"));
    includes.extend(
        [
            "${STM_GENERATED}",
            "${STM_HAL}/Inc",
            "${STM_DEVICE}/Include",
            "${STM32_CUBE}/Drivers/CMSIS/Include",
        ]
        .map(String::from),
    );
    line(&format!(
        "target_include_directories(${{PROJECT_NAME}} PRIVATE\n{}\n)",
        list(&includes, "  ")
    ));
    line(&format!(
        "target_compile_definitions(${{PROJECT_NAME}} PRIVATE\n{}\n)",
        list(&defines, "  ")
    ));
    line(&format!("set(STM_CPU {cpu_list})"));
    line(&format!("target_compile_options(${{PROJECT_NAME}} PRIVATE ${{STM_CPU}} -g3 -gdwarf-4 {optimization} -ffunction-sections -fdata-sections)"));
    line("# 경고는 프로젝트의 소스에만 겁니다(SDK의 경고는 내 코드가 아닙니다).");
    line("set_source_files_properties(${STM_USER_SOURCES} PROPERTIES COMPILE_OPTIONS \"-Wall;-Wextra\")");
    if !user_c.is_empty() {
        line(&format!(
            "set_source_files_properties(\n{}\n  PROPERTIES COMPILE_OPTIONS \"-Wall;-Wextra;-Werror=implicit-function-declaration\")",
            list(&user_c, "  ")
        ));
    }
    line(&format!("target_link_options(${{PROJECT_NAME}} PRIVATE ${{STM_CPU}} \"-T${{CMAKE_SOURCE_DIR}}/{ld}\" -nostartfiles --specs=nano.specs --specs=nosys.specs \"SHELL:-u _printf_float\" -Wl,--gc-sections \"-Wl,-Map=${{CMAKE_BINARY_DIR}}/${{PROJECT_NAME}}.map\")"));
    line("target_link_libraries(${PROJECT_NAME} PRIVATE m)");
    Ok(json!({
        "cmake": t,
        "files": support.iter().map(|(name, text)| json!({"name": format!("{DIR}/{name}"), "text": text})).collect::<Vec<_>>(),
    }))
}

/// One of this module's functions by name, with its arguments in order (`src/rust-core.js` `rustFn`).
pub fn call(name: &str, args: &[Value]) -> Option<Result<Value, String>> {
    let null = Value::Null;
    let v = |i: usize| args.get(i).unwrap_or(&null);
    let family = v(0).as_str().unwrap_or("");
    Some(match name {
        "prefix_of" => Ok(json!(prefix_of(family))),
        "startup_of" => Ok(json!(startup_of(family))),
        "hal_modules" => Ok(hal_modules()),
        "linker_name" => Ok(json!(linker_name(family))),
        "linker_script" => Ok(json!(linker_script(family))),
        "main_header" => main_header(v(0)).map(|text| json!(text)),
        "build_environment" => build_environment(v(0)),
        "project_cmake" => project_cmake(v(0)),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn comments_and_dead_blocks_do_not_define() {
        let text = "/* void A(void) { } */\n// void B(void) {\n#if 0\nvoid C(void) {\n#else\nvoid D ( void )\n{\n#endif\n#if 1\nvoid E(){\n#else\nvoid F(void){\n#endif\nxvoid_G(void){ G2 (void) {";
        let live = strip_c(text);
        for (name, there) in [
            ("A", false),
            ("B", false),
            ("C", false),
            ("D", true),
            ("E", true),
            ("F", false),
            ("G", false),
            ("G2", true),
        ] {
            assert_eq!(defines(&live, name), there, "{name}\n{live}");
        }
        // A directive on a CRLF line is not seen as one (the JavaScript pattern's `.` stops at the carriage return).
        assert!(defines(
            &strip_c("#if 0\r\nvoid H(void) {\r\n#endif\r\n"),
            "H"
        ));
    }

    #[test]
    fn a_project_with_its_own_handler() {
        let project = json!({
            "code": "void SysTick_Handler(void) { HAL_IncTick(); }\nint main(void) { }\n",
            "mcu": {"family": "STM32F103RB", "pins": {"PA5": {"function": "GPIO_Output", "label": "LD2"}},
                "peripherals": {"USART2": {"enabled": true, "baud": 9600}, "TIM2": {"enabled": true}}, "nvic": {"USART2_IRQn": {"enabled": true, "priority": 0}}},
            "firmware": {"files": [{"name": "Core/Inc/main.h", "text": ""}]},
        });
        let env = build_environment(&project).unwrap();
        let text = env["text"].as_str().unwrap();
        assert!(!text.contains("void SysTick_Handler"));
        assert!(text.contains("extern UART_HandleTypeDef huart2;\nextern TIM_HandleTypeDef htim2;"));
        assert!(text.contains("void USART2_IRQHandler(void) { HAL_UART_IRQHandler(&huart2); }"));
        let names: Vec<&str> = env["files"]
            .as_array()
            .unwrap()
            .iter()
            .map(|f| f["file"].as_str().unwrap())
            .collect();
        assert_eq!(
            names,
            [
                "Core/Src/stm32f1xx_it.c",
                "Core/Src/syscalls.c",
                "Core/Src/sysmem.c",
                "STM32F103RBTX_FLASH.ld",
                "Core/Inc/stm32f1xx_it.h",
                "Core/Src/stm32f1xx_hal_msp.c"
            ]
        );
        let it = env["files"][0]["text"].as_str().unwrap();
        assert!(it.contains(" *   SysTick_Handler() — main.c"));
        assert!(it.contains("void USART2_IRQHandler(void)\n{\n  /* USER CODE BEGIN USART2_IRQn 0 */\n\n  /* USER CODE END USART2_IRQn 0 */\n  HAL_UART_IRQHandler(&huart2);\n"));
        assert!(main_header(&project)
            .unwrap()
            .contains("#define LD2_Pin GPIO_PIN_5\n#define LD2_GPIO_Port GPIOA"));
    }
}
