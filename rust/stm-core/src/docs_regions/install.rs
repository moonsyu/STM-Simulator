//! Writing regions.

use super::*;

pub(super) enum Anchor<'a> {
    Role,
    FunctionEnd(&'a str),
}

fn definition_role(role: &str) -> bool {
    is_mx_init(role) && role != "MX_GPIO_Init"
}

fn insert_region(
    source: &str,
    tag: &str,
    role: &str,
    text: &str,
    anchor: &Anchor,
) -> Result<String, String> {
    let (at, level) = match anchor {
        Anchor::Role => anchor_for(source, role)?,
        Anchor::FunctionEnd(name) => function_end_anchor(source, name)?,
    };
    let s = source.as_bytes();
    let pad = if level == 0
        && definition_role(role)
        && at > 1
        && s[at - 1] == b'\n'
        && s[at - 2] != b'\n'
    {
        "\n"
    } else {
        ""
    };
    let unit = indent_unit(source);
    let text = region_text(tag, role, text, &unit.repeat(level), &unit);
    Ok(insert_at(source, at, &format!("{pad}{text}")))
}

fn set_region(
    source: &str,
    tag: &str,
    role: &str,
    text: &str,
    anchor: &Anchor,
) -> Result<String, String> {
    let regions = regions_of(source);
    let current = regions.iter().find(|r| r.tag == tag && r.role == role);
    if text.trim().is_empty() {
        return Ok(current.map_or_else(|| source.to_string(), |r| remove_region_tidy(source, r)));
    }
    match current {
        Some(r) => Ok(replace_region(source, r, text)),
        None => insert_region(source, tag, role, text, anchor),
    }
}

/// A region written once and owned by one device: left alone when another device has it.
fn shared_region(
    source: &str,
    tag: &str,
    role: &str,
    content: impl Fn(&str) -> String,
) -> Result<String, String> {
    if regions_of(source)
        .iter()
        .find(|r| r.role == role)
        .is_some_and(|r| r.tag != tag)
    {
        return Ok(source.to_string());
    }
    set_region(
        source,
        tag,
        role,
        &content(&without_docs_regions(source)),
        &Anchor::Role,
    )
}

fn has_call(source: &str, name: &str) -> Result<bool, String> {
    let main = main_loop(source)?.main;
    let mask = mask_c(source);
    Ok(find_call(&mask.as_bytes()[main.open..main.end], name).is_some())
}

/// The GPIO setup of a device as it goes into an MX_GPIO_Init that may not declare GPIO_InitStruct.
fn gpio_body(source: &str, body: &str) -> Result<String, String> {
    let stripped = without_gpio_declaration(body);
    if stripped.trim().is_empty() {
        return Ok(String::new());
    }
    let outside = without_docs_regions(source);
    let declared = c_functions(&outside)?
        .iter()
        .find(|f| f.name == "MX_GPIO_Init")
        .is_some_and(|f| {
            has_declaration(
                mask_c(&outside[f.open + 1..f.end - 1]).as_bytes(),
                "GPIO_InitTypeDef",
                "GPIO_InitStruct",
            )
        });
    Ok(
        if declared || !has_word(stripped.as_bytes(), "GPIO_InitStruct") {
            stripped
        } else {
            format!("{{\nGPIO_InitTypeDef GPIO_InitStruct = {{0}};\n{stripped}\n}}")
        },
    )
}

/// The existing function already calls the peripheral's HAL_<X>_Init(&handle) that the Docs body would add.
pub(super) fn initialises(source: &str, f: &Function, body: &str) -> bool {
    let mask = mask_c(body);
    match hal_init_call(mask.as_bytes()) {
        None => false,
        Some(call) => {
            let call = squeeze(call);
            let own = squeeze(mask_c(&source[f.start..f.end]).as_bytes());
            own.windows(call.len()).any(|w| w == call.as_slice())
        }
    }
}

fn install_function(source: &str, tag: &str, name: &str, body: &str) -> Result<String, String> {
    let regions = regions_of(source);
    let current = regions.iter().find(|r| r.role == name);
    if current.is_some_and(|r| r.tag != tag) {
        return Ok(source.to_string());
    }
    let definition = format!("static void {name}(void) {{\n{}\n}}", body.trim());
    let find = |text: &str| -> Result<Option<Function>, String> {
        Ok(c_functions(text)?.into_iter().find(|f| f.name == name))
    };
    let existing = find(source)?;
    let call_role = format!("{name}_CALL");
    let call = format!("{name}();");
    let mut source = if let Some(r) = current {
        let is_definition = existing
            .as_ref()
            .is_none_or(|f| f.start >= r.start && f.end <= r.end);
        replace_region(source, r, if is_definition { &definition } else { body })
    } else if let Some(f) = &existing {
        // An MX_<PERIPH>_Init already in the file (from the Pinout or the example) already initialises the
        // peripheral: adding the Docs body inside it would declare its locals twice and initialise twice.
        if initialises(source, f, body) {
            return if has_call(source, name)? {
                Ok(source.to_string())
            } else {
                insert_region(source, tag, &call_role, &call, &Anchor::Role)
            };
        }
        insert_region(source, tag, name, body, &Anchor::FunctionEnd(name))?
    } else {
        insert_region(source, tag, name, &definition, &Anchor::Role)?
    };
    let regions = regions_of(&source);
    let own = regions.iter().find(|r| r.role == name);
    let now = find(&source)?;
    let created = matches!((own, &now), (Some(r), Some(f)) if f.start >= r.start && f.end <= r.end);
    let proto_role = format!("{name}_PROTO");
    if created
        && !regions.iter().any(|r| r.role == proto_role)
        && !has_prototype(mask_c(&source).as_bytes(), name)
    {
        source = insert_region(
            &source,
            tag,
            &proto_role,
            &format!("static void {name}(void);"),
            &Anchor::Role,
        )?;
    }
    if !regions_of(&source).iter().any(|r| r.role == call_role) && !has_call(&source, name)? {
        source = insert_region(&source, tag, &call_role, &call, &Anchor::Role)?;
    }
    Ok(source)
}

/// The shared roles a module writes: a region with one of them is kept for the device, or handed to another device
/// that needs it when this one is removed.
pub fn module_needs(module: &Module) -> HashSet<String> {
    let mut needs: HashSet<String> = HashSet::from(["HEADERS".to_string()]);
    for (_, name) in &module.handles {
        needs.insert(format!("HANDLE_{name}"));
    }
    for (name, _) in &module.functions {
        needs.insert(name.clone());
        needs.insert(format!("{name}_PROTO"));
        needs.insert(format!("{name}_CALL"));
    }
    if let Some(coupled) = &module.coupled {
        for (name, _) in &module.functions {
            if let Some(group) = coupled.functions.get(name) {
                needs.insert(format!("INC_{group}"));
            }
        }
        for (_, name) in &module.handles {
            if let Some(group) = coupled.handles.get(name) {
                needs.insert(format!("INC_{group}"));
            }
        }
        if has_gpio(module) {
            if let Some(group) = coupled.functions.get("MX_GPIO_Init") {
                needs.insert(format!("INC_{group}"));
                needs.insert("MX_GPIO_Init_CALL".to_string());
            }
        }
    }
    needs
}

fn has_gpio(module: &Module) -> bool {
    !without_gpio_declaration(&module.gpio).trim().is_empty()
}

pub(super) enum Released {
    Source(String),
    NeedOthers,
}

fn release(source: &str, region: &Region, others: Option<&[Other]>) -> (Released, bool) {
    let Some(others) = others else {
        return (Released::NeedOthers, false);
    };
    match others
        .iter()
        .find(|o| o.tag != region.tag && o.needs.contains(&region.role))
    {
        Some(heir) => (
            Released::Source(retag_region(source, region, &heir.tag)),
            true,
        ),
        None => (Released::Source(remove_region_tidy(source, region)), false),
    }
}

/// `#include "<group>.h"` (with or without a folder) on a line of `text`.
fn includes_header(text: &str, group: &str) -> bool {
    let (plain, nested) = (format!("\"{group}.h\""), format!("/{group}.h\""));
    text.lines().any(|line| {
        let line = line.trim_start();
        line.starts_with('#')
            && line[1..].trim_start().starts_with("include")
            && (line.contains(&plain) || line.contains(&nested))
    })
}

/// main.c of a project with per-peripheral files: the header of the pair that holds the device's init code.
fn include_region(source: &str, tag: &str, group: &str) -> Result<String, String> {
    shared_region(source, tag, &format!("INC_{group}"), |outside| {
        if includes_header(outside, group) {
            String::new()
        } else {
            format!("#include \"{group}.h\"")
        }
    })
}

/// … and the call of its init function, when main does not call it yet.
fn call_region(source: &str, tag: &str, name: &str, before: &str) -> Result<String, String> {
    let role = format!("{name}_CALL");
    if regions_of(source).iter().any(|r| r.role == role) || has_call(source, name)? {
        return Ok(source.to_string());
    }
    let text = if before.trim().is_empty() {
        format!("{name}();")
    } else {
        format!("{{\n{}\n}}\n{name}();", before.trim())
    };
    insert_region(source, tag, &role, &text, &Anchor::Role)
}

/// Functions main.c defines itself: everything but a definition inside this device's own region.
fn defined_in_main(source: &str, tag: &str) -> Result<HashSet<String>, String> {
    let regions = regions_of(source);
    Ok(c_functions(source)?
        .into_iter()
        .filter(|f| {
            !regions
                .iter()
                .any(|r| r.tag == tag && r.role == f.name && f.start >= r.start && f.end <= r.end)
        })
        .map(|f| f.name)
        .collect())
}

/// Writes one device's regions into main.c. Regions of other devices are never touched; shared resources (headers,
/// handles, MX_<PERIPH>_Init) are written once and owned by one device. With per-peripheral files, the init functions
/// and handles those files define are included and called instead of written, and the bodies the files do not hold
/// yet are returned.
pub fn install_device_regions(
    source: &str,
    tag: &str,
    module: &Module,
    others: Option<&[Other]>,
) -> Result<Outcome<(String, Vec<FileRegion>)>, String> {
    let (_, broken) = docs_regions(source);
    if let Some(bad) = broken.iter().find(|b| b.tag == tag) {
        return Err(format!(
            "main.c의 {tag} {} 영역 표시가 손상되었습니다({}). 남은 STM-DOCS 표시를 복구하거나 삭제한 뒤 다시 적용하세요.",
            bad.role, bad.reason
        ));
    }
    main_loop(source)?;
    let need = module_needs(module);
    let mut source = source.to_string();
    loop {
        let regions = regions_of(&source);
        let Some(r) = regions.iter().find(|r| {
            r.tag == tag && !PER_DEVICE_ROLES.contains(&r.role.as_str()) && !need.contains(&r.role)
        }) else {
            break;
        };
        match release(&source, r, others).0 {
            Released::Source(next) => source = next,
            Released::NeedOthers => return Ok(Outcome::NeedOthers),
        }
    }
    source = set_region(&source, tag, "DECL", &module.declarations, &Anchor::Role)?;
    // Code the program already has outside Docs regions (e.g. the device's own HAL example) is not added a second time.
    let present = |source: &str, text: &str| {
        !text.trim().is_empty() && {
            let outside = without_docs_regions(source);
            loose_find(&outside, text, 0, outside.len()).is_some()
        }
    };
    let init = if present(&source, &module.init) {
        String::new()
    } else {
        scoped(&module.init)
    };
    source = set_region(&source, tag, "INIT", &init, &Anchor::Role)?;
    let step = if present(&source, &module.step) {
        String::new()
    } else {
        scoped(&module.step)
    };
    source = set_region(&source, tag, "LOOP", &step, &Anchor::Role)?;

    let mut file_regions = Vec::new();
    let own = defined_in_main(&source, tag)?;
    // The pair that defines `name`, unless main.c defines the function itself.
    let pair_of = |name: &str| -> Option<&Coupled> {
        module
            .coupled
            .as_ref()
            .filter(|c| c.functions.contains_key(name) && !own.contains(name))
    };
    if has_gpio(module) {
        if let Some(coupled) = pair_of("MX_GPIO_Init") {
            let group = &coupled.functions["MX_GPIO_Init"];
            source = set_region(&source, tag, "MX_GPIO_Init", "", &Anchor::Role)?;
            source = include_region(&source, tag, group)?;
            source = call_region(&source, tag, "MX_GPIO_Init", "")?;
            if !coupled.in_pair || coupled.stored.contains(group) {
                file_regions.push(FileRegion {
                    group: group.clone(),
                    function: "MX_GPIO_Init".into(),
                    body: module.gpio.clone(),
                });
            }
        } else {
            source = ensure_gpio_init(&source)?;
            let body = gpio_body(&source, &module.gpio)?;
            source = set_region(
                &source,
                tag,
                "MX_GPIO_Init",
                &body,
                &Anchor::FunctionEnd("MX_GPIO_Init"),
            )?;
        }
    } else {
        source = set_region(&source, tag, "MX_GPIO_Init", "", &Anchor::Role)?;
    }
    source = shared_region(&source, tag, "HEADERS", |outside| {
        DOCS_INCLUDES
            .iter()
            .filter(|line| !outside.contains(&line[9..]))
            .copied()
            .collect::<Vec<_>>()
            .join("\n")
    })?;
    for (kind, name) in &module.handles {
        let role = format!("HANDLE_{name}");
        let pair = module.coupled.as_ref().and_then(|c| c.handles.get(name));
        let declared = has_declaration(
            mask_c(&without_docs_regions(&source)).as_bytes(),
            kind,
            name,
        );
        let theirs = regions_of(&source)
            .iter()
            .any(|r| r.role == role && r.tag != tag);
        match pair {
            Some(group) if !declared && !theirs => {
                source = set_region(&source, tag, &role, "", &Anchor::Role)?;
                source = include_region(&source, tag, group)?;
            }
            _ => {
                source = shared_region(&source, tag, &role, |outside| {
                    if has_declaration(mask_c(outside).as_bytes(), kind, name) {
                        String::new()
                    } else {
                        format!("{kind} {name};")
                    }
                })?;
            }
        }
    }
    for (name, body) in &module.functions {
        match pair_of(name) {
            Some(coupled) => {
                let group = &coupled.functions[name];
                source = set_region(&source, tag, name, "", &Anchor::Role)?;
                source = set_region(&source, tag, &format!("{name}_PROTO"), "", &Anchor::Role)?;
                source = include_region(&source, tag, group)?;
                let before = coupled.before.get(name).map_or("", String::as_str);
                source = call_region(&source, tag, name, before)?;
                if !coupled.in_pair || coupled.stored.contains(group) {
                    file_regions.push(FileRegion {
                        group: group.clone(),
                        function: name.clone(),
                        body: body.clone(),
                    });
                }
            }
            None => source = install_function(&source, tag, name, body)?,
        }
    }
    Ok(Outcome::Done((source, file_regions)))
}

/// Removes one device's regions by marker, whatever was edited inside them.
pub fn remove_device_regions(
    source: &str,
    tag: &str,
    others: Option<&[Other]>,
) -> Outcome<(String, RemoveReport)> {
    let mut report = RemoveReport {
        missing: docs_regions(source)
            .1
            .iter()
            .filter(|b| b.tag == tag)
            .map(|b| format!("{}: {}", b.role, b.reason))
            .collect(),
        ..RemoveReport::default()
    };
    let mut source = source.to_string();
    loop {
        let regions = regions_of(&source);
        let Some(r) = regions.iter().find(|r| r.tag == tag) else {
            break;
        };
        if PER_DEVICE_ROLES.contains(&r.role.as_str()) {
            source = remove_region_tidy(&source, r);
            report.removed += 1;
        } else {
            match release(&source, r, others) {
                (Released::NeedOthers, _) => return Outcome::NeedOthers,
                (Released::Source(next), retagged) => {
                    source = next;
                    if retagged {
                        report.retagged += 1;
                    } else {
                        report.removed += 1;
                    }
                }
            }
        }
    }
    Outcome::Done((source, report))
}

/// A register-level body for a function of a per-peripheral file (`gpio.c`, `i2c.c` …): one region at the end of
/// the function, owned by one device as in main.c. An empty body takes the device's region out.
pub fn set_file_function_region(
    source: &str,
    tag: &str,
    name: &str,
    body: &str,
) -> Result<String, String> {
    let per_device = PER_DEVICE_ROLES.contains(&name);
    if !per_device
        && regions_of(source)
            .iter()
            .any(|r| r.role == name && r.tag != tag)
    {
        return Ok(source.to_string());
    }
    // A function that already initialises the peripheral (HAL_<X>_Init(&handle)) is not given the body a second time.
    if name != "MX_GPIO_Init"
        && !regions_of(source)
            .iter()
            .any(|r| r.role == name && r.tag == tag)
    {
        if let Some(f) = c_functions(source)?.iter().find(|f| f.name == name) {
            if initialises(source, f, body) {
                return Ok(source.to_string());
            }
        }
    }
    let body = if name == "MX_GPIO_Init" {
        gpio_body(source, body)?
    } else {
        body.to_string()
    };
    set_region(source, tag, name, &body, &Anchor::FunctionEnd(name))
}

/// What the per-peripheral sources define: init function → pair and handle → pair ("MX_I2C1_Init" → "i2c",
/// "hi2c1" → "i2c"), read from the generated `<pair>.c` files (`void MX_…_Init(void) {`, `…_HandleTypeDef name;`).
pub fn coupling_of(
    files: &[(String, String)],
) -> (HashMap<String, String>, HashMap<String, String>) {
    let (mut functions, mut handles) = (HashMap::new(), HashMap::new());
    for (name, text) in files {
        let base = name.rsplit('/').next().unwrap_or(name);
        let Some(group) = base.strip_suffix(".c") else {
            continue;
        };
        for line in text.lines() {
            let line = line.trim_end();
            if let Some(function) = line
                .strip_prefix("void ")
                .and_then(|l| l.strip_suffix("(void) {"))
            {
                if is_mx_init(function) {
                    functions.insert(function.to_string(), group.to_string());
                }
            } else if let Some((kind, handle)) =
                line.strip_suffix(';').and_then(|l| l.split_once(' '))
            {
                if kind.ends_with("_HandleTypeDef")
                    && kind.bytes().all(is_word)
                    && !handle.is_empty()
                    && handle.bytes().all(is_word)
                {
                    handles.insert(handle.to_string(), group.to_string());
                }
            }
        }
    }
    (functions, handles)
}
