//! The generic logic-level recorder, wire encoders, protocol decoders and noise model the interpreter's session uses
//! (`src/signals.js` before the move, feature 62 stage 7). The firmware emulator's own signals are in
//! `emu/stm32/signals.rs`.
//!
//! Time unit: microseconds. Levels: 0/1. A `Trace` is one wire's recorded edges; the JavaScript `SignalRecorder` keeps
//! the channels by name (label, pins, parameters) and holds each one's trace by its address, as it does the noise.
//! An encoder answers the edges it drew through the output list: `[numbers…, count, us, level, …, count, …]`.

// The exports take the addresses the JavaScript classes keep; the caller is JavaScript.
#![allow(clippy::not_unsafe_ptr_arg_deref)]

use crate::raconfig::{num, out, there, to_num, truthy};
use serde_json::{json, Map, Value};
use std::cell::RefCell;

type Edge = [f64; 2];
const FRAMES: usize = 4000;

/// `v ^ 1` of a level.
fn flipped(level: f64) -> f64 {
    f64::from(to_int32(level) ^ 1)
}
/// JavaScript's ToInt32.
fn to_int32(v: f64) -> i32 {
    if !v.is_finite() {
        return 0;
    }
    v.trunc().rem_euclid(4_294_967_296.0) as u32 as i32
}
fn js_max(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else {
        a.max(b)
    }
}

// ---------- noise ----------

/// Deterministic xorshift32 so a simulation with the same seed is reproducible.
#[derive(Default)]
pub struct Noise {
    enabled: bool,
    bit_error_rate: f64,
    glitch_rate: f64,
    jitter_ns: f64,
    state: u32,
    bit_errors: f64,
    glitches: f64,
}
impl Noise {
    fn random(&mut self) -> f64 {
        let mut x = self.state;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.state = x;
        f64::from(x) / 4_294_967_296.0
    }
    fn hit(&mut self, rate: f64) -> bool {
        self.enabled && rate != 0.0 && self.random() < rate
    }
    fn flip(&mut self) -> bool {
        let hit = self.hit(self.bit_error_rate);
        self.bit_errors += f64::from(u8::from(hit));
        hit
    }
    fn glitch(&mut self) -> bool {
        let hit = self.hit(self.glitch_rate);
        self.glitches += f64::from(u8::from(hit));
        hit
    }
    fn jitter(&mut self) -> f64 {
        if self.enabled && self.jitter_ns != 0.0 {
            (self.random() * 2.0 - 1.0) * self.jitter_ns / 1000.0
        } else {
            0.0
        }
    }
    /// A bit as it is on the wire.
    fn wire(&mut self, bit: f64) -> f64 {
        if self.flip() {
            flipped(bit)
        } else {
            bit
        }
    }
}

// ---------- edges ----------

/// The level at a time: that of the last edge not after it, `initial` before the first.
pub fn level_at(edges: &[Edge], us: f64, initial: f64) -> f64 {
    let (mut lo, mut hi, mut level) = (0isize, edges.len() as isize - 1, initial);
    while lo <= hi {
        let mid = (lo + hi) >> 1;
        let edge = edges[mid as usize];
        if edge[0] <= us {
            level = edge[1];
            lo = mid + 1;
        } else {
            hi = mid - 1;
        }
    }
    level
}
fn push(edges: &mut Vec<Edge>, mut us: f64, level: f64) {
    if let Some(last) = edges.last().copied() {
        if us < last[0] {
            us = last[0];
        }
        if last[1] == level {
            return;
        }
        if last[0] == us {
            let n = edges.len();
            edges[n - 1][1] = level;
            if n > 1 && edges[n - 2][1] == level {
                edges.pop();
            }
            return;
        }
    }
    edges.push([us, level]);
}
fn bits_of(value: f64, count: u32, lsb: bool) -> Vec<f64> {
    let value = to_int32(value);
    (0..count)
        .map(|i| f64::from((value >> ((if lsb { i } else { count - 1 - i }) & 31)) & 1))
        .collect()
}
fn byte_of(bits: &[f64], lsb: bool) -> i32 {
    bits.iter().enumerate().fold(0, |v, (i, b)| {
        let at = if lsb { i } else { bits.len() - 1 - i };
        v | (to_int32(*b) << (at & 31))
    })
}
/// `list.reduce((a, b) => a ^ b, 0)`.
fn parity_of(bits: &[f64]) -> i32 {
    bits.iter().fold(0, |a, b| a ^ to_int32(*b))
}

/// The edges of one wire, and the spans its transmitter marked on it.
pub struct Trace {
    idle: f64,
    limit: f64,
    edges: Vec<Edge>,
    dropped: f64,
    /// (from, to, bits, lsb first): a transfer's frame width and bit order on a clock line.
    spans: Vec<(f64, f64, f64, bool)>,
}
impl Trace {
    fn edge(&mut self, us: f64, level: f64) {
        let level = f64::from(u8::from(level != 0.0 && !level.is_nan()));
        push(&mut self.edges, us, level);
        if self.edges.len() as f64 > self.limit {
            let n = (self.limit / 4.0).floor() as usize;
            if n > 0 {
                self.idle = self.edges[n - 1][1];
                self.edges.drain(..n);
                self.dropped += n as f64;
            }
        }
    }
    fn at(&self, us: f64) -> f64 {
        level_at(&self.edges, us, self.idle)
    }
    fn samples(&self, from: f64, to: f64, list: &mut Vec<f64>) {
        let start = if from.is_finite() {
            from
        } else {
            self.edges.first().map_or(0.0, |e| e[0])
        };
        list.extend([start, self.at(start)]);
        let first = self.edges.partition_point(|e| e[0] <= start);
        for e in self.edges[first..].iter().take(19_999) {
            if e[0] > to {
                break;
            }
            list.extend(e);
        }
    }
}

// ---------- encoders ----------

const EVEN: u32 = 1;
const ODD: u32 = 2;
/// What a UART receiver reads: STM32 16x oversampling, samples 7/8/9 of each bit; a disagreement sets the noise
/// flag, the majority decides the bit. (value, framing error, parity error, noise)
fn sample_uart(
    edges: &[Edge],
    start: f64,
    baud: f64,
    bits: u32,
    parity: u32,
) -> (i32, bool, bool, bool) {
    let t = 1e6 / baud;
    let mut noisy = false;
    let mut bit = |i: u32| -> f64 {
        let sum: f64 = [7.0, 8.0, 9.0]
            .iter()
            .map(|k| level_at(edges, start + f64::from(i) * t + k * t / 16.0, 1.0))
            .sum();
        if sum % 3.0 != 0.0 {
            noisy = true;
        }
        f64::from(u8::from(sum >= 2.0))
    };
    let first = bit(0);
    let data: Vec<f64> = (0..bits).map(|i| bit(i + 1)).collect();
    let mut wrong = false;
    if parity != 0 {
        let p = to_int32(bit(bits + 1));
        wrong = parity_of(&data) ^ p ^ i32::from(parity == ODD) != 0;
    }
    let stop = bit(bits + 1 + u32::from(parity != 0));
    (
        byte_of(&data, true),
        stop != 1.0 || first != 0.0,
        wrong,
        noisy,
    )
}
/// UART: start bit, data LSB first, optional parity, stop bits.
fn encode_uart(
    noise: &mut Noise,
    start: f64,
    value: f64,
    baud: f64,
    bits: u32,
    parity: u32,
    stop_bits: u32,
) -> (Vec<Edge>, f64) {
    let t_bit = 1e6 / baud;
    let data = bits_of(value, bits, true);
    let mut logical = vec![0.0];
    logical.extend(&data);
    if parity != 0 {
        logical.push(f64::from(parity_of(&data) ^ i32::from(parity == ODD)));
    }
    logical.extend(std::iter::repeat_n(1.0, stop_bits.max(1) as usize));
    let mut edges = vec![[start - t_bit, 1.0]];
    for (i, bit) in logical.iter().enumerate() {
        let at = i as f64;
        let t = start + at * t_bit + if i > 0 { noise.jitter() } else { 0.0 };
        let wire = noise.wire(*bit);
        push(&mut edges, t, wire);
        if noise.glitch() {
            let m = start + (at + 0.5) * t_bit - t_bit / 32.0;
            let level = level_at(&edges, m, 1.0);
            push(&mut edges, m, flipped(level));
            push(&mut edges, m + t_bit / 16.0, level);
        }
    }
    let end = start + logical.len() as f64 * t_bit;
    push(&mut edges, end, 1.0);
    (edges, end)
}
/// One I2C transaction being drawn: START, per byte 8 bits MSB first and the ACK slot, STOP. The receiver's answer to
/// each byte comes from the devices, so the bytes are drawn one call at a time.
struct I2c {
    half: f64,
    t: f64,
    scl: Vec<Edge>,
    sda: Vec<Edge>,
    bus_error: bool,
    nacked: bool,
}
impl I2c {
    fn new(start: f64, clock: f64, begins: bool) -> I2c {
        let half = 5e5 / clock;
        let idle = f64::from(u8::from(begins));
        let mut e = I2c {
            half,
            t: start,
            scl: vec![[start - half, idle]],
            sda: vec![[start - half, idle]],
            bus_error: false,
            nacked: false,
        };
        if begins {
            push(&mut e.sda, e.t, 0.0);
            e.t += half;
            push(&mut e.scl, e.t, 0.0);
        }
        e
    }
    /// The eight bits of a byte: what the other side saw, or none after a glitch on the clock (a bus error).
    fn byte(&mut self, noise: &mut Noise, value: f64) -> Option<i32> {
        let h = self.half;
        let mut got = Vec::with_capacity(8);
        for bit in bits_of(value, 8, false) {
            let v = noise.wire(bit);
            push(&mut self.sda, self.t + h / 2.0, v);
            let up = self.t + h + noise.jitter();
            push(&mut self.scl, up, 1.0);
            got.push(v);
            if noise.glitch() {
                push(&mut self.scl, self.t + h * 1.5, 0.0);
                push(&mut self.scl, self.t + h * 1.6, 1.0);
                self.bus_error = true;
            }
            push(&mut self.scl, self.t + 2.0 * h, 0.0);
            self.t += 2.0 * h;
            if self.bus_error {
                return None;
            }
        }
        Some(byte_of(&got, false))
    }
    /// The ACK slot; whether it was seen as an ACK.
    fn ack(&mut self, noise: &mut Noise, ack: bool, stretch: f64) -> bool {
        let h = self.half;
        let level = noise.wire(f64::from(u8::from(!ack)));
        if stretch > 0.0 {
            self.t += stretch;
        }
        push(&mut self.sda, self.t + h / 2.0, level);
        push(&mut self.scl, self.t + h, 1.0);
        push(&mut self.scl, self.t + 2.0 * h, 0.0);
        self.t += 2.0 * h;
        self.nacked |= level != 0.0;
        level == 0.0
    }
    fn end(&mut self, stop: bool) {
        if stop || self.bus_error || self.nacked {
            let h = self.half;
            push(&mut self.sda, self.t + h / 2.0, 0.0);
            push(&mut self.scl, self.t + h, 1.0);
            push(&mut self.sda, self.t + 2.0 * h, 1.0);
            self.t += 2.0 * h;
        }
    }
}
/// The three wires of an SPI bus while words are drawn on them.
struct Spi {
    half: f64,
    cpol: f64,
    second: bool,
    t: f64,
    sck: Vec<Edge>,
    mosi: Vec<Edge>,
    miso: Vec<Edge>,
}
impl Spi {
    fn new(start: f64, clock: f64, cpol: f64, cpha: f64, idle_mosi: f64) -> Spi {
        Spi {
            half: 5e5 / clock,
            cpol,
            second: cpha != 0.0,
            t: start,
            sck: vec![[start, cpol]],
            mosi: vec![[start, idle_mosi]],
            miso: vec![[start, 1.0]],
        }
    }
    fn bit(&mut self, noise: &mut Noise, out: f64, back: f64) {
        let (t, h, active) = (self.t, self.half, flipped(self.cpol));
        if self.second {
            let late = js_max(0.0, noise.jitter());
            push(&mut self.sck, t + late, active);
            push(&mut self.mosi, t + h / 4.0, out);
            push(&mut self.miso, t + h / 4.0, back);
            push(&mut self.sck, t + h, self.cpol);
        } else {
            push(&mut self.mosi, t, out);
            push(&mut self.miso, t, back);
            let up = t + h + noise.jitter();
            push(&mut self.sck, up, active);
            push(&mut self.sck, t + 2.0 * h, self.cpol);
        }
        if noise.glitch() {
            let g = t + h * 0.5;
            push(&mut self.sck, g, active);
            push(&mut self.sck, g + h / 8.0, self.cpol);
        }
        self.t += 2.0 * h;
    }
}
/// Synchronous USART: LSB first data on TX with a CK burst; LastBit decides whether the MSB clock pulse is output.
fn encode_usart_sync(
    noise: &mut Noise,
    start: f64,
    value: f64,
    baud: f64,
    cpol: f64,
    cpha: bool,
    last_bit: bool,
) -> (Vec<Edge>, Vec<Edge>, f64) {
    let t = 1e6 / baud;
    let h = t / 2.0;
    let (mut ck, mut tx) = (vec![[start - t, cpol]], vec![[start - t, 1.0]]);
    let mut frame = vec![0.0];
    frame.extend(bits_of(value, 8, true));
    frame.push(1.0);
    for (i, bit) in frame.iter().enumerate() {
        let at = start + i as f64 * t + if i > 0 { noise.jitter() } else { 0.0 };
        let wire = noise.wire(*bit);
        push(&mut tx, at, wire);
    }
    let active = flipped(cpol);
    for i in 0..8 {
        if i == 7 && !last_bit {
            break;
        }
        let bit_start = start + (f64::from(i) + 1.0) * t;
        let lead = if cpha { bit_start } else { bit_start + h };
        push(&mut ck, lead, active);
        push(&mut ck, lead + h, cpol);
        if noise.glitch() {
            push(&mut ck, lead + h * 0.25, cpol);
            push(&mut ck, lead + h * 0.35, active);
        }
    }
    let end = start + frame.len() as f64 * t;
    push(&mut tx, end, 1.0);
    (ck, tx, end)
}

// ---------- decoders: reconstruct protocol frames from recorded edges ----------

fn hex(v: i32) -> String {
    format!("0x{:02X}", v as u32)
}
/// A line of a bus being decoded: its trace and the parameters its channel was defined with.
struct Wire<'a> {
    trace: &'a Trace,
    params: &'a Value,
}
fn param<'a>(params: &'a Value, key: &str) -> Option<&'a Value> {
    there(params.get(key)).filter(|v| !v.is_null())
}
/// `params[key] || default`.
fn or_param(params: &Value, key: &str, default: f64) -> f64 {
    param(params, key)
        .filter(|v| truthy(v))
        .map_or(default, |v| to_num(Some(v)))
}
fn frame(start: f64, end: f64, label: String) -> Map<String, Value> {
    let mut f = Map::new();
    f.insert("startUs".into(), out(start));
    f.insert("endUs".into(), out(end));
    f.insert("label".into(), json!(label));
    f
}
fn failed(start: f64, end: f64, label: String, error: &str) -> Value {
    let mut f = frame(start, end, label);
    f.insert("error".into(), json!(error));
    Value::Object(f)
}
fn plain(start: f64, end: f64, label: &str) -> Value {
    Value::Object(frame(start, end, label.into()))
}
fn decode_uart(lead: &Wire) -> Vec<Value> {
    let p = lead.params;
    let baud = or_param(p, "baud", 9600.0);
    let (bits, stop) = (or_param(p, "bits", 8.0), or_param(p, "stopBits", 1.0));
    let parity = match param(p, "parity").and_then(Value::as_str) {
        None | Some("" | "none") => 0,
        Some("odd") => ODD,
        Some(_) => EVEN,
    };
    let t_bit = 1e6 / baud;
    let len = (1.0 + bits + f64::from(u8::from(parity != 0)) + stop) * t_bit;
    let e = &lead.trace.edges;
    let mut frames = Vec::new();
    let mut t = f64::NEG_INFINITY;
    for i in 0..e.len() {
        if e[i][1] != 0.0 || e[i][0] < t {
            continue;
        }
        let before = if i > 0 { e[i - 1][1] } else { lead.trace.idle };
        if before != 1.0 {
            continue;
        }
        let start = e[i][0];
        let (value, fe, pe, ne) = sample_uart(e, start, baud, bits as u32, parity);
        let shown = match value {
            32..=126 => format!(" '{}'", char::from(value as u8)),
            _ => String::new(),
        };
        let errors: Vec<&str> = [(fe, "framing"), (pe, "parity"), (ne, "noise")]
            .iter()
            .filter(|(is, _)| *is)
            .map(|(_, name)| *name)
            .collect();
        let mut f = frame(start, start + len, hex(value) + &shown);
        f.insert("value".into(), json!(value));
        if !errors.is_empty() {
            f.insert("error".into(), json!(errors.join("+")));
        }
        frames.push(Value::Object(f));
        t = start + len - t_bit / 2.0;
        if frames.len() >= FRAMES {
            break;
        }
    }
    frames
}
fn decode_i2c(scl: Option<&Wire>, sda: Option<&Wire>) -> Vec<Value> {
    let (Some(scl), Some(sda)) = (scl, sda) else {
        return Vec::new();
    };
    let (scl, sda) = (scl.trace, sda.trace);
    let mut times: Vec<f64> = scl.edges.iter().chain(&sda.edges).map(|e| e[0]).collect();
    times.sort_by(f64::total_cmp);
    times.dedup();
    let mut frames = Vec::new();
    let (mut in_tx, mut first, mut bits, mut byte_start) = (false, false, Vec::new(), 0.0);
    let (mut was_c, mut was_d) = (scl.idle, sda.idle);
    for t in times {
        let (c, d) = (scl.at(t), sda.at(t));
        if c == 1.0 && was_c == 1.0 && d != was_d {
            if d == 0.0 {
                if in_tx && bits.len() > 1 {
                    frames.push(failed(byte_start, t, "BUS".into(), "bus error"));
                }
                frames.push(plain(t, t, if in_tx { "Sr" } else { "START" }));
                in_tx = true;
                first = true;
            } else {
                if bits.len() > 1 && bits.len() < 9 {
                    frames.push(failed(byte_start, t, "BUS".into(), "bus error"));
                }
                frames.push(plain(t, t, "STOP"));
                in_tx = false;
            }
            bits.clear();
        } else if in_tx && c == 1.0 && was_c == 0.0 {
            if bits.is_empty() {
                byte_start = t;
            }
            bits.push(d);
            if bits.len() == 9 {
                let v = byte_of(&bits[..8], false);
                let nack = bits[8] == 1.0;
                let answer = if nack { "NACK" } else { "ACK" };
                let label = if first {
                    let way = if v & 1 != 0 { 'R' } else { 'W' };
                    format!("ADDR {} {way} {answer}", hex(v >> 1))
                } else {
                    format!("{} {answer}", hex(v))
                };
                let mut f = frame(byte_start, t, label);
                f.insert("value".into(), json!(v));
                f.insert("ack".into(), json!(!nack));
                if nack {
                    f.insert("error".into(), json!("NACK"));
                }
                frames.push(Value::Object(f));
                bits.clear();
                first = false;
            }
        }
        was_c = c;
        was_d = d;
        if frames.len() >= FRAMES {
            break;
        }
    }
    frames
}
/// A clocked bus: SPI, or the synchronous USART (`sync`: lines CK/TX/RX, always LSB first).
fn decode_clocked<'a>(role: &dyn Fn(&str) -> Option<&'a Wire<'a>>, sync: bool) -> Vec<Value> {
    let (clock, name_out, name_in) = if sync {
        ("ck", "tx", "rx")
    } else {
        ("sck", "mosi", "miso")
    };
    let Some(ck) = role(clock) else {
        return Vec::new();
    };
    let level = |wire: Option<&Wire>, t: f64| wire.map_or(1.0, |w| w.trace.at(t));
    let (tx, rx, cs) = (role(name_out), role(name_in), role("nss"));
    let p = ck.params;
    let number = |key: &str| param(p, key).map(|v| to_num(Some(v)));
    let cpol = number("cpol").unwrap_or(0.0);
    let trailing = param(p, "cpha").is_some_and(|v| num(v) != Some(0.0));
    let lsb = sync || param(p, "lsbFirst").is_some_and(truthy);
    let mut capture = Vec::new();
    let mut before = ck.trace.idle;
    for [t, l] in &ck.trace.edges {
        if *l != before && (before == cpol) != trailing {
            capture.push(*t);
        }
        before = *l;
    }
    let gap = number("gapUs").unwrap_or_else(|| match number("clockHz") {
        Some(hz) if hz != 0.0 && !hz.is_nan() => 16e6 / hz,
        _ => 50.0,
    });
    // A transmitter that records its transfers (the RA SPI masters, 8-32 bit frames) gives each stretch of the clock
    // line its own frame width and bit order; elsewhere frames are 8 bits in the line's bit order.
    let spans = &ck.trace.spans;
    let span_at = |t: f64| -> Option<usize> {
        let after = spans.partition_point(|s| s.0 <= t + 1e-9);
        after.checked_sub(1).filter(|i| t <= spans[*i].1 + 1e-9)
    };
    let mut frames = Vec::new();
    let mut group: Vec<f64> = Vec::new();
    let mut group_span: Option<usize> = None;
    let flush = |group: &mut Vec<f64>, span: Option<usize>, frames: &mut Vec<Value>| {
        let width = span.map_or(8.0, |s| spans[s].2);
        let w = if width >= 1.0 { width as usize } else { 8 };
        let order = if sync {
            true
        } else {
            span.map_or(lsb, |s| spans[s].3)
        };
        let word = |line: Option<&Wire>, times: &[f64]| -> f64 {
            times.iter().enumerate().fold(0.0, |v, (j, t)| {
                let k = if order { j } else { w - 1 - j };
                v + level(line, t - 1e-6) * 2f64.powi(k as i32)
            })
        };
        let shown = |v: f64| {
            format!(
                "0x{:0>1$X}",
                v as u64,
                if w == 8 { 2 } else { w.div_ceil(4) }
            )
        };
        for times in group.chunks(w) {
            let (start, end) = (times[0], times[times.len() - 1]);
            if times.len() < w {
                frames.push(failed(
                    start,
                    end,
                    format!("{} bit", times.len()),
                    "incomplete",
                ));
                continue;
            }
            let (m, s) = (word(tx, times), word(rx, times));
            let label = format!(
                "{} {} / {} {}",
                name_out.to_uppercase(),
                shown(m),
                name_in.to_uppercase(),
                shown(s)
            );
            let mut f = frame(start, end, label);
            f.insert("value".into(), out(m));
            f.insert("answer".into(), out(s));
            frames.push(Value::Object(f));
        }
        group.clear();
    };
    let mut last = f64::NEG_INFINITY;
    for t in capture {
        if cs.is_some_and(|cs| cs.trace.at(t) != 0.0) {
            flush(&mut group, group_span, &mut frames);
            continue;
        }
        let span = span_at(t);
        let released =
            cs.is_some_and(|cs| !group.is_empty() && cs.trace.at((t + last) / 2.0) != 0.0);
        if t - last > gap || span != group_span || released {
            flush(&mut group, group_span, &mut frames);
        }
        group_span = span;
        group.push(t);
        last = t;
        if frames.len() >= FRAMES {
            break;
        }
    }
    flush(&mut group, group_span, &mut frames);
    frames
}
fn decode_one_wire(lead: &Wire) -> Vec<Value> {
    let e = &lead.trace.edges;
    let mut frames = Vec::new();
    let (mut bits, mut start) = (Vec::new(), 0.0);
    let mut i = 0;
    while i + 1 < e.len() {
        i += 1;
        if e[i][1] != 1.0 || e[i - 1][1] != 0.0 {
            continue;
        }
        let t = e[i - 1][0];
        let low = e[i][0] - t;
        if low >= 400.0 {
            if !bits.is_empty() {
                frames.push(failed(
                    start,
                    t,
                    format!("{} bit", bits.len()),
                    "incomplete",
                ));
            }
            bits.clear();
            frames.push(plain(t, e[i][0], "RESET"));
            if let Some(next) = e.get(i + 1) {
                if next[1] == 0.0 && next[0] - e[i][0] < 80.0 {
                    let end = e.get(i + 2).map_or(next[0], |n| n[0]);
                    frames.push(plain(next[0], end, "PRESENCE"));
                    i += 1;
                }
            }
            continue;
        }
        if bits.is_empty() {
            start = t;
        }
        bits.push(f64::from(u8::from(low < 15.0)));
        if bits.len() == 8 {
            let v = byte_of(&bits, true);
            let mut f = frame(start, e[i][0], hex(v));
            f.insert("value".into(), json!(v));
            frames.push(Value::Object(f));
            bits.clear();
        }
        if frames.len() >= FRAMES {
            break;
        }
    }
    frames
}
fn decode_digital(lead: &Wire) -> Vec<Value> {
    lead.trace
        .edges
        .windows(2)
        .take(FRAMES)
        .map(|e| plain(e[0][0], e[1][0], if e[0][1] != 0.0 { "H" } else { "L" }))
        .collect()
}
/// `[kind, index of the lead, [[trace, params]]]` → the frames.
fn decode(kind: &str, lead: usize, members: &[Value]) -> Vec<Value> {
    let wires: Vec<Wire> = members
        .iter()
        .map(|m| Wire {
            // SAFETY: the number is an address `stm_trace_new` answered, kept by the living JavaScript channel.
            trace: unsafe { &*(m[0].as_u64().unwrap_or(0) as usize as *const Trace) },
            params: &m[1],
        })
        .collect();
    let role = |name: &str| {
        wires
            .iter()
            .find(|w| w.params.get("role").and_then(Value::as_str) == Some(name))
    };
    let lead = &wires[lead];
    match kind {
        "uart" => decode_uart(lead),
        "i2c" => decode_i2c(role("scl"), role("sda")),
        "spi" => decode_clocked(&role, false),
        "usart-sync" => decode_clocked(&role, true),
        "onewire" | "1-wire" => decode_one_wire(lead),
        _ => decode_digital(lead),
    }
}

/// One of this module's functions by name, with its arguments in order (`src/rust-core.js` `rustExact`).
pub fn call(name: &str, args: &[Value]) -> Option<Result<Value, String>> {
    let null = Value::Null;
    let v = |i: usize| there(args.get(i)).unwrap_or(&null);
    Some(match name {
        "validate_noise" => crate::project::validate_noise(v(0)),
        "wave_decode" => {
            let members = v(2).as_array().map_or(&[][..], Vec::as_slice);
            let lead = v(1).as_u64().unwrap_or(0) as usize;
            if lead >= members.len() {
                return Some(Err("wave_decode: no lead".into()));
            }
            Ok(Value::Array(decode(
                v(0).as_str().unwrap_or(""),
                lead,
                members,
            )))
        }
        _ => return None,
    })
}

// ---------- the exports ----------

thread_local! {
    static INPUT: RefCell<Vec<f64>> = const { RefCell::new(Vec::new()) };
    static OUTPUT: RefCell<Vec<f64>> = const { RefCell::new(Vec::new()) };
    /// The I2C transactions being drawn: one may start while a device answers a byte of another.
    static I2CS: RefCell<Vec<I2c>> = const { RefCell::new(Vec::new()) };
    /// The noise of a line without any.
    static QUIET: RefCell<Noise> = RefCell::new(Noise::default());
}
pub(crate) fn answer(fill: impl FnOnce(&mut Vec<f64>)) {
    OUTPUT.with(|o| {
        let mut o = o.borrow_mut();
        o.clear();
        fill(&mut o);
    });
}
fn list(out: &mut Vec<f64>, edges: &[Edge]) {
    out.push(edges.len() as f64);
    out.extend(edges.iter().flatten());
}
pub(crate) fn input<T>(read: impl FnOnce(&[f64]) -> T) -> T {
    INPUT.with(|i| read(&i.borrow()))
}
fn input_edges(from: usize, n: usize) -> Vec<Edge> {
    input(|i| {
        i[from..]
            .chunks_exact(2)
            .take(n)
            .map(|e| [e[0], e[1]])
            .collect()
    })
}
fn noisy<T>(noise: *mut Noise, run: impl FnOnce(&mut Noise) -> T) -> T {
    // SAFETY: the address is one `stm_noise_new` answered, kept by the living JavaScript object, or null.
    match unsafe { noise.as_mut() } {
        Some(noise) => run(noise),
        None => QUIET.with(|q| run(&mut q.borrow_mut())),
    }
}
// SAFETY of the uses: the addresses are those `stm_noise_new` / `stm_trace_new` answered, kept by the JavaScript
// objects and freed only when those are collected.
macro_rules! at {
    ($p:expr) => {
        unsafe { &mut *$p }
    };
}
/// Writes a UART byte (8N1) on a wire and reads it as its receiver does: (value, framing error, parity error, noise).
pub(crate) fn draw_uart(
    trace: *mut Trace,
    noise: *mut Noise,
    start: f64,
    value: f64,
    baud: f64,
) -> (f64, bool, bool, bool) {
    let (edges, _) = noisy(noise, |n| encode_uart(n, start, value, baud, 8, 0, 1));
    draw(trace, &edges);
    let (seen, fe, pe, ne) = sample_uart(&edges, start, baud, 8, 0);
    (f64::from(seen), fe, pe, ne)
}
/// Adds edges to a wire (null: one that is not recorded).
fn draw(trace: *mut Trace, edges: &[Edge]) {
    // SAFETY: see `at!`, or null.
    if let Some(trace) = unsafe { trace.as_mut() } {
        for [us, level] in edges {
            trace.edge(*us, *level);
        }
    }
}
/// One phase of an I2C transaction as it went over the wires.
pub(crate) struct Drawn {
    pub seen: Vec<f64>,
    pub acks: Vec<bool>,
    pub bus_error: bool,
    pub end: f64,
}
/// Draws the bytes of one phase on SCL and SDA. `answers`: the bytes come from the device, and it goes on without an
/// ACK; `ack` is the receiver's answer to byte `i` as it saw it; `ends`: whether the phase begins with START, whether
/// it ends with STOP.
pub(crate) fn draw_i2c(
    (scl, sda): (*mut Trace, *mut Trace),
    noise: *mut Noise,
    (start, clock): (f64, f64),
    bytes: &[f64],
    answers: bool,
    ack: impl Fn(usize, i32) -> bool,
    ends: (bool, bool),
) -> Drawn {
    let mut e = I2c::new(start, clock, ends.0);
    let (mut seen, mut acks) = (Vec::new(), Vec::new());
    noisy(noise, |n| {
        for (i, value) in bytes.iter().enumerate() {
            let Some(v) = e.byte(n, *value) else {
                break;
            };
            seen.push(f64::from(v));
            let taken = e.ack(n, ack(i, v), 0.0);
            acks.push(taken);
            if !taken && !answers {
                break;
            }
        }
    });
    e.end(ends.1);
    draw(scl, &e.scl);
    draw(sda, &e.sda);
    Drawn {
        seen,
        acks,
        bus_error: e.bus_error,
        end: e.t,
    }
}
/// Room for `len` numbers of input; the answer is where to write them.
#[no_mangle]
pub extern "C" fn stm_wave_input(len: u32) -> *mut f64 {
    INPUT.with(|i| {
        let mut input = i.borrow_mut();
        input.resize(len as usize, 0.0);
        input.as_mut_ptr()
    })
}
#[no_mangle]
pub extern "C" fn stm_wave_output() -> *const f64 {
    OUTPUT.with(|o| o.borrow().as_ptr())
}
#[no_mangle]
pub extern "C" fn stm_wave_output_len() -> u32 {
    OUTPUT.with(|o| o.borrow().len() as u32)
}
#[no_mangle]
pub extern "C" fn stm_noise_new(seed: u32) -> *mut Noise {
    Box::into_raw(Box::new(Noise {
        state: if seed == 0 { 1 } else { seed },
        ..Noise::default()
    }))
}
#[no_mangle]
pub extern "C" fn stm_noise_free(noise: *mut Noise) {
    // SAFETY: see `at!`.
    drop(unsafe { Box::from_raw(noise) });
}
#[no_mangle]
pub extern "C" fn stm_noise_set(
    noise: *mut Noise,
    enabled: u32,
    errors: f64,
    glitches: f64,
    jitter: f64,
) {
    let n = at!(noise);
    n.enabled = enabled != 0;
    n.bit_error_rate = errors;
    n.glitch_rate = glitches;
    n.jitter_ns = jitter;
}
/// 0 `random()`, 1 `flip()`, 2 `glitch()`, 3 `jitter()`, 4 the state, 5 bit errors, 6 glitches so far.
#[no_mangle]
pub extern "C" fn stm_noise_get(noise: *mut Noise, what: u32) -> f64 {
    let n = at!(noise);
    match what {
        0 => n.random(),
        1 => f64::from(u8::from(n.flip())),
        2 => f64::from(u8::from(n.glitch())),
        3 => n.jitter(),
        4 => f64::from(n.state),
        5 => n.bit_errors,
        _ => n.glitches,
    }
}
#[no_mangle]
pub extern "C" fn stm_trace_new(idle: f64, limit: f64) -> *mut Trace {
    Box::into_raw(Box::new(Trace {
        idle,
        limit,
        edges: Vec::new(),
        dropped: 0.0,
        spans: Vec::new(),
    }))
}
#[no_mangle]
pub extern "C" fn stm_trace_free(trace: *mut Trace) {
    // SAFETY: see `at!`.
    drop(unsafe { Box::from_raw(trace) });
}
#[no_mangle]
pub extern "C" fn stm_trace_edge(trace: *mut Trace, us: f64, level: f64) {
    at!(trace).edge(us, level);
}
/// The `n` edges of the input, one after another.
#[no_mangle]
pub extern "C" fn stm_trace_write(trace: *mut Trace, n: u32) {
    for [us, level] in input_edges(0, n as usize) {
        at!(trace).edge(us, level);
    }
}
#[no_mangle]
pub extern "C" fn stm_trace_level(trace: *mut Trace, us: f64) -> f64 {
    at!(trace).at(us)
}
/// 0 `idle`, 1 `dropped`.
#[no_mangle]
pub extern "C" fn stm_trace_get(trace: *mut Trace, what: u32) -> f64 {
    let t = at!(trace);
    if what == 0 {
        t.idle
    } else {
        t.dropped
    }
}
/// Everything recorded goes; the level the line had before its first edge stays.
#[no_mangle]
pub extern "C" fn stm_trace_clear(trace: *mut Trace) {
    let t = at!(trace);
    t.edges.clear();
    t.spans.clear();
    t.dropped = 0.0;
}
/// 0 every edge, 1 the samples from `from` to `to`: pairs in the output.
#[no_mangle]
pub extern "C" fn stm_trace_read(trace: *mut Trace, what: u32, from: f64, to: f64) {
    let t = at!(trace);
    answer(|o| {
        if what == 0 {
            o.extend(t.edges.iter().flatten());
        } else {
            t.samples(from, to, o);
        }
    });
}
/// A transfer's frame width and bit order on a clock line. The list is trimmed a quarter at a time, so a long run does
/// not shift it on every transfer; at least `keep` spans stay, which reach back past the edges kept.
#[no_mangle]
pub extern "C" fn stm_trace_span(
    trace: *mut Trace,
    from: f64,
    to: f64,
    bits: f64,
    lsb: u32,
    keep: f64,
) {
    let spans = &mut at!(trace).spans;
    spans.push((from, to, bits, lsb != 0));
    if spans.len() as f64 > keep * 1.25 {
        let extra = spans.len() - (keep.max(0.0) as usize).min(spans.len());
        spans.drain(..extra);
    }
}
/// The level at `us` in the `n` edges of the input.
#[no_mangle]
pub extern "C" fn stm_wave_level_at(n: u32, us: f64, initial: f64) -> f64 {
    level_at(&input_edges(0, n as usize), us, initial)
}
/// → value, framing error, parity error, noise; the edges are in the input.
#[no_mangle]
pub extern "C" fn stm_wave_sample_uart(n: u32, start: f64, baud: f64, bits: u32, parity: u32) {
    let (value, fe, pe, ne) = sample_uart(&input_edges(0, n as usize), start, baud, bits, parity);
    answer(|o| o.extend([value, fe.into(), pe.into(), ne.into()].map(f64::from)));
}
/// → end, value, framing error, parity error, noise, the edges.
#[no_mangle]
pub extern "C" fn stm_wave_uart(
    noise: *mut Noise,
    start: f64,
    value: f64,
    baud: f64,
    bits: u32,
    parity: u32,
    stop_bits: u32,
) {
    let (edges, end) = noisy(noise, |n| {
        encode_uart(n, start, value, baud, bits, parity, stop_bits)
    });
    let (value, fe, pe, ne) = sample_uart(&edges, start, baud, bits, parity);
    answer(|o| {
        o.push(end);
        o.extend([value, fe.into(), pe.into(), ne.into()].map(f64::from));
        list(o, &edges);
    });
}
#[no_mangle]
pub extern "C" fn stm_wave_i2c_begin(start: f64, clock: f64, begins: u32) {
    I2CS.with(|i| i.borrow_mut().push(I2c::new(start, clock, begins != 0)));
}
fn i2c<T>(run: impl FnOnce(&mut I2c) -> T) -> Option<T> {
    I2CS.with(|i| i.borrow_mut().last_mut().map(run))
}
/// The byte the other side saw, -1 after a bus error.
#[no_mangle]
pub extern "C" fn stm_wave_i2c_byte(noise: *mut Noise, value: f64) -> i32 {
    noisy(noise, |n| i2c(|e| e.byte(n, value)))
        .flatten()
        .unwrap_or(-1)
}
/// Whether the ACK slot was seen as an ACK.
#[no_mangle]
pub extern "C" fn stm_wave_i2c_ack(noise: *mut Noise, ack: u32, stretch: f64) -> u32 {
    noisy(noise, |n| i2c(|e| e.ack(n, ack != 0, stretch))).map_or(0, u32::from)
}
/// → end, bus error, SCL, SDA. The transaction is over.
#[no_mangle]
pub extern "C" fn stm_wave_i2c_end(stop: u32) {
    let Some(mut e) = I2CS.with(|i| i.borrow_mut().pop()) else {
        return;
    };
    e.end(stop != 0);
    answer(|o| {
        o.extend([e.t, f64::from(u8::from(e.bus_error))]);
        list(o, &e.scl);
        list(o, &e.sda);
    });
}
/// The byte the slave sees on MOSI.
#[no_mangle]
pub extern "C" fn stm_wave_spi_out(noise: *mut Noise, value: f64, lsb: u32) -> i32 {
    let bits: Vec<f64> = noisy(noise, |n| {
        bits_of(value, 8, lsb != 0)
            .iter()
            .map(|b| n.wire(*b))
            .collect()
    });
    byte_of(&bits, lsb != 0)
}
/// The rest of an SPI byte, with what the slave answered: → end, the byte the master sees, SCK, MOSI, MISO.
#[allow(clippy::too_many_arguments)]
#[no_mangle]
pub extern "C" fn stm_wave_spi(
    noise: *mut Noise,
    start: f64,
    seen: f64,
    reply: f64,
    clock: f64,
    cpol: f64,
    cpha: f64,
    lsb: u32,
    idle_mosi: f64,
) {
    let lsb = lsb != 0;
    let mut e = Spi::new(start, clock, cpol, cpha, idle_mosi);
    let master = noisy(noise, |n| {
        let back: Vec<f64> = bits_of(f64::from(to_int32(reply) & 255), 8, lsb)
            .iter()
            .map(|b| n.wire(*b))
            .collect();
        for (o, b) in bits_of(seen, 8, lsb).iter().zip(&back) {
            e.bit(n, *o, *b);
        }
        byte_of(&back, lsb)
    });
    answer(|o| {
        o.extend([e.t, f64::from(master)]);
        list(o, &e.sck);
        list(o, &e.mosi);
        list(o, &e.miso);
    });
}
/// `n` frames of `bits` bits back to back (the input: pairs of what MOSI and MISO carry, drawn as given):
/// → end, SCK, MOSI, MISO.
#[allow(clippy::too_many_arguments)]
#[no_mangle]
pub extern "C" fn stm_wave_spi_frames(
    noise: *mut Noise,
    n: u32,
    start: f64,
    clock: f64,
    cpol: f64,
    cpha: f64,
    lsb: u32,
    bits: u32,
) {
    let mut e = Spi::new(start, clock, cpol, cpha, 0.0);
    noisy(noise, |noise| {
        for [tx, rx] in input_edges(0, n as usize) {
            for i in 0..bits {
                let k = if lsb != 0 { i } else { bits - 1 - i };
                let bit = |v: f64| (v / 2f64.powi(k as i32)).floor() % 2.0;
                e.bit(noise, bit(tx), bit(rx));
            }
        }
    });
    answer(|o| {
        o.push(e.t);
        list(o, &e.sck);
        list(o, &e.mosi);
        list(o, &e.miso);
    });
}
/// → end, CK, TX.
#[no_mangle]
pub extern "C" fn stm_wave_usart_sync(
    noise: *mut Noise,
    start: f64,
    value: f64,
    baud: f64,
    cpol: f64,
    cpha: u32,
    last_bit: u32,
) {
    let (ck, tx, end) = noisy(noise, |n| {
        encode_usart_sync(n, start, value, baud, cpol, cpha != 0, last_bit != 0)
    });
    answer(|o| {
        o.push(end);
        list(o, &ck);
        list(o, &tx);
    });
}
/// What a receiver that samples DATA on rising CK edges (the value just before the edge) observes: the input holds the
/// `n` edges of CK, then the `m` of DATA.
#[no_mangle]
pub extern "C" fn stm_wave_rising(n: u32, m: u32, from: f64, to: f64) {
    let ck = input_edges(0, n as usize);
    let data = input_edges(2 * n as usize, m as usize);
    answer(|o| {
        for e in ck.windows(2) {
            let t = e[1][0];
            if t < from || t > to {
                continue;
            }
            if e[1][1] == 1.0 && e[0][1] == 0.0 {
                o.push(level_at(&data, t - 1e-6, 1.0));
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn trace(edges: Vec<Edge>) -> Trace {
        Trace {
            idle: 1.0,
            limit: 60000.0,
            edges,
            dropped: 0.0,
            spans: Vec::new(),
        }
    }

    #[test]
    fn a_uart_byte_is_drawn_and_read_back() {
        let mut quiet = Noise::default();
        let (edges, end) = encode_uart(&mut quiet, 100.0, 65.0, 115_200.0, 8, EVEN, 1);
        assert_eq!(
            sample_uart(&edges, 100.0, 115_200.0, 8, EVEN),
            (65, false, false, false)
        );
        assert!((end - 100.0 - 11.0 * 1e6 / 115_200.0).abs() < 1e-6);
        let t = trace(edges);
        let params = json!({"baud": 115200, "parity": "even"});
        let frames = decode_uart(&Wire {
            trace: &t,
            params: &params,
        });
        assert_eq!(frames.len(), 1);
        assert_eq!(frames[0]["label"], "0x41 'A'");
        // The other parity finds an error.
        let odd = json!({"baud": 115200, "parity": "odd"});
        let frames = decode_uart(&Wire {
            trace: &t,
            params: &odd,
        });
        assert_eq!(frames[0]["error"], "parity");
    }

    #[test]
    fn an_i2c_transaction_is_drawn_and_read_back() {
        let mut quiet = Noise::default();
        let mut e = I2c::new(1000.0, 100_000.0, true);
        assert_eq!(e.byte(&mut quiet, 161.0), Some(161));
        assert!(e.ack(&mut quiet, true, 0.0));
        assert_eq!(e.byte(&mut quiet, 85.0), Some(85));
        assert!(!e.ack(&mut quiet, false, 0.0));
        e.end(true);
        let (scl, sda) = (trace(e.scl), trace(e.sda));
        let none = Value::Null;
        let wire = |trace| Wire {
            trace,
            params: &none,
        };
        let labels: Vec<Value> = decode_i2c(Some(&wire(&scl)), Some(&wire(&sda)))
            .iter()
            .map(|f| f["label"].clone())
            .collect();
        assert_eq!(labels, ["START", "ADDR 0x50 R ACK", "0x55 NACK", "STOP"]);
    }

    #[test]
    fn noise_repeats_and_hits() {
        let noise = |seed| Noise {
            enabled: true,
            bit_error_rate: 0.5,
            state: seed,
            ..Noise::default()
        };
        let (mut a, mut b) = (noise(7), noise(7));
        let hits: Vec<bool> = (0..64).map(|_| a.flip()).collect();
        assert_eq!(hits, (0..64).map(|_| b.flip()).collect::<Vec<bool>>());
        assert!(a.bit_errors > 10.0 && a.bit_errors < 54.0);
        assert_eq!(Noise::default().jitter(), 0.0);
    }

    #[test]
    fn a_full_trace_keeps_its_newest_edges() {
        let mut t = trace(Vec::new());
        t.limit = 8.0;
        for i in 0..20 {
            t.edge(f64::from(i), f64::from(i % 2));
        }
        assert!(t.edges.len() <= 8 && t.dropped > 0.0);
        assert_eq!(t.at(19.0), 1.0);
        let mut list = Vec::new();
        t.samples(17.5, 18.5, &mut list);
        assert_eq!(list, [17.5, 1.0, 18.0, 0.0]);
    }
}
