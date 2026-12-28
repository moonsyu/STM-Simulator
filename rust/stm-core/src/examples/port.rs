//! Ports a HAL example written for the STM32F446RE to the STM32F103RB (NUCLEO-F103RB); `src/example-port.js` before
//! 1.63.81 (feature 62 stage 8). The pin configuration moves to the F1 profile (clock, DMA channels, IRQ names, AFIO
//! remaps, signals that have no route on their F4 pin), functions the generator owns are regenerated for the F1, and the
//! rest of the code gets the F4 → F1 HAL translations (DMA streams, ADC fields, GPIO Alternate, sample times). Timer
//! prescalers are scaled so the example keeps its timing at the F1 timer clock.

use super::{board_pin, header_signal, text};
use crate::csource::c_functions_as_javascript;
use crate::js_re;
use crate::jsre::re;
use crate::jsval::{js_display, js_number, number, to_num, truthy};
use crate::mcu::{profile, routes_of};
use crate::pfiles::generate_hal;
use regex_lite::Captures;
use serde_json::{json, Map, Value};

pub const F1: &str = "STM32F103RB";

js_re!(DCMI, r"\bHAL_DCMI_");
js_re!(I2S, r"\bHAL_I2S_|PLLI2S");
js_re!(SD, r"\bHAL_SD_");
/// Reasons an example cannot run on the STM32F103RB (hardware the F103 medium-density part does not have).
pub fn unavailable(project: &Value) -> Vec<String> {
    let on = |id: &str| {
        project["mcu"]["peripherals"][id]
            .get("enabled")
            .is_some_and(truthy)
    };
    let code = project["code"].as_str().unwrap_or("");
    // The plain search first: the patterns are slow over a whole main.c, and nearly no example has these names.
    let mut reasons: Vec<String> = Vec::new();
    if on("DCMI") || (code.contains("HAL_DCMI_") && DCMI.is_match(code)) {
        reasons.push("DCMI 카메라 인터페이스".into());
    }
    if (code.contains("HAL_I2S_") || code.contains("PLLI2S")) && I2S.is_match(code) {
        reasons.push("I2S 디지털 오디오".into());
    }
    if on("SDIO") || (code.contains("HAL_SD_") && SD.is_match(code)) {
        reasons.push("SDIO".into());
    }
    for id in ["UART4", "UART5", "USART6", "TIM5", "TIM6", "TIM7", "CAN2"] {
        if on(id) {
            reasons.push(id.into());
        }
    }
    reasons
}

/// What a port changed.
pub struct Port {
    pub mcu: Value,
    /// Signals that have another pin on the F1: (old, new).
    pub moved: Vec<(String, String)>,
    timers: Vec<(String, Value, Value)>,
    /// DMA streams and the channels that take their place.
    channels: Vec<(String, String)>,
    /// Timers whose 32-bit counter became a 16-bit one.
    narrow: Vec<String>,
}
impl Port {
    fn channel(&self, stream: &str) -> Option<&str> {
        self.channels
            .iter()
            .find(|(s, _)| s == stream)
            .map(|(_, c)| c.as_str())
    }
    pub fn moved_to(&self, pin: &str) -> Option<&str> {
        self.moved
            .iter()
            .find(|(from, _)| from == pin)
            .map(|(_, to)| to.as_str())
    }
}
/// `Math.round`.
fn round(v: f64) -> f64 {
    (v + 0.5).floor()
}
fn entries(v: &Value) -> impl Iterator<Item = (&String, &Value)> {
    v.as_object().into_iter().flatten()
}
fn scale_timer(c: &Value, from: f64, to: f64) -> Value {
    let mut q = c.clone();
    if c["mode"] == "encoder" {
        return q;
    }
    let ratio = to / from;
    let prescaler = (to_num(c.get("prescaler")) + 1.0) * ratio;
    if prescaler.fract() == 0.0 {
        q["prescaler"] = number(prescaler - 1.0);
    } else {
        q["period"] = number((round((to_num(c.get("period")) + 1.0) * ratio) - 1.0).max(0.0));
        if c.get("pulse").is_some_and(truthy) {
            q["pulse"] = number(round(to_num(c.get("pulse")) * ratio));
        }
    }
    q
}
js_re!(STREAM_IRQ, r"^(DMA\d_Stream\d)(_IRQn)$");
/// F1 pin configuration for an F4 one.
pub fn port_mcu(f4: &Value) -> Result<Port, String> {
    let f1 = profile(F1)?;
    let hz = to_num(f4.get("timerClockHz"));
    // 84 MHz (example PLL) → 64 MHz (HSI/2 × 16); 16 MHz (HSI) → 8 MHz (HSI).
    let to = if hz == 84e6 {
        64e6
    } else if hz == 16e6 {
        8e6
    } else {
        (round(hz / 4e6) * 4e6).clamp(8e6, 64e6)
    };
    let mut pins = f4["pins"].as_object().cloned().unwrap_or_default();
    let routes = routes_of(f1);
    let listed = |key: &str, pin: &str| {
        f1[key]
            .as_array()
            .is_some_and(|list| list.iter().any(|p| p == pin))
    };
    // Signals without an F1 route at their pin move to a free F1 pin of the same signal (e.g. TIM2_CH1: PA5 → PA0/PA15).
    let mut moved = Vec::new();
    for (pin, p) in entries(&f4["pins"]) {
        let function = text(p, "function");
        if listed("gpioPins", pin)
            && crate::mcuconfig::pin_functions(pin, f1)
                .iter()
                .any(|f| f == function)
        {
            continue;
        }
        let (id, signal) = function.split_once('_').unwrap_or((function, ""));
        let free = |o: &str| {
            pins.get(o)
                .is_none_or(|q| ["Reset", "Reserved"].contains(&text(q, "function")))
        };
        let mut options: Vec<&str> = routes[id][signal]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .filter(|o| free(o))
            .collect();
        options.sort_by_key(|o| listed("jtagPins", o));
        let Some(target) = options.first().map(|o| o.to_string()) else {
            return Err(format!(
                "{pin} {function}: STM32F103RB에서 옮길 핀이 없습니다."
            ));
        };
        pins.shift_remove(pin);
        pins.insert(target.clone(), p.clone());
        moved.push((pin.clone(), target));
    }
    let (mut timers, mut narrow, mut peripherals) = (Vec::new(), Vec::new(), Map::new());
    for (id, c) in entries(&f4["peripherals"]) {
        let timer = crate::periph::is_timer(id);
        let mut q = if timer && hz != to {
            scale_timer(c, hz, to)
        } else {
            c.clone()
        };
        // F1 timers are 16-bit: a free-running 32-bit counter (ARR 0xFFFFFFFF) becomes a 16-bit one.
        if timer && to_num(q.get("period")) > 65535.0 {
            q["period"] = json!(65535);
            narrow.push(id.clone());
        }
        if timer && (q.get("prescaler") != c.get("prescaler") || q.get("period") != c.get("period"))
        {
            timers.push((id.clone(), c.clone(), q.clone()));
        }
        peripherals.insert(id.clone(), q);
    }
    let mut mcu = json!({"family": F1, "pins": pins, "peripherals": peripherals, "nvic": {}, "timerClockHz": number(to)});
    // CAN1 keeps its bit rate at the F1's PCLK1 when the prescaler divides evenly (16 MHz → 8 MHz: 2 → 1).
    if mcu["peripherals"]["CAN1"]
        .get("prescaler")
        .is_some_and(truthy)
    {
        let clock = |config: &Value| crate::canconfig::pclk1_hz(config);
        let scaled = to_num(mcu["peripherals"]["CAN1"].get("prescaler")) * clock(&mcu) / clock(f4);
        if scaled.fract() == 0.0 && scaled >= 1.0 {
            mcu["peripherals"]["CAN1"]["prescaler"] = number(scaled);
        }
    }
    let mut channels = Vec::new();
    if f4.get("dma").is_some_and(truthy) {
        let mut dma = Map::new();
        for (request, d) in entries(&f4["dma"]) {
            let channel = f1["dmaRequests"][request][0][0]
                .as_str()
                .ok_or("Cannot read properties of undefined (reading '0')")?;
            channels.push((text(d, "stream").to_string(), channel.to_string()));
            let mut own = json!({"stream": channel, "channel": 0});
            for key in ["mode", "priority"] {
                if let Some(v) = d.get(key) {
                    own[key] = v.clone();
                }
            }
            dma.insert(request.clone(), own);
        }
        mcu["dma"] = Value::Object(dma);
    }
    let mut port = Port {
        mcu,
        moved,
        timers,
        channels,
        narrow,
    };
    let known = crate::mcu::irq_names_of(f1);
    for (irq, n) in entries(&f4["nvic"]) {
        let name = match irq.as_str() {
            "ADC_IRQn" => "ADC1_2_IRQn".to_string(),
            // The F103 shares CAN1's first two vectors with USB.
            "CAN1_TX_IRQn" => "USB_HP_CAN1_TX_IRQn".to_string(),
            "CAN1_RX0_IRQn" => "USB_LP_CAN1_RX0_IRQn".to_string(),
            _ => STREAM_IRQ
                .replace(irq, |m: &Captures| {
                    format!("{}{}", port.channel(&m[1]).unwrap_or(&m[1]), &m[2])
                })
                .into_owned(),
        };
        if known.contains(&name) {
            port.mcu["nvic"][&name] = n.clone();
        }
    }
    Ok(port)
}

js_re!(
    F4_HEADER,
    r"/\* Copy this main\.c into a CubeIDE STM32F446RE project[\s\S]*?\*/"
);
js_re!(
    F1_HEADER,
    r"/\* Copy this main\.c into a CubeIDE STM32F103RB project[\s\S]*?\*/"
);
js_re!(STREAM_WORDS, r"\bDMA(\d) Stream(\d)\b");
js_re!(
    F4_FIELDS,
    r"[ \t]*[\w.\[\]>-]+\.Init\.(Channel|FIFOMode|FIFOThreshold|MemBurst|PeriphBurst|ClockPrescaler|Resolution|ExternalTrigConvEdge|DMAContinuousRequests|EOCSelection)\s*=[^;\n]*;([ \t]*\r?\n)?"
);
js_re!(
    ALTERNATE,
    r"[ \t]*[\w.\[\]>-]+\.Alternate\s*=[^;\n]*;([ \t]*\r?\n)?"
);
js_re!(
    F4_CLOCKS,
    r"[ \t]*__HAL_RCC_(SYSCFG|DMA2)_CLK_ENABLE\(\);([ \t]*\r?\n)?"
);
js_re!(SCAN, r"(\.Init\.ScanConvMode\s*=\s*)(ENABLE|DISABLE)\b");
js_re!(SAMPLING, r"\bADC_SAMPLETIME_(\d+)CYCLES\b");
js_re!(ADC_IRQ, r"\bADC_IRQ(n|Handler)\b");
js_re!(CAN_TX_IRQ, r"\bCAN1_TX_IRQ(n|Handler)\b");
js_re!(CAN_RX_IRQ, r"\bCAN1_RX0_IRQ(n|Handler)\b");
js_re!(FAST, r"\bGPIO_SPEED_FREQ_VERY_HIGH\b");
js_re!(COMMENT_LINE, r"(?m)^//.*$");
js_re!(ASSIGNED, r"\b(\w+)\s*=\s*([^;]+);");
js_re!(DIFFERENCE, r"\(uint32_t\)\(([^()]*-)");
js_re!(GPIO_AF, r"\bGPIO_AF\d+_\w+");
fn sampling(cycles: &str) -> Option<&'static str> {
    Some(match cycles {
        "3" => "1CYCLE_5",
        "15" => "13CYCLES_5",
        "28" => "28CYCLES_5",
        "56" => "55CYCLES_5",
        "84" | "112" => "71CYCLES_5",
        "144" | "480" => "239CYCLES_5",
        _ => return None,
    })
}
/// The functions of a source by name (the last of a name), as (name, text).
fn functions(source: &str) -> Result<Vec<(String, String)>, String> {
    Ok(c_functions_as_javascript(source)?
        .into_iter()
        .map(|f| (f.name, source[f.start..f.end].to_string()))
        .collect())
}
fn named<'a>(list: &'a [(String, String)], name: &str) -> Option<&'a str> {
    list.iter()
        .rev()
        .find(|(own, _)| own == name)
        .map(|(_, text)| text.as_str())
}
/// The generated main.c of a port's two configurations, asked for once and used for each of its files.
pub struct Generated {
    f4_full: Vec<(String, String)>,
    f4_min: Vec<(String, String)>,
    f1_full: Vec<(String, String)>,
    f1_min: Vec<(String, String)>,
    f1_header: Option<String>,
}
impl Generated {
    pub fn new(f4: &Value, port: &Port) -> Result<Self, String> {
        let of = |mcu: &Value, minimal| functions(&generate_hal(mcu, minimal, false)?);
        let own = generate_hal(&port.mcu, false, false)?;
        Ok(Generated {
            f4_full: of(f4, false)?,
            f4_min: of(f4, true)?,
            f1_full: functions(&own)?,
            f1_min: of(&port.mcu, true)?,
            f1_header: F1_HEADER.find(&own).map(|m| m.as_str().to_string()),
        })
    }
}
fn all(out: &str, pattern: &str, with: &str) -> String {
    re(pattern).replace_all(out, with).into_owned()
}
/// C source of an F4 example translated for the F1 configuration `port`.
pub fn port_code(code: &str, f4: &Value, port: &Port, made: &Generated) -> Result<String, String> {
    let mut out = code.to_string();
    // Generator-owned functions: SystemClock_Config and MX_GPIO_Init are always regenerated (F1 clock tree, AFIO
    // remaps); other MX_* functions are regenerated when the example left them as generated.
    for (name, own) in functions(code)? {
        let (full, min) = (named(&made.f4_full, &name), named(&made.f4_min, &name));
        if full.is_none() && min.is_none() {
            continue;
        }
        let as_made = full == Some(own.as_str()) || min == Some(own.as_str());
        let minimal = min == Some(own.as_str()) || full.is_none();
        let first = if minimal { &made.f1_min } else { &made.f1_full };
        let new = named(first, &name)
            .or_else(|| named(&made.f1_full, &name))
            .or_else(|| named(&made.f1_min, &name));
        if let Some(new) = new {
            let always = ["SystemClock_Config", "MX_GPIO_Init", "MX_DMA_Init"];
            if as_made || always.contains(&name.as_str()) {
                out = out.replacen(&own, new, 1);
            }
        }
    }
    if let Some(header) = &made.f1_header {
        if let Some(m) = F4_HEADER.find(&out) {
            out = format!("{}{header}{}", &out[..m.start()], &out[m.end()..]);
        }
    }
    for (stream, channel) in &port.channels {
        // A stream's name, also in front of `_IRQn`.
        out = all(
            &out,
            &format!(r"\b{stream}(\b|_)"),
            &format!("{channel}${{1}}"),
        );
    }
    // Comments spell streams as "DMA1 Stream5".
    out = STREAM_WORDS
        .replace_all(&out, |m: &Captures| {
            port.channel(&format!("DMA{}_Stream{}", &m[1], &m[2]))
                .map_or(m[0].to_string(), |c| c.replacen('_', " ", 1))
        })
        .into_owned();
    for (id, from, to) in &port.timers {
        let handle = format!("htim{}", &id[3..]);
        let of = |v: &Value, key: &str| js_display(v.get(key));
        for (field, key) in [("Prescaler", "prescaler"), ("Period", "period")] {
            out = all(
                &out,
                &format!(r"({handle}\.Init\.{field}\s*=\s*){}\b", of(from, key)),
                &format!("${{1}}{}", of(to, key)),
            );
        }
        if from.get("pulse") != to.get("pulse") {
            out = all(
                &out,
                &format!(r"(\.Pulse\s*=\s*){}\b", of(from, "pulse")),
                &format!("${{1}}{}", of(to, "pulse")),
            );
        }
        out = all(
            &out,
            &format!(r"\({} \+ 1\)", of(from, "prescaler")),
            &format!("({} + 1)", of(to, "prescaler")),
        );
    }
    let (hz, f4_hz) = (
        to_num(port.mcu.get("timerClockHz")),
        to_num(f4.get("timerClockHz")),
    );
    out = all(
        &out,
        &format!(r"\b{} MHz\b", js_number(f4_hz / 1e6)),
        &format!("{} MHz", js_number(hz / 1e6)),
    );
    out = all(&out, &format!(r"\b{}\b", js_number(f4_hz)), &js_number(hz));
    for drop in [&F4_FIELDS, &ALTERNATE, &F4_CLOCKS] {
        out = drop.replace_all(&out, "").into_owned();
    }
    out = SCAN.replace_all(&out, "${1}ADC_SCAN_${2}").into_owned();
    out = SAMPLING
        .replace_all(&out, |m: &Captures| {
            sampling(&m[1]).map_or(m[0].to_string(), |s| format!("ADC_SAMPLETIME_{s}"))
        })
        .into_owned();
    out = ADC_IRQ.replace_all(&out, "ADC1_2_IRQ${1}").into_owned();
    out = CAN_TX_IRQ
        .replace_all(&out, "USB_HP_CAN1_TX_IRQ${1}")
        .into_owned();
    out = CAN_RX_IRQ
        .replace_all(&out, "USB_LP_CAN1_RX0_IRQ${1}")
        .into_owned();
    out = FAST.replace_all(&out, "GPIO_SPEED_FREQ_HIGH").into_owned();
    // The guide comment names the pins of the circuit.
    for (from, to) in &port.moved {
        if let Some(m) = COMMENT_LINE.find(&out) {
            let line = all(m.as_str(), &format!(r"\b{from}\b"), to);
            out = format!("{}{line}{}", &out[..m.start()], &out[m.end()..]);
        }
    }
    for id in &port.narrow {
        out = narrow_counter(&out, &id[3..]);
    }
    if let Some(m) = GPIO_AF.find(&out) {
        return Err(format!(
            "STM32F103RB로 옮길 수 없는 F4 대체 기능 설정이 남았습니다: {}",
            m.as_str()
        ));
    }
    Ok(out)
}
/// A counter that became 16-bit: elapsed-time differences wrap at 16 bits (intervals stay below 65.5 ms).
fn narrow_counter(source: &str, timer: &str) -> String {
    let counter = format!("__HAL_TIM_GET_COUNTER(&htim{timer})");
    let mut names: Vec<String> = Vec::new();
    loop {
        let before = names.len();
        for m in ASSIGNED.captures_iter(source) {
            let holds =
                m[2].contains(&counter) || names.iter().any(|n| n == crate::jsre::trim(&m[2]));
            if holds && !names.contains(&m[1].to_string()) {
                names.push(m[1].to_string());
            }
        }
        if names.len() == before {
            break;
        }
    }
    let words: Vec<_> = names.iter().map(|n| re(&format!(r"\b{n}\b"))).collect();
    let lines: Vec<String> = source
        .split('\n')
        .map(|line| {
            if line.contains(&counter) || words.iter().any(|w| w.is_match(line)) {
                DIFFERENCE.replace_all(line, "(uint16_t)(${1}").into_owned()
            } else {
                line.to_string()
            }
        })
        .collect();
    lines.join("\n")
}

js_re!(C_FILE, r"(?i)\.(c|h)$");
/// The F103 version of an example project, or the reason it cannot run. `board`: the board being edited, whose header
/// pins the wires name.
pub fn port_example(project: &Value, board: &str) -> Result<Value, String> {
    let reasons = unavailable(project);
    if !reasons.is_empty() {
        return Err(format!(
            "STM32F103RB에는 {}가 없어 이 예제를 실행할 수 없습니다.",
            reasons.join(", ")
        ));
    }
    let f4 = &project["mcu"];
    let port = port_mcu(f4)?;
    let made = Generated::new(f4, &port)?;
    let mut p = project.clone();
    p["mcu"] = port.mcu.clone();
    p["boardId"] = json!("nucleo-f103rb");
    p["code"] = json!(port_code(text(project, "code"), f4, &port, &made)?);
    let files = p.get_mut("firmware").and_then(|f| f.get_mut("files"));
    for file in files.and_then(Value::as_array_mut).into_iter().flatten() {
        if C_FILE.is_match(text(file, "name")) {
            file["text"] = json!(port_code(text(file, "text"), f4, &port, &made)?);
        }
    }
    // Wires that went to a moved signal's header pins now go to the new pin.
    if !port.moved.is_empty() {
        let shift = |v: &mut Value| {
            let to = v
                .as_str()
                .and_then(|id| header_signal(board, id))
                .and_then(|signal| port.moved_to(&signal));
            if let Some(to) = to {
                *v = board_pin(board, to).map_or(Value::Null, Value::String);
            }
        };
        for w in p["wires"].as_array_mut().into_iter().flatten() {
            shift(&mut w["from"]);
            shift(&mut w["to"]);
        }
        for part in p["components"].as_array_mut().into_iter().flatten() {
            let held = part.get_mut("attachments").and_then(Value::as_object_mut);
            for (_, hole) in held.into_iter().flatten() {
                shift(hole);
            }
        }
    }
    Ok(p)
}
