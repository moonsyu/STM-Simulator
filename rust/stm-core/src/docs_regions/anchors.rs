//! Where a region goes.

use super::*;

pub(super) struct MainLoop {
    pub(super) main: Function,
    pub(super) at: usize,
    pub(super) open: usize,
}

/// `\b(?:while\s*\(\s*(?:1|true)\s*\)|for\s*\(\s*;\s*;\s*\))\s*\{` at `i` → the end of the match.
fn loop_at(m: &[u8], i: usize) -> Option<usize> {
    if !boundary(m, i) {
        return None;
    }
    let j = if m[i..].starts_with(b"while") {
        let j = skip_ws(m, expect(m, skip_ws(m, i + 5), b'(')?);
        let j = if m[j..].starts_with(b"true") {
            j + 4
        } else {
            expect(m, j, b'1')?
        };
        expect(m, skip_ws(m, j), b')')?
    } else if m[i..].starts_with(b"for") {
        let j = expect(m, skip_ws(m, i + 3), b'(')?;
        let j = expect(m, skip_ws(m, j), b';')?;
        let j = expect(m, skip_ws(m, j), b';')?;
        expect(m, skip_ws(m, j), b')')?
    } else {
        return None;
    };
    expect(m, skip_ws(m, j), b'{')
}

pub(super) fn main_loop(source: &str) -> Result<MainLoop, String> {
    let main = c_functions(source)?
        .into_iter()
        .find(|f| f.name == "main")
        .ok_or(NO_MAIN)?;
    let mask = mask_c(source);
    let m = mask.as_bytes();
    let mut i = main.open + 1;
    while i < m.len() {
        match loop_at(m, i) {
            Some(end) => {
                if i >= main.end {
                    break;
                }
                let depth: i64 = m[main.open + 1..i]
                    .iter()
                    .map(|&b| match b {
                        b'{' => 1,
                        b'}' => -1,
                        _ => 0,
                    })
                    .sum();
                if depth == 0 {
                    return Ok(MainLoop {
                        main,
                        at: i,
                        open: end - 1,
                    });
                }
                i = end;
            }
            None => i += 1,
        }
    }
    Err(NO_LOOP.into())
}

/// An include of a per-peripheral header goes under `#include "main.h"`, as the generator writes them.
fn after_main_h(source: &str) -> Option<usize> {
    let s = source.as_bytes();
    let regions = regions_of(source);
    let mut line = 0;
    while line < s.len() {
        let end = after_line(s, line);
        let text = source[line..end].trim();
        if text.starts_with('#')
            && text[1..].trim_start().starts_with("include")
            && text.contains("\"main.h\"")
            && inside_region(&regions, line).is_none()
        {
            return Some(end);
        }
        line = end;
    }
    None
}

/// (offset, indentation level) for a new region of `role`.
pub(super) fn anchor_for(source: &str, role: &str) -> Result<(usize, usize), String> {
    let s = source.as_bytes();
    let regions = regions_of(source);
    if matches!(role, "DECL" | "INIT" | "LOOP") || role.ends_with("_CALL") {
        let ml = main_loop(source)?;
        let (open, end) = (ml.main.open, ml.main.end);
        match role {
            "DECL" => {
                let at = last_region(&regions, "DECL", open, end)
                    .map_or_else(|| after_line(s, open), |r| r.end);
                return Ok((at, 1));
            }
            "INIT" => {
                if let Some(r) = last_region(&regions, "INIT", open, end) {
                    return Ok((r.end, 1));
                }
                let at = match find(s, USER_2, open) {
                    Some(u) if u < ml.at => after_line(s, u),
                    _ => line_start(s, ml.at),
                };
                return Ok((at, 1));
            }
            "LOOP" => {
                if let Some(r) = last_region(&regions, "LOOP", open, end) {
                    return Ok((r.end, 2));
                }
                let at = match find(s, USER_3, ml.open) {
                    Some(u) if u < end => after_line(s, u),
                    _ => after_line(s, ml.open),
                };
                return Ok((at, 2));
            }
            _ => {}
        }
        // Peripheral init calls follow the last MX_*_Init() call before the user section, as in CubeMX output.
        let mask = mask_c(source);
        let m = mask.as_bytes();
        let limit = match find(s, USER_2, open) {
            Some(u) if u < ml.at => u,
            _ => ml.at,
        };
        let mut at: Option<usize> = None;
        for index in mx_init_calls(&m[..limit]) {
            if index > open {
                at = Some(
                    inside_region(&regions, index).map_or_else(|| after_line(s, index), |r| r.end),
                );
            }
        }
        for r in &regions {
            if r.role.ends_with("_CALL") && r.start > open && r.end <= limit {
                at = Some(at.map_or(r.end, |a| a.max(r.end)));
            }
        }
        let at = at.unwrap_or_else(|| {
            let body = &m[open..limit.max(open)];
            match find_call(body, "SystemClock_Config").or_else(|| find_call(body, "HAL_Init")) {
                Some(index) => after_line(s, open + index),
                None => last_region(&regions, "DECL", open, end)
                    .map_or_else(|| after_line(s, open), |r| r.end),
            }
        });
        return Ok((at, 1));
    }
    let fns = c_functions(source)?;
    let first = fns.first();
    let top = || match first {
        None => s.len(),
        Some(f) => {
            inside_region(&regions, f.start).map_or_else(|| line_start(s, f.start), |r| r.start)
        }
    };
    if role.ends_with("_PROTO") {
        let mask = mask_c(source);
        let mut at: Option<usize> = None;
        for index in init_prototypes(mask.as_bytes()) {
            if first.is_some_and(|f| index > f.start) {
                break;
            }
            at = Some(
                inside_region(&regions, index).map_or_else(|| after_line(s, index), |r| r.end),
            );
        }
        for r in &regions {
            if r.role.ends_with("_PROTO") && (first.is_none() || r.end <= top()) {
                at = Some(at.map_or(r.end, |a| a.max(r.end)));
            }
        }
        return Ok((at.unwrap_or_else(top), 0));
    }
    if role.starts_with("INC_") {
        return Ok((after_main_h(source).unwrap_or_else(top), 0));
    }
    if role == "HEADERS" || role.starts_with("HANDLE_") {
        return Ok((top(), 0));
    }
    // A created MX_*_Init definition: after the last MX init definition, else before the support functions.
    let mut at: Option<usize> = None;
    for f in &fns {
        if is_mx_init(&f.name) || f.name == "SystemClock_Config" {
            let here =
                inside_region(&regions, f.start).map_or_else(|| after_line(s, f.end), |r| r.end);
            at = Some(at.map_or(here, |a| a.max(here)));
        }
    }
    let at = at.unwrap_or_else(|| {
        fns.iter()
            .find(|f| TAIL_FUNCTIONS.contains(&f.name.as_str()))
            .map_or(s.len(), |f| line_start(s, f.start))
    });
    Ok((at, 0))
}

pub(super) fn function_end_anchor(source: &str, name: &str) -> Result<(usize, usize), String> {
    let f = c_functions(source)?
        .into_iter()
        .find(|f| f.name == name)
        .ok_or_else(|| format!("{name} 함수를 찾을 수 없습니다."))?;
    Ok((line_start(source.as_bytes(), f.end - 1), 1))
}

/// Creates an empty CubeMX-style MX_GPIO_Init (prototype, definition and call) when the file has none.
pub(super) fn ensure_gpio_init(source: &str) -> Result<String, String> {
    if c_functions(source)?
        .iter()
        .any(|f| f.name == "MX_GPIO_Init")
    {
        return Ok(source.to_string());
    }
    let mut source = source.to_string();
    if !has_prototype(mask_c(&source).as_bytes(), "MX_GPIO_Init") {
        let (at, _) = anchor_for(&source, "MX_GPIO_Init_PROTO")?;
        source = insert_at(&source, at, "static void MX_GPIO_Init(void);\n");
    }
    let fns = c_functions(&source)?;
    let unit = indent_unit(&source);
    let definition = format!("\nstatic void MX_GPIO_Init(void) {{\n{unit}GPIO_InitTypeDef GPIO_InitStruct = {{0}};\n}}\n");
    source = if let Some(clock) = fns.iter().find(|f| f.name == "SystemClock_Config") {
        insert_at(
            &source,
            after_line(source.as_bytes(), clock.end - 1),
            &definition,
        )
    } else if let Some(tail) = fns
        .iter()
        .find(|f| TAIL_FUNCTIONS.contains(&f.name.as_str()))
    {
        insert_at(
            &source,
            line_start(source.as_bytes(), tail.start),
            &format!("{}\n", &definition[1..]),
        )
    } else {
        let kept = source.trim_end_matches(|c: char| c.is_ascii() && is_space(c as u8));
        format!("{kept}\n{definition}")
    };
    let main = main_loop(&source)?.main;
    let mask = mask_c(&source);
    let body = &mask.as_bytes()[main.open..main.end];
    if find_call(body, "MX_GPIO_Init").is_none() {
        let at = match find_call(body, "SystemClock_Config").or_else(|| find_call(body, "HAL_Init"))
        {
            Some(index) => after_line(source.as_bytes(), main.open + index),
            None => after_line(source.as_bytes(), main.open),
        };
        source = insert_at(
            &source,
            at,
            &format!("{}MX_GPIO_Init();\n", indent_unit(&source)),
        );
    }
    Ok(source)
}
