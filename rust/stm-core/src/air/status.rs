//! What the screen and the tests ask.

use super::*;

impl Air {
    pub(super) fn status(&self, m: usize) -> String {
        let module = &self.modules[m];
        let baud = js_number(module.uart_baud());
        match &module.kind {
            Kind::Bluetooth(b) => {
                let role = if b.hc05 && b.role == "master" {
                    "마스터"
                } else {
                    "슬레이브"
                };
                if !module.powered {
                    return "전원과 GND를 확인하세요. (VCC 3.3~6 V)".into();
                }
                let peer = b.peer.map(|p| self.peer_name(p));
                if b.hc05 && b.at {
                    let kept = peer.map_or(String::new(), |p| format!(" · {p}와 연결 유지"));
                    return format!("AT 명령 모드 · {baud} baud · {role}{kept}");
                }
                if let Some(peer) = peer {
                    return format!("연결됨 · {peer} · {baud} baud · {role}");
                }
                let doing = if b.pair_at.is_some() {
                    " · 상대를 찾아 페어링 중"
                } else if module.searching() {
                    " · PIN이 같은 슬레이브를 찾는 중"
                } else {
                    ""
                };
                format!("연결 대기 · {baud} baud · {role}{doing}")
            }
            Kind::Wifi(w) => {
                let s = &w.s;
                if !module.powered {
                    return "전원과 GND를 확인하세요. (VCC 3.0~3.6 V 전용)".into();
                }
                if !s.enabled {
                    return if s.boot_at.is_some() {
                        "부팅 중"
                    } else {
                        "CH_PD를 3.3 V에 연결하세요."
                    }
                    .into();
                }
                let mut roles = Vec::new();
                if let Some(ap) = &s.ap {
                    roles.push(format!("AP {}", quoted(&ap.ssid)));
                }
                if let Some(ap) = s.joined.and_then(|net| self.access_point(net).0) {
                    let ip = s.ip.as_deref().unwrap_or("");
                    roles.push(format!("{} 접속 · {ip}", quoted(&ap.ssid)));
                }
                if let Some(port) = s.server {
                    roles.push(format!("TCP 서버 {}", js_number(port)));
                }
                let roles = if roles.is_empty() {
                    "AT 명령 대기".into()
                } else {
                    roles.join(" · ")
                };
                let links = match s.links.len() {
                    0 => String::new(),
                    n => format!(" · 연결 {n}개"),
                };
                let through = if s.through.is_some() {
                    " · 패스스루"
                } else {
                    ""
                };
                format!("{baud} baud · {roles}{links}{through}")
            }
        }
    }
    /// A module as the tests and the views ask for it.
    pub(super) fn describe(&self, m: usize) -> Value {
        let module = &self.modules[m];
        let mut out = json!({ "input": module.input, "status": self.status(m) });
        match &module.kind {
            Kind::Bluetooth(b) => {
                out["role"] = json!(b.role);
                out["btPin"] = json!(b.pin);
                out["btName"] = json!(b.name);
                out["at"] = json!(b.at);
                out["peer"] = match b.peer {
                    None => Value::Null,
                    Some(Peer::Phone) => json!(-1),
                    Some(Peer::Module(p)) => json!(p),
                };
            }
            Kind::Wifi(w) => {
                out["enabled"] = json!(w.s.enabled);
                out["ip"] = json!(w.s.ip);
            }
        }
        out
    }
    pub(super) fn take_events(&mut self) -> Value {
        let list = std::mem::take(&mut self.events)
            .into_iter()
            .map(|e| match e {
                Event::Note(protocol, at, message) => json!([0, protocol, at, message]),
                Event::Report(message) => json!([1, message]),
                Event::Sent(m, baud, frames) => {
                    let flat: Vec<f64> = frames
                        .iter()
                        .flat_map(|(at, v)| [*at, f64::from(*v)])
                        .collect();
                    json!([2, m, baud, flat])
                }
            });
        Value::Array(list.collect())
    }
}
