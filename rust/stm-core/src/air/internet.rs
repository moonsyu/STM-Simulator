//! The hosts on the internet behind the router: TCP on their ports; what they answer goes back over the link the module
//! opened.

use super::{fact_of, Air, Timer, AIR_WIFI, INTERNET_US};
use crate::jsre::{is_space, trim, utf16_prefix};
use crate::jsval::{js_number, js_to_number};
use crate::project::units;
use crate::stmboards::keep_serial;
use serde_json::json;

/// `new TextDecoder().decode(bytes)`.
fn text(bytes: &[u8]) -> String {
    let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
    String::from_utf8_lossy(bytes).into_owned()
}
fn log(output: &mut String, line: &str) {
    output.push_str(line);
    output.push('\n');
    keep_serial(output);
}

/// HTTP/1.1 with Connection: close. GET / (a greeting), /time (seconds since the run started), /led?state=on|off;
/// POST /data stores the body. The requests show in the serial monitor's "웹 서버" target.
#[derive(Default)]
pub struct Web {
    pub links: Vec<usize>,
    pub output: String,
    buffers: Vec<(usize, Vec<u8>)>,
    on: bool,
    stored: usize,
}
/// MQTT 3.1.1 (QoS 0, QoS 1 acknowledged): CONNECT, PUBLISH, SUBSCRIBE / UNSUBSCRIBE with + and # filters, PINGREQ,
/// DISCONNECT. Network clients share the topics; the serial monitor's "MQTT 브로커" target publishes "topic message"
/// lines and shows what passes through.
#[derive(Default)]
pub struct Broker {
    pub links: Vec<usize>,
    pub output: String,
    buffers: Vec<(usize, Vec<u8>)>,
    clients: Vec<Client>,
}
struct Client {
    link: usize,
    id: String,
    filters: Vec<String>,
}

/// What came over a link so far, with more.
fn gathered(buffers: &mut Vec<(usize, Vec<u8>)>, link: usize, data: &[u8]) -> Vec<u8> {
    let mut all = match buffers.iter().position(|b| b.0 == link) {
        Some(i) => buffers.swap_remove(i).1,
        None => Vec::new(),
    };
    all.extend(data);
    all
}
/// Whether a topic is one of a filter's: `+` is one level, `#` the rest.
pub fn topic_matches(filter: &str, topic: &str) -> bool {
    let mut levels = topic.split('/');
    for f in filter.split('/') {
        if f == "#" {
            return true;
        }
        match levels.next() {
            Some(t) if f == "+" || f == t => {}
            _ => return false,
        }
    }
    levels.next().is_none()
}
fn publish_packet(topic: &str, payload: &[u8]) -> Vec<u8> {
    let mut rest = 2 + topic.len() + payload.len();
    let mut out = vec![0x30];
    loop {
        let more = if rest >= 128 { 128 } else { 0 };
        out.push((rest % 128) as u8 | more);
        rest /= 128;
        if rest == 0 {
            break;
        }
    }
    out.extend([(topic.len() >> 8) as u8, topic.len() as u8]);
    out.extend(topic.bytes());
    out.extend(payload);
    out
}
/// A text with its length before it: the text, and where the next one starts.
fn string_at(b: &[u8], at: usize) -> (String, usize) {
    let byte = |i: usize| usize::from(b.get(i).copied().unwrap_or(0));
    let end = at + 2 + (byte(at) << 8 | byte(at + 1));
    let part = b.get((at + 2).min(b.len())..end.min(b.len()));
    (text(part.unwrap_or(&[])), end)
}
/// The first MQTT packet of the bytes: how long it is and where its content starts.
fn packet_at(b: &[u8]) -> Option<(usize, usize)> {
    let (mut len, mut unit, mut i) = (0, 1, 1);
    while i < 5 && i < b.len() {
        len += usize::from(b[i] & 127) * unit;
        unit *= 128;
        if b[i] & 128 == 0 {
            break;
        }
        i += 1;
    }
    (i < b.len() && b.len() > i + len).then_some((i + 1 + len, i + 1))
}

/// The path and the query (with its `?`) of a request's target, as a URL has them.
fn target_of(target: &str) -> (String, String) {
    let clean: String = target
        .trim_matches(|c: char| c <= ' ')
        .chars()
        .filter(|c| !matches!(c, '\t' | '\n' | '\r'))
        .collect();
    let clean = clean.split('#').next().unwrap_or("");
    let (path, query) = match clean.split_once('?') {
        Some((p, q)) => (p, q),
        None => (clean, ""),
    };
    let mut path = path.replace('\\', "/");
    let lower = path.to_ascii_lowercase();
    if lower.starts_with("http://") {
        path.drain(..5);
    }
    // `//host/path`: only the path counts here.
    if let Some(rest) = path.strip_prefix("//") {
        let rest = rest.trim_start_matches('/');
        path = rest.find('/').map_or("", |i| &rest[i..]).to_string();
    }
    let mut parts: Vec<&str> = Vec::new();
    let all: Vec<&str> = path.strip_prefix('/').unwrap_or(&path).split('/').collect();
    for (i, part) in all.iter().enumerate() {
        let last = i + 1 == all.len();
        match part.to_ascii_lowercase().replace("%2e", ".").as_str() {
            ".." => {
                parts.pop();
                if last {
                    parts.push("");
                }
            }
            "." => {
                if last {
                    parts.push("");
                }
            }
            _ => parts.push(part),
        }
    }
    let encoded = |text: &str, special: &str| -> String {
        text.bytes()
            .map(|b| {
                if b <= b' ' || b >= 0x7f || special.contains(char::from(b)) {
                    format!("%{b:02X}")
                } else {
                    char::from(b).to_string()
                }
            })
            .collect()
    };
    let query = encoded(query, "\"<>'");
    (
        format!("/{}", encoded(&parts.join("/"), "\"<>^`{}")),
        if query.is_empty() {
            query
        } else {
            format!("?{query}")
        },
    )
}
/// The first value of a name in a query.
fn query_value(query: &str, name: &str) -> Option<String> {
    let decoded = |t: &str| {
        let b = t.as_bytes();
        let (mut out, mut i) = (Vec::new(), 0);
        while i < b.len() {
            let hex = t.get(i + 1..i + 3).filter(|_| b[i] == b'%');
            let hex = hex.filter(|h| h.bytes().all(|c| c.is_ascii_hexdigit()));
            if let Some(v) = hex.and_then(|h| u8::from_str_radix(h, 16).ok()) {
                out.push(v);
                i += 3;
            } else {
                out.push(if b[i] == b'+' { b' ' } else { b[i] });
                i += 1;
            }
        }
        String::from_utf8_lossy(&out).into_owned()
    };
    query
        .trim_start_matches('?')
        .split('&')
        .map(|p| p.split_once('=').unwrap_or((p, "")))
        .find(|(key, _)| decoded(key) == name)
        .map(|(_, value)| decoded(value))
}
/// The length a request's head gives its body; 0 without one.
fn content_length(head: &str) -> f64 {
    let lower = head.to_ascii_lowercase();
    lower
        .match_indices("content-length:")
        .find_map(|(i, name)| {
            let rest = lower[i + name.len()..].trim_start_matches(is_space);
            let end = rest
                .find(|c: char| !c.is_ascii_digit())
                .unwrap_or(rest.len());
            (end > 0).then(|| js_to_number(&rest[..end]))
        })
        .unwrap_or(0.0)
}

impl Air {
    fn internet_reply(&mut self, link: usize, bytes: &[u8], at: f64) {
        self.reply(link, bytes, at, AIR_WIFI + INTERNET_US);
    }
    pub(super) fn web_deliver(&mut self, link: usize, data: &[u8], at: f64) {
        let buf = gathered(&mut self.web.buffers, link, data);
        let raw = text(&buf);
        let request = raw.split_once("\r\n\r\n");
        let Some((head, body)) = request.filter(|(h, b)| b.len() as f64 >= content_length(h))
        else {
            self.web.buffers.push((link, buf));
            return;
        };
        let mut first = head.split("\r\n").next().unwrap_or("").split(' ');
        let method = first.next().unwrap_or("");
        let (path, query) = target_of(first.next().unwrap_or("/"));
        let mut status = 200;
        let content = match (method, path.as_str()) {
            ("GET", "/") => {
                r#"{"message":"STM Lab 웹 서버입니다.","paths":["/time","/led?state=on","POST /data"]}"#
                    .to_string()
            }
            ("GET", "/time") => {
                let seconds = (self.now / 1e3 + 0.5).floor() / 1e3;
                format!("{{\"seconds\":{}}}", js_number(seconds))
            }
            ("GET", "/led") => {
                match query_value(&query, "state").as_deref() {
                    Some("on") => self.web.on = true,
                    Some("off") => self.web.on = false,
                    _ => {}
                }
                format!("{{\"led\":\"{}\"}}", if self.web.on { "on" } else { "off" })
            }
            ("POST", "/data") => {
                self.web.stored += 1;
                format!("{{\"received\":{},\"count\":{}}}", json!(body), self.web.stored)
            }
            _ => {
                status = 404;
                r#"{"error":"없는 경로입니다."}"#.to_string()
            }
        };
        let with = if method == "POST" {
            format!(" · {body}")
        } else {
            String::new()
        };
        let line = format!("{method} {path}{query} → {status}{with}");
        log(&mut self.web.output, &line);
        let host = fact_of("web", "name");
        self.note("Wi-Fi", at, format!("{host}: {method} {path} → {status}"));
        let reason = if status == 200 { "OK" } else { "Not Found" };
        let answer = format!(
            "HTTP/1.1 {status} {reason}\r\nContent-Type: application/json; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{content}",
            content.len()
        );
        self.internet_reply(link, answer.as_bytes(), at);
        self.timers.push((at + INTERNET_US, Timer::Close(link)));
    }
    pub(super) fn broker_deliver(&mut self, link: usize, data: &[u8], at: f64) {
        let mut buf = gathered(&mut self.broker.buffers, link, data);
        while let Some((end, start)) = packet_at(&buf) {
            let rest = buf.split_off(end);
            self.packet(link, buf[0], &buf[start..], at);
            buf = rest;
        }
        self.broker.buffers.push((link, buf));
    }
    fn packet(&mut self, link: usize, first: u8, body: &[u8], at: f64) {
        let clients = &mut self.broker.clients;
        let c = clients
            .iter()
            .position(|c| c.link == link)
            .unwrap_or_else(|| {
                clients.push(Client {
                    link,
                    id: "?".into(),
                    filters: Vec::new(),
                });
                clients.len() - 1
            });
        let id = clients[c].id.clone();
        let byte = |i: usize| body.get(i).copied().unwrap_or(0);
        match first >> 4 {
            1 => {
                let (_, protocol) = string_at(body, 0);
                let id = string_at(body, protocol + 4).0;
                log(&mut self.broker.output, &format!("{id} 접속"));
                self.broker.clients[c].id = id;
                self.internet_reply(link, &[0x20, 2, 0, 0], at);
            }
            3 => {
                let (topic, o) = string_at(body, 0);
                let qos = first >> 1 & 3;
                let from = if qos == 0 { o } else { o + 2 };
                if qos == 1 {
                    self.internet_reply(link, &[0x40, 2, byte(o), byte(o + 1)], at);
                }
                self.publish(&topic, body.get(from..).unwrap_or(&[]), at, &id);
            }
            8 => {
                let mut granted = 0;
                let mut o = 2;
                while o < body.len() {
                    let (filter, next) = string_at(body, o);
                    log(&mut self.broker.output, &format!("{id} 구독 {filter}"));
                    self.broker.clients[c].filters.push(filter);
                    granted += 1;
                    o = next + 1;
                }
                let mut answer = vec![0x90, (2 + granted) as u8, byte(0), byte(1)];
                answer.resize(4 + granted, 0);
                self.internet_reply(link, &answer, at);
            }
            10 => {
                let mut o = 2;
                while o < body.len() {
                    let (filter, next) = string_at(body, o);
                    self.broker.clients[c].filters.retain(|f| *f != filter);
                    o = next;
                }
                self.internet_reply(link, &[0xb0, 2, byte(0), byte(1)], at);
            }
            12 => self.internet_reply(link, &[0xd0, 0], at),
            14 => {
                self.broker.clients.remove(c);
                log(&mut self.broker.output, &format!("{id} 끊음"));
            }
            _ => {}
        }
    }
    fn publish(&mut self, topic: &str, payload: &[u8], at: f64, from: &str) {
        let message = text(payload);
        log(
            &mut self.broker.output,
            &format!("{from} → {topic}: {message}"),
        );
        let text = format!("MQTT {topic}: {}", utf16_prefix(&message, 40));
        self.note("Wi-Fi", at, text);
        let listeners: Vec<usize> = self
            .broker
            .clients
            .iter()
            .filter(|c| c.filters.iter().any(|f| topic_matches(f, topic)))
            .map(|c| c.link)
            .collect();
        let packet = publish_packet(topic, payload);
        for link in listeners {
            self.internet_reply(link, &packet, at);
        }
    }
    /// Lines of "topic message" from the serial monitor.
    pub(super) fn broker_input(&mut self, text: &str, at: f64) -> Result<usize, String> {
        let mut n = 0;
        for line in text.split('\n') {
            let line = line.strip_suffix('\r').unwrap_or(line);
            if trim(line).is_empty() {
                continue;
            }
            let rest = line.trim_start_matches(is_space);
            let message = rest
                .find(is_space)
                .map(|i| (&rest[..i], rest[i..].trim_start_matches(is_space)))
                .filter(|(_, m)| super::one_line(m))
                .ok_or("\"토픽 메시지\" 형식으로 보내세요. 예: stm/led 1")?;
            self.publish(message.0, message.1.as_bytes(), at, "모니터");
            n += units(line);
        }
        Ok(n)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filters_match_levels() {
        assert!(topic_matches("stm/+/led", "stm/a/led") && topic_matches("stm/#", "stm/a/b"));
        assert!(!topic_matches("stm/+", "stm/a/b") && !topic_matches("stm/a/b", "stm/a"));
    }
    #[test]
    fn a_target_has_a_path_and_a_query() {
        let of = |t: &str| {
            let (p, q) = target_of(t);
            format!("{p}{q}")
        };
        assert_eq!(of("/led?state=on"), "/led?state=on");
        assert_eq!(of("/a/../b/./c d#x"), "/b/c%20d");
        assert_eq!(of("http://api.stm-lab.test/time"), "/time");
        assert_eq!(of(""), "/");
        assert_eq!(
            query_value("?a=1&state=o%6E", "state").as_deref(),
            Some("on")
        );
    }
    #[test]
    fn packets_have_a_variable_length() {
        assert_eq!(packet_at(&[0x30]), None);
        assert_eq!(packet_at(&[0xc0, 0]), Some((2, 2)));
        let long = publish_packet("t", &[7; 200]);
        assert_eq!(packet_at(&long), Some((long.len(), 3)));
        assert_eq!(packet_at(&long[..100]), None);
    }
}
