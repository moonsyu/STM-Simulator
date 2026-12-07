//! Bit-level logic timelines for protocol pins (UART TX/RX, I²C SDA/SCL, SPI SCK/MOSI/MISO/NSS, USART CK) and their
//! noise and decoders: `src/emu/stm32f446/signals.js` before the move (feature 62, stage 5 ③).
//!
//! A line is its edges: `[time in µs, level]` in time order. The JavaScript `Line` keeps the name, the identity and
//! the fields other code hangs on it (`protocol`, `uart`, `rx`), and its numbers are here. `Signals` on that side
//! keeps the lines by name, the logic-analyzer channels and the receivers; the noise source and the waveforms are
//! here. Noise is applied to the produced waveforms, and receivers decode those waveforms, so corrupted bits really
//! reach the firmware.

// The exports take the pointers the JavaScript classes keep; the caller is JavaScript.
#![allow(clippy::not_unsafe_ptr_arg_deref)]

use std::cell::RefCell;

/// JavaScript's ToInt32.
fn to_int32(v: f64) -> i32 {
    if !v.is_finite() {
        return 0;
    }
    v.trunc().rem_euclid(4_294_967_296.0) as u32 as i32
}
/// `level ^ 1`.
fn flipped(level: f64) -> f64 {
    f64::from(to_int32(level) ^ 1)
}
/// Whether a level counts as high (`!level` is false).
fn high(level: f64) -> bool {
    level != 0.0 && !level.is_nan()
}
fn js_max(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else {
        a.max(b)
    }
}

pub struct Line {
    idle: f64,
    edges: Vec<[f64; 2]>,
    limit: f64,
    end: f64,
    dropped: f64,
}
impl Line {
    pub fn new(idle: f64, limit: f64) -> Line {
        Line {
            idle,
            edges: Vec::new(),
            limit,
            end: 0.0,
            dropped: 0.0,
        }
    }
    /// Append a level from time t (µs). Edges must be appended in time order; an edge earlier than the last one
    /// truncates the future (re-drive).
    pub fn push(&mut self, t: f64, level: f64) {
        while self.edges.last().is_some_and(|e| e[0] > t) {
            self.edges.pop();
        }
        let last = self.edges.last().map_or(self.idle, |e| e[1]);
        if last == level {
            return;
        }
        self.edges.push([t, level]);
        if self.edges.len() as f64 > self.limit {
            let n = (self.limit / 5.0).floor().max(0.0) as usize;
            self.edges.drain(..n.min(self.edges.len()));
            self.dropped += n as f64;
        }
    }
    pub fn level_at(&self, t: f64) -> f64 {
        let e = &self.edges;
        let (mut lo, mut hi, mut ans) = (0isize, e.len() as isize - 1, -1isize);
        while lo <= hi {
            let mid = (lo + hi) >> 1;
            if e[mid as usize][0] <= t {
                ans = mid;
                lo = mid + 1;
            } else {
                hi = mid - 1;
            }
        }
        if ans >= 0 {
            return e[ans as usize][1];
        }
        match e.first() {
            Some(first) => flipped(first[1]),
            None => self.idle,
        }
    }
    /// The index of the first edge with time > t.
    pub fn next_edge_after(&self, t: f64) -> Option<usize> {
        let e = &self.edges;
        let (mut lo, mut hi) = (0usize, e.len());
        while lo < hi {
            let mid = (lo + hi) >> 1;
            if e[mid][0] <= t {
                lo = mid + 1;
            } else {
                hi = mid;
            }
        }
        (lo < e.len()).then_some(lo)
    }
    fn samples(&self, from: f64, to: f64, out: &mut Vec<f64>) {
        let start = if from == f64::NEG_INFINITY { 0.0 } else { from };
        out.extend([start, self.level_at(start)]);
        for [t, l] in &self.edges {
            if *t > from && *t <= to {
                out.extend([*t, *l]);
            }
        }
    }
}

/// The noise of a chip's signals: mulberry32, as `prng` of core.js.
pub struct Signals {
    enabled: bool,
    bit_error_rate: f64,
    glitch_rate: f64,
    jitter_ns: f64,
    state: u32,
    corrupted_bits: f64,
    glitches: f64,
}
impl Default for Signals {
    fn default() -> Self {
        Self::new()
    }
}
impl Signals {
    pub fn new() -> Signals {
        Signals {
            enabled: false,
            bit_error_rate: 0.0,
            glitch_rate: 0.0,
            jitter_ns: 0.0,
            state: 1,
            corrupted_bits: 0.0,
            glitches: 0.0,
        }
    }
    pub fn random(&mut self) -> f64 {
        self.state = self.state.wrapping_add(0x6d2b_79f5);
        let mut t = self.state;
        t = (t ^ (t >> 15)).wrapping_mul(t | 1);
        t ^= t.wrapping_add((t ^ (t >> 7)).wrapping_mul(t | 61));
        f64::from(t ^ (t >> 14)) / 4_294_967_296.0
    }
    fn flip(&mut self) -> bool {
        if !self.enabled {
            return false;
        }
        let p = self.bit_error_rate;
        if p > 0.0 && self.random() < p {
            self.corrupted_bits += 1.0;
            return true;
        }
        false
    }
    fn glitch(&mut self) -> bool {
        if !self.enabled {
            return false;
        }
        let p = self.glitch_rate;
        if p > 0.0 && self.random() < p {
            self.glitches += 1.0;
            return true;
        }
        false
    }
    fn jitter(&mut self) -> f64 {
        if !self.enabled || self.jitter_ns == 0.0 || self.jitter_ns.is_nan() {
            return 0.0;
        }
        let u = self.random() + self.random() + self.random() - 1.5;
        u * 2.0 * self.jitter_ns / 1000.0
    }
    /// Drive a sequence of [durationUs, level] bit cells from t0, with noise. Answers where it ends.
    pub fn drive(&mut self, line: &mut Line, t0: f64, cells: &[[f64; 2]], noisy: bool) -> f64 {
        let mut t = t0;
        for [duration, level0] in cells {
            let mut level = *level0;
            if noisy && self.flip() {
                level = flipped(level);
            }
            let at = t + if noisy { self.jitter() } else { 0.0 };
            line.push(at, level);
            if noisy && self.glitch() {
                // short opposite pulse around the cell centre
                let w = duration * 0.3;
                let c = t + duration * (0.35 + 0.3 * self.random());
                line.push(c, flipped(level));
                line.push(c + w, level);
            }
            t += duration;
        }
        line.end = js_max(line.end, t);
        t
    }
    /// UART frame: start, data LSB first (parity already inside `value`), stop.
    pub fn uart_frame(
        &mut self,
        line: &mut Line,
        t0: f64,
        value: f64,
        baud: f64,
        data_bits: f64,
        stop_bits: f64,
    ) -> f64 {
        let bit = 1e6 / baud;
        let value = to_int32(value);
        let mut cells = vec![[bit, 0.0]];
        let mut i = 0u32;
        while f64::from(i) < data_bits {
            cells.push([bit, f64::from((value >> (i & 31)) & 1)]);
            i += 1;
        }
        cells.push([bit * stop_bits, 1.0]);
        self.drive(line, t0, &cells, true)
    }
}

/// The parity of a frame, as the numbers the JavaScript side passes.
const PARITY_NONE: u32 = 0;
const PARITY_EVEN: u32 = 1;

/// A UART frame sampled from a falling edge.
struct Frame {
    false_start: bool,
    value: i32,
    framing_error: bool,
    parity_error: bool,
    noise: bool,
    end: f64,
    stop_end: f64,
}
/// Decode one UART frame starting at falling edge t0 on `level(t)`: every bit is sampled three times around its
/// middle, the majority counts and a disagreement is noise.
fn sample_uart_frame(
    level: &dyn Fn(f64) -> f64,
    t0: f64,
    baud: f64,
    data_bits: f64,
    parity: u32,
    stop_bits: f64,
) -> Frame {
    let bit = 1e6 / baud;
    let at = |i: f64, f: f64| t0 + (i + f) * bit;
    let s3 = |i: f64| {
        let (a, b, c) = (
            level(at(i, 7.0 / 16.0)),
            level(at(i, 8.0 / 16.0)),
            level(at(i, 9.0 / 16.0)),
        );
        (a + b + c >= 2.0, !(a == b && b == c))
    };
    let start = s3(0.0);
    if start.0 {
        return Frame {
            false_start: true,
            value: 0,
            framing_error: false,
            parity_error: false,
            noise: false,
            end: at(0.0, 0.5),
            stop_end: 0.0,
        };
    }
    let (mut value, mut noise, mut ones) = (0i32, start.1, 0u32);
    let mut i = 0u32;
    while f64::from(i) < data_bits {
        let s = s3(f64::from(i) + 1.0);
        value |= i32::from(s.0) << (i & 31);
        noise |= s.1;
        ones += u32::from(s.0);
        i += 1;
    }
    let stop = s3(data_bits + 1.0);
    noise |= stop.1;
    let parity_error = match parity {
        PARITY_NONE => false,
        PARITY_EVEN => ones & 1 == 1,
        _ => ones & 1 == 0,
    };
    Frame {
        false_start: false,
        value,
        framing_error: !stop.0,
        parity_error,
        noise,
        end: at(data_bits + 1.0, 0.5),
        stop_end: t0 + (data_bits + 1.0 + stop_bits) * bit,
    }
}
/// The level of several lines together (`UartReceiver.level`): low when any of them is.
fn level_of(lines: &[&Line], t: f64) -> f64 {
    if lines.iter().any(|l| !high(l.level_at(t))) {
        0.0
    } else {
        1.0
    }
}
/// `decodeUart`: [t, value, flags] of every frame (flags: framing 1, parity 2, noise 4).
#[allow(clippy::too_many_arguments)]
fn decode_uart(
    line: &Line,
    baud: f64,
    data_bits: f64,
    parity: u32,
    stop_bits: f64,
    from: f64,
    to: f64,
    out: &mut Vec<f64>,
) {
    let mut t = if from == f64::NEG_INFINITY {
        -1.0
    } else {
        from
    };
    for _ in 0..100_000 {
        let mut edge = line.next_edge_after(t);
        while let Some(at) = edge {
            if line.edges[at][1] == 0.0 {
                break;
            }
            edge = line.next_edge_after(line.edges[at][0]);
        }
        let Some(at) = edge else { break };
        let t0 = line.edges[at][0];
        if t0 > to {
            break;
        }
        let with_parity = data_bits + if parity != PARITY_NONE { 1.0 } else { 0.0 };
        let f = sample_uart_frame(
            &|x| line.level_at(x),
            t0,
            baud,
            with_parity,
            parity,
            stop_bits,
        );
        if f.false_start {
            t = f.end;
            continue;
        }
        let value = if parity != PARITY_NONE {
            f.value & ((1i32 << (to_int32(data_bits) & 31)).wrapping_sub(1))
        } else {
            f.value
        };
        let flags =
            u8::from(f.framing_error) | u8::from(f.parity_error) << 1 | u8::from(f.noise) << 2;
        out.extend([t0, f64::from(value), f64::from(flags)]);
        t = f.end;
    }
}
/// `decodeI2c`: a start is [0, t, n, then n × (start, t, value, ack)], a stop [1, t].
fn decode_i2c(sda: &Line, scl: &Line, out: &mut Vec<f64>) {
    // The times of all edges, each once, in order (`[...new Set(times)].sort((a, b) => a - b)`).
    let mut times: Vec<f64> = sda.edges.iter().chain(&scl.edges).map(|e| e[0]).collect();
    times.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    times.dedup();
    let mut bits: Vec<f64> = Vec::new();
    // Where the frame under way keeps its count of bytes, and where its byte under way began.
    let mut frame: Option<usize> = None;
    let mut byte_start = 0.0;
    let (mut prev_sda, mut prev_scl) = (sda.idle, scl.idle);
    for t in times {
        let (d, c) = (sda.level_at(t), scl.level_at(t));
        if high(prev_scl) && high(c) && high(prev_sda) && !high(d) {
            out.extend([0.0, t, 0.0]);
            frame = Some(out.len() - 1);
            bits.clear();
        } else if high(prev_scl) && high(c) && !high(prev_sda) && high(d) {
            out.extend([1.0, t]);
            frame = None;
            bits.clear();
        } else if !high(prev_scl) && high(c) {
            if let Some(count) = frame {
                if bits.is_empty() {
                    byte_start = t;
                }
                bits.push(d);
                if bits.len() == 9 {
                    let value = bits[..8].iter().fold(0i32, |v, b| (v << 1) | to_int32(*b));
                    let ack = bits[8] == 0.0;
                    out.extend([byte_start, t, f64::from(value), f64::from(u8::from(ack))]);
                    out[count] += 1.0;
                    bits.clear();
                }
            }
        }
        prev_sda = d;
        prev_scl = c;
    }
}
/// `decodeSpi`: [t, end, mosi, miso] of every word.
#[allow(clippy::too_many_arguments)]
fn decode_spi(
    sck: &Line,
    mosi: &Line,
    miso: Option<&Line>,
    nss: Option<&Line>,
    cpol: f64,
    cpha: f64,
    bits: f64,
    lsb_first: bool,
    out: &mut Vec<f64>,
) {
    let (mut a, mut b, mut n, mut start) = (0i32, 0i32, 0u32, 0.0);
    let mut prev = sck.idle;
    let sample_rising = (to_int32(cpol) ^ to_int32(cpha)) == 0;
    for [t, level] in &sck.edges {
        if nss.is_some_and(|l| l.level_at(*t) == 1.0) {
            prev = *level;
            n = 0;
            a = 0;
            b = 0;
            continue;
        }
        let rising = !high(prev) && high(*level);
        let falling = high(prev) && !high(*level);
        prev = *level;
        if (sample_rising && rising) || (!sample_rising && falling) {
            if n == 0 {
                start = *t;
            }
            let mo = to_int32(mosi.level_at(*t));
            let mi = miso.map_or(1, |l| to_int32(l.level_at(*t)));
            if lsb_first {
                a |= mo << (n & 31);
                b |= mi << (n & 31);
            } else {
                a = (a << 1) | mo;
                b = (b << 1) | mi;
            }
            n += 1;
            if f64::from(n) == bits {
                out.extend([start, *t, f64::from(a), f64::from(b)]);
                n = 0;
                a = 0;
                b = 0;
            }
        }
    }
}
/// `UartReceiver.scan`: the next falling edge of the lines together after `from`, and how far the search went.
fn scan(lines: &[&Line], from: f64) -> (Option<f64>, f64) {
    let mut t = from;
    for _ in 0..10_000 {
        // `!next || e[0] < next`: an edge at time 0 counts as none yet, as it did.
        let mut next: Option<f64> = None;
        for l in lines {
            if let Some(at) = l.next_edge_after(t) {
                let e = l.edges[at][0];
                if next.is_none_or(|n| n == 0.0 || n.is_nan() || e < n) {
                    next = Some(e);
                }
            }
        }
        let Some(next) = next else { break };
        if level_of(lines, next) == 0.0 && level_of(lines, next - 1e-6) == 1.0 {
            return (Some(next), t);
        }
        t = next;
    }
    (None, t)
}

// ---------- what the JavaScript side calls ----------

thread_local! {
    /// What the JavaScript side passes that is not a plain number: bit cells, or the lines of a receiver.
    static INPUT: RefCell<Vec<f64>> = const { RefCell::new(Vec::new()) };
    /// What a call answers that is more than one number.
    static OUTPUT: RefCell<Vec<f64>> = const { RefCell::new(Vec::new()) };
}
/// The first `n` numbers of the input, for another model that takes a list (a CAN frame).
pub fn input<T>(n: usize, read: impl FnOnce(&[f64]) -> T) -> T {
    INPUT.with(|i| {
        let input = i.borrow();
        read(&input[..n.min(input.len())])
    })
}
fn answer(fill: impl FnOnce(&mut Vec<f64>)) -> u32 {
    OUTPUT.with(|o| {
        let mut out = o.borrow_mut();
        out.clear();
        fill(&mut out);
        out.len() as u32
    })
}
/// The lines whose pointers are the first `n` numbers of the input.
fn lines_of<'a>(n: u32) -> Vec<&'a Line> {
    INPUT.with(|i| {
        i.borrow()
            .iter()
            .take(n as usize)
            // SAFETY: the numbers are pointers `stm_line_new` answered, kept by living JavaScript `Line`s.
            .map(|p| unsafe { &*(*p as usize as *const Line) })
            .collect()
    })
}
// SAFETY of every export below: the pointers are those `stm_line_new` / `stm_signals_new` answered, kept by the
// JavaScript objects and freed only when those are collected; a null line is told apart where one may be absent.
macro_rules! at {
    ($p:expr) => {
        unsafe { &mut *$p }
    };
}
/// Room for `len` numbers of input; the answer is where to write them.
#[no_mangle]
pub extern "C" fn stm_sig_input(len: u32) -> *mut f64 {
    INPUT.with(|i| {
        let mut input = i.borrow_mut();
        input.resize(len as usize, 0.0);
        input.as_mut_ptr()
    })
}
/// Where the numbers of the last answer are.
#[no_mangle]
pub extern "C" fn stm_sig_output() -> *const f64 {
    OUTPUT.with(|o| o.borrow().as_ptr())
}
#[no_mangle]
pub extern "C" fn stm_line_new(idle: f64, limit: f64) -> *mut Line {
    Box::into_raw(Box::new(Line::new(idle, limit)))
}
#[no_mangle]
pub extern "C" fn stm_line_free(line: *mut Line) {
    // SAFETY: see `at!`.
    drop(unsafe { Box::from_raw(line) });
}
#[no_mangle]
pub extern "C" fn stm_line_push(line: *mut Line, t: f64, level: f64) {
    at!(line).push(t, level);
}
#[no_mangle]
pub extern "C" fn stm_line_level_at(line: *mut Line, t: f64) -> f64 {
    at!(line).level_at(t)
}
/// The index of the first edge after `t`, -1 when there is none.
#[no_mangle]
pub extern "C" fn stm_line_next_edge(line: *mut Line, t: f64) -> i32 {
    at!(line).next_edge_after(t).map_or(-1, |i| i as i32)
}
/// Where the edges are: pairs of numbers (time, level).
#[no_mangle]
pub extern "C" fn stm_line_edges(line: *mut Line) -> *const f64 {
    at!(line).edges.as_ptr().cast()
}
#[no_mangle]
pub extern "C" fn stm_line_len(line: *mut Line) -> u32 {
    at!(line).edges.len() as u32
}
/// The line gets `n` edges (the JavaScript side writes them where the answer points).
#[no_mangle]
pub extern "C" fn stm_line_resize(line: *mut Line, n: u32) -> *mut f64 {
    let line = at!(line);
    line.edges.resize(n as usize, [0.0, 0.0]);
    line.edges.as_mut_ptr().cast()
}
/// 0 `idle`, 1 `limit`, 2 `end`, 3 `dropped`.
#[no_mangle]
pub extern "C" fn stm_line_get(line: *mut Line, what: u32) -> f64 {
    let line = at!(line);
    match what {
        0 => line.idle,
        1 => line.limit,
        2 => line.end,
        _ => line.dropped,
    }
}
#[no_mangle]
pub extern "C" fn stm_line_set(line: *mut Line, what: u32, value: f64) {
    let line = at!(line);
    match what {
        0 => line.idle = value,
        1 => line.limit = value,
        2 => line.end = value,
        _ => line.dropped = value,
    }
}
/// `samples(from, to)`: the count of numbers of the answer (pairs).
#[no_mangle]
pub extern "C" fn stm_line_samples(line: *mut Line, from: f64, to: f64) -> u32 {
    let line = at!(line);
    answer(|out| line.samples(from, to, out))
}
#[no_mangle]
pub extern "C" fn stm_signals_new() -> *mut Signals {
    Box::into_raw(Box::new(Signals::new()))
}
#[no_mangle]
pub extern "C" fn stm_signals_free(signals: *mut Signals) {
    // SAFETY: see `at!`.
    drop(unsafe { Box::from_raw(signals) });
}
/// `setNoise`: the normalized configuration; the random source starts again from the seed.
#[no_mangle]
pub extern "C" fn stm_signals_noise(
    signals: *mut Signals,
    enabled: u32,
    bit_error_rate: f64,
    glitch_rate: f64,
    jitter_ns: f64,
    seed: u32,
) {
    let s = at!(signals);
    s.enabled = enabled != 0;
    s.bit_error_rate = bit_error_rate;
    s.glitch_rate = glitch_rate;
    s.jitter_ns = jitter_ns;
    s.state = if seed == 0 { 1 } else { seed };
}
#[no_mangle]
pub extern "C" fn stm_signals_random(signals: *mut Signals) -> f64 {
    at!(signals).random()
}
/// 0 `flip()`, 1 `glitch()`: whether this bit is hit.
#[no_mangle]
pub extern "C" fn stm_signals_hit(signals: *mut Signals, what: u32) -> u32 {
    let s = at!(signals);
    u32::from(if what == 0 { s.flip() } else { s.glitch() })
}
#[no_mangle]
pub extern "C" fn stm_signals_jitter(signals: *mut Signals) -> f64 {
    at!(signals).jitter()
}
/// 0 `stats.corruptedBits`, 1 `stats.glitches`.
#[no_mangle]
pub extern "C" fn stm_signals_stat(signals: *mut Signals, what: u32) -> f64 {
    let s = at!(signals);
    if what == 0 {
        s.corrupted_bits
    } else {
        s.glitches
    }
}
/// `drive(line, t0, cells, {noisy})`: the `n` cells are pairs of numbers in the input.
#[no_mangle]
pub extern "C" fn stm_signals_drive(
    signals: *mut Signals,
    line: *mut Line,
    t0: f64,
    n: u32,
    noisy: u32,
) -> f64 {
    let cells: Vec<[f64; 2]> = INPUT.with(|i| {
        i.borrow()
            .chunks_exact(2)
            .take(n as usize)
            .map(|c| [c[0], c[1]])
            .collect()
    });
    at!(signals).drive(at!(line), t0, &cells, noisy != 0)
}
#[no_mangle]
pub extern "C" fn stm_signals_uart_frame(
    signals: *mut Signals,
    line: *mut Line,
    t0: f64,
    value: f64,
    baud: f64,
    data_bits: f64,
    stop_bits: f64,
) -> f64 {
    at!(signals).uart_frame(at!(line), t0, value, baud, data_bits, stop_bits)
}
/// `decodeUart`: the count of numbers of the answer (threes: time, value, flags).
#[no_mangle]
pub extern "C" fn stm_sig_decode_uart(
    line: *mut Line,
    baud: f64,
    data_bits: f64,
    parity: u32,
    stop_bits: f64,
    from: f64,
    to: f64,
) -> u32 {
    let line = at!(line);
    answer(|out| decode_uart(line, baud, data_bits, parity, stop_bits, from, to, out))
}
#[no_mangle]
pub extern "C" fn stm_sig_decode_i2c(sda: *mut Line, scl: *mut Line) -> u32 {
    let (sda, scl) = (at!(sda), at!(scl));
    answer(|out| decode_i2c(sda, scl, out))
}
/// `decodeSpi`: `miso` and `nss` may be null.
#[allow(clippy::too_many_arguments)]
#[no_mangle]
pub extern "C" fn stm_sig_decode_spi(
    sck: *mut Line,
    mosi: *mut Line,
    miso: *mut Line,
    nss: *mut Line,
    cpol: f64,
    cpha: f64,
    bits: f64,
    lsb_first: u32,
) -> u32 {
    // SAFETY: see `at!`; the two optional lines are checked for null.
    let (miso, nss) = unsafe { (miso.as_ref(), nss.as_ref()) };
    let (sck, mosi) = (at!(sck), at!(mosi));
    answer(|out| decode_spi(sck, mosi, miso, nss, cpol, cpha, bits, lsb_first != 0, out))
}
/// `sampleUartFrame` over the `n` lines of the input: false start, value, framing error, parity error, noise, end,
/// stop end.
#[no_mangle]
pub extern "C" fn stm_sig_sample(
    n: u32,
    t0: f64,
    baud: f64,
    data_bits: f64,
    parity: u32,
    stop_bits: f64,
) -> u32 {
    let lines = lines_of(n);
    let f = sample_uart_frame(
        &|t| level_of(&lines, t),
        t0,
        baud,
        data_bits,
        parity,
        stop_bits,
    );
    answer(|out| {
        out.extend([
            f64::from(u8::from(f.false_start)),
            f64::from(f.value),
            f64::from(u8::from(f.framing_error)),
            f64::from(u8::from(f.parity_error)),
            f64::from(u8::from(f.noise)),
            f.end,
            f.stop_end,
        ]);
    })
}
/// `UartReceiver.scan` over the `n` lines of the input: the falling edge (NaN when there is none) and how far the
/// search went.
#[no_mangle]
pub extern "C" fn stm_sig_scan(n: u32, from: f64) -> u32 {
    let lines = lines_of(n);
    let (edge, t) = scan(&lines, from);
    answer(|out| out.extend([edge.unwrap_or(f64::NAN), t]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_keeps_its_edges_in_time_order() {
        let mut l = Line::new(1.0, 50000.0);
        l.push(10.0, 0.0);
        l.push(20.0, 1.0);
        l.push(20.0, 1.0);
        assert_eq!(l.edges, [[10.0, 0.0], [20.0, 1.0]]);
        assert_eq!(
            (l.level_at(5.0), l.level_at(10.0), l.level_at(25.0)),
            (1.0, 0.0, 1.0)
        );
        assert_eq!(l.next_edge_after(10.0), Some(1));
        assert_eq!(l.next_edge_after(20.0), None);
        l.push(15.0, 1.0); // a re-drive truncates the future
        assert_eq!(l.edges, [[10.0, 0.0], [15.0, 1.0]]);
        assert_eq!(Line::new(0.0, 5.0).level_at(3.0), 0.0);
    }
    #[test]
    fn the_random_source_is_mulberry32() {
        let mut s = Signals::new();
        s.state = 7;
        let first = s.random();
        assert!((0.0..1.0).contains(&first));
        s.state = 7;
        assert_eq!(s.random(), first);
    }
    #[test]
    fn a_uart_frame_reads_back() {
        let mut s = Signals::new();
        let mut l = Line::new(1.0, 50000.0);
        let mut t = 0.0;
        for c in b"OK" {
            t = s.uart_frame(&mut l, t, f64::from(*c), 9600.0, 8.0, 1.0);
        }
        let mut out = Vec::new();
        decode_uart(
            &l,
            9600.0,
            8.0,
            PARITY_NONE,
            1.0,
            f64::NEG_INFINITY,
            f64::INFINITY,
            &mut out,
        );
        assert_eq!(out.chunks(3).map(|f| f[1] as u8).collect::<Vec<_>>(), b"OK");
        assert!(out.chunks(3).all(|f| f[2] == 0.0));
        // 'O' is 0x4F: after the start bit the line is high for four bits, then falls at the fifth cell.
        let (edge, _) = scan(&[&l], 0.0);
        assert!(edge.is_some_and(|t| (t - 5e6 / 9600.0).abs() < 1e-6));
    }
}
