//! Markers in a source and the regions between them.

use super::*;

pub fn docs_marker(tag: &str, role: &str, begin: bool) -> String {
    if begin {
        format!("/* STM-DOCS BEGIN {tag} {role} · Docs 예제 */")
    } else {
        format!("/* STM-DOCS END {tag} {role} */")
    }
}

pub(super) struct Mark {
    pub(super) begin: bool,
    pub(super) tag: String,
    pub(super) role: String,
    pub(super) start: usize,
    pub(super) end: usize,
}

/// `/\* STM-DOCS (BEGIN|END) ([A-Za-z0-9_-]+:[A-Za-z0-9_-]+) ([A-Za-z0-9_]+)[^*]*\*/` after the fixed head.
fn mark_at(source: &str, p: usize) -> Option<(bool, String, String, usize)> {
    let s = source.as_bytes();
    let (begin, mut i) = if s[p..].starts_with(b"BEGIN ") {
        (true, p + 6)
    } else if s[p..].starts_with(b"END ") {
        (false, p + 4)
    } else {
        return None;
    };
    let tag_char = |b: u8| b.is_ascii_alphanumeric() || b == b'_' || b == b'-';
    let tag_start = i;
    while i < s.len() && tag_char(s[i]) {
        i += 1;
    }
    if i == tag_start || s.get(i) != Some(&b':') {
        return None;
    }
    i += 1;
    let key_start = i;
    while i < s.len() && tag_char(s[i]) {
        i += 1;
    }
    if i == key_start || s.get(i) != Some(&b' ') {
        return None;
    }
    let tag = source[tag_start..i].to_string();
    i += 1;
    let role_start = i;
    while i < s.len() && is_word(s[i]) {
        i += 1;
    }
    if i == role_start {
        return None;
    }
    let role = source[role_start..i].to_string();
    while i < s.len() && s[i] != b'*' {
        i += 1;
    }
    (s.get(i) == Some(&b'*') && s.get(i + 1) == Some(&b'/')).then_some((begin, tag, role, i + 2))
}

fn marks(source: &str) -> Vec<Mark> {
    let s = source.as_bytes();
    let head = b"/* STM-DOCS ";
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(at) = find(s, head, from) {
        match mark_at(source, at + head.len()) {
            Some((begin, tag, role, end)) => {
                out.push(Mark {
                    begin,
                    tag,
                    role,
                    start: at,
                    end,
                });
                from = end;
            }
            None => from = at + 1,
        }
    }
    out
}

/// The start of the line when only blanks precede `i` on it, else `i`.
pub(crate) fn line_start(s: &[u8], i: usize) -> usize {
    let mut j = i;
    while j > 0 && matches!(s[j - 1], b' ' | b'\t') {
        j -= 1;
    }
    if j == 0 || s[j - 1] == b'\n' {
        j
    } else {
        i
    }
}

/// Past the line break when only blanks follow `i` on its line, else `i`.
pub(crate) fn line_end(s: &[u8], i: usize) -> usize {
    let mut j = i;
    while j < s.len() && matches!(s[j], b' ' | b'\t' | b'\r') {
        j += 1;
    }
    if j < s.len() && s[j] == b'\n' {
        j + 1
    } else if j >= s.len() {
        j
    } else {
        i
    }
}

pub(super) fn after_line(s: &[u8], i: usize) -> usize {
    s[i.min(s.len())..]
        .iter()
        .position(|&b| b == b'\n')
        .map_or(s.len(), |n| i + n + 1)
}

pub fn docs_regions(source: &str) -> (Vec<Region>, Vec<Broken>) {
    let s = source.as_bytes();
    let marks = marks(source);
    let mut used = vec![false; marks.len()];
    let (mut regions, mut broken) = (Vec::new(), Vec::new());
    for (i, a) in marks.iter().enumerate() {
        if !a.begin {
            continue;
        }
        let mut close = None;
        for (k, b) in marks.iter().enumerate().skip(i + 1) {
            if b.tag == a.tag && b.role == a.role {
                if !b.begin {
                    close = Some(k);
                }
                break;
            }
        }
        match close {
            None => broken.push(Broken {
                tag: a.tag.clone(),
                role: a.role.clone(),
                reason: "END 표시를 찾을 수 없습니다",
            }),
            Some(j) => {
                used[i] = true;
                used[j] = true;
                let b = &marks[j];
                regions.push(Region {
                    tag: a.tag.clone(),
                    role: a.role.clone(),
                    start: line_start(s, a.start),
                    end: line_end(s, b.end),
                    body_start: line_end(s, a.end),
                    body_end: line_start(s, b.start),
                    begin: (a.start, a.end),
                    close: (b.start, b.end),
                });
            }
        }
    }
    for (i, m) in marks.iter().enumerate() {
        if !m.begin && !used[i] {
            broken.push(Broken {
                tag: m.tag.clone(),
                role: m.role.clone(),
                reason: "BEGIN 표시를 찾을 수 없습니다",
            });
        }
    }
    (regions, broken)
}

pub(super) fn regions_of(source: &str) -> Vec<Region> {
    docs_regions(source).0
}

pub fn without_docs_regions(source: &str) -> String {
    let mut out = source.to_string();
    for r in regions_of(source).iter().rev() {
        out.replace_range(r.start..r.end, "");
    }
    out
}

/// Indentation follows the file (CubeMX output uses two spaces per level): `/\n( +|\t)(?![*\s])\S/`.
pub fn indent_unit(source: &str) -> String {
    let s = source.as_bytes();
    for (k, &b) in s.iter().enumerate() {
        if b != b'\n' {
            continue;
        }
        let mut j = k + 1;
        if s.get(j) == Some(&b' ') {
            while s.get(j) == Some(&b' ') {
                j += 1;
            }
        } else if s.get(j) == Some(&b'\t') {
            j += 1;
        } else {
            continue;
        }
        if s.get(j).is_some_and(|&c| c != b'*' && !is_space(c)) {
            return source[k + 1..j].to_string();
        }
    }
    "    ".to_string()
}

fn indent_with(text: &str, pad: &str, unit: &str) -> String {
    let mut depth: i64 = 0;
    let mut lines = Vec::new();
    for line in text.split('\n') {
        let t = line.trim();
        let mask = mask_c(t);
        let lead = mask.bytes().take_while(|&b| b == b'}').count() as i64;
        lines.push(if t.is_empty() {
            String::new()
        } else {
            format!("{pad}{}{t}", unit.repeat((depth - lead).max(0) as usize))
        });
        depth += mask.bytes().filter(|&b| b == b'{').count() as i64;
        depth -= mask.bytes().filter(|&b| b == b'}').count() as i64;
    }
    lines.join("\n")
}

pub(super) fn region_text(tag: &str, role: &str, body: &str, pad: &str, unit: &str) -> String {
    let body = body.trim();
    let inner = if body.is_empty() {
        String::new()
    } else {
        indent_with(body, pad, unit) + "\n"
    };
    format!(
        "{pad}{}\n{inner}{pad}{}\n",
        docs_marker(tag, role, true),
        docs_marker(tag, role, false)
    )
}

pub(super) fn insert_at(source: &str, at: usize, text: &str) -> String {
    let s = source.as_bytes();
    let before = if at > 0 && s[at - 1] != b'\n' {
        "\n"
    } else {
        ""
    };
    let after = if at < s.len() && s[at] != b'\n' && !text.ends_with('\n') {
        "\n"
    } else {
        ""
    };
    format!("{}{before}{text}{after}{}", &source[..at], &source[at..])
}

pub(super) fn replace_region(source: &str, region: &Region, body: &str) -> String {
    let pad: String = source[region.start..]
        .chars()
        .take_while(|&c| c == ' ' || c == '\t')
        .collect();
    format!(
        "{}{}{}",
        &source[..region.start],
        region_text(&region.tag, &region.role, body, &pad, &indent_unit(source)),
        &source[region.end..]
    )
}

pub(super) fn retag_region(source: &str, region: &Region, tag: &str) -> String {
    format!(
        "{}{}{}{}{}",
        &source[..region.begin.0],
        docs_marker(tag, &region.role, true),
        &source[region.begin.1..region.close.0],
        docs_marker(tag, &region.role, false),
        &source[region.close.1..]
    )
}

pub(super) fn remove_region_tidy(source: &str, r: &Region) -> String {
    let s = source.as_bytes();
    let mut start = r.start;
    if start >= 2 && s[start - 1] == b'\n' && s[start - 2] == b'\n' && s.get(r.end) == Some(&b'\n')
    {
        start -= 1;
    }
    format!("{}{}", &source[..start], &source[r.end..])
}

pub(super) fn inside_region(regions: &[Region], at: usize) -> Option<&Region> {
    regions.iter().find(|r| at >= r.start && at < r.end)
}

pub(super) fn last_region<'a>(
    regions: &'a [Region],
    role: &str,
    from: usize,
    to: usize,
) -> Option<&'a Region> {
    regions
        .iter()
        .rev()
        .find(|r| r.role == role && r.start >= from && r.end <= to)
}
