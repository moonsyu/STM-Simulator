//! The code the device Docs wrote before every device had its own markers (0.23 to 0.26.0): one marked block of all the
//! devices, a file pair `stm_device_docs.c/.h`, or no markers at all. Read here to take it out of a project
//! (`src/device-code-insertion.js` before 1.63.82, feature 62).

use super::snippets::{body_of, functions};
use crate::csedit::checksum;
use crate::docs_regions::{line_end, line_start, loose_find};
use crate::js_re;
use crate::jsre;

js_re!(MARK, r"/\* STM DEVICE DOCS (\w+) (?:BEGIN|END) \*/");
js_re!(HOOK, r"\bSTM_Devices_\w+Callback\s*\([^;{}]*\)\s*;");
/// The names of the shared blocks, in the order they are met.
pub fn names(source: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for m in MARK.captures_iter(source) {
        if !out.iter().any(|n| *n == m[1]) {
            out.push(m[1].to_string());
        }
    }
    out
}
fn sorted_names(source: &str) -> Vec<String> {
    let mut out = names(source);
    out.sort();
    out
}
/// Where the shared block `name` is, its markers included.
pub fn managed_region(source: &str, name: &str) -> Result<Option<(usize, usize)>, String> {
    let find = |edge: &str| {
        let mark = format!("/* STM DEVICE DOCS {name} {edge} */");
        source.find(&mark).map(|at| (at, at + mark.len()))
    };
    match (find("BEGIN"), find("END")) {
        (None, None) => Ok(None),
        (Some((start, _)), Some((last, end))) if last >= start => Ok(Some((start, end))),
        _ => Err(format!("장치 예제의 {name} 영역 표시를 복구하세요.")),
    }
}
fn after_break(source: &str, at: usize) -> usize {
    if at > 0 && source.as_bytes()[at - 1] == b'\n' {
        at - 1
    } else {
        at
    }
}
/// The source without the shared blocks.
pub fn strip(source: &str) -> Result<String, String> {
    let mut out = source.to_string();
    for name in sorted_names(source) {
        if let Some((start, end)) = managed_region(&out, &name)? {
            let start = after_break(&out, start);
            let end = end + usize::from(out.as_bytes().get(end) == Some(&b'\n'));
            out.replace_range(start..end, "");
        }
    }
    Ok(out)
}
/// What an unedited project's shared blocks were remembered by.
pub fn managed_checksum(source: &str) -> Result<String, String> {
    let mut blocks = Vec::new();
    for name in sorted_names(source) {
        blocks.push(managed_region(source, &name)?.map_or("", |(a, b)| &source[a..b]));
    }
    Ok(checksum(&blocks.join("\n")))
}
/// Takes out the calls of the old generated callbacks: a wrapper that only made that call goes with it, a callback with
/// the user's own code stays.
pub fn remove_hooks(source: &str) -> Result<String, String> {
    let mut out = source.to_string();
    for f in functions(source)?.iter().rev() {
        let own = body_of(source, f);
        let body = HOOK.replace_all(own, "");
        if body == own {
            continue;
        }
        if jsre::trim(&body).is_empty() {
            out.replace_range(f.start..f.end, "");
        } else {
            out.replace_range(f.open + 1..f.end - 1, &body);
        }
    }
    Ok(out)
}
js_re!(BLOCK_REST, r"[{}\s;]");
/// Takes out the shared blocks nothing is left in.
pub fn drop_empty_regions(source: &str) -> String {
    let mut out = source.to_string();
    for name in names(source) {
        let Ok(Some((start, end))) = managed_region(&out, &name) else {
            continue;
        };
        let block = &out[start..end];
        let (from, to) = (
            block.find("*/").map_or(0, |i| i + 2),
            block.rfind("/*").unwrap_or(0),
        );
        // `slice(from, to)`: nothing when the marks are not in that order.
        let inner = block.get(from..to).unwrap_or("");
        if BLOCK_REST.replace_all(inner, "").is_empty() {
            let start = after_break(&out, start);
            out.replace_range(start..end, "");
        }
    }
    out
}
/// The source without a snippet found whatever its white space is; none when it is not there.
pub fn cut_loose(source: &str, snippet: &str) -> Option<String> {
    let s = source.as_bytes();
    let (from, to) = loose_find(source, snippet, 0, source.len())?;
    let mut start = line_start(s, from);
    if start != from && (start == 0 || s[start - 1] != b'\n') {
        start = from;
    }
    Some(format!(
        "{}{}",
        &source[..start],
        &source[line_end(s, to)..]
    ))
}
js_re!(
    DEFAULT_DELAY,
    r"(/\* USER CODE BEGIN 3 \*/)\s*HAL_Delay\(500\);([ \t]*\r?\n[ \t]*)(/\* USER CODE END 3 \*/)"
);
js_re!(OLD_INCLUDE, r#"(?m)^\s*#include\s+"stm_device_docs.h"\s*$"#);
js_re!(OLD_CALLS, r"\bSTM_Devices_(?:Init|Step)\(\);");
/// main.c without what it called of the old file pair, and without the empty project's default delay.
pub fn clean_main(source: &str) -> Result<String, String> {
    let code = remove_hooks(source)?;
    let code = DEFAULT_DELAY.replace(&code, "${1}${2}${3}");
    let code = OLD_INCLUDE.replace_all(&code, "");
    Ok(OLD_CALLS.replace_all(&code, "").into_owned())
}
