//! The nodes outside the circuit: the PC, the broker, the phones.

use super::*;

impl Air {
    /// What the serial monitor shows of a node outside the circuit.
    pub(super) fn output(&mut self, node: Node) -> &mut String {
        match node {
            Node::Broker => &mut self.broker.output,
            Node::Web => &mut self.web.output,
            Node::Pc | Node::Module(_) => &mut self.pc_output,
        }
    }
    pub(super) fn take(&mut self, node: Node, bytes: &[u8]) {
        let output = self.output(node);
        output.push_str(&latin(bytes));
        keep_last(output, OUTPUT);
    }
    /// Bytes arrive over a link at its end `link` of `node`.
    pub(super) fn deliver(&mut self, node: Node, link: usize, data: &[u8], at: f64) {
        match node {
            Node::Module(m) => {
                let s = self.wifi(m);
                if !s.enabled {
                    return;
                }
                if !s.cipmode {
                    let id = self.links[link].id;
                    let head = format!("\r\n+IPD,{}{}:", self.prefix(m, id), data.len());
                    self.say(m, &head, at);
                }
                self.emit(m, data, at);
            }
            Node::Pc => self.take(node, data),
            Node::Broker => self.broker_deliver(link, data, at),
            Node::Web => self.web_deliver(link, data, at),
        }
    }
    pub(super) fn drop_link(&mut self, m: usize, link: usize, us: f64, notify: bool) {
        let s = self.wifi(m);
        let Some(i) = s.links.iter().position(|l| *l == link) else {
            return;
        };
        s.links.remove(i);
        if s.through == Some(link) {
            s.through = None;
        }
        if notify {
            let text = format!("{}CLOSED\r\n", self.prefix(m, self.links[link].id));
            self.say(m, &text, us);
        }
        let (Some(remote), peer) = (self.links[link].remote, self.links[link].peer) else {
            return;
        };
        let links = self.links_of(remote);
        let Some(k) = links.iter().position(|l| *l == peer) else {
            return;
        };
        links.remove(k);
        if let Node::Module(r) = remote {
            if self.wifi(r).enabled {
                let text = format!("{}CLOSED\r\n", self.prefix(r, self.links[peer].id));
                self.say(r, &text, us);
            }
        }
    }

    /// What the serial monitor sends to `pc`, `broker` or `phone:<module id>`: how much of it went out.
    pub(super) fn outside_input(
        &mut self,
        target: &str,
        text: &str,
        at: f64,
    ) -> Result<usize, String> {
        match target {
            "pc" => return Ok(self.pc_send(text.as_bytes(), at)),
            "web" => {
                return Err(
                    "웹 서버에는 직접 보낼 수 없습니다. 보드가 요청을 보내면 여기에 기록됩니다."
                        .into(),
                )
            }
            "broker" => return self.broker_input(text, at),
            _ => {}
        }
        let id = target.strip_prefix("phone:").unwrap_or("");
        let found = self
            .order
            .iter()
            .copied()
            .find(|m| self.modules[*m].id == id && self.modules[*m].bt().is_some());
        let Some(m) = found.filter(|m| self.modules[*m].powered) else {
            return Ok(0);
        };
        let name = self.modules[m].name.clone();
        let b = self.bluetooth(m);
        let (peer, master) = (b.peer, b.hc05 && b.role == "master");
        if let Some(Peer::Module(other)) = peer {
            return Err(format!(
                "{name}은 {}와 연결되어 있습니다.",
                self.modules[other].name
            ));
        }
        if master {
            return Err(format!(
                "{name}은 마스터입니다. 스마트폰은 슬레이브에 연결합니다."
            ));
        }
        // The phone pairs with one slave at a time, when the serial monitor first sends to it.
        if let Some(other) = self.phone.filter(|other| *other != m) {
            self.disconnect(other, at, "스마트폰이 다른 모듈로 연결");
        }
        let mut start = at;
        if peer.is_none() {
            self.bluetooth(m).peer = Some(Peer::Phone);
            self.phone = Some(m);
            start += PAIR_US;
            self.note("Bluetooth", at, format!("스마트폰 ↔ {name} 연결"));
        }
        for value in text.bytes() {
            if let Some(delay) = self.air(m, AIR_BLUETOOTH, true) {
                self.emit(m, &[value], start + delay);
            }
        }
        Ok(text.len())
    }
    /// The PC sends over its open connections, or to the first TCP server on the router.
    fn pc_send(&mut self, bytes: &[u8], mut at: f64) -> usize {
        if self.pc_links.is_empty() {
            let found = self
                .stations()
                .find(|(_, s)| s.joined == Some(Net::Router) && s.server.is_some())
                .map(|(m, s)| (m, s.server.unwrap_or(0.0), s.ip.clone().unwrap_or_default()));
            let Some((m, port, ip)) = found else {
                return 0;
            };
            let id = self.free_id(Node::Module(m));
            if id < 0.0 {
                return 0;
            }
            let side = Link {
                id,
                tcp: true,
                host: fact("PC", "ip").into(),
                port: 49152.0,
                local_port: port,
                server: true,
                remote: Some(Node::Pc),
                peer: 0,
            };
            let mine = Link {
                id: 0.0,
                tcp: true,
                host: ip.clone(),
                port,
                local_port: 49152.0,
                server: false,
                remote: Some(Node::Module(m)),
                peer: 0,
            };
            self.open((Node::Module(m), side), (Node::Pc, mine));
            self.say(m, &format!("{id},CONNECT\r\n"), at);
            let text = format!("PC → {} TCP {ip}:{}", self.modules[m].name, js_number(port));
            self.note("Wi-Fi", at, text);
            at += TCP_US;
        }
        for l in self.pc_links.clone() {
            self.reply(l, bytes, at, AIR_WIFI);
        }
        bytes.len()
    }
    /// Bytes from a node outside the circuit to the module at the other end of its link.
    pub(super) fn reply(&mut self, link: usize, bytes: &[u8], at: f64, takes: f64) {
        let (remote, peer) = (self.links[link].remote, self.links[link].peer);
        let Some(Node::Module(m)) = remote else {
            return;
        };
        if let Some(delay) = self.air(m, takes, true) {
            if self.wifi(m).links.contains(&peer) {
                self.deliver(Node::Module(m), peer, bytes, at + delay);
            }
        }
    }
}
