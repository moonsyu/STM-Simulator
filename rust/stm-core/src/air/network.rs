//! Access points, addresses, connections and what is sent over them.

use super::*;

impl Air {
    pub(super) fn access_point(&self, net: Net) -> (Option<Ap>, String) {
        match net {
            Net::Router => (Some(router_ap()), ROUTER_MAC.into()),
            Net::Module(w) => match &self.modules[w].kind {
                Kind::Wifi(w) => (w.s.ap.clone(), w.ap_mac.clone()),
                Kind::Bluetooth(_) => (None, String::new()),
            },
        }
    }
    pub(super) fn link(&self, m: usize, id: f64) -> Option<usize> {
        let links = &self.modules[m].wifi()?.links;
        links.iter().copied().find(|l| self.links[*l].id == id)
    }
    /// `0,` before what concerns a connection while AT+CIPMUX=1.
    pub(super) fn prefix(&mut self, m: usize, id: f64) -> String {
        if self.wifi(m).mux {
            format!("{id},")
        } else {
            String::new()
        }
    }
    pub(super) fn join(&mut self, m: usize, ssid: Option<&str>, pwd: &str, us: f64) {
        if !self.wifi(m).enabled {
            return;
        }
        let net = match ssid {
            Some(ssid) if ssid == fact("ROUTER", "ssid") => Some(Net::Router),
            Some(ssid) => self
                .stations()
                .find(|(w, s)| {
                    *w != m && s.enabled && s.ap.as_ref().is_some_and(|ap| ap.ssid == ssid)
                })
                .map(|x| Net::Module(x.0)),
            None => None,
        };
        let Some((net, ap)) = net.and_then(|n| Some((n, self.access_point(n).0?))) else {
            return self.say(m, "+CWJAP:3\r\n\r\nERROR\r\n", us);
        };
        if ap.ecn != 0.0 && ap.pwd != pwd {
            return self.say(m, "+CWJAP:2\r\n\r\nERROR\r\n", us);
        }
        self.leave(m, us);
        let (subnet, name, client) = match net {
            Net::Router => {
                self.router_clients += 1;
                ("192.168.1", "공유기".to_string(), self.router_clients)
            }
            Net::Module(w) => {
                let name = self.modules[w].name.clone();
                let s = self.wifi(w);
                s.clients += 1;
                ("192.168.4", name, s.clients)
            }
        };
        let ip = format!("{subnet}.{}", client + 1);
        let text = format!(
            "{} → {name} AP {} 접속 · {ip}",
            self.modules[m].name,
            quoted(&ap.ssid)
        );
        let s = self.wifi(m);
        s.joined = Some(net);
        s.ip = Some(ip);
        self.note("Wi-Fi", us, text);
        self.say(m, "WIFI CONNECTED\r\nWIFI GOT IP\r\n\r\nOK\r\n", us);
    }
    pub(super) fn leave(&mut self, m: usize, us: f64) {
        let s = self.wifi(m);
        if s.joined.take().is_none() {
            return;
        }
        s.ip = None;
        for l in s.links.clone() {
            self.drop_link(m, l, us, true);
        }
    }
    /// What answers on an address of this module's network: the AP at .1, stations at their leased address.
    fn resolve(&self, m: usize, host: &str) -> Option<Node> {
        let own = self.modules[m].wifi()?;
        let net = own.joined.or(own.ap.as_ref().map(|_| Net::Module(m)))?;
        if net == Net::Router {
            if host == fact("PC", "ip") {
                return Some(Node::Pc);
            }
            if let Some(found) = internet_host(host) {
                return Some(found.0);
            }
        }
        if host == "192.168.4.1" {
            // A module on the router's network has no such address; the router itself takes no connections.
            return match net {
                Net::Module(ap) if ap != m => Some(Node::Module(ap)),
                _ => None,
            };
        }
        self.stations()
            .find(|(w, s)| *w != m && s.joined == Some(net) && s.ip.as_deref() == Some(host))
            .map(|x| Node::Module(x.0))
    }
    /// The next connection number of a node; -1 when a module has five.
    pub(super) fn free_id(&self, node: Node) -> f64 {
        match node {
            Node::Module(m) => (0..5)
                .map(f64::from)
                .find(|id| self.link(m, *id).is_none())
                .unwrap_or(-1.0),
            Node::Pc => self.pc_links.len() as f64,
            Node::Broker => self.broker.links.len() as f64,
            Node::Web => self.web.links.len() as f64,
        }
    }
    pub(super) fn links_of(&mut self, node: Node) -> &mut Vec<usize> {
        match node {
            Node::Module(m) => &mut self.wifi(m).links,
            Node::Pc => &mut self.pc_links,
            Node::Broker => &mut self.broker.links,
            Node::Web => &mut self.web.links,
        }
    }
    /// Joins two ends: (of `a`, of `b`).
    pub(super) fn open(&mut self, a: (Node, Link), b: (Node, Link)) -> (usize, usize) {
        let (at, other) = (self.links.len(), self.links.len() + 1);
        for ((node, link), own, peer) in [(a, at, other), (b, other, at)] {
            self.links.push(Link { peer, ..link });
            self.links_of(node).push(own);
        }
        (at, other)
    }
    pub(super) fn connect(
        &mut self,
        m: usize,
        a: &[String],
        at: f64,
    ) -> Result<Option<Vec<String>>, String> {
        let mux = self.wifi(m).mux;
        let number = |t: Option<&String>| t.map_or(f64::NAN, |t| js_to_number(t));
        let args = if mux { a.get(1..).unwrap_or(&[]) } else { a };
        let id = if mux { number(a.first()) } else { 0.0 };
        let kind = args.first().map_or("undefined", String::as_str);
        let port = number(args.get(2));
        if kind != "TCP" && kind != "UDP" {
            return Err(format!("지원하지 않는 연결 종류: {kind}"));
        }
        if id.fract() != 0.0
            || !(0.0..=4.0).contains(&id)
            || !port.is_finite()
            || port.fract() != 0.0
        {
            return Err(String::new());
        }
        if self.link(m, id).is_some() {
            self.say(m, "ALREADY CONNECTED\r\n\r\nERROR\r\n", at);
            return Ok(None);
        }
        let s = self.wifi(m);
        if s.ip.is_none() && s.ap.is_none() {
            return Err(
                "AP에 접속한 다음(AT+CWJAP) 또는 AP를 연 다음(AT+CWSAP) 연결하세요.".into(),
            );
        }
        let own_ip = s.ip.clone().unwrap_or_else(|| "192.168.4.1".into());
        let host = args[1].clone();
        if kind == "UDP" {
            let local = number(args.get(3));
            let link = Link {
                id,
                tcp: false,
                host,
                port,
                local_port: if local.is_nan() || local == 0.0 {
                    1024.0 + self.free_id(Node::Module(m))
                } else {
                    local
                },
                server: false,
                remote: None,
                peer: usize::MAX,
            };
            self.links.push(link);
            let at_link = self.links.len() - 1;
            self.wifi(m).links.push(at_link);
            let text = format!("{}CONNECT\r\n\r\nOK\r\n", self.prefix(m, id));
            self.say(m, &text, at);
            return Ok(None);
        }
        let listens = |air: &Self, node: Node| match node {
            Node::Module(r) => air.modules[r].wifi().and_then(|s| s.server) == Some(port),
            Node::Pc => port == pc_port(),
            Node::Broker => port == port_of("broker"),
            Node::Web => port == port_of("web"),
        };
        let Some(remote) = self.resolve(m, &host).filter(|r| listens(self, *r)) else {
            self.timers.push((at + TCP_US, Timer::Refused(m)));
            return Ok(None);
        };
        let peer_id = self.free_id(remote);
        if peer_id < 0.0 {
            return Err("상대 모듈의 연결 수가 가득 찼습니다.".into());
        }
        let local_port = 49152.0 + id;
        let local = Link {
            id,
            tcp: true,
            host: host.clone(),
            port,
            local_port,
            server: false,
            remote: Some(remote),
            peer: 0,
        };
        let other = Link {
            id: peer_id,
            tcp: true,
            host: own_ip,
            port: local_port,
            local_port: port,
            server: true,
            remote: Some(Node::Module(m)),
            peer: 0,
        };
        self.open((Node::Module(m), local), (remote, other));
        let up = Timer::Connected(m, id, remote, peer_id, host, port);
        self.timers.push((at + TCP_US, up));
        Ok(None)
    }
    pub(super) fn begin_send(
        &mut self,
        m: usize,
        a: &[String],
        at: f64,
    ) -> Result<Option<Vec<String>>, String> {
        const FIRST: &str = "먼저 AT+CIPSTART로 연결하세요.";
        let s = self.wifi(m);
        // Transparent transmission: everything after the prompt goes out until a lone +++ (ESP8266 AT reference).
        if s.cipmode && a.is_empty() {
            let Some(link) = s.links.first().copied() else {
                return Err(FIRST.into());
            };
            s.through = Some(link);
            s.held.clear();
            self.say(m, "OK\r\n\r\n>", at);
            return Ok(None);
        }
        let number = |i: usize| a.get(i).map_or(f64::NAN, |t| js_to_number(t));
        let mux = s.mux;
        let id = if mux { number(0) } else { 0.0 };
        let length = number(usize::from(mux));
        let link = self.link(m, id).ok_or(FIRST)?;
        if length.fract() != 0.0 || !(1.0..=2048.0).contains(&length) {
            return Err("AT+CIPSEND 길이는 1~2048입니다.".into());
        }
        self.wifi(m).sending = Some((link, length as usize, Vec::new()));
        self.say(m, "OK\r\n> ", at);
        Ok(None)
    }
    pub(super) fn flush_through(&mut self, m: usize, us: f64) {
        let s = self.wifi(m);
        s.flushing = false;
        let Some(link) = s.through else {
            return;
        };
        if us - s.held_at < THROUGH_QUIET_US && s.held.len() < THROUGH_MAX {
            s.flushing = true;
            let at = s.held_at + THROUGH_QUIET_US;
            self.timers.push((at, Timer::Flush(m)));
            return;
        }
        let data = std::mem::take(&mut s.held);
        if data == b"+++" {
            s.through = None;
            let text = format!("{}: 패스스루 끝 (+++)", self.modules[m].name);
            return self.note("Wi-Fi", us, text);
        }
        self.transfer(m, link, &data, us);
    }
    pub(super) fn transfer(&mut self, m: usize, link: usize, data: &[u8], at: f64) {
        let l = &self.links[link];
        let (tcp, port, peer, host) = (l.tcp, l.port, l.peer, l.host.clone());
        let target = if tcp {
            l.remote
        } else {
            self.resolve(m, &host)
        };
        let to = target.map_or(host, |t| self.name(t).to_string());
        let (from, size) = (self.modules[m].name.clone(), data.len());
        let kind = if tcp { "TCP" } else { "UDP" };
        let Some(delay) = self.air(m, AIR_WIFI, tcp) else {
            return self.note("Wi-Fi", at, format!("{from} → {to} {kind} {size} B 손실"));
        };
        let arrive = at + delay;
        let mut unheard = "";
        match target {
            Some(t) if tcp => {
                if self.links_of(t).contains(&peer) {
                    self.deliver(t, peer, data, arrive);
                }
            }
            Some(Node::Module(t)) => {
                let links = &self.modules[t].wifi().expect("a Wi-Fi module").links;
                let port = links
                    .iter()
                    .copied()
                    .find(|l| !self.links[*l].tcp && self.links[*l].local_port == port);
                match port {
                    Some(l) => self.deliver(Node::Module(t), l, data, arrive),
                    None => unheard = " · 받는 포트 없음",
                }
            }
            Some(t) => self.take(t, data),
            None => unheard = " · 받는 포트 없음",
        }
        self.note(
            "Wi-Fi",
            at,
            format!("{from} → {to} {kind} {size} B{unheard}"),
        );
    }
}
