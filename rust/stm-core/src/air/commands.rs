//! Reading an AT command and its values.

use super::*;

pub(super) fn is_baud(v: f64) -> bool {
    let list = WIRELESS["WIRELESS_BAUDS"].as_array();
    list.is_some_and(|l| l.iter().any(|b| b.as_f64() == Some(v)))
}
pub(super) fn is_pin(text: &str) -> bool {
    text.len() == 4 && text.bytes().all(|c| c.is_ascii_digit())
}
pub(super) fn fact_of(host: &str, key: &str) -> &'static str {
    WIRELESS["INTERNET"][host][key].as_str().unwrap_or("")
}
pub(super) fn port_of(host: &str) -> f64 {
    WIRELESS["INTERNET"][host]["port"].as_f64().unwrap_or(0.0)
}
/// The internet host of a name or an address, and its address.
pub(super) fn internet_host(name: &str) -> Option<(Node, &'static str)> {
    [("broker", Node::Broker), ("web", Node::Web)]
        .into_iter()
        .find(|(host, _)| fact_of(host, "name") == name || fact_of(host, "ip") == name)
        .map(|(host, node)| (node, fact_of(host, "ip")))
}
/// `AT+NAME?` or `AT+NAME=a,"b"`: the name, whether it asks, the values.
pub(super) fn at_command(line: &str) -> Option<(&str, bool, Vec<String>)> {
    let rest = line.strip_prefix("AT+")?;
    let end = rest
        .find(|c: char| !c.is_ascii_uppercase() && c != '_')
        .unwrap_or(rest.len());
    let (cmd, tail) = rest.split_at(end);
    let values = match tail {
        "" | "?" => "",
        _ => tail.strip_prefix('=').filter(|v| one_line(v))?,
    };
    (!cmd.is_empty()).then(|| (cmd, tail == "?", values_of(values)))
}
/// The values between commas; what is in quotes may have commas.
fn values_of(mut text: &str) -> Vec<String> {
    let mut out = Vec::new();
    while let Some(first) = text.chars().next() {
        if let Some((inside, rest)) = text.strip_prefix('"').and_then(|t| t.split_once('"')) {
            out.push(inside.into());
            text = rest;
        } else if first == ',' {
            text = &text[1..];
        } else {
            let end = text.find(',').unwrap_or(text.len());
            out.push(text[..end].into());
            text = &text[end..];
        }
    }
    out
}
