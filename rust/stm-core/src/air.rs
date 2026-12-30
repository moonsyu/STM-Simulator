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
use crate::stmboards::keep_serial;
use crate::wave::{answer, input};
use serde_json::{json, Value};
use std::collections::VecDeque;

mod internet;
use internet::{Broker, Web};

mod bluetooth;
mod commands;
mod exports;
mod hub;
mod network;
mod outside;
mod status;
mod wifi;
use commands::*;
pub use exports::*;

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
