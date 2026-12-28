//! The hub: its modules, the time that passes, and bytes on the UART lines.

use super::*;

impl Air {
    pub(super) fn new() -> Self {
        Air {
            modules: Vec::new(),
            order: Vec::new(),
            links: Vec::new(),
            timers: Vec::new(),
            now: 0.0,
            seed: 0x2545_f491,
            events: Vec::new(),
            router_clients: 0,
            phone: None,
            phone_output: String::new(),
            pc_links: Vec::new(),
            pc_output: String::new(),
            broker: Broker::default(),
            web: Web::default(),
        }
    }
    /// A module of the circuit: `{id, name, variant, index, baud, role, btPin}`.
    pub(super) fn add(&mut self, part: &Value) -> usize {
        let text = |key: &str| part[key].as_str().unwrap_or("").to_string();
        let index = part["index"].as_u64().unwrap_or(0) as usize;
        let baud = part["baud"].as_f64().unwrap_or(f64::NAN);
        let variant = text("variant");
        let kind = if variant == "esp01-wifi-8" {
            let mac = |vendor: &str| format!("{vendor}:fe:34:00:00:{:02x}", index * 2 + 1);
            Kind::Wifi(Box::new(Wifi {
                ap_mac: mac("1a"),
                sta_mac: mac("18"),
                ..Wifi::default()
            }))
        } else {
            let hc05 = variant == "hc05-bluetooth-6";
            Kind::Bluetooth(Box::new(Bluetooth {
                hc05,
                role: if hc05 { text("role") } else { "slave".into() },
                pin: text("btPin"),
                name: if hc05 { "HC-05" } else { "HC-06" }.into(),
                cmode: 1.0,
                address: index % BT_ADDRESSES.len(),
                ..Bluetooth::default()
            }))
        };
        self.modules.push(Module {
            id: text("id"),
            name: text("name"),
            part_baud: baud,
            baud,
            kind,
            ..Module::default()
        });
        self.modules.len() - 1
    }
    pub(super) fn bluetooth(&mut self, m: usize) -> &mut Bluetooth {
        match &mut self.modules[m].kind {
            Kind::Bluetooth(b) => b,
            Kind::Wifi(_) => unreachable!("not a Bluetooth module"),
        }
    }
    pub(super) fn wifi(&mut self, m: usize) -> &mut Station {
        match &mut self.modules[m].kind {
            Kind::Wifi(w) => &mut w.s,
            Kind::Bluetooth(_) => unreachable!("not a Wi-Fi module"),
        }
    }
    /// The Wi-Fi modules of the circuit.
    pub(super) fn stations(&self) -> impl Iterator<Item = (usize, &Station)> {
        self.order
            .iter()
            .filter_map(|m| Some((*m, self.modules[*m].wifi()?)))
    }
    pub(super) fn name(&self, node: Node) -> &str {
        match node {
            Node::Module(m) => &self.modules[m].name,
            Node::Pc => "PC",
            Node::Broker => fact_of("broker", "name"),
            Node::Web => fact_of("web", "name"),
        }
    }
    pub(super) fn note(&mut self, protocol: &'static str, at: f64, message: String) {
        self.events.push(Event::Note(protocol, at, message));
    }
    /// The same sequence every run.
    fn random(&mut self) -> f64 {
        let mut x = self.seed;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.seed = x;
        f64::from(x) / 4_294_967_296.0
    }
    /// How long bytes of a module are on the air; None: lost for good.
    pub(super) fn air(&mut self, sender: usize, base: f64, reliable: bool) -> Option<f64> {
        let rate = self.modules[sender].loss.clamp(0.0, 100.0) / 100.0;
        let mut delay = base;
        if rate == 0.0 {
            return Some(delay);
        }
        let mut tries = 0;
        while self.random() < rate {
            if !reliable || tries >= RETRIES {
                return None;
            }
            delay += base;
            tries += 1;
        }
        Some(delay)
    }
    /// Bytes on a module's TXD.
    pub(super) fn emit(&mut self, m: usize, bytes: &[u8], at: f64) {
        if bytes.is_empty() {
            return;
        }
        let baud = self.modules[m].uart_baud();
        let mut t = at.max(self.modules[m].tx_free);
        let frames = bytes
            .iter()
            .map(|v| {
                t += 1e7 / baud;
                (t, *v)
            })
            .collect();
        self.modules[m].tx_free = t;
        self.events.push(Event::Sent(m, baud, frames));
    }
    pub(super) fn say(&mut self, m: usize, text: &str, at: f64) {
        self.emit(m, &sent(text), at);
    }
    /// Advances with the main board's circuit: `pins` of each module in the circuit's order.
    pub(super) fn advance(&mut self, us: f64, pins: &[Pins]) {
        self.now = us;
        for (i, m) in self.order.clone().into_iter().enumerate() {
            let at = pins.get(i).copied().unwrap_or([f64::NAN; 4]);
            if self.modules[m].bt().is_some() {
                self.update_bluetooth(m, us, &at);
            } else {
                self.update_wifi(m, us, &at);
            }
        }
        for _ in 0..256 {
            let Some(i) = self.timers.iter().position(|t| t.0 <= us) else {
                break;
            };
            let (_, timer) = self.timers.remove(i);
            self.fire(timer, us);
        }
    }
    fn fire(&mut self, timer: Timer, us: f64) {
        match timer {
            Timer::Join(m, ssid, pwd) => self.join(m, ssid.as_deref(), &pwd, us),
            Timer::Refused(m) => self.say(m, "ERROR\r\nCLOSED\r\n", us),
            Timer::Connected(m, id, remote, peer_id, host, port) => {
                let line = format!("{}CONNECT\r\n\r\nOK\r\n", self.prefix(m, id));
                self.say(m, &line, us);
                if let Node::Module(r) = remote {
                    self.say(r, &format!("{peer_id},CONNECT\r\n"), us);
                }
                let text = format!(
                    "{} → {} TCP {host}:{port}",
                    self.modules[m].name,
                    self.name(remote)
                );
                self.note("Wi-Fi", us, text);
            }
            Timer::Flush(m) => self.flush_through(m, us),
            Timer::Close(link) => {
                let (remote, peer) = (self.links[link].remote, self.links[link].peer);
                if let Some(Node::Module(m)) = remote {
                    if self.wifi(m).links.contains(&peer) {
                        self.drop_link(m, peer, us, true);
                    }
                }
            }
        }
    }
    /// Bytes on a UART TX line for the modules whose RXD is on that net (`wired`, in the circuit's order).
    pub(super) fn transmit(&mut self, frames: &[(f64, u8)], baud: f64, wired: &[bool]) -> u32 {
        let mut count = 0;
        for (i, m) in self.order.clone().into_iter().enumerate() {
            if !wired.get(i).copied().unwrap_or(false) || !self.modules[m].powered {
                continue;
            }
            let own = self.modules[m].uart_baud();
            if own != baud {
                self.events.push(Event::Report(format!(
                    "RX 무시 · {}은 {} baud인데 보낸 쪽은 {} baud",
                    self.modules[m].name,
                    js_number(own),
                    js_number(baud)
                )));
                continue;
            }
            if self.modules[m].bt().is_some() {
                self.receive_bluetooth(m, frames);
            } else {
                self.receive_wifi(m, frames);
            }
            count += 1;
        }
        count
    }
}
