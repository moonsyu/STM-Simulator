//! The DMA lines of a request.

use super::*;

fn dac_request(request: &str) -> Option<char> {
    let digit = request.strip_prefix("DAC")?;
    (digit == "1" || digit == "2").then(|| digit.chars().next().unwrap())
}
/// `…_CH<digit>` at the end of a request → the digit.
fn request_channel(request: &str) -> Option<char> {
    let at = request.rfind("_CH")?;
    let mut rest = request[at + 3..].chars();
    let digit = rest.next().filter(char::is_ascii_digit)?;
    rest.next().is_none().then_some(digit)
}
pub(super) fn dma_link(request: &str) -> String {
    if let Some(n) = dac_request(request) {
        format!("DMA_Handle{n}")
    } else if request == "ADC1" || request == "DCMI" {
        "DMA_Handle".into()
    } else if let Some(n) = request_channel(request) {
        format!("hdma[TIM_DMA_ID_CC{n}]")
    } else if request.ends_with("_RX") {
        "hdmarx".into()
    } else {
        "hdmatx".into()
    }
}
fn dma_width(request: &str) -> (&'static str, &'static str) {
    // `TIM<digit>_CH…`
    let timer_request = request
        .strip_prefix("TIM")
        .and_then(|rest| rest.strip_prefix(|c: char| c.is_ascii_digit()))
        .is_some_and(|rest| rest.starts_with("_CH"));
    if request == "ADC1" || dac_request(request).is_some() {
        ("HALFWORD", "HALFWORD")
    } else if timer_request {
        ("WORD", "HALFWORD")
    } else if request == "DCMI" || request.starts_with("SDIO") {
        ("WORD", "WORD")
    } else {
        ("BYTE", "BYTE")
    }
}
fn dma_dir(request: &str) -> &'static str {
    if request == "MEMTOMEM" {
        "DMA_MEMORY_TO_MEMORY"
    } else if request.ends_with("_RX") || request == "ADC1" || request == "DCMI" {
        "DMA_PERIPH_TO_MEMORY"
    } else {
        "DMA_MEMORY_TO_PERIPH"
    }
}
/// The peripheral a DMA request belongs to (`None` for memory to memory).
pub fn dma_owner(request: &str) -> Option<String> {
    if request == "MEMTOMEM" {
        None
    } else if dac_request(request).is_some() {
        Some("DAC".into())
    } else if request == "ADC1" || request == "DCMI" {
        Some(request.into())
    } else if request.starts_with("SDIO") {
        Some("SDIO".into())
    } else {
        // Without its `_RX`, `_TX` or `_CH<digit>` (the first one there is).
        for (at, _) in request.match_indices('_') {
            let rest = &request[at + 1..];
            let ends = rest == "RX"
                || rest == "TX"
                || (rest.len() == 3
                    && rest.starts_with("CH")
                    && rest.as_bytes()[2].is_ascii_digit());
            if ends {
                return Some(request[..at].into());
            }
        }
        Some(request.into())
    }
}
pub(super) fn dma_lines(name: &str, request: &str, d: &Value, f1: bool) -> Vec<String> {
    let (p, m) = dma_width(request);
    let set = |key: &str, value: &str| format!("  {name}.Init.{key} = {value};");
    let mut lines = vec![format!(
        "  {name}.Instance = {};",
        js_display(d.get("stream"))
    )];
    if !f1 {
        lines.push(set(
            "Channel",
            &format!("DMA_CHANNEL_{}", js_display(d.get("channel"))),
        ));
    }
    lines.push(set("Direction", dma_dir(request)));
    lines.push(set(
        "PeriphInc",
        if request == "MEMTOMEM" {
            "DMA_PINC_ENABLE"
        } else {
            "DMA_PINC_DISABLE"
        },
    ));
    lines.push(set("MemInc", "DMA_MINC_ENABLE"));
    lines.push(set("PeriphDataAlignment", &format!("DMA_PDATAALIGN_{p}")));
    lines.push(set("MemDataAlignment", &format!("DMA_MDATAALIGN_{m}")));
    lines.push(set(
        "Mode",
        if d.get("mode") == Some(&json!("circular")) {
            "DMA_CIRCULAR"
        } else {
            "DMA_NORMAL"
        },
    ));
    lines.push(set(
        "Priority",
        &format!("DMA_PRIORITY_{}", text(d.get("priority")).to_uppercase()),
    ));
    if !f1 {
        lines.push(set(
            "FIFOMode",
            if request.starts_with("SDIO") {
                "DMA_FIFOMODE_ENABLE"
            } else {
                "DMA_FIFOMODE_DISABLE"
            },
        ));
    }
    lines.push(format!(
        "  if (HAL_DMA_Init(&{name}) != HAL_OK) Error_Handler();"
    ));
    lines
}
