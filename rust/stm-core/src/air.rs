//! Wireless UART modules: HC-05 / HC-06 Bluetooth SPP and the ESP-01 with ESP8266 AT firmware (`src/wireless.js` before
//! the move, feature 62 stage 7). A board talks to its module over a real UART (same net, same baud); what crosses the
//! air is modelled at message level: no radio physics, only a loss rate set on the module. Outside the circuit there
//! are a phone (Bluetooth), a router with a PC on it (Wi-Fi), and behind the router an MQTT broker and a web server
//! (`broker.stm-lab.test`, `api.stm-lab.test`).
//!
//! Facts come from the HC Serial Bluetooth manual, the HC-05 importer datasheet, the Ai-Thinker ESP-01 datasheet and
//! the Espressif ESP8266 AT command reference (`docs/device-visual-references.json` lists them).
//!
//! The JavaScript side reads the modules' pins, finds which TXD a line reaches, and hands what the modules send to the
//! boards: it takes what happened (`Event`) after each call, in order.

// The exports take the addresses the JavaScript classes keep; the caller is JavaScript.
#![allow(clippy::not_unsafe_ptr_arg_deref)]

use crate::catalog::WIRELESS;
use crate::jsre::trim as trimmed;
use crate::jsval::{js_number, js_to_number};
use crate::record::to_fixed;
use crate::wave::{answer, input};
use serde_json::{json, Value};
use std::collections::VecDeque;

mod internet;
use internet::{Broker, Web};

const LINE: &str = "\r\n";
const AIR_BLUETOOTH: f64 = 20000.0;
const AIR_WIFI: f64 = 5000.0;
const PAIR_US: f64 = 1_500_000.0;
const JOIN_US: f64 = 1_500_000.0;
const BOOT_US: f64 = 300_000.0;
const TCP_US: f64 = 50000.0;
/// HC-06: "the command of HC-06 end or not is determined by the time interval" and at most one command per second.
const HC06_GAP_US: f64 = 500_000.0;
/// Link-layer retries of what may not get lost (Bluetooth, TCP); UDP is just gone.
const RETRIES: u32 = 7;
/// ESP8266 transparent mode sends after this much quiet, or this many bytes.
const THROUGH_QUIET_US: f64 = 20000.0;
const THROUGH_MAX: usize = 2048;
/// The internet behind the router (documentation addresses, RFC 5737) answers a little later than the local network.
const INTERNET_US: f64 = 20000.0;
const OUTPUT: usize = 4000;
const HC06_BAUDS: [(&str, f64); 12] = [
    ("1", 1200.0),
    ("2", 2400.0),
    ("3", 4800.0),
    ("4", 9600.0),
    ("5", 19200.0),
    ("6", 38400.0),
    ("7", 57600.0),
    ("8", 115_200.0),
    ("9", 230_400.0),
    ("A", 460_800.0),
    ("B", 921_600.0),
    ("C", 1_382_400.0),
];
const BT_ADDRESSES: [[&str; 3]; 4] = [
    ["98d3", "31", "f5a1b2"],
    ["98d3", "31", "f5a1b3"],
    ["98d3", "31", "f5a1b4"],
    ["98d3", "31", "f5a1b5"],
];

/// A text of bytes, a character each (`String.fromCharCode`).
fn latin(bytes: &[u8]) -> String {
    bytes.iter().map(|b| char::from(*b)).collect()
}
/// The bytes a module sends for a text: the low byte of each character's first UTF-16 unit.
fn sent(text: &str) -> Vec<u8> {
    text.chars()
        .map(|c| c.encode_utf16(&mut [0; 2])[0] as u8)
        .collect()
}
/// The last `units` UTF-16 units of a text that has grown.
fn keep_last(text: &mut String, units: usize) {
    let mut over = crate::project::units(text).saturating_sub(units);
    let mut from = 0;
    for c in text.chars() {
        if over == 0 {
            break;
        }
        over = over.saturating_sub(c.len_utf16());
        from += c.len_utf8();
    }
    text.drain(..from);
}
fn lines(list: &[String]) -> String {
    list.iter().map(|l| format!("{l}{LINE}")).collect()
}
fn quoted(text: &str) -> String {
    format!("\"{text}\"")
}
fn one_line(text: &str) -> bool {
    !text.contains(['\n', '\r', '\u{2028}', '\u{2029}'])
}

/// What the JavaScript side carries out after a call.
enum Event {
    /// A line of the trace view.
    Note(&'static str, f64, String),
    /// Why a line's bytes did not reach a module, for the board that sent them.
    Report(String),
    /// Bytes on a module's TXD: (when each has arrived, byte), at a speed.
    Sent(usize, f64, Vec<(f64, u8)>),
}
/// The other end of a connection.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Node {
    Module(usize),
    Pc,
    Broker,
    Web,
}
/// The access point a module is on.
#[derive(Clone, Copy, PartialEq)]
enum Net {
    Router,
    Module(usize),
}
#[derive(Clone, Copy, PartialEq)]
enum Peer {
    Phone,
    Module(usize),
}
/// One end of a connection; they stay where they are after it closes.
struct Link {
    id: f64,
    tcp: bool,
    host: String,
    port: f64,
    local_port: f64,
    server: bool,
    remote: Option<Node>,
    peer: usize,
}
#[derive(Clone)]
struct Ap {
    ssid: String,
    pwd: String,
    channel: f64,
    ecn: f64,
}
enum Timer {
    Join(usize, Option<String>, String),
    Refused(usize),
    /// A TCP connection is up: the module, its link's id, the other end, the id there, host and port.
    Connected(usize, f64, Node, f64, String, f64),
    Flush(usize),
    Close(usize),
}
#[derive(Default)]
struct Module {
    id: String,
    name: String,
    /// The speed set on the part, and its loss rate in %, as they are now.
    part_baud: f64,
    loss: f64,
    baud: f64,
    powered: bool,
    tx_free: f64,
    input: String,
    status: String,
    kind: Kind,
}
enum Kind {
    Bluetooth(Box<Bluetooth>),
    Wifi(Box<Wifi>),
}
impl Default for Kind {
    fn default() -> Self {
        Kind::Wifi(Box::default())
    }
}
#[derive(Default)]
struct Bluetooth {
    hc05: bool,
    role: String,
    pin: String,
    name: String,
    cmode: f64,
    bind: String,
    address: usize,
    peer: Option<Peer>,
    at: bool,
    at38400: bool,
    pair_at: Option<f64>,
    last_byte: f64,
}
#[derive(Default)]
struct Wifi {
    ap_mac: String,
    sta_mac: String,
    overvolted: bool,
    s: Station,
}
/// What a reset clears.
struct Station {
    enabled: bool,
    boot_at: Option<f64>,
    echo: bool,
    mode: f64,
    ap: Option<Ap>,
    joined: Option<Net>,
    ip: Option<String>,
    mux: bool,
    server: Option<f64>,
    links: Vec<usize>,
    sending: Option<(usize, usize, Vec<u8>)>,
    clients: u32,
    cipmode: bool,
    through: Option<usize>,
    held: Vec<u8>,
    held_at: f64,
    flushing: bool,
}
impl Default for Station {
    fn default() -> Self {
        Station {
            enabled: false,
            boot_at: None,
            echo: true,
            mode: 1.0,
            ap: None,
            joined: None,
            ip: None,
            mux: false,
            server: None,
            links: Vec::new(),
            sending: None,
            clients: 0,
            cipmode: false,
            through: None,
            held: Vec::new(),
            held_at: 0.0,
            flushing: false,
        }
    }
}
/// The voltages at a module's pins p1, p2, p5 and p6 (NaN: none).
type Pins = [f64; 4];
fn high(v: f64) -> bool {
    v >= 2.0
}
fn volts(pins: &Pins) -> f64 {
    if pins[0].is_nan() || pins[1].is_nan() || pins[1] >= 0.1 {
        0.0
    } else {
        pins[0] - pins[1]
    }
}
impl Module {
    fn bt(&self) -> Option<&Bluetooth> {
        match &self.kind {
            Kind::Bluetooth(b) => Some(b),
            Kind::Wifi(_) => None,
        }
    }
    fn wifi(&self) -> Option<&Station> {
        match &self.kind {
            Kind::Wifi(w) => Some(&w.s),
            Kind::Bluetooth(_) => None,
        }
    }
    fn uart_baud(&self) -> f64 {
        match self.bt() {
            Some(b) if b.hc05 && b.at && b.at38400 => 38400.0,
            _ => self.baud,
        }
    }
    /// Slaves wait; only a master searches. Both ends need the same PIN (manual: master + slave, "the password must be
    /// correct").
    fn searching(&self) -> bool {
        self.powered
            && self.bt().is_some_and(|b| {
                b.hc05 && b.role == "master" && b.peer.is_none() && !b.at38400 && !b.at
            })
    }
    fn discoverable(&self) -> bool {
        self.powered
            && self
                .bt()
                .is_some_and(|b| b.role == "slave" && b.peer.is_none() && !b.at38400)
    }
    /// Status LED: double flash when paired, once in 2 s in AT mode at 38400, fast while waiting (HC-05 importer
    /// datasheet).
    fn led(&self, micros: f64) -> bool {
        let Some(b) = self.bt() else {
            return self.powered;
        };
        let t = micros / 1000.0;
        self.powered
            && if b.peer.is_some() {
                t % 1000.0 < 80.0 || (200.0..280.0).contains(&(t % 1000.0))
            } else if b.hc05 && b.at && b.at38400 {
                t % 2000.0 < 120.0
            } else {
                t % 500.0 < 250.0
            }
    }
}

/// One per run, shared by every board of the circuit.
pub struct Air {
    modules: Vec<Module>,
    /// The modules of the circuit now, in its order.
    order: Vec<usize>,
    links: Vec<Link>,
    timers: Vec<(f64, Timer)>,
    now: f64,
    seed: u32,
    events: Vec<Event>,
    /// Stations the router has given an address.
    router_clients: u32,
    phone: Option<usize>,
    phone_output: String,
    pc_links: Vec<usize>,
    pc_output: String,
    broker: Broker,
    web: Web,
}
fn fact(group: &str, key: &str) -> &'static str {
    WIRELESS[group][key].as_str().unwrap_or("")
}
const ROUTER_MAC: &str = "c8:3a:35:00:00:01";
fn router_ap() -> Ap {
    Ap {
        ssid: fact("ROUTER", "ssid").into(),
        pwd: fact("ROUTER", "pwd").into(),
        channel: 6.0,
        ecn: 3.0,
    }
}
fn pc_port() -> f64 {
    WIRELESS["PC"]["port"].as_f64().unwrap_or(0.0)
}

impl Air {
    fn new() -> Self {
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
    fn add(&mut self, part: &Value) -> usize {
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
    fn bluetooth(&mut self, m: usize) -> &mut Bluetooth {
        match &mut self.modules[m].kind {
            Kind::Bluetooth(b) => b,
            Kind::Wifi(_) => unreachable!("not a Bluetooth module"),
        }
    }
    fn wifi(&mut self, m: usize) -> &mut Station {
        match &mut self.modules[m].kind {
            Kind::Wifi(w) => &mut w.s,
            Kind::Bluetooth(_) => unreachable!("not a Wi-Fi module"),
        }
    }
    /// The Wi-Fi modules of the circuit.
    fn stations(&self) -> impl Iterator<Item = (usize, &Station)> {
        self.order
            .iter()
            .filter_map(|m| Some((*m, self.modules[*m].wifi()?)))
    }
    fn name(&self, node: Node) -> &str {
        match node {
            Node::Module(m) => &self.modules[m].name,
            Node::Pc => "PC",
            Node::Broker => fact_of("broker", "name"),
            Node::Web => fact_of("web", "name"),
        }
    }
    fn note(&mut self, protocol: &'static str, at: f64, message: String) {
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
    fn air(&mut self, sender: usize, base: f64, reliable: bool) -> Option<f64> {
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
    fn emit(&mut self, m: usize, bytes: &[u8], at: f64) {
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
    fn say(&mut self, m: usize, text: &str, at: f64) {
        self.emit(m, &sent(text), at);
    }
    /// Advances with the main board's circuit: `pins` of each module in the circuit's order.
    fn advance(&mut self, us: f64, pins: &[Pins]) {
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
    fn transmit(&mut self, frames: &[(f64, u8)], baud: f64, wired: &[bool]) -> u32 {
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

    // ---------------------------------------------------------------- Bluetooth
    fn update_bluetooth(&mut self, m: usize, us: f64, pins: &Pins) {
        let volts = volts(pins);
        let on = (3.3..=6.0).contains(&volts);
        let was = self.modules[m].powered;
        let at = high(pins[2]);
        let b = self.bluetooth(m);
        let hc05 = b.hc05;
        if on && !was && hc05 {
            b.at38400 = at;
        }
        if !on && was {
            self.disconnect(m, us, "전원 꺼짐");
        }
        self.modules[m].powered = on;
        if !on {
            let b = self.bluetooth(m);
            b.at = false;
            b.pair_at = None;
            self.modules[m].input.clear();
            return;
        }
        let b = self.bluetooth(m);
        if hc05 && at != b.at {
            b.at = at;
            if !at {
                b.at38400 = false;
            }
            self.modules[m].input.clear();
        }
        if !hc05
            && !self.modules[m].input.is_empty()
            && us - self.bluetooth(m).last_byte >= HC06_GAP_US
        {
            let line = std::mem::take(&mut self.modules[m].input);
            if self.bluetooth(m).peer.is_none() {
                self.hc06_command(m, &line, us);
            }
        }
        if !self.modules[m].searching() {
            self.bluetooth(m).pair_at = None;
            return;
        }
        let slave = self
            .order
            .iter()
            .copied()
            .find(|s| *s != m && self.modules[*s].discoverable() && self.matches(m, *s));
        let b = self.bluetooth(m);
        match (slave, b.pair_at) {
            (None, _) => b.pair_at = None,
            (Some(_), None) => b.pair_at = Some(us + PAIR_US),
            (Some(s), Some(at)) if us >= at => {
                b.pair_at = None;
                b.peer = Some(Peer::Module(s));
                self.bluetooth(s).peer = Some(Peer::Module(m));
                let text = format!("{} ↔ {} 연결", self.modules[m].name, self.modules[s].name);
                self.note("Bluetooth", us, text);
            }
            _ => {}
        }
    }
    fn matches(&self, master: usize, slave: usize) -> bool {
        let (Some(a), Some(b)) = (self.modules[master].bt(), self.modules[slave].bt()) else {
            return false;
        };
        a.pin == b.pin && (a.cmode == 1.0 || a.bind == BT_ADDRESSES[b.address].join(","))
    }
    fn peer_name(&self, peer: Peer) -> &str {
        match peer {
            Peer::Phone => "스마트폰",
            Peer::Module(m) => &self.modules[m].name,
        }
    }
    fn disconnect(&mut self, m: usize, us: f64, why: &str) {
        let Some(peer) = self.bluetooth(m).peer.take() else {
            return;
        };
        match peer {
            Peer::Phone => self.phone = None,
            Peer::Module(p) => self.bluetooth(p).peer = None,
        }
        let text = format!(
            "{} ↔ {} 연결 끊김 · {why}",
            self.modules[m].name,
            self.peer_name(peer)
        );
        self.note("Bluetooth", us, text);
    }
    fn receive_bluetooth(&mut self, m: usize, frames: &[(f64, u8)]) {
        let hc05 = self.bluetooth(m).hc05;
        for (at, value) in frames.iter().copied() {
            if hc05 && self.bluetooth(m).at {
                let text = &mut self.modules[m].input;
                text.push(char::from(value));
                if text.ends_with(LINE) {
                    let line = std::mem::take(text);
                    self.hc05_command(m, &line[..line.len() - 2], at);
                } else if text.chars().count() > 128 {
                    text.clear();
                }
                continue;
            }
            if let Some(peer) = self.bluetooth(m).peer {
                match (self.air(m, AIR_BLUETOOTH, true), peer) {
                    (Some(_), Peer::Phone) => {
                        self.phone_output.push(char::from(value));
                        keep_last(&mut self.phone_output, OUTPUT);
                    }
                    (Some(delay), Peer::Module(p)) => self.emit(p, &[value], at + delay),
                    (None, _) => {
                        let text = format!(
                            "{}: 재전송 {RETRIES}회 실패 · 1 B 손실",
                            self.modules[m].name
                        );
                        self.note("Bluetooth", at, text);
                    }
                }
                continue;
            }
            // Before pairing an HC-06 reads AT commands; a master or slave HC-05 in communication mode drops what it
            // cannot send.
            if !hc05 {
                let text = &mut self.modules[m].input;
                text.push(char::from(value));
                keep_last(text, 64);
                self.bluetooth(m).last_byte = at;
            }
        }
        let b = self.bluetooth(m);
        let command = b.hc05 && b.at;
        if let (Some(peer), Some(last), false) = (b.peer, frames.last(), command) {
            let text = format!(
                "{} → {} {} B",
                self.modules[m].name,
                self.peer_name(peer),
                frames.len()
            );
            self.note("Bluetooth", last.0, text);
        }
    }
    /// No terminator; the reply follows at once (the module has no OK for anything else).
    fn hc06_command(&mut self, m: usize, line: &str, us: f64) {
        let Some(rest) = line.strip_prefix("AT") else {
            return;
        };
        if rest.is_empty() {
            return self.say(m, "OK", us);
        }
        let Some(rest) = rest.strip_prefix('+').filter(|r| one_line(r)) else {
            return;
        };
        if rest.starts_with("VERSION") {
            self.say(m, "OKlinvorV1.8", us);
        } else if let Some(name) = rest.strip_prefix("NAME") {
            if (1..=20).contains(&name.chars().count()) {
                self.bluetooth(m).name = name.into();
                self.say(m, "OKsetname", us);
            }
        } else if let Some(pin) = rest.strip_prefix("PIN") {
            if is_pin(pin) {
                self.bluetooth(m).pin = pin.into();
                self.say(m, "OKsetPIN", us);
            }
        } else if let Some(code) = rest.strip_prefix("BAUD") {
            if let Some((_, baud)) = HC06_BAUDS.iter().find(|x| x.0 == code) {
                self.say(m, &format!("OK{baud}"), us);
                self.modules[m].baud = *baud;
            }
        }
    }
    fn hc05_command(&mut self, m: usize, line: &str, at: f64) {
        match self.hc05_answer(m, trimmed(line), at) {
            Ok(None) => {}
            Ok(Some(text)) => self.say(m, &format!("{text}OK\r\n"), at),
            Err(code) => self.say(m, &format!("ERROR:({code})\r\n"), at),
        }
    }
    /// The lines before `OK`, None when it has answered itself, or the code of the error.
    fn hc05_answer(&mut self, m: usize, line: &str, at: f64) -> Result<Option<String>, u8> {
        let head = line
            .get(..2)
            .filter(|h| h.eq_ignore_ascii_case("AT"))
            .ok_or(0)?;
        let rest = &line[head.len()..];
        if rest.is_empty() {
            return Ok(Some(String::new()));
        }
        let rest = rest.strip_prefix('+').ok_or(0)?;
        let end = rest
            .find(|c: char| !c.is_ascii_alphabetic())
            .unwrap_or(rest.len());
        let (cmd, tail) = (rest[..end].to_ascii_uppercase(), &rest[end..]);
        let query = tail == "?";
        let value = tail.strip_prefix('=');
        if cmd.is_empty() || !(tail.is_empty() || query || value.is_some_and(one_line)) {
            return Err(0);
        }
        let value = value.unwrap_or("");
        let line = |text: String| Ok(Some(format!("{text}{LINE}")));
        let done = Ok(Some(String::new()));
        let bit = |value: &str| match value {
            "0" => Ok(0.0),
            "1" => Ok(1.0),
            _ => Err(6),
        };
        let baud = self.modules[m].baud;
        let b = self.bluetooth(m);
        match (cmd.as_str(), query) {
            ("RESET" | "ORGL", _) => {
                if cmd == "ORGL" {
                    b.role = "slave".into();
                    b.pin = "1234".into();
                    b.name = "HC-05".into();
                    b.cmode = 1.0;
                    b.bind.clear();
                    self.modules[m].baud = 38400.0;
                }
                self.say(m, "OK\r\n", at);
                self.disconnect(m, at, "모듈 재시작");
                Ok(None)
            }
            ("VERSION", true) => line("+VERSION:2.0-20100601".into()),
            ("ADDR", true) => line(format!("+ADDR:{}", BT_ADDRESSES[b.address].join(":"))),
            ("STATE", true) => line(format!(
                "+STATE:{}",
                if b.peer.is_some() {
                    "CONNECTED"
                } else if b.pair_at.is_some() {
                    "PAIRING"
                } else if b.at38400 {
                    "INITIALIZED"
                } else {
                    "PAIRABLE"
                }
            )),
            ("NAME", true) => line(format!("+NAME:{}", b.name)),
            ("NAME", false) => {
                if value.is_empty() || value.chars().count() > 32 {
                    return Err(4);
                }
                b.name = value.into();
                done
            }
            ("PSWD", true) => line(format!("+PSWD:{}", b.pin)),
            ("PSWD", false) => {
                let pin = value.replace('"', "");
                if !is_pin(&pin) {
                    return Err(5);
                }
                b.pin = pin;
                done
            }
            ("ROLE", true) => line(format!("+ROLE:{}", u8::from(b.role == "master"))),
            ("ROLE", false) => {
                b.role = if bit(value)? == 1.0 {
                    "master"
                } else {
                    "slave"
                }
                .into();
                done
            }
            ("CMODE", true) => line(format!("+CMODE:{}", b.cmode)),
            ("CMODE", false) => {
                b.cmode = bit(value)?;
                done
            }
            ("BIND", true) => {
                let bind = if b.bind.is_empty() { "0:0:0" } else { &b.bind };
                line(format!("+BIND:{}", bind.replace(',', ":")))
            }
            ("BIND", false) => {
                let parts: Vec<&str> = value.split(',').collect();
                let hex = |i: usize, most: usize| {
                    parts.get(i).is_some_and(|p| {
                        (1..=most).contains(&p.len()) && p.bytes().all(|c| c.is_ascii_hexdigit())
                    })
                };
                if parts.len() != 3 || !hex(0, 4) || !hex(1, 2) || !hex(2, 6) {
                    return Err(6);
                }
                b.bind = value.to_lowercase();
                done
            }
            ("UART", true) => line(format!("+UART:{},0,0", js_number(baud))),
            ("UART", false) => {
                let set: Vec<f64> = value.split(',').map(js_to_number).collect();
                if set.len() < 3 || !is_baud(set[0]) || set[1] != 0.0 || set[2] != 0.0 {
                    return Err(7);
                }
                self.say(m, "OK\r\n", at);
                self.modules[m].baud = set[0];
                Ok(None)
            }
            _ => Err(0),
        }
    }

    // ---------------------------------------------------------------- Wi-Fi (ESP8266 AT firmware)
    fn update_wifi(&mut self, m: usize, us: f64, pins: &Pins) {
        let volts = volts(pins);
        let in_range = (3.0..=3.6).contains(&volts);
        let over = volts > 3.6;
        if let Kind::Wifi(w) = &self.modules[m].kind {
            if over && !w.overvolted {
                let text = format!(
                    "{}: VCC {} V · ESP-01은 3.0~3.6 V 전용입니다. 3.3 V에 연결하세요.",
                    self.modules[m].name,
                    to_fixed(volts, 1)
                );
                self.events.push(Event::Note("Wi-Fi", us, text));
            }
        }
        if let Kind::Wifi(w) = &mut self.modules[m].kind {
            w.overvolted = over;
        }
        self.modules[m].powered = in_range;
        // CH_PD is active high with no pull-up on the module; RST idles high and resets when pulled low.
        let on = in_range && high(pins[2]) && (pins[3].is_nan() || pins[3] >= 0.8);
        let s = self.wifi(m);
        if on && !s.enabled && s.boot_at.is_none() {
            s.boot_at = Some(us + BOOT_US);
        }
        if !on && (s.enabled || s.boot_at.is_some()) {
            self.power_down(m, us);
        }
        let s = self.wifi(m);
        if s.boot_at.is_some_and(|at| us >= at) {
            s.boot_at = None;
            s.enabled = true;
            self.say(m, "ready\r\n", us);
        }
    }
    fn power_down(&mut self, m: usize, us: f64) {
        for l in self.wifi(m).links.clone() {
            self.drop_link(m, l, us, false);
        }
        *self.wifi(m) = Station::default();
        self.modules[m].input.clear();
        self.modules[m].baud = self.modules[m].part_baud;
        let on_it: Vec<usize> = self
            .stations()
            .filter(|(_, s)| s.joined == Some(Net::Module(m)))
            .map(|x| x.0)
            .collect();
        for other in on_it {
            let s = self.wifi(other);
            s.joined = None;
            s.ip = None;
            if s.enabled {
                self.say(other, "WIFI DISCONNECT\r\n", us);
            }
            for l in self.wifi(other).links.clone() {
                self.drop_link(other, l, us, false);
            }
        }
    }
    fn receive_wifi(&mut self, m: usize, frames: &[(f64, u8)]) {
        if !self.wifi(m).enabled {
            return;
        }
        for (at, value) in frames.iter().copied() {
            let s = self.wifi(m);
            if s.through.is_some() {
                s.held.push(value);
                s.held_at = at;
                if !s.flushing {
                    s.flushing = true;
                    self.timers.push((at + THROUGH_QUIET_US, Timer::Flush(m)));
                }
                continue;
            }
            if let Some((_, length, data)) = &mut s.sending {
                data.push(value);
                if data.len() >= *length {
                    if let Some((link, _, data)) = s.sending.take() {
                        let text = format!("\r\nRecv {} bytes\r\n\r\nSEND OK\r\n", data.len());
                        self.say(m, &text, at);
                        self.transfer(m, link, &data, at);
                    }
                }
                continue;
            }
            if s.echo {
                self.emit(m, &[value], at);
            }
            let text = &mut self.modules[m].input;
            text.push(char::from(value));
            if text.ends_with(LINE) {
                let line = std::mem::take(text);
                self.wifi_command(m, trimmed(&line), at);
            } else if text.chars().count() > 256 {
                text.clear();
            }
        }
    }
    fn wifi_command(&mut self, m: usize, line: &str, at: f64) {
        match self.wifi_answer(m, line, at) {
            Ok(None) => {}
            Ok(Some(list)) => self.say(m, &format!("{}\r\nOK\r\n", lines(&list)), at),
            Err(why) => {
                if !why.is_empty() {
                    let text = format!("{}: {why}", self.modules[m].name);
                    self.note("Wi-Fi", at, text);
                }
                self.say(m, "ERROR\r\n", at);
            }
        }
    }
    /// The lines before `OK`, None when it answers itself or later, or why it is an error (no text: no note).
    fn wifi_answer(
        &mut self,
        m: usize,
        line: &str,
        at: f64,
    ) -> Result<Option<Vec<String>>, String> {
        let done = Ok(Some(Vec::new()));
        let bad = || Err(String::new());
        if line == "AT" {
            return done;
        }
        if line == "ATE0" || line == "ATE1" {
            self.wifi(m).echo = line == "ATE1";
            return done;
        }
        let Some((cmd, query, a)) = at_command(line) else {
            return Err(if line.is_empty() {
                String::new()
            } else {
                format!("지원하지 않는 AT 명령: {line}")
            });
        };
        let arg = |i: usize| a.get(i).map_or("undefined", String::as_str);
        let num = |i: usize| a.get(i).map_or(f64::NAN, |t| js_to_number(t));
        let flag = |i: usize| match num(i) {
            0.0 => Ok(false),
            1.0 => Ok(true),
            _ => Err(String::new()),
        };
        let s = self.wifi(m);
        match cmd {
            "RST" => {
                self.say(m, "\r\nOK\r\n", at);
                self.power_down(m, at);
                self.wifi(m).boot_at = Some(at + BOOT_US);
                Ok(None)
            }
            "GMR" => Ok(Some(
                [
                    "AT version:2.2.0.0(simulated)",
                    "SDK version:v3.4",
                    "compile time:simulated",
                    "Bin version:2.2.0(1MB)",
                ]
                .map(String::from)
                .to_vec(),
            )),
            "UART_CUR" | "UART_DEF" => {
                let baud = num(0);
                if !is_baud(baud) {
                    return Err(format!("지원하지 않는 속도: {}", arg(0)));
                }
                self.say(m, "\r\nOK\r\n", at);
                self.modules[m].baud = baud;
                Ok(None)
            }
            "CWMODE" | "CWMODE_CUR" | "CWMODE_DEF" => {
                if query {
                    return Ok(Some(vec![format!("+CWMODE:{}", s.mode)]));
                }
                let mode = num(0);
                if ![0.0, 1.0, 2.0, 3.0].contains(&mode) {
                    return bad();
                }
                s.mode = mode;
                if mode < 2.0 {
                    s.ap = None;
                }
                done
            }
            "CWSAP" | "CWSAP_CUR" | "CWSAP_DEF" => {
                if query {
                    return match &s.ap {
                        Some(ap) => Ok(Some(vec![format!(
                            "+CWSAP:{},{},{},{},4,0",
                            quoted(&ap.ssid),
                            quoted(&ap.pwd),
                            js_number(ap.channel),
                            ap.ecn
                        )])),
                        None => bad(),
                    };
                }
                if s.mode < 2.0 {
                    return Err("AT+CWSAP는 AT+CWMODE=2 또는 3에서만 됩니다.".into());
                }
                let ecn = num(3);
                let open = ecn == 0.0;
                if arg(0).is_empty()
                    || ![0.0, 2.0, 3.0, 4.0].contains(&ecn)
                    || !open && !(8..=64).contains(&arg(1).chars().count())
                {
                    return Err("AT+CWSAP 값 오류 · 암호는 8~64자, ecn은 0/2/3/4입니다.".into());
                }
                let channel = num(2);
                s.ap = Some(Ap {
                    ssid: arg(0).into(),
                    pwd: if open { String::new() } else { arg(1).into() },
                    channel: if channel.is_nan() || channel == 0.0 {
                        1.0
                    } else {
                        channel
                    },
                    ecn,
                });
                done
            }
            "CWLAP" => {
                let mut seen: Vec<(Ap, String)> = self
                    .order
                    .iter()
                    .filter(|w| **w != m)
                    .filter_map(|w| match &self.modules[*w].kind {
                        Kind::Wifi(w) if w.s.enabled => Some((w.s.ap.clone()?, w.ap_mac.clone())),
                        _ => None,
                    })
                    .collect();
                seen.push((router_ap(), ROUTER_MAC.into()));
                Ok(Some(
                    seen.iter()
                        .enumerate()
                        .map(|(i, (ap, mac))| {
                            format!(
                                "+CWLAP:({},{},{},{},{})",
                                ap.ecn,
                                quoted(&ap.ssid),
                                -40 - i as i32 * 5,
                                quoted(mac),
                                js_number(ap.channel)
                            )
                        })
                        .collect(),
                ))
            }
            "CWJAP" | "CWJAP_CUR" | "CWJAP_DEF" => {
                if query {
                    let Some(net) = s.joined else {
                        return Ok(Some(vec!["No AP".into()]));
                    };
                    let (Some(ap), mac) = self.access_point(net) else {
                        return Ok(Some(vec!["No AP".into()]));
                    };
                    return Ok(Some(vec![format!(
                        "+CWJAP:{},{},{},-40",
                        quoted(&ap.ssid),
                        quoted(&mac),
                        js_number(ap.channel)
                    )]));
                }
                if s.mode != 1.0 && s.mode != 3.0 {
                    return Err("AT+CWJAP는 AT+CWMODE=1 또는 3에서만 됩니다.".into());
                }
                let join =
                    Timer::Join(m, a.first().cloned(), a.get(1).cloned().unwrap_or_default());
                self.timers.push((at + JOIN_US, join));
                Ok(None)
            }
            "CWQAP" => {
                self.leave(m, at);
                done
            }
            "CIFSR" => {
                let Kind::Wifi(w) = &self.modules[m].kind else {
                    return bad();
                };
                let mut out = Vec::new();
                if w.s.ap.is_some() {
                    out.push("+CIFSR:APIP,\"192.168.4.1\"".to_string());
                    out.push(format!("+CIFSR:APMAC,{}", quoted(&w.ap_mac)));
                }
                if w.s.mode == 1.0 || w.s.mode == 3.0 {
                    let ip = w.s.ip.as_deref().unwrap_or("0.0.0.0");
                    out.push(format!("+CIFSR:STAIP,{}", quoted(ip)));
                    out.push(format!("+CIFSR:STAMAC,{}", quoted(&w.sta_mac)));
                }
                Ok(Some(out))
            }
            "CIPMUX" => {
                if query {
                    return Ok(Some(vec![format!("+CIPMUX:{}", u8::from(s.mux))]));
                }
                if !s.links.is_empty() {
                    return Err("연결이 열려 있으면 AT+CIPMUX를 바꿀 수 없습니다.".into());
                }
                if s.server.is_some() {
                    return Err("서버가 열려 있으면 AT+CIPMUX를 바꿀 수 없습니다.".into());
                }
                s.mux = flag(0)?;
                done
            }
            "CIPMODE" => {
                if query {
                    return Ok(Some(vec![format!("+CIPMODE:{}", u8::from(s.cipmode))]));
                }
                let mode = flag(0)?;
                if mode && s.mux {
                    return Err("패스스루(AT+CIPMODE=1)는 AT+CIPMUX=0에서만 됩니다.".into());
                }
                s.cipmode = mode;
                done
            }
            "CIPSERVER" => {
                if !s.mux {
                    return Err("AT+CIPSERVER는 AT+CIPMUX=1 다음에 사용합니다.".into());
                }
                match arg(0) {
                    "0" => s.server = None,
                    "1" => s.server = Some(if a.len() > 1 { num(1) } else { 333.0 }),
                    _ => return bad(),
                }
                done
            }
            "CIPSTART" => self.connect(m, &a, at),
            "CIPDOMAIN" => {
                let host = internet_host(arg(0)).filter(|_| s.joined == Some(Net::Router));
                match host {
                    Some(h) => Ok(Some(vec![format!("+CIPDOMAIN:{}", h.1)])),
                    None => Err(format!(
                        "이름을 찾을 수 없습니다: {} (공유기 STM-Router에 접속해야 인터넷 이름을 찾습니다)",
                        arg(0)
                    )),
                }
            }
            "CIPSTATUS" => {
                let s = self.modules[m].wifi().expect("a Wi-Fi module");
                let state = if !s.links.is_empty() {
                    3
                } else if s.ip.is_some() || s.ap.is_some() {
                    2
                } else {
                    5
                };
                let mut out = vec![format!("STATUS:{state}")];
                out.extend(s.links.iter().map(|l| {
                    let l = &self.links[*l];
                    format!(
                        "+CIPSTATUS:{},{},{},{},{},{}",
                        l.id,
                        quoted(if l.tcp { "TCP" } else { "UDP" }),
                        quoted(&l.host),
                        js_number(l.port),
                        js_number(l.local_port),
                        u8::from(l.server)
                    )
                }));
                Ok(Some(out))
            }
            "CIPSEND" => self.begin_send(m, &a, at),
            "CIPCLOSE" => {
                let id = if s.mux { num(0) } else { 0.0 };
                let Some(link) = self.link(m, id) else {
                    return bad();
                };
                self.drop_link(m, link, at, true);
                done
            }
            _ => Err(format!("지원하지 않는 AT 명령: AT+{cmd}")),
        }
    }
    fn access_point(&self, net: Net) -> (Option<Ap>, String) {
        match net {
            Net::Router => (Some(router_ap()), ROUTER_MAC.into()),
            Net::Module(w) => match &self.modules[w].kind {
                Kind::Wifi(w) => (w.s.ap.clone(), w.ap_mac.clone()),
                Kind::Bluetooth(_) => (None, String::new()),
            },
        }
    }
    fn link(&self, m: usize, id: f64) -> Option<usize> {
        let links = &self.modules[m].wifi()?.links;
        links.iter().copied().find(|l| self.links[*l].id == id)
    }
    /// `0,` before what concerns a connection while AT+CIPMUX=1.
    fn prefix(&mut self, m: usize, id: f64) -> String {
        if self.wifi(m).mux {
            format!("{id},")
        } else {
            String::new()
        }
    }
    fn join(&mut self, m: usize, ssid: Option<&str>, pwd: &str, us: f64) {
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
    fn leave(&mut self, m: usize, us: f64) {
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
    fn free_id(&self, node: Node) -> f64 {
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
    fn links_of(&mut self, node: Node) -> &mut Vec<usize> {
        match node {
            Node::Module(m) => &mut self.wifi(m).links,
            Node::Pc => &mut self.pc_links,
            Node::Broker => &mut self.broker.links,
            Node::Web => &mut self.web.links,
        }
    }
    /// Joins two ends: (of `a`, of `b`).
    fn open(&mut self, a: (Node, Link), b: (Node, Link)) -> (usize, usize) {
        let (at, other) = (self.links.len(), self.links.len() + 1);
        for ((node, link), own, peer) in [(a, at, other), (b, other, at)] {
            self.links.push(Link { peer, ..link });
            self.links_of(node).push(own);
        }
        (at, other)
    }
    fn connect(&mut self, m: usize, a: &[String], at: f64) -> Result<Option<Vec<String>>, String> {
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
    fn begin_send(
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
    fn flush_through(&mut self, m: usize, us: f64) {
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
    fn transfer(&mut self, m: usize, link: usize, data: &[u8], at: f64) {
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
    /// What the serial monitor shows of a node outside the circuit.
    fn output(&mut self, node: Node) -> &mut String {
        match node {
            Node::Broker => &mut self.broker.output,
            Node::Web => &mut self.web.output,
            Node::Pc | Node::Module(_) => &mut self.pc_output,
        }
    }
    fn take(&mut self, node: Node, bytes: &[u8]) {
        let output = self.output(node);
        output.push_str(&latin(bytes));
        keep_last(output, OUTPUT);
    }
    /// Bytes arrive over a link at its end `link` of `node`.
    fn deliver(&mut self, node: Node, link: usize, data: &[u8], at: f64) {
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
    fn drop_link(&mut self, m: usize, link: usize, us: f64, notify: bool) {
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

    // ---------------------------------------------------------------- outside the circuit
    /// What the serial monitor sends to `pc`, `broker` or `phone:<module id>`: how much of it went out.
    fn outside_input(&mut self, target: &str, text: &str, at: f64) -> Result<usize, String> {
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
    fn reply(&mut self, link: usize, bytes: &[u8], at: f64, takes: f64) {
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

    // ---------------------------------------------------------------- what the screen shows
    fn status(&self, m: usize) -> String {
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
    fn describe(&self, m: usize) -> Value {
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
    fn take_events(&mut self) -> Value {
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
fn is_baud(v: f64) -> bool {
    let list = WIRELESS["WIRELESS_BAUDS"].as_array();
    list.is_some_and(|l| l.iter().any(|b| b.as_f64() == Some(v)))
}
fn is_pin(text: &str) -> bool {
    text.len() == 4 && text.bytes().all(|c| c.is_ascii_digit())
}
fn fact_of(host: &str, key: &str) -> &'static str {
    WIRELESS["INTERNET"][host][key].as_str().unwrap_or("")
}
fn port_of(host: &str) -> f64 {
    WIRELESS["INTERNET"][host]["port"].as_f64().unwrap_or(0.0)
}
/// The internet host of a name or an address, and its address.
fn internet_host(name: &str) -> Option<(Node, &'static str)> {
    [("broker", Node::Broker), ("web", Node::Web)]
        .into_iter()
        .find(|(host, _)| fact_of(host, "name") == name || fact_of(host, "ip") == name)
        .map(|(host, node)| (node, fact_of(host, "ip")))
}
/// `AT+NAME?` or `AT+NAME=a,"b"`: the name, whether it asks, the values.
fn at_command(line: &str) -> Option<(&str, bool, Vec<String>)> {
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

// ---------- the exports ----------
// SAFETY of the uses: the address is the one `stm_air_new` answered, kept by the JavaScript hub and freed only when that
// is collected.
macro_rules! at {
    ($ptr:expr) => {
        unsafe { &mut *$ptr }
    };
}
#[no_mangle]
pub extern "C" fn stm_air_new() -> *mut Air {
    Box::into_raw(Box::new(Air::new()))
}
#[no_mangle]
pub extern "C" fn stm_air_free(air: *mut Air) {
    drop(unsafe { Box::from_raw(air) });
}
/// The modules in the circuit now: (module, the part's baud, its loss rate) of each in the input.
#[no_mangle]
pub extern "C" fn stm_air_parts(air: *mut Air) {
    let air = at!(air);
    input(|i| {
        air.order.clear();
        for x in i.chunks_exact(3) {
            let m = x[0] as usize;
            air.modules[m].part_baud = x[1];
            air.modules[m].loss = x[2];
            air.order.push(m);
        }
    });
}
/// Time goes on, with the four voltages of each module in the input: → powered 1 | connected 2 | LED 4 | another status
/// text 8 of each; answers whether something happened (`wireless_events`).
#[no_mangle]
pub extern "C" fn stm_air_advance(air: *mut Air, us: f64) -> u32 {
    let air = at!(air);
    let pins: Vec<Pins> = input(|i| {
        i.chunks_exact(4)
            .map(|x| [x[0], x[1], x[2], x[3]])
            .collect()
    });
    air.advance(us, &pins);
    let mut shown = VecDeque::new();
    for m in air.order.clone() {
        let status = air.status(m);
        let module = &mut air.modules[m];
        let other = module.status != status;
        module.status = status;
        let linked = module.bt().is_some_and(|b| b.peer.is_some());
        let flags = [module.powered, linked, module.led(us), other];
        shown.push_back(
            (0..4)
                .map(|i| f64::from(u8::from(flags[i]) << i))
                .sum::<f64>(),
        );
    }
    answer(|o| o.extend(shown));
    u32::from(!air.events.is_empty())
}
/// Bytes on a UART line: in the input whether each module's RXD is on it, then (when, byte) of each byte. → how many
/// modules took them.
#[no_mangle]
pub extern "C" fn stm_air_transmit(air: *mut Air, baud: f64) -> u32 {
    let air = at!(air);
    let modules = air.order.len();
    let (wired, frames) = input(|i| {
        let (wired, frames) = i.split_at(modules.min(i.len()));
        (
            wired.iter().map(|w| *w != 0.0).collect::<Vec<_>>(),
            frames
                .chunks_exact(2)
                .map(|f| (f[0], f[1] as u8))
                .collect::<Vec<_>>(),
        )
    });
    air.transmit(&frames, baud, &wired)
}
/// Whether something waits in `wireless_events`.
#[no_mangle]
pub extern "C" fn stm_air_waits(air: *mut Air) -> u32 {
    u32::from(!at!(air).events.is_empty())
}
/// A module's UART speed (0), or whether it has power (1).
#[no_mangle]
pub extern "C" fn stm_air_module(air: *mut Air, m: u32, what: u32) -> f64 {
    let module = &at!(air).modules[m as usize];
    if what == 0 {
        module.uart_baud()
    } else {
        f64::from(u8::from(module.powered))
    }
}

/// One of this module's functions by name (`src/rust-core.js` `rustFn`): the first argument is the hub's address.
pub fn call(name: &str, args: &[Value]) -> Option<Result<Value, String>> {
    if !name.starts_with("wireless_") {
        return None;
    }
    let text = |i: usize| args.get(i).and_then(Value::as_str).unwrap_or("");
    let number = |i: usize| args.get(i).and_then(Value::as_f64).unwrap_or(0.0);
    if name == "wireless_topic_matches" {
        return Some(Ok(json!(internet::topic_matches(text(0), text(1)))));
    }
    let at = args.first().and_then(Value::as_u64).unwrap_or(0) as usize as *mut Air;
    // SAFETY: see `at!`; null is no hub.
    let air = unsafe { at.as_mut() }?;
    Some(Ok(match name {
        "wireless_module" => json!(air.add(&args[1])),
        "wireless_describe" => air.describe(number(1) as usize),
        "wireless_events" => air.take_events(),
        "wireless_input" => match air.outside_input(text(1), text(2), number(3)) {
            Ok(n) => json!(n),
            Err(e) => return Some(Err(e)),
        },
        "wireless_output" => json!(match text(1) {
            "pc" => &air.pc_output,
            "broker" => &air.broker.output,
            "web" => &air.web.output,
            _ => &air.phone_output,
        }),
        "wireless_emit" => {
            let bytes: Vec<u8> = args
                .get(2)
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .map(|v| v.as_u64().unwrap_or(0) as u8)
                .collect();
            air.emit(number(1) as usize, &bytes, number(3));
            Value::Null
        }
        _ => return None,
    }))
}
