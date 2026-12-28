//! Applying a device's example to a project and taking it out again (`src/device-assistance.js` before 1.63.82, feature
//! 62): the circuit, the Pinout settings, the regions in main.c and in the per-peripheral files.

use super::circuit::{
    allocate_pins, bind_parts, convert, list_mut, part_of, repair_wiring, values, wires, Report,
    Target,
};
use super::legacy;
use super::recipe::{expected_nets, parts, primary_part, recipe_for, recipe_id, terminal, Pins};
use super::snippets::{
    body_of, entries, example_statements, expand_registers, function_of, functions, register_cards,
    register_setup, remap_gpio_calls, text,
};
use super::{family_of, is_f1};
use crate::circuit::wiring_topology;
use crate::csedit::{checksum, replace_identifiers};
use crate::docs_regions::{
    coupling_of, docs_regions, install_device_regions, module_needs, remove_device_regions,
    set_file_function_region, Coupled, FileRegion, Module, Other, Outcome, RemoveReport,
};
use crate::examples::Boards;
use crate::js_re;
use crate::jsre;
use crate::mcu::js_display;
use crate::mcuconfig::{irq_for_pin, validate_mcu};
use crate::parts::{terminal_keys, terminal_label};
use crate::pfiles::{generate_hal, generated_sources, peripheral_files};
use crate::place::attachments;
use crate::raconfig::{to_num, truthy};
use regex_lite::Captures;
use serde_json::{json, Map, Value};
use std::collections::{HashMap, HashSet};

type R<T> = Result<T, String>;

const OLD_FILE: &str = "stm_device_docs.c";
const OLD_HEADER: &str = "stm_device_docs.h";

/// What stays the same while one example is applied or removed.
pub struct Context<'a> {
    boards: Boards<'a>,
    pins: Pins,
}
impl<'a> Context<'a> {
    pub fn new(active: &'a str, wiring: &'a str) -> Self {
        Context {
            boards: Boards { active, wiring },
            pins: Pins::new(active),
        }
    }
    fn recipe(&self, kind: &str, project: &Value) -> R<Value> {
        recipe_for(kind, is_f1(project), &self.boards)
    }
}
fn bindings(project: &Value) -> &[Value] {
    project["deviceDocs"]["bindings"]
        .as_array()
        .map_or(&[], Vec::as_slice)
}
fn bindings_mut(project: &mut Value) -> R<&mut Vec<Value>> {
    list_mut(&mut project["deviceDocs"], "bindings")
}
fn tag_of(binding: &Value) -> String {
    format!("{}:{}", text(binding, "type"), text(binding, "key"))
}
fn has(list: &Value, key: &str) -> bool {
    list.get(key).is_some_and(truthy)
}

// ---------- the code of one device ----------

/// Text of an example with the pins and peripherals the device has in the project.
pub fn remap_code(source: &str, binding: &Value, sample: &Value) -> R<String> {
    let empty = Map::new();
    let moved = binding["pins"].as_object().unwrap_or(&empty);
    let mut calls: Vec<String> = Vec::new();
    let source = remap_gpio_calls(source, moved, |call| {
        calls.push(call);
        format!("DOCS_GPIO_PAIR_{}", calls.len() - 1)
    })?;
    let handle = |id: &str| {
        if crate::periph::is_serial(id) {
            crate::periph::serial_handle(id)
        } else {
            format!("h{}", id.to_lowercase())
        }
    };
    let mut names = Map::new();
    for (old, next) in entries(binding, "peripherals") {
        let next = js_display(Some(next));
        names.insert(old.clone(), json!(next));
        names.insert(handle(old), json!(handle(&next)));
        names.insert(format!("{old}_IRQn"), json!(format!("{next}_IRQn")));
    }
    let channels = crate::mcu::routes_of(&crate::mcu::profile(crate::mcu::DEFAULT_FAMILY)?);
    let number = |pin: &str| super::snippets::line_of(pin);
    for (old, next) in moved {
        let next = next.as_str().unwrap_or("");
        let function = function_of(&sample["mcu"]["pins"][old.as_str()]);
        if function == "GPIO_EXTI" {
            names.insert(
                format!("GPIO_PIN_{}", number(old)),
                json!(format!("GPIO_PIN_{}", number(next))),
            );
        }
        if let Some(own) = function.strip_prefix("ADC1_IN") {
            let channel = entries(&channels, "ADC1")
                .find(|(_, pins)| pins.as_array().is_some_and(|l| l.iter().any(|p| p == next)))
                .and_then(|(channel, _)| channel.get(2..));
            if let Some(channel) = channel {
                names.insert(
                    format!("ADC_CHANNEL_{own}"),
                    json!(format!("ADC_CHANNEL_{channel}")),
                );
            }
        }
    }
    let source = replace_identifiers(&source, &Value::Object(names));
    js_re!(PAIR, r"DOCS_GPIO_PAIR_(\d+)");
    Ok(PAIR
        .replace_all(&source, |m: &Captures| {
            m[1].parse::<usize>()
                .ok()
                .and_then(|i| calls.get(i).cloned())
                .unwrap_or_else(|| "undefined".into())
        })
        .into_owned())
}
/// An I2C address in an example's code (`0x3c << 1`) as another one.
pub fn readdress(sample: &mut Value, from: &Value, to: &Value) {
    let hex = |v: &Value| format!("0x{:x}", v.as_u64().unwrap_or(0));
    let old = jsre::re(&format!(r"(?i){}(\s*<<\s*1)", hex(from)));
    let code = old
        .replace_all(text(sample, "code"), format!("{}${{1}}", hex(to)))
        .into_owned();
    sample["code"] = json!(code);
}
/// The Pinout settings of a project that are the device's.
pub fn own_config(project: &Value, binding: &Value) -> Value {
    let mcu = &project["mcu"];
    let pick = |kind: &str| -> Map<String, Value> {
        values(binding, kind)
            .into_iter()
            .filter_map(|id| {
                let own = mcu[kind].get(&id).filter(|v| truthy(v))?.clone();
                Some((id, own))
            })
            .collect()
    };
    let (pins, peripherals) = (pick("pins"), pick("peripherals"));
    let exti: Vec<String> = pins
        .iter()
        .filter(|(_, c)| function_of(c) == "GPIO_EXTI")
        .map(|(pin, _)| irq_for_pin(pin))
        .collect();
    let nvic: Map<String, Value> = entries(mcu, "nvic")
        .filter(|(irq, _)| {
            exti.contains(irq)
                || peripherals
                    .keys()
                    .any(|id| irq.starts_with(&format!("{id}_")))
        })
        .map(|(irq, v)| (irq.clone(), v.clone()))
        .collect();
    let mut out = mcu.clone();
    if let Some(fields) = out.as_object_mut() {
        fields.shift_remove("dma");
        fields.insert("pins".into(), Value::Object(pins));
        fields.insert("peripherals".into(), Value::Object(peripherals));
        fields.insert("nvic".into(), Value::Object(nvic));
    }
    out
}
fn config_with(config: &Value, changes: &[(&str, Value)]) -> Value {
    let mut out = config.clone();
    for (key, value) in changes {
        out[*key] = value.clone();
    }
    out
}
fn binding_sample(binding: &Value, project: &Value, context: &Context) -> R<Value> {
    let kind = text(binding, "type");
    let mut sample = context.recipe(kind, project)?;
    let Some(template) = primary_part(&sample, kind) else {
        return Ok(sample);
    };
    let id = text(template, "id").to_string();
    let serving = binding["parts"].get(&id);
    let chosen = parts(project)
        .iter()
        .find(|p| p.get("id").is_some() && p.get("id") == serving);
    if let (Some(from), Some(to)) = (
        template.get("address").cloned(),
        chosen.and_then(|p| p.get("address")).cloned(),
    ) {
        if from != to {
            readdress(&mut sample, &from, &to);
        }
        if let Some(own) = list_mut(&mut sample, "components")?
            .iter_mut()
            .find(|p| p["type"] == kind)
        {
            own["address"] = to;
        }
    }
    Ok(sample)
}
fn chosen_cards(config: &Value, binding: &Value, sample: &Value) -> R<Vec<Value>> {
    let api = text(binding, "api");
    let mut cards = register_cards(config, text(binding, "type"), sample);
    cards.retain(|c| api == "all" || c["id"] == api);
    if cards.is_empty() {
        return Err("해당 장치에서 사용할 수 없는 레지스터 예제입니다.".into());
    }
    Ok(cards)
}
js_re!(C_NAME, r"\.c$");
fn base_of(name: &str) -> &str {
    name.rsplit('/').next().unwrap_or(name)
}
/// A generated `.c` the project keeps as a file.
fn is_pair(f: &Value) -> bool {
    f["origin"] == "gen" && C_NAME.is_match(text(f, "name"))
}
fn files(project: &Value) -> &[Value] {
    project["firmware"]["files"]
        .as_array()
        .map_or(&[], Vec::as_slice)
}
/// Feature 51: a project that generates a pair of .c/.h files per peripheral has the device's init code in gpio.c,
/// i2c.c … (the generator writes it from the Pinout settings Docs changed). This tells the installer which pair defines
/// an init function or a handle, so main.c includes and calls instead of defining them again. `in_pair` false: a
/// register-level body the pair does not hold — it is put into the pair's function. `stored`: pairs the project keeps as
/// files (an example's hand-written init, a file the user edited) — the generator does not write those, so the device's
/// init code is added to their functions as Docs regions.
fn coupling(
    config: &Value,
    project: &Value,
    in_pair: bool,
    before: HashMap<String, String>,
) -> Option<Coupled> {
    if !has(config, "coupleFiles") {
        return None;
    }
    let pairs = peripheral_files(&validate_mcu(config).ok()?, false, false).ok()?;
    let (functions, handles) = coupling_of(&pairs);
    let stored = files(project)
        .iter()
        .filter(|f| is_pair(f))
        .map(|f| base_of(text(f, "name")).trim_end_matches(".c").to_string())
        .collect();
    Some(Coupled {
        functions,
        handles,
        before,
        in_pair,
        stored,
    })
}
js_re!(
    ADC_CLOCK,
    r"(?m)^[ \t]*RCC_PeriphCLKInitTypeDef[\s\S]*?HAL_RCCEx_PeriphCLKConfig[^\n]*\n"
);
js_re!(HANDLE, r"(?m)^(\w+_HandleTypeDef)\s+(\w+)\s*;");
js_re!(INIT_NAME, r"^MX_\w+_Init$");
fn slot_of(project: &Value, binding: &Value) -> String {
    match binding.get("slot").filter(|s| !s.is_null()) {
        Some(slot) => js_display(Some(slot)),
        None => bindings(project)
            .iter()
            .position(|b| b["key"] == binding["key"])
            .map_or("-1".into(), |i| i.to_string()),
    }
}
fn prefix_of(project: &Value, binding: &Value) -> String {
    format!("STM_D{}_", slot_of(project, binding))
}
/// The code one device contributes: user-facing statements for main and its CubeMX-style init pieces.
pub fn device_module(binding: &Value, project: &Value, context: &Context) -> R<Module> {
    let sample = binding_sample(binding, project, context)?;
    let prefix = prefix_of(project, binding);
    let config = own_config(project, binding);
    if binding["mode"] == "baremetal" {
        return register_module(binding, project, &sample, &prefix, &config);
    }
    let family = sample["mcu"]["family"]
        .as_str()
        .unwrap_or(crate::mcu::DEFAULT_FAMILY);
    let parsed =
        crate::chal::compile_hal(text(&sample, "code"), &[], family).map_err(|e| e.message)?;
    let declared: Vec<(&str, &str)> = parsed["globals"]
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|g| g["declarations"].as_array().into_iter().flatten())
        .map(|d| (text(d, "type"), text(d, "name")))
        .collect();
    let is_handle = |kind: &str| kind.ends_with("_HandleTypeDef");
    let own: HashSet<&str> = declared
        .iter()
        .filter(|(kind, _)| is_handle(kind))
        .map(|(_, name)| *name)
        .collect();
    let names: Map<String, Value> = declared
        .iter()
        .filter(|(_, name)| !own.contains(name))
        .map(|(_, name)| (name.to_string(), json!(format!("{prefix}{name}"))))
        .collect();
    let names = Value::Object(names);
    let example = example_statements(&sample, text(binding, "api"), &prefix)?;
    let map = |t: &str| remap_code(&replace_identifiers(t, &names), binding, &sample);
    let channel = entries(&config, "pins")
        .find_map(|(_, c)| function_of(c).strip_prefix("ADC1_"))
        .map(|f| f.get(2..).unwrap_or(""));
    let adc_select = channel.map_or(String::new(), |channel| {
        let time = if config["family"] == crate::examples::port::F1 {
            "ADC_SAMPLETIME_239CYCLES_5"
        } else {
            "ADC_SAMPLETIME_3CYCLES"
        };
        format!("ADC_ChannelConfTypeDef docsChannel = {{0}}; docsChannel.Channel = ADC_CHANNEL_{channel}; docsChannel.Rank = 1; docsChannel.SamplingTime = {time}; HAL_ADC_ConfigChannel(&hadc1, &docsChannel);\n")
    });
    let uses = ["pins", "peripherals"]
        .iter()
        .any(|key| entries(&config, key).next().is_some());
    let generated = if uses {
        generate_hal(
            &config_with(&config, &[("coupleFiles", json!(false))]),
            false,
            false,
        )?
    } else {
        String::new()
    };
    let made = functions(&generated)?;
    let body = |name: &str| {
        made.iter()
            .find(|f| f.name == name)
            .map_or("", |f| body_of(&generated, f))
    };
    // F1: the ADC clock (PCLK2 / ADCPRE <= 14 MHz) is set in the generated SystemClock_Config, which Docs does not
    // replace; a Docs-created MX_ADC1_Init sets it first.
    let adc_clock = ADC_CLOCK
        .find(body("SystemClock_Config"))
        .map_or("", |m| m.as_str());
    let mut handles: Vec<(String, String)> = Vec::new();
    for m in HANDLE.captures_iter(&generated) {
        match handles.iter_mut().find(|(_, name)| *name == m[2]) {
            Some(own) => own.0 = m[1].to_string(),
            None => handles.push((m[1].to_string(), m[2].to_string())),
        }
    }
    for (kind, name) in declared.iter().filter(|(kind, _)| is_handle(kind)) {
        let name = remap_code(name, binding, &sample)?;
        if !handles.iter().any(|(_, own)| *own == name) {
            handles.push((kind.to_string(), name));
        }
    }
    let inits = made
        .iter()
        .filter(|f| INIT_NAME.is_match(&f.name) && f.name != "MX_GPIO_Init")
        .map(|f| {
            let body = body_of(&generated, f);
            let clock = if f.name == "MX_ADC1_Init" {
                adc_clock
            } else {
                ""
            };
            (f.name.clone(), format!("{clock}{body}"))
        })
        .collect();
    let before = if jsre::trim(adc_clock).is_empty() {
        HashMap::new()
    } else {
        HashMap::from([("MX_ADC1_Init".to_string(), adc_clock.to_string())])
    };
    Ok(Module {
        declarations: map(&example.globals)?,
        init: map(&example.init)?,
        step: adc_select + &map(&example.step)?,
        gpio: body("MX_GPIO_Init").to_string(),
        functions: inits,
        handles,
        coupled: if generated.is_empty() {
            None
        } else {
            coupling(&config, project, true, before)
        },
    })
}
fn register_module(
    binding: &Value,
    project: &Value,
    sample: &Value,
    prefix: &str,
    config: &Value,
) -> R<Module> {
    let cards = chosen_cards(config, binding, sample)?;
    let setup = |c: &Value| {
        let lines = register_setup(c);
        let own: Vec<&str> = lines
            .split('\n')
            .filter(|line| *line != "SystemCoreClockUpdate();")
            .collect();
        own.join("\n")
    };
    let filled = |t: &str| !jsre::trim(t).is_empty();
    let mut functions = Vec::new();
    for (id, s) in entries(config, "peripherals").filter(|(_, s)| has(s, "enabled")) {
        let alone = config_with(
            config,
            &[
                ("pins", json!({})),
                ("peripherals", json!({ id.as_str(): s })),
            ],
        );
        let body = setup(&alone);
        if filled(&body) {
            functions.push((format!("MX_{id}_Init"), expand_registers(&body, prefix)?));
        }
    }
    let step = if cards.len() == 1 {
        text(&cards[0], "code").to_string()
    } else {
        let blocks: Vec<String> = cards
            .iter()
            .map(|c| format!("{{\n{}\n}}", text(c, "code")))
            .collect();
        blocks.join("\n")
    };
    let gpio = setup(&config_with(config, &[("peripherals", json!({}))]));
    Ok(Module {
        declarations: String::new(),
        init: "SystemCoreClockUpdate();".into(),
        step: expand_registers(&format!("{step}\nBM_delay(100);"), prefix)?,
        gpio: if filled(&gpio) {
            expand_registers(&gpio, prefix)?
        } else {
            String::new()
        },
        functions,
        handles: Vec::new(),
        coupled: coupling(config, project, false, HashMap::new()),
    })
}
/// The other applied devices and the shared pieces each needs.
fn others(project: &Value, binding: &Value, context: &Context) -> Vec<Other> {
    bindings(project)
        .iter()
        .filter(|b| b["key"] != binding["key"])
        .map(|b| Other {
            tag: tag_of(b),
            needs: device_module(b, project, context)
                .map(|m| module_needs(&m))
                .unwrap_or_default(),
        })
        .collect()
}
/// main.c with a device's regions, and the bodies that belong in per-peripheral files. The other devices are worked out
/// only when a shared region has to change hands.
fn install(project: &Value, binding: &Value, context: &Context) -> R<(String, Vec<FileRegion>)> {
    let (code, tag) = (text(project, "code"), tag_of(binding));
    let module = device_module(binding, project, context)?;
    if let Outcome::Done(done) = install_device_regions(code, &tag, &module, None)? {
        return Ok(done);
    }
    let others = others(project, binding, context);
    match install_device_regions(code, &tag, &module, Some(&others))? {
        Outcome::Done(done) => Ok(done),
        Outcome::NeedOthers => Err("장치 Docs 영역을 정리하지 못했습니다.".into()),
    }
}
fn uninstall(
    source: &str,
    tag: &str,
    others: impl FnOnce() -> Vec<Other>,
) -> R<(String, RemoveReport)> {
    if let Outcome::Done(done) = remove_device_regions(source, tag, None) {
        return Ok(done);
    }
    match remove_device_regions(source, tag, Some(&others())) {
        Outcome::Done(done) => Ok(done),
        Outcome::NeedOthers => Err("장치 Docs 영역을 정리하지 못했습니다.".into()),
    }
}
fn install_binding(project: &mut Value, binding: &Value, context: &Context) -> R<()> {
    let (code, _) = install(project, binding, context)?;
    project["code"] = json!(code);
    Ok(())
}
/// Feature 51: the per-peripheral files the project stores, after Docs changed the applied devices. A pair the generator
/// writes has the device's init code already (it comes from the Pinout settings Docs changed). A stored pair (an
/// example's hand-written init, a file the user edited) and a register-level body get it as a Docs region in the init
/// function: regions of devices that are gone are taken out, the applied devices' are written, and a file Docs made that
/// is back to the generated text is not kept.
fn sync_pair_files(project: &mut Value, context: &Context) -> R<()> {
    if !has(&project["mcu"], "coupleFiles") || project["firmware"]["mode"] != "hal" {
        return Ok(());
    }
    let applied = bindings(project).to_vec();
    let tags: HashSet<String> = applied.iter().map(tag_of).collect();
    for f in list_mut(&mut project["firmware"], "files")? {
        if !is_pair(f) {
            continue;
        }
        let own = text(f, "text").to_string();
        let mut body = own.clone();
        let mut gone: Vec<String> = Vec::new();
        for r in docs_regions(&own).0 {
            if !tags.contains(&r.tag) && !gone.contains(&r.tag) {
                gone.push(r.tag);
            }
        }
        for tag in gone {
            body = uninstall(&body, &tag, Vec::new)?.0;
        }
        if body != own {
            f["text"] = json!(body);
        }
    }
    let stores = files(project).iter().any(is_pair);
    let mut pairs: Option<Vec<(String, String)>> = None;
    for b in &applied {
        // A HAL example's init code is what the generator writes into the pair.
        if b["mode"] != "baremetal" && !stores {
            continue;
        }
        let Ok((_, regions)) = install(project, b, context) else {
            continue;
        };
        for r in regions {
            let base = format!("{}.c", r.group);
            let at = files(project)
                .iter()
                .position(|f| base_of(text(f, "name")) == base);
            let at = match at {
                Some(at) if files(project)[at]["origin"] != "gen" => continue, // the user's own file of that name
                Some(at) => at,
                None => {
                    if pairs.is_none() {
                        pairs = Some(peripheral_files(&project["mcu"], false, false)?);
                    }
                    let made = pairs.iter().flatten().find(|(name, _)| *name == base);
                    let Some((_, body)) = made else { continue };
                    let own = json!({"name": format!("Core/Src/{base}"), "text": body, "origin": "gen", "base": body});
                    let list = list_mut(&mut project["firmware"], "files")?;
                    list.push(own);
                    list.len() - 1
                }
            };
            let f = &mut list_mut(&mut project["firmware"], "files")?[at];
            let body = set_file_function_region(text(f, "text"), &tag_of(b), &r.function, &r.body)?;
            f["text"] = json!(body);
        }
    }
    list_mut(&mut project["firmware"], "files")?
        .retain(|f| !(is_pair(f) && f["base"].is_string() && f["text"] == f["base"]));
    Ok(())
}

// ---------- code written by versions before per-device markers ----------

js_re!(GPIO_STRUCT, r"(?m)^\s*GPIO_InitTypeDef[^\n]*\n");
js_re!(GPIO_CLOCK, r"(?m)^\s*__HAL_RCC_GPIO\w_CLK_ENABLE\(\);\s*$");
js_re!(BRACES, r"[{}\s]");
/// What a device's code was before 0.26.1, with what each piece is called in the report.
fn legacy_texts(binding: &Value, project: &Value, context: &Context) -> R<Vec<(String, String)>> {
    let module = device_module(binding, project, context)?;
    let config = own_config(project, binding);
    let block = |t: &str| format!("{{\n{t}\n}}");
    let mut texts: Vec<(String, String)> = Vec::new();
    if binding["mode"] == "baremetal" {
        let sample = binding_sample(binding, project, context)?;
        let prefix = prefix_of(project, binding);
        let cards = chosen_cards(&config, binding, &sample)?;
        let setup = expand_registers(&register_setup(&config), &prefix)?;
        let step = format!("{}\nBM_delay(100);", text(&cards[0], "code"));
        texts.push(("INIT".into(), block(&setup)));
        texts.push(("LOOP".into(), block(&expand_registers(&step, &prefix)?)));
    } else {
        texts.push(("DECL".into(), module.declarations.clone()));
        texts.push(("INIT".into(), block(&module.init)));
        texts.push(("LOOP".into(), block(&module.step)));
    }
    // GPIO setup was generated for all devices together; this device's per-pin blocks are removed.
    for (pin, c) in entries(&config, "pins") {
        let alone = config_with(
            &config,
            &[
                ("pins", json!({ pin.as_str(): c })),
                ("peripherals", json!({})),
                ("nvic", json!({})),
            ],
        );
        let Ok(made) = generate_hal(&alone, false, true) else {
            continue;
        };
        let Ok(all) = functions(&made) else { continue };
        let body = all
            .iter()
            .find(|f| f.name == "MX_GPIO_Init")
            .map_or("", |f| body_of(&made, f));
        let body = GPIO_STRUCT.replace(body, "");
        let body = GPIO_CLOCK.replace_all(&body, "").into_owned();
        texts.push((format!("MX_GPIO_Init {pin}"), body));
    }
    texts.retain(|(_, t)| !BRACES.replace_all(t, "").is_empty());
    Ok(texts)
}
/// Takes a device's code of an older version out of main.c by its text. How many pieces went, and those not found.
fn remove_legacy_code(
    project: &mut Value,
    binding: &Value,
    context: &Context,
) -> R<(usize, Vec<String>)> {
    let mut code = text(project, "code").to_string();
    let (mut removed, mut missing) = (0, Vec::new());
    for (label, snippet) in legacy_texts(binding, project, context)? {
        match legacy::cut_loose(&code, &snippet) {
            Some(next) => {
                code = next;
                removed += 1;
            }
            None => missing.push(format!(
                "{label}: 이전 버전 코드와 일치하는 부분을 찾지 못했습니다"
            )),
        }
    }
    project["code"] = json!(legacy::drop_empty_regions(&code));
    Ok((removed, missing))
}
fn drop_key(v: &mut Value, key: &str) {
    if let Some(fields) = v.as_object_mut() {
        fields.shift_remove(key);
    }
}
/// Unedited regions written by 0.23–0.26.0 are converted to per-device markers.
fn migrate_legacy(project: &mut Value, skip: &Value, context: &Context) -> R<bool> {
    let code = text(project, "code");
    if legacy::names(code).is_empty() {
        return Ok(false);
    }
    let docs = &project["deviceDocs"];
    if !has(docs, "inlineChecksum")
        || docs["inlineChecksum"].as_str() != Some(&legacy::managed_checksum(code)?)
    {
        return Ok(false);
    }
    project["code"] = json!(legacy::strip(code)?);
    drop_key(&mut project["deviceDocs"], "inlineChecksum");
    for b in bindings(project).to_vec() {
        if b["key"] != skip["key"] {
            install_binding(project, &b, context)?;
        }
    }
    Ok(true)
}
fn clean_old_files(project: &mut Value) -> R<()> {
    for (name, key) in [(OLD_FILE, "checksum"), (OLD_HEADER, "headerChecksum")] {
        if let Some(f) = files(project).iter().find(|f| f["name"] == name) {
            let docs = &project["deviceDocs"];
            if !has(docs, key) || docs[key].as_str() != Some(&checksum(text(f, "text"))) {
                return Err("stm_device_docs 파일이 직접 수정되어 있습니다. 수정 내용을 다른 소스 파일로 옮긴 뒤 Docs 파일을 삭제하면 새로 생성할 수 있습니다.".into());
            }
        }
    }
    project["code"] = json!(legacy::clean_main(text(project, "code"))?);
    let mut kept = Vec::new();
    for f in files(project) {
        if f["name"] == OLD_FILE || f["name"] == OLD_HEADER {
            continue;
        }
        let mut f = f.clone();
        f["text"] = json!(legacy::remove_hooks(text(&f, "text"))?);
        kept.push(f);
    }
    project["firmware"] = json!({"mode": "hal", "files": kept});
    drop_key(&mut project["deviceDocs"], "checksum");
    drop_key(&mut project["deviceDocs"], "headerChecksum");
    Ok(())
}

// ---------- applying ----------

/// Whether the applied examples need the ARM build: the simulator's interpreter runs no register-level code.
fn needs_arm(project: &Value, context: &Context) -> R<bool> {
    for b in bindings(project) {
        if b["mode"] == "baremetal" {
            return Ok(true);
        }
        let sample = recipe_for(text(b, "type"), false, &context.boards)?;
        if sample["ide"]["native"]["target"] == "arm" {
            return Ok(true);
        }
    }
    Ok(false)
}
fn update_target(project: &mut Value, original: &Value, context: &Context) -> R<bool> {
    let bare = needs_arm(project, context)?;
    if bare {
        if project["ide"].is_null() {
            project["ide"] = json!({"breakpoints": [], "watches": []});
        }
        let own = &project["ide"]["native"]["configuration"];
        let configuration = if truthy(own) {
            own.clone()
        } else {
            json!("Debug")
        };
        project["ide"]["native"] = json!({"target": "arm", "configuration": configuration});
    } else if project["ide"]["native"]["target"] == "arm" && needs_arm(original, context)? {
        project["ide"]["native"]["target"] = json!("simulator");
    }
    Ok(bare)
}
/// Compiles a project as the simulator will.
fn compile(project: &Value) -> R<()> {
    let made = generated_sources(project)
        .into_iter()
        .map(|(name, text)| json!({"name": name, "text": text}));
    let sources: Vec<Value> = files(project).iter().cloned().chain(made).collect();
    let family = project["mcu"]["family"]
        .as_str()
        .unwrap_or(crate::mcu::DEFAULT_FAMILY);
    crate::chal::compile_hal(text(project, "code"), &sources, family)
        .map(|_| ())
        .map_err(|e| e.message)
}
fn component_of<'a>(project: &'a Value, target: &Value) -> Option<&'a Value> {
    let id = target.get("id").filter(|_| target["type"] == "part")?;
    parts(project).iter().find(|p| p.get("id") == Some(id))
}
/// The key a target's example is kept by.
pub fn binding_key(project: &Value, target: &Value) -> Option<String> {
    if let Some(id) = component_of(project, target)
        .map(|c| text(c, "id"))
        .filter(|id| !id.is_empty())
    {
        return Some(id.to_string());
    }
    match target["id"].as_str() {
        Some("board") => Some("surface_board".into()),
        Some("breadboard") => Some("surface_breadboard".into()),
        _ => None,
    }
}
fn number_slots(project: &mut Value) -> R<()> {
    for (i, b) in bindings_mut(project)?.iter_mut().enumerate() {
        if b["slot"].is_null() {
            b["slot"] = json!(i);
        }
    }
    Ok(())
}
/// The lists' items, each once and in the order they come.
fn once(items: impl IntoIterator<Item = String>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for item in items {
        if !out.contains(&item) {
            out.push(item);
        }
    }
    out
}
fn listed(v: &Value) -> Vec<String> {
    v.as_array()
        .into_iter()
        .flatten()
        .map(|x| js_display(Some(x)))
        .collect()
}
fn system_clock(source: &str) -> R<Option<(usize, usize)>> {
    Ok(functions(source)?
        .iter()
        .find(|f| f.name == "SystemClock_Config")
        .map(|f| (f.start, f.end)))
}
js_re!(BIT_TIMED, r"^ref_rgb_(neopixel|gravity)");
/// Applies the example of a device, the board or a breadboard to a project.
pub fn apply(original: &Value, target: &Value, options: &Value, context: &Context) -> R<Value> {
    let option = |key: &str, other: &str| match options.get(key) {
        Some(v) => js_display(Some(v)),
        None => other.to_string(),
    };
    let (api, mode) = (option("api", "all"), option("mode", "hal"));
    let mut project = original.clone();
    let mut report = Report::default();
    if project["firmware"]["mode"] != "hal" {
        return Err("현재 프로젝트를 STM32 HAL 실행 환경으로 전환한 뒤 적용하세요.".into());
    }
    let component = component_of(&project, target).cloned();
    let kind = match (&component, target["id"].as_str()) {
        (Some(c), _) => text(c, "type").to_string(),
        (None, Some(id @ ("board" | "breadboard"))) => id.to_string(),
        _ => String::new(),
    };
    if recipe_id(&kind).is_none() {
        return Err("장치 또는 보드/빵판을 먼저 선택하세요.".into());
    }
    if mode != "hal" && mode != "baremetal" {
        return Err("예제 모드를 확인하세요.".into());
    }
    if mode == "baremetal" && family_of(&project) != crate::mcu::F4 {
        return Err("레지스터 예제는 NUCLEO-F446RE(STM32F4 레지스터)용입니다. NUCLEO-F103RB에서는 HAL 예제를 사용하세요.".into());
    }
    project["surfaces"]["board"]["hidden"] = json!(false);
    let mut sample = context.recipe(&kind, &project)?;
    let clock = |p: &Value| to_num(p["mcu"].get("timerClockHz"));
    if clock(&sample) != clock(&project) && BIT_TIMED.is_match(&kind) {
        let hz = sample["mcu"]["timerClockHz"].clone();
        if !crate::ioc::user_pins(&project["mcu"]).is_empty() || !bindings(&project).is_empty() {
            return Err(format!(
                "이 장치의 비트 타이밍에는 {} Hz 클록이 필요합니다. Pinout의 클록을 맞춰 주세요.",
                js_display(Some(&hz))
            ));
        }
        project["mcu"]["timerClockHz"] = hz;
        let mut code = text(&project, "code").to_string();
        if let Some((start, end)) = system_clock(&code)? {
            let made = generate_hal(&project["mcu"], false, false)?;
            let own = system_clock(&made)?.map_or("", |(a, b)| &made[a..b]);
            code.replace_range(start..end, own);
        }
        project["code"] = json!(code);
    }
    let id = component.as_ref().map(|c| text(c, "id").to_string());
    let key = id.clone().unwrap_or_else(|| format!("surface_{kind}"));
    if project["deviceDocs"].is_null() {
        project["deviceDocs"] = json!({"bindings": []});
    }
    let family = crate::catalog::entry(&kind)
        .and_then(|e| e.get("family"))
        .and_then(Value::as_str)
        .unwrap_or(&kind);
    let baud = component
        .as_ref()
        .and_then(|c| c.get("baud"))
        .filter(|b| truthy(b));
    if let (true, Some(baud)) = (family == "uart" || family == "rs485", baud) {
        sample["mcu"]["peripherals"]["USART1"]["baud"] = baud.clone();
    }
    clean_old_files(&mut project)?;
    number_slots(&mut project)?;
    let prior = bindings(&project).iter().find(|b| b["key"] == key).cloned();
    let ids = |list: &[Value]| -> HashSet<String> {
        list.iter().map(|o| text(o, "id").to_string()).collect()
    };
    let (before_parts, before_wires) = (ids(parts(&project)), ids(wires(&project)));
    let before_mcu = project["mcu"].clone();
    let device = Target {
        id: id.as_deref(),
        kind: &kind,
    };
    let map = bind_parts(
        &mut project,
        &sample,
        &device,
        prior.as_ref(),
        &context.pins,
        &mut report,
    )?;
    let allocated = allocate_pins(&project, &sample, &map, prior.as_ref(), &context.pins)?;
    let changes = report.changes();
    repair_wiring(
        &mut project,
        &sample,
        &map,
        &allocated.pins,
        &context.pins,
        &mut report,
    )?;
    project["mcu"] = allocated.config.clone();
    // A device whose parts are all on the breadboard and already wired as the example needs keeps its layout.
    let mounted = |id: &Value| {
        parts(&project)
            .iter()
            .find(|c| c.get("id") == Some(id))
            .is_some_and(|part| {
                let map = attachments(part);
                crate::layout::contacts(part)
                    .1
                    .iter()
                    .all(|key| map.iter().any(|(k, hole)| k == key && hole.is_string()))
            })
    };
    let untouched = report.changes() == changes
        && parts(&project)
            .iter()
            .all(|c| before_parts.contains(text(c, "id")))
        && map.values().all(mounted);
    if !untouched {
        lay_out(&mut project, &map, &device, &mut report, context)?;
    }
    // Wires Docs added follow the editor's rules: one end per pin/hole, none on a lead that is in a breadboard hole.
    tidy_ends(&mut project, &before_wires, context)?;
    if let Some(own) = component.as_ref().filter(|c| c.get("address").is_some()) {
        refuse_same_address(&project, own)?;
    }
    if mode == "hal" && api != "all" && !text(&sample, "code").contains(&format!("{api}(")) {
        return Err("이 장치의 HAL 함수 목록에서 적용할 함수를 선택하세요.".into());
    }
    let added = added_by_docs(
        &project,
        prior.as_ref(),
        &allocated.pins,
        &allocated.peripherals,
        (&before_parts, &before_wires, &before_mcu),
        id.as_deref(),
    );
    let used: HashSet<u64> = bindings(&project)
        .iter()
        .filter_map(|b| b["slot"].as_u64())
        .collect();
    let slot = match &prior {
        Some(own) => own["slot"].as_u64().unwrap_or(0),
        None => (0..).find(|n| !used.contains(n)).unwrap_or(0),
    };
    let binding = json!({"key": key, "type": kind, "parts": map, "pins": allocated.pins,
        "peripherals": allocated.peripherals, "api": api, "mode": mode, "slot": slot, "added": added});
    let list = bindings_mut(&mut project)?;
    match list.iter().position(|b| b["key"] == key) {
        Some(at) => list[at] = binding.clone(),
        None => list.push(binding.clone()),
    }
    let step = |p: &Value| {
        let own = to_num(p["simulation"].get("stepMs"));
        if own.is_nan() || own == 0.0 {
            1.0
        } else {
            own
        }
    };
    let waveform = |p: &Value| has(&p["simulation"], "pwmWaveform");
    project["simulation"] = json!({"stepMs": crate::mcu::number(step(&project).min(step(&sample))),
        "pwmWaveform": waveform(&project) || waveform(&sample)});
    let tag = tag_of(&binding);
    let migrated = migrate_legacy(&mut project, &binding, context)?;
    if let (false, Some(own)) = (migrated, &prior) {
        let (regions, broken) = docs_regions(text(&project, "code"));
        if !regions.iter().any(|r| r.tag == tag) && !broken.iter().any(|r| r.tag == tag) {
            // Re-applying an example inserted by an older version: take out its old code first.
            let mut old = own.clone();
            old["slot"] = json!(slot);
            let (removed, missing) = remove_legacy_code(&mut project, &old, context)?;
            if removed > 0 {
                report.warnings.extend(missing);
            }
        }
    }
    install_binding(&mut project, &binding, context)?;
    sync_pair_files(&mut project, context)?;
    let bare = update_target(&mut project, original, context)?;
    let valid = crate::project::validate_project(&project)?;
    if !bare {
        compile(&valid)?;
    }
    Ok(json!({"project": valid, "report": report.json(), "binding": binding, "file": "main.c"}))
}
fn lay_out(
    project: &mut Value,
    map: &Map<String, Value>,
    device: &Target,
    report: &mut Report,
    context: &Context,
) -> R<()> {
    let ids: Vec<&Value> = map.values().collect();
    let preferred = device.id.filter(|_| device.kind == "breadboard");
    let circuit = crate::layout::circuit_of(project, &json!(context.boards.active));
    let (done, made) = crate::layout::arrange::arrange(
        circuit,
        &json!({"partIds": ids, "preferredBoard": preferred}),
    )?;
    project["components"] = Value::Array(done.components);
    project["wires"] = Value::Array(done.wires);
    if !done.surfaces.is_null() {
        project["surfaces"] = done.surfaces;
    }
    report.added_wires += made.added_wires as usize;
    report.mounted_parts += made.mounted_parts as usize;
    Ok(())
}
fn tidy_ends(project: &mut Value, before: &HashSet<String>, context: &Context) -> R<()> {
    let added: Vec<Value> = wires(project)
        .iter()
        .filter(|w| !before.contains(text(w, "id")))
        .map(|w| w["id"].clone())
        .collect();
    let moves = {
        let ends =
            crate::ends::Ends::new(parts(project), &project["surfaces"], context.boards.active);
        crate::ends::legalize_wire_ends(&ends, wires(project), &added)
    };
    let list = list_mut(project, "wires")?;
    for m in &moves {
        let at = m[0].as_u64().unwrap_or(0) as usize;
        list[at][m[1].as_str().unwrap_or("from")] = m[2].clone();
        drop_key(&mut list[at], "points");
    }
    Ok(())
}
fn refuse_same_address(project: &Value, own: &Value) -> R<()> {
    let bus = |p: &Value| {
        let sda = terminal_keys(p)
            .into_iter()
            .find(|k| terminal_label(text(p, "type"), k).as_deref() == Some("SDA"));
        terminal(text(p, "id"), sda.as_deref().unwrap_or("undefined"))
    };
    let mut nets = wiring_topology(project)?;
    let mine = nets.find(&bus(own));
    for other in parts(project) {
        if other["id"] != own["id"]
            && other.get("address") == own.get("address")
            && nets.find(&bus(other)) == mine
        {
            let address = own["address"].as_u64().unwrap_or(0);
            return Err(format!("같은 I2C 버스에 주소 0x{address:x} 장치가 이미 있습니다. 장치 속성에서 지원하는 다른 주소를 선택하세요."));
        }
    }
    Ok(())
}
/// What Docs itself added, so that removal restores only that.
fn added_by_docs(
    project: &Value,
    prior: Option<&Value>,
    pins: &Map<String, Value>,
    peripherals: &Map<String, Value>,
    before: (&HashSet<String>, &HashSet<String>, &Value),
    own: Option<&str>,
) -> Value {
    let null = Value::Null;
    let prior = prior.unwrap_or(&null);
    let was = &prior["added"];
    let (before_parts, before_wires, before_mcu) = before;
    let had = |kind: &str| {
        if was[kind].is_null() {
            values(prior, kind)
        } else {
            listed(&was[kind])
        }
    };
    let (had_pins, had_peripherals, had_nvic) =
        (had("pins"), had("peripherals"), listed(&was["nvic"]));
    let chosen = |map: &Map<String, Value>| -> Vec<String> {
        map.values().map(|v| js_display(Some(v))).collect()
    };
    let pins = chosen(pins).into_iter().filter(|pin| {
        before_mcu["pins"]
            .get(pin)
            .is_none_or(|c| function_of(c) == "Reset")
            || had_pins.contains(pin)
    });
    let peripherals = chosen(peripherals).into_iter().filter(|id| {
        !before_mcu["peripherals"]
            .get(id)
            .is_some_and(|p| has(p, "enabled"))
            || had_peripherals.contains(id)
    });
    let nvic = entries(&project["mcu"], "nvic")
        .map(|(irq, _)| irq.clone())
        .filter(|irq| !has(&before_mcu["nvic"], irq) || had_nvic.contains(irq));
    // Those of the last time that are still there, then the new ones.
    let still = |kind: &str, list: &[Value]| -> Vec<String> {
        listed(&was[kind])
            .into_iter()
            .filter(|id| list.iter().any(|o| o["id"] == *id))
            .collect()
    };
    let new_parts = |boards: bool| {
        parts(project)
            .iter()
            .filter(move |p| {
                !before_parts.contains(text(p, "id")) && (p["type"] == "breadboard") == boards
            })
            .map(|p| text(p, "id").to_string())
    };
    let new_wires = wires(project)
        .iter()
        .map(|w| text(w, "id").to_string())
        .filter(|id| !before_wires.contains(id));
    let mut own_parts = once(
        still("parts", parts(project))
            .into_iter()
            .chain(new_parts(false)),
    );
    own_parts.retain(|id| Some(id.as_str()) != own);
    json!({
        "pins": once(pins),
        "peripherals": once(peripherals),
        "nvic": once(nvic),
        "parts": own_parts,
        "boards": once(still("boards", parts(project)).into_iter().chain(new_parts(true))),
        "wires": once(still("wires", wires(project)).into_iter().chain(new_wires)),
    })
}

// ---------- removing ----------

/// Adds to the first remaining example `uses` picks what it now has to restore.
fn inherit(project: &mut Value, kind: &str, value: &str, uses: impl Fn(&Value) -> bool) {
    let Ok(list) = bindings_mut(project) else {
        return;
    };
    let Some(heir) = list.iter_mut().find(|b| uses(b)) else {
        return;
    };
    if let Some(own) = heir
        .get_mut("added")
        .and_then(|added| added.get_mut(kind))
        .and_then(Value::as_array_mut)
        .filter(|own| !own.iter().any(|v| v == value))
    {
        own.push(json!(value));
    }
}
/// The nets an applied example needs, as ends of the project that are still there.
fn binding_groups(project: &Value, b: &Value, context: &Context) -> R<Vec<Vec<String>>> {
    let sample = context.recipe(text(b, "type"), project)?;
    let ids: HashSet<&str> = parts(project).iter().map(|p| text(p, "id")).collect();
    let mut out = Vec::new();
    for net in expected_nets(&sample, &context.pins)? {
        let group = once(
            net.iter()
                .filter_map(|id| convert(id, &context.pins, &b["pins"], &b["parts"])),
        );
        if group.len() > 1
            && group
                .iter()
                .all(|id| part_of(id).is_none_or(|part| ids.contains(part)))
        {
            out.push(group);
        }
    }
    Ok(out)
}
fn is_whole(project: &Value, groups: &[Vec<String>]) -> R<bool> {
    let mut nets = wiring_topology(project)?;
    Ok(groups.iter().all(|g| {
        let root = nets.find(&g[0]);
        g.iter().all(|id| nets.find(id) == root)
    }))
}
js_re!(OWN_PART, r"^docsPart\d+$");
/// Takes out the parts, wires and breadboards Docs added for a device. A wire another applied example still depends on
/// stays, and that example then owns it.
fn remove_circuit(
    project: &mut Value,
    binding: &Value,
    context: &Context,
    counts: &mut Value,
) -> R<()> {
    let added = &binding["added"];
    let own = |id: &str| binding["key"] == id;
    let claimed: HashSet<String> = bindings(project)
        .iter()
        .flat_map(|b| values(b, "parts"))
        .collect();
    let listed_parts = if added["parts"].is_null() {
        values(binding, "parts")
            .into_iter()
            .filter(|id| OWN_PART.is_match(id))
            .collect()
    } else {
        listed(&added["parts"])
    };
    let gone: HashSet<String> = listed_parts
        .into_iter()
        .filter(|id| {
            !own(id)
                && !claimed.contains(id)
                && parts(project)
                    .iter()
                    .any(|p| p["id"] == **id && p["type"] != "breadboard")
        })
        .collect();
    let ends = |w: &Value| [js_display(w.get("from")), js_display(w.get("to"))];
    let touches = |w: &Value| {
        ends(w)
            .iter()
            .any(|e| part_of(e).is_some_and(|id| gone.contains(id)))
    };
    let own_wires: HashSet<String> = listed(&added["wires"]).into_iter().collect();
    let is_own = |w: &Value| own_wires.contains(text(w, "id"));
    let candidates: Vec<Value> = wires(project)
        .iter()
        .filter(|w| is_own(w) && !touches(w))
        .cloned()
        .collect();
    let before = wires(project).len();
    list_mut(project, "components")?.retain(|p| !gone.contains(text(p, "id")));
    list_mut(project, "wires")?.retain(|w| !touches(w) && !is_own(w));
    let mut groups = Vec::new();
    for b in bindings(project) {
        groups.extend(binding_groups(project, b, context)?);
    }
    for w in &candidates {
        if is_whole(project, &groups)? {
            break;
        }
        list_mut(project, "wires")?.push(w.clone());
    }
    // Restored wires that turned out unnecessary go again.
    for w in &candidates {
        let Some(at) = wires(project).iter().position(|x| x["id"] == w["id"]) else {
            continue;
        };
        list_mut(project, "wires")?.remove(at);
        if !is_whole(project, &groups)? {
            list_mut(project, "wires")?.insert(at, w.clone());
        }
    }
    counts["removedParts"] = json!(gone.len());
    counts["removedWires"] = json!(before as i64 - wires(project).len() as i64);
    let heir = |b: &Value| has(b, "added");
    for w in &candidates {
        if wires(project).iter().any(|x| x["id"] == w["id"]) {
            inherit(project, "wires", text(w, "id"), heir);
        }
    }
    let mut boards = 0;
    for id in listed(&added["boards"]) {
        if !parts(project).iter().any(|p| p["id"] == *id) {
            continue;
        }
        let prefix = format!("breadboard:{id}:");
        let busy = parts(project).iter().any(|p| {
            attachments(p)
                .iter()
                .any(|(_, hole)| js_display(Some(hole)).starts_with(&prefix))
        }) || wires(project)
            .iter()
            .any(|w| ends(w).iter().any(|e| e.starts_with(&prefix)));
        if busy {
            inherit(project, "boards", &id, heir);
        } else {
            list_mut(project, "components")?.retain(|p| p["id"] != *id);
            boards += 1;
        }
    }
    counts["removedBoards"] = json!(boards);
    Ok(())
}
/// Takes a device's pins, peripherals and interrupts out of the Pinout settings. One another example uses stays, and
/// that example then restores it.
fn restore_config(project: &mut Value, binding: &Value) -> (usize, usize) {
    let mut counts = (0, 0);
    let added = binding["added"].clone();
    let kept = |kind: &str| {
        if added[kind].is_null() {
            values(binding, kind)
        } else {
            listed(&added[kind])
        }
    };
    for kind in ["pins", "peripherals"] {
        let used: HashSet<String> = bindings(project)
            .iter()
            .flat_map(|b| values(b, kind))
            .collect();
        for id in kept(kind) {
            if used.contains(&id) {
                inherit(project, kind, &id, |b| values(b, kind).contains(&id));
            } else if has(&project["mcu"][kind], &id) {
                drop_key(&mut project["mcu"][kind], &id);
                *(if kind == "pins" {
                    &mut counts.0
                } else {
                    &mut counts.1
                }) += 1;
            }
        }
    }
    let config = project["mcu"].clone();
    let interrupt = |pin: &str| -> Option<String> {
        (function_of(&config["pins"][pin]) == "GPIO_EXTI").then(|| irq_for_pin(pin))
    };
    let of = |irq: &str, id: &str| irq.starts_with(&format!("{id}_"));
    for irq in listed(&added["nvic"]) {
        if has(&config["nvic"], &irq) {
            inherit(project, "nvic", &irq, |b| {
                values(b, "peripherals").iter().any(|id| of(&irq, id))
                    || values(b, "pins")
                        .iter()
                        .any(|pin| interrupt(pin).as_deref() == Some(&irq))
            });
        }
    }
    let needed: HashSet<String> = entries(&config, "pins")
        .filter_map(|(pin, _)| interrupt(pin))
        .collect();
    let own = if added["nvic"].is_null() {
        entries(&config, "nvic")
            .map(|(irq, _)| irq.clone())
            .filter(|irq| {
                irq.starts_with("EXTI")
                    || values(binding, "peripherals").iter().any(|id| of(irq, id))
            })
            .collect()
    } else {
        listed(&added["nvic"])
    };
    for irq in own {
        let busy = needed.contains(&irq)
            || entries(&config, "peripherals").any(|(id, p)| has(p, "enabled") && of(&irq, id));
        if has(&config["nvic"], &irq) && !busy {
            drop_key(&mut project["mcu"]["nvic"], &irq);
        }
    }
    counts
}
/// Removes the code Docs inserted for one device, and with `circuit` the parts and wires it added.
pub fn remove(original: &Value, target: &Value, circuit: bool, context: &Context) -> R<Value> {
    let mut project = original.clone();
    let mut report = json!({"removed": 0, "retagged": 0, "missing": [], "legacy": false, "restoredPins": 0,
        "restoredPeripherals": 0, "removedParts": 0, "removedWires": 0, "removedBoards": 0, "warnings": []});
    let key = binding_key(&project, target);
    let find = |project: &Value| {
        bindings(project)
            .iter()
            .find(|b| key.is_some() && b["key"].as_str() == key.as_deref())
            .cloned()
    };
    if find(&project).is_none() {
        return Err("이 장치에 적용된 Docs 예제가 없습니다.".into());
    }
    number_slots(&mut project)?;
    let binding = find(&project).unwrap_or_default();
    let tag = tag_of(&binding);
    let had = docs_regions(text(&project, "code"))
        .0
        .iter()
        .any(|r| r.tag == tag);
    if migrate_legacy(&mut project, &binding, context)? {
        report["legacy"] = json!(true);
    } else {
        let (code, done) = uninstall(text(&project, "code"), &tag, || {
            others(&project, &binding, context)
        })?;
        project["code"] = json!(code);
        report["removed"] = json!(done.removed);
        report["retagged"] = json!(done.retagged);
        report["missing"] = json!(done.missing);
        if !had && done.missing.is_empty() {
            let (removed, missing) = remove_legacy_code(&mut project, &binding, context)?;
            report["removed"] = json!(done.removed + removed);
            report["missing"] = json!(missing);
            report["legacy"] = json!(true);
        }
    }
    bindings_mut(&mut project)?.retain(|b| b["key"] != binding["key"]);
    if legacy::names(text(&project, "code")).is_empty() {
        drop_key(&mut project["deviceDocs"], "inlineChecksum");
    }
    let (pins, peripherals) = restore_config(&mut project, &binding);
    report["restoredPins"] = json!(pins);
    report["restoredPeripherals"] = json!(peripherals);
    if circuit {
        remove_circuit(&mut project, &binding, context, &mut report)?;
    }
    sync_pair_files(&mut project, context)?;
    let bare = update_target(&mut project, original, context)?;
    let valid = crate::project::validate_project(&project)?;
    if !bare {
        if let Err(message) = compile(&valid) {
            report["warnings"] = json!([format!("제거 후 main.c 확인 필요: {message}")]);
        }
    }
    Ok(
        json!({"project": valid, "report": report, "binding": binding, "file": "main.c", "action": "remove"}),
    )
}

/// An example of a device as the Docs panel shows it: with the pins and handles it has in the project when it is applied.
/// Nothing is allocated and no circuit changes.
pub fn preview(
    mcu: &Value,
    kind: &str,
    api: &str,
    binding: Option<&Value>,
    address: Option<&Value>,
    context: &Context,
) -> R<String> {
    let mut sample = recipe_for(kind, false, &context.boards)?;
    let own = primary_part(&sample, kind).and_then(|p| p.get("address").cloned());
    if let (Some(from), Some(to)) = (own, address) {
        readdress(&mut sample, &from, to);
    }
    let example = example_statements(&sample, api, "example_")?;
    let Some(binding) = binding else {
        return Ok(example.preview);
    };
    let empty = |t: &str| jsre::trim(t).is_empty();
    if api != "all" && empty(&example.init) && empty(&example.step) {
        let mut config = mcu.clone();
        for kind in ["pins", "peripherals"] {
            let own: Map<String, Value> = values(binding, kind)
                .into_iter()
                .filter_map(|id| {
                    Some((
                        id.clone(),
                        mcu[kind].get(&id).filter(|v| truthy(v))?.clone(),
                    ))
                })
                .collect();
            config[kind] = Value::Object(own);
        }
        let made = generate_hal(&config, false, false)?;
        let all = functions(&made)?;
        let setup = all
            .iter()
            .filter(|f| f.name != "main")
            .map(|f| body_of(&made, f))
            .find(|body| super::snippets::names_call(body, api));
        if let Some(body) = setup {
            return Ok(super::snippets::indent_c(body, 0));
        }
    }
    remap_code(&example.preview, binding, &sample)
}
