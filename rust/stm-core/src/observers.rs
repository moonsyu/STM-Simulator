//! The parts that watch the circuit over time, one observer each: the HC-SR04's trigger and echo, passive buzzers,
//! servos, motors, steppers, encoders, the scanned and TM1637 digit displays, and the single-wire sensors (DS18B20,
//! DHT11/22, URM09 trigger). Also the contact bounce of the buttons.
//!
//! Moved here from `src/sensors.js`, `passive-buzzer.js`, `device-motion.js`, `catalog-motion.js`,
//! `catalog-singlewire.js` and `button-bounce.js` (feature 62 stage 7). The JavaScript side finds the voltages at the
//! part's pins (not a number where there is none), hands them over as a list with the time, and writes the answered
//! numbers into the readings of the part.

// The exports take the addresses the JavaScript classes keep; the caller is JavaScript.
#![allow(clippy::not_unsafe_ptr_arg_deref)]

use crate::jsmath::exp;
use crate::raconfig::js_round;
use crate::wave::{answer, input};
use serde_json::{json, Value};
use std::collections::{HashSet, VecDeque};

const NONE: f64 = f64::NAN;

fn to_int32(v: f64) -> i32 {
    if !v.is_finite() {
        return 0;
    }
    v.trunc().rem_euclid(4_294_967_296.0) as u32 as i32
}
fn flag(b: bool) -> f64 {
    f64::from(u8::from(b))
}
/// `Math.sign`: a zero keeps its sign.
fn sign(v: f64) -> f64 {
    if v == 0.0 || v.is_nan() {
        v
    } else {
        v.signum()
    }
}
/// `v ?? 0` of a voltage.
fn or0(v: f64) -> f64 {
    if v.is_nan() {
        0.0
    } else {
        v
    }
}
/// The pins A and B of an encoder in its four positions.
const QUADRATURE: [[f64; 2]; 4] = [[1.0, 1.0], [0.0, 1.0], [0.0, 0.0], [1.0, 0.0]];

/// The step count of a four-phase motor and the phase it holds.
#[derive(Default)]
struct Steps {
    steps: f64,
    phase: Option<i32>,
}
impl Steps {
    /// The magnets of `phase` are on; whether the step was one the motor cannot follow.
    fn hold(&mut self, phase: i32) -> bool {
        let delta = self.phase.map_or(0, |old| (phase - old + 4) % 4);
        match delta {
            1 => self.steps += 1.0,
            3 => self.steps -= 1.0,
            _ => {}
        }
        self.phase = Some(phase);
        delta == 2
    }
}
fn phase_of(order: [i32; 4], mask: i32) -> Option<i32> {
    order.iter().position(|m| *m == mask).map(|i| i as i32)
}
fn mask(on: [bool; 4]) -> i32 {
    on.iter()
        .enumerate()
        .fold(0, |m, (i, on)| m | i32::from(*on) << i)
}

#[derive(Default)]
struct Ultrasonic {
    high: bool,
    start: f64,
    /// Width and start of the echo.
    pulse: Option<(f64, f64)>,
}
struct Buzzer {
    high: bool,
    frequency: f64,
    duty: f64,
    rise: f64,
    fall: f64,
    period: f64,
    edge: f64,
}
struct Servo {
    at: f64,
    angle: f64,
    high: bool,
    rise: Option<f64>,
    period: Option<f64>,
    target: f64,
    pulse: f64,
    valid_at: Option<f64>,
}
/// A turning shaft: its speed follows a target with a time constant.
struct Shaft {
    at: f64,
    angle: f64,
    speed: f64,
    target: f64,
    tau: f64,
}
impl Shaft {
    /// The preceding input is integrated over the elapsed time; zero-time GPIO edges do not move the motor.
    fn turn(&mut self, target: f64, tau: f64, micros: f64) {
        let dt = elapsed(&mut self.at, micros);
        self.speed = self.target + (self.speed - self.target) * exp(-dt / self.tau);
        self.target = target;
        self.tau = tau;
        self.angle = (self.angle + self.speed * 6.0 * dt) % 360.0;
    }
}
fn elapsed(at: &mut f64, micros: f64) -> f64 {
    let dt = (micros - *at).max(0.0) / 1e6;
    *at = micros;
    dt
}
struct Encoder {
    position: f64,
    scheduled: f64,
    end: Option<f64>,
    phase: f64,
}
#[derive(Default)]
struct Digits {
    digits: [f64; 4],
    at: [f64; 4],
    pending: [f64; 4],
    since: [f64; 4],
}
#[derive(Default)]
struct Tm1637 {
    clk: bool,
    dio: bool,
    active: bool,
    bits: u32,
    byte: u32,
    first: bool,
    address: Option<usize>,
    ack_clock: bool,
    display: Option<bool>,
    digits: [u32; 4],
}
#[derive(Clone, Copy, PartialEq)]
enum Wire {
    Ds18b20,
    Dht11,
    Dht22,
    Urm09,
}
struct SingleWire {
    kind: Wire,
    bits: u32,
    byte: u32,
    pulses: Vec<[f64; 2]>,
    queue: VecDeque<bool>,
    host: bool,
    high: bool,
    fall: f64,
    rise: f64,
    reading: bool,
    ready: f64,
    pending: f64,
    converted: f64,
}
enum Observer {
    Ultrasonic(Ultrasonic),
    Buzzer(Buzzer),
    Servo(Servo),
    DcMotor(Shaft),
    Motor(Shaft),
    Stepper(Steps),
    CatalogStepper { steps: Steps, bipolar: bool },
    Encoder(Encoder),
    Digits(Digits),
    Tm1637(Tm1637),
    SingleWire(SingleWire),
}
pub struct Observed(Observer);

impl Observer {
    /// `position`: where the encoder's shaft stands.
    fn new(kind: u32, micros: f64, position: f64) -> Observer {
        let shaft = || Shaft {
            at: micros,
            angle: 90.0,
            speed: 0.0,
            target: 0.0,
            tau: 0.15,
        };
        let wire = |kind| {
            Observer::SingleWire(SingleWire {
                kind,
                bits: 0,
                byte: 0,
                pulses: Vec::new(),
                queue: VecDeque::new(),
                host: false,
                high: false,
                fall: NONE,
                rise: NONE,
                reading: false,
                ready: NONE,
                pending: NONE,
                converted: 25.0,
            })
        };
        match kind {
            0 => Observer::Ultrasonic(Ultrasonic::default()),
            1 => Observer::Buzzer(Buzzer {
                high: false,
                frequency: 0.0,
                duty: 0.0,
                rise: NONE,
                fall: NONE,
                period: NONE,
                edge: NONE,
            }),
            2 => Observer::Servo(Servo {
                at: micros,
                angle: 90.0,
                high: false,
                rise: None,
                period: None,
                target: NONE,
                pulse: NONE,
                valid_at: None,
            }),
            3 => Observer::DcMotor(shaft()),
            4 => Observer::Motor(shaft()),
            5 => Observer::Stepper(Steps::default()),
            6 | 7 => Observer::CatalogStepper {
                steps: Steps::default(),
                bipolar: kind == 7,
            },
            8 => Observer::Encoder(Encoder {
                position: or0(position),
                scheduled: 0.0,
                end: None,
                phase: 0.0,
            }),
            9 => Observer::Digits(Digits::default()),
            10 => Observer::Tm1637(Tm1637::default()),
            11 => wire(Wire::Ds18b20),
            12 => wire(Wire::Dht11),
            13 => wire(Wire::Dht22),
            _ => wire(Wire::Urm09),
        }
    }
    /// The circuit was solved at `micros`; `v` is the list of the kind (see the JavaScript callers), `o` its answer.
    fn step(&mut self, v: &[f64], micros: f64, o: &mut Vec<f64>) {
        let high = |i: usize| v[i] >= 2.0;
        match self {
            // powered, trigger, ground, distance
            Observer::Ultrasonic(s) => {
                if v[0] == 0.0 {
                    s.high = false;
                    s.pulse = None;
                    return;
                }
                let high = v[1] - v[2] >= 2.0;
                if high && !s.high {
                    s.start = micros;
                }
                if !high && s.high && micros - s.start >= 10.0 {
                    s.pulse = Some((js_round(v[3] * 58.0), micros));
                }
                s.high = high;
            }
            // the voltage across it → frequency, duty
            Observer::Buzzer(s) => {
                s.step(v[0], micros);
                o.extend([s.frequency, s.duty]);
            }
            // powered, signal → on, angle, target, pulse
            Observer::Servo(s) => s.step(v[0] != 0.0, high(1), micros, o),
            // a, b, the driver of both ends (0 none, 1 one, 2 one that brakes) → rpm, angle, mode (coast, drive, the
            // driver's)
            Observer::DcMotor(s) => {
                let across = or0(v[0] - v[1]);
                let mode = if v[2] != 0.0 {
                    2.0
                } else {
                    flag(across.abs() > 0.01)
                };
                let target = (across / 12.0 * 3000.0).clamp(-6000.0, 6000.0);
                s.turn(target, if v[2] == 2.0 { 0.05 } else { 0.15 }, micros);
                let turning = s.speed.abs() > 1.0;
                o.extend([
                    s.speed,
                    s.angle,
                    mode,
                    flag(turning),
                    if turning { sign(s.speed) } else { 0.0 },
                ]);
            }
            // powered, speed input, the two direction inputs → rpm, angle, on, direction
            Observer::Motor(s) => {
                let direction = match (high(2), high(3)) {
                    (a, b) if a == b => 0.0,
                    (true, _) => 1.0,
                    _ => -1.0,
                };
                let powered = v[0] != 0.0;
                let target = if powered {
                    direction * (or0(v[1]) / 3.3).clamp(0.0, 1.0) * 3000.0
                } else {
                    0.0
                };
                s.turn(target, 0.15, micros);
                let on = powered && s.speed.abs() > 1.0;
                o.extend([s.speed, s.angle, flag(on), sign(s.speed)]);
            }
            // powered, four inputs → on, steps, angle, phase, whether the step was invalid
            Observer::Stepper(s) => {
                let powered = v[0] != 0.0;
                let phase = phase_of([1, 2, 4, 8], mask([high(1), high(2), high(3), high(4)]));
                let mut invalid = false;
                match phase {
                    Some(phase) if powered => invalid = s.hold(phase),
                    _ if !powered => s.phase = None,
                    _ => {}
                }
                o.extend([
                    flag(powered && phase.is_some()),
                    s.steps,
                    s.steps * 1.8,
                    f64::from(phase.filter(|_| powered).unwrap_or(-1)),
                    flag(invalid),
                ]);
            }
            // the pins → on, steps, angle, phase
            Observer::CatalogStepper { steps: s, bipolar } => {
                let across = |a: usize, b: usize| or0(v[a]) - or0(v[b]);
                let phase = if *bipolar {
                    let (a, b) = (across(0, 1), across(2, 3));
                    phase_of([5, 6, 10, 9], mask([a > 1.0, a < -1.0, b > 1.0, b < -1.0]))
                } else {
                    let on = [1, 2, 3, 4].map(|n| across(0, n) > 2.0);
                    phase_of([1, 2, 4, 8], mask(on))
                };
                if let Some(phase) = phase {
                    s.hold(phase);
                }
                let step = if *bipolar { 1.8 } else { 360.0 / 2048.0 };
                o.extend([
                    flag(phase.is_some()),
                    s.steps,
                    s.steps * step,
                    f64::from(phase.unwrap_or(-1)),
                ]);
            }
            Observer::Encoder(_) => {}
            // the lit segments of the four digits, or nothing when no time has passed → what the eye sees
            Observer::Digits(s) => {
                for (d, bits) in v.iter().copied().enumerate().take(4) {
                    if bits == 0.0 {
                        s.pending[d] = 0.0;
                        if micros - s.at[d] > 30000.0 {
                            s.digits[d] = 0.0;
                        }
                    } else if s.pending[d] != bits {
                        s.pending[d] = bits;
                        s.since[d] = micros;
                    } else if micros - s.since[d] >= 100.0 {
                        s.digits[d] = bits;
                        s.at[d] = micros;
                    }
                }
                o.extend(s.digits);
            }
            // the pins, whether the board drives DIO, the acknowledge bit → powered, the bit, display, four digits
            Observer::Tm1637(s) => {
                let powered = module_powered(v[0], v[1]);
                let ack = s.step(
                    powered,
                    or0(v[2]) > 1.65,
                    or0(v[3]) > 1.65,
                    v[4] != 0.0,
                    v[5] != 0.0,
                );
                o.extend([flag(powered), flag(ack), s.display.map_or(NONE, flag)]);
                let shown = powered && s.display == Some(true);
                o.extend(s.digits.map(|d| if shown { f64::from(d) } else { 0.0 }));
            }
            // the supply pins, whether a board pin is on the wire, whether it drives it and its voltage, the
            // temperature or distance, the humidity → powered, whether the part drives the wire
            Observer::SingleWire(s) => {
                let powered = module_powered(v[0], v[1]);
                if !powered || v[2] == 0.0 {
                    s.pulses.clear();
                    s.queue.clear();
                    s.host = false;
                    s.high = false;
                    o.extend([0.0, 0.0]);
                    return;
                }
                o.extend([1.0, flag(s.step(v[3] != 0.0, v[4], v[5], v[6], micros))]);
            }
        }
    }
}
/// The supply of a catalog module: 2.7 – 5.5 V over a grounded GND.
fn module_powered(vcc: f64, gnd: f64) -> bool {
    (2.7..=5.5).contains(&(vcc - gnd)) && gnd.abs() < 0.1
}
impl Buzzer {
    /// Decode the voltage across the actual terminals, including wires and loads. A DC level (also averaged PWM)
    /// cannot produce a continuous passive tone.
    fn step(&mut self, voltage: f64, micros: f64) {
        let high = if voltage >= 2.0 {
            true
        } else if voltage <= 0.8 {
            false
        } else {
            self.high
        };
        if high != self.high {
            if high {
                let (period, high_time) = (micros - self.rise, self.fall - self.rise);
                let valid = (500.0 - 1e-6..=50000.0 + 1e-6).contains(&period)
                    && high_time > 0.0
                    && high_time < period;
                self.frequency = if valid { 1e6 / period } else { 0.0 };
                self.duty = if valid { high_time / period } else { 0.0 };
                self.period = period;
                self.rise = micros;
                self.fall = NONE;
            } else {
                self.fall = micros;
            }
            self.high = high;
            self.edge = micros;
        }
        // Stop after missing edges, including a disconnected lead or PWM Stop.
        if micros - self.edge > 1.5 * self.period || micros - self.rise > 2.0 * self.period {
            self.frequency = 0.0;
            self.duty = 0.0;
        }
    }
}
impl Servo {
    fn step(&mut self, powered: bool, signal: bool, micros: f64, o: &mut Vec<f64>) {
        let dt = elapsed(&mut self.at, micros);
        let level = powered && signal;
        if level && !self.high {
            self.period = self.rise.map(|rise| micros - rise);
            self.rise = Some(micros);
        }
        if !level && self.high && powered {
            let width = micros - self.rise.unwrap_or(0.0);
            let period = self.period.unwrap_or(0.0);
            if (900.0..=2100.0).contains(&width) && (10000.0..=30000.0).contains(&period) {
                self.target = ((width - 1000.0) * 0.18).clamp(0.0, 180.0);
                self.pulse = width;
                self.valid_at = Some(micros);
            }
        }
        self.high = level;
        let active = powered && self.valid_at.is_some_and(|at| micros - at < 100_000.0);
        if active {
            let left = self.target - self.angle;
            self.angle += sign(left) * left.abs().min(360.0 * dt);
        }
        let shown = |v: f64| if active { v } else { NONE };
        o.extend([
            flag(active),
            self.angle,
            shown(self.target),
            shown(self.pulse),
        ]);
        if !powered {
            self.rise = None;
            self.valid_at = None;
        }
    }
}
impl Tm1637 {
    /// The two-wire frame of the display: start, bytes LSB first, an acknowledge the display drives, stop.
    fn step(&mut self, powered: bool, clk: bool, dio: bool, master: bool, mut ack: bool) -> bool {
        if powered {
            if clk && self.clk && master && !ack {
                if self.dio && !dio {
                    self.active = true;
                    self.bits = 0;
                    self.byte = 0;
                    self.first = true;
                } else if !self.dio && dio {
                    self.active = false;
                }
            }
            if self.active && !self.clk && clk {
                if self.bits < 8 {
                    self.byte |= u32::from(dio) << self.bits;
                    self.bits += 1;
                    if self.bits == 8 {
                        self.take();
                    }
                } else {
                    self.ack_clock = true;
                }
            }
            if self.active && self.clk && !clk && self.bits == 8 {
                ack = !self.ack_clock;
                if self.ack_clock {
                    self.ack_clock = false;
                    self.bits = 0;
                    self.byte = 0;
                }
            }
        } else {
            ack = false;
            self.active = false;
            self.digits = [0; 4];
            self.display = Some(false);
        }
        self.clk = clk;
        self.dio = dio;
        ack
    }
    fn take(&mut self) {
        if self.first {
            self.first = false;
            match self.byte & 0xf0 {
                0xc0 => self.address = Some((self.byte & 7) as usize),
                0x80 => self.display = Some(self.byte & 8 != 0),
                _ => self.address = None,
            }
        } else if let Some(address) = &mut self.address {
            if let Some(digit) = self.digits.get_mut(*address) {
                *digit = self.byte;
            }
            *address += 1;
        }
    }
}
/// The CRC of a DS18B20's scratchpad.
fn crc8(bytes: &[u8]) -> u8 {
    bytes.iter().fold(0, |mut crc, b| {
        let mut b = *b;
        for _ in 0..8 {
            let mix = (crc ^ b) & 1;
            crc >>= 1;
            if mix != 0 {
                crc ^= 0x8c;
            }
            b >>= 1;
        }
        crc
    })
}
impl SingleWire {
    /// Microsecond-level sensor responses are driven by actual GPIO edges and wiring. → whether the part drives the
    /// wire now (low; the URM09 high).
    fn step(&mut self, output: bool, level: f64, value: f64, humidity: f64, us: f64) -> bool {
        let driven = |pulses: &[[f64; 2]]| pulses.iter().any(|[a, b]| us >= *a && us < *b);
        if self.kind == Wire::Urm09 {
            let high = output && level > 1.8;
            if high && !self.high {
                self.rise = us;
            }
            if !high && self.high && us - self.rise >= 10.0 {
                self.pulses = vec![[us + 100.0, us + 100.0 + value * 58.0]];
            }
            self.high = high;
            return driven(&self.pulses) && !output;
        }
        let low = output && level < 0.8;
        if low && !self.host {
            self.fall = us;
        }
        if !low && self.host {
            let duration = us - self.fall;
            if self.kind == Wire::Ds18b20 {
                self.command(duration, value, us);
            } else if duration >= 1000.0 {
                self.pulses = dht_frame(self.kind, value, humidity, us);
            }
        }
        self.host = low;
        let low = driven(&self.pulses);
        self.pulses.retain(|[_, end]| *end > us);
        low
    }
    /// The board let the wire of a DS18B20 go after `duration`.
    fn command(&mut self, duration: f64, temperature: f64, us: f64) {
        if duration >= 400.0 {
            self.pulses = vec![[us + 15.0, us + 240.0]];
            self.bits = 0;
            self.byte = 0;
            self.reading = false;
            self.queue.clear();
        } else if self.reading {
            if !self.queue.pop_front().unwrap_or(true) {
                self.pulses.push([us, us + 50.0]);
            }
        } else if duration > 0.0 {
            self.byte |= u32::from(duration < 30.0) << self.bits;
            self.bits += 1;
            if self.bits < 8 {
                return;
            }
            if self.byte == 0x44 {
                self.ready = us + 750_000.0;
                self.pending = temperature;
            }
            if self.byte == 0xbe {
                if us >= self.ready {
                    self.converted = self.pending;
                }
                let raw = to_int32(js_round(self.converted * 16.0)) as u16;
                let [low, high] = raw.to_le_bytes();
                let mut bytes = vec![low, high, 75, 70, 127, 255, 12, 16];
                bytes.push(crc8(&bytes));
                self.queue = bytes
                    .iter()
                    .flat_map(|b| (0..8).map(move |i| b >> i & 1 != 0))
                    .collect();
                self.reading = true;
            }
            self.byte = 0;
            self.bits = 0;
        }
    }
}
/// The low times of a DHT11's or DHT22's answer: a response, 40 bits and the end.
fn dht_frame(kind: Wire, t: f64, h: f64, us: f64) -> Vec<[f64; 2]> {
    let mut bytes = if kind == Wire::Dht11 {
        vec![
            h.floor(),
            js_round(h % 1.0 * 10.0),
            t.floor(),
            js_round(t % 1.0 * 10.0),
        ]
    } else {
        let raw_t = to_int32(js_round(t.abs() * 10.0)) | if t < 0.0 { 0x8000 } else { 0 };
        let raw_h = to_int32(js_round(h * 10.0));
        [raw_h >> 8, raw_h & 255, raw_t >> 8, raw_t & 255]
            .map(f64::from)
            .to_vec()
    };
    bytes.push(f64::from(to_int32(bytes.iter().sum()) & 255));
    let mut at = us + 20.0;
    let mut pulses = vec![[at, at + 80.0]];
    at += 160.0;
    for b in bytes {
        for i in (0..8).rev() {
            pulses.push([at, at + 50.0]);
            at += 50.0
                + if to_int32(b) >> i & 1 != 0 {
                    70.0
                } else {
                    28.0
                };
        }
    }
    pulses.push([at, at + 50.0]);
    pulses
}

// ---------- button bounce ----------

/// Feature 23 — contact bounce of buttons. A real push button does not change cleanly: for a few milliseconds after it
/// is pressed or let go the contact opens and closes again. A program that toggles an LED on every "press" without
/// waiting then toggles it several times; the course fixes that with a 20–100 ms debounce. With `simulation.bounceMs`
/// set, a press or release is followed by the contact flipping once a millisecond for that long, ending in the new
/// state. Both engines stop at those times and take the input over, so polling code and edge interrupts see every flip.
/// A button is known here by the number the JavaScript side gave its name.
#[derive(Default)]
pub struct Bounce {
    ms: f64,
    /// When, which button, whether it is pressed.
    queue: VecDeque<(f64, i32, bool)>,
    target: HashSet<i32>,
}
/// The bounce times a project may have (ms); 0 is off.
const BOUNCE_MS: [u32; 5] = [0, 2, 5, 10, 20];
impl Bounce {
    fn press(&mut self, buttons: &[f64], now: f64) {
        let before = std::mem::take(&mut self.target);
        for b in buttons.chunks_exact(2) {
            let (key, goal) = (b[0] as i32, b[1] != 0.0);
            if goal {
                self.target.insert(key);
            }
            if goal == before.contains(&key) {
                continue;
            }
            // A change in the middle of an earlier bounce starts over from the new state.
            self.queue.retain(|f| f.1 != key);
            // An even number of flips, the last one (back to the new state) no later than the time: 2 ms → 2, 5 → 4.
            let flips = (self.ms / 2.0).floor() as i32 * 2;
            for k in 1..=flips {
                self.queue.push_back((
                    now + f64::from(k),
                    key,
                    if k % 2 != 0 { !goal } else { goal },
                ));
            }
        }
        self.queue
            .make_contiguous()
            .sort_by(|a, b| a.0.total_cmp(&b.0));
    }
}

// ---------- the exports ----------

pub fn call(name: &str, _: &[Value]) -> Option<Result<Value, String>> {
    match name {
        "bounce_times" => Some(Ok(json!(BOUNCE_MS))),
        _ => None,
    }
}
// SAFETY of the uses: the addresses are those the `_new` exports answered, kept by the JavaScript faces and freed only
// when those are collected.
macro_rules! at {
    ($p:expr) => {
        unsafe { &mut *$p }
    };
}
#[no_mangle]
pub extern "C" fn stm_obs_new(kind: u32, micros: f64, position: f64) -> *mut Observed {
    Box::into_raw(Box::new(Observed(Observer::new(kind, micros, position))))
}
#[no_mangle]
pub extern "C" fn stm_obs_free(observed: *mut Observed) {
    drop(unsafe { Box::from_raw(observed) });
}
/// The list of the input at `micros`; the answer is in the output.
#[no_mangle]
pub extern "C" fn stm_obs_step(observed: *mut Observed, micros: f64) {
    answer(|o| input(|v| at!(observed).0.step(v, micros, o)));
}
/// Whether a module of `device-defs.js` has its supply (5 V parts 4.5 – 5.5 V, the others 2.7 – 3.6 V).
#[no_mangle]
pub extern "C" fn stm_obs_powered(five: u32, vcc: f64, gnd: f64) -> u32 {
    let range = if five != 0 { 4.5..=5.5 } else { 2.7..=3.6 };
    u32::from(gnd.abs() < 0.1 && range.contains(&(vcc - gnd)))
}
/// Whether the echo pin of an HC-SR04 is high.
#[no_mangle]
pub extern "C" fn stm_obs_echo(observed: *mut Observed, micros: f64) -> u32 {
    let Observer::Ultrasonic(s) = &at!(observed).0 else {
        return 0;
    };
    u32::from(
        s.pulse
            .is_some_and(|(width, at)| micros >= at && micros <= at + width),
    )
}
/// `pulseIn`: takes the echo; its width, 0 when it is over or longer than the timeout, -1 when there is none.
#[no_mangle]
pub extern "C" fn stm_obs_pulse(observed: *mut Observed, timeout: f64, micros: f64) -> f64 {
    let Observer::Ultrasonic(s) = &mut at!(observed).0 else {
        return -1.0;
    };
    match s.pulse.take() {
        None => -1.0,
        Some((width, at)) if micros > at + width || width > timeout => 0.0,
        Some((width, _)) => width,
    }
}
/// The shaft of an encoder module was turned to `position`: its quarter steps wait 2 ms each, at most 4000 of them with
/// the `events` of the program. 1: the output has how many to schedule, their direction and the time before the first;
/// 0: nothing to do; -1: the queue is full.
#[no_mangle]
pub extern "C" fn stm_obs_turn(
    observed: *mut Observed,
    position: f64,
    powered: u32,
    events: f64,
    micros: f64,
) -> i32 {
    let Observer::Encoder(s) = &mut at!(observed).0 else {
        return 0;
    };
    let delta = position - s.position;
    if delta == 0.0 {
        return 0;
    }
    s.position = position;
    if powered == 0 {
        return 0;
    }
    let count = delta.abs() * 4.0;
    if count + s.scheduled + events > 4000.0 {
        return -1;
    }
    let start = s.end.map_or(micros, |end| end.max(micros));
    s.scheduled += count;
    let mut end = start;
    let mut i = 0.0;
    while i < count {
        end += 2000.0;
        i += 1.0;
    }
    s.end = Some(end);
    answer(|o| o.extend([count, sign(delta), start]));
    1
}
/// The same for a catalog encoder, whose quarter steps start now (at most 4000 a turn, with or without power).
#[no_mangle]
pub extern "C" fn stm_obs_turn_catalog(observed: *mut Observed, position: f64) -> i32 {
    let Observer::Encoder(s) = &mut at!(observed).0 else {
        return 0;
    };
    let delta = position - s.position;
    if delta == 0.0 {
        return 0;
    }
    s.position = position;
    answer(|o| o.extend([(delta.abs() * 4.0).min(4000.0), sign(delta)]));
    1
}
/// A scheduled quarter step in `direction` is due; the output has the pins A and B (nothing without power).
#[no_mangle]
pub extern "C" fn stm_obs_quarter(observed: *mut Observed, direction: f64, powered: u32) -> u32 {
    let Observer::Encoder(s) = &mut at!(observed).0 else {
        return 0;
    };
    s.scheduled -= 1.0;
    if powered == 0 {
        return 0;
    }
    s.phase = (s.phase + direction + 4.0) % 4.0;
    let pins = QUADRATURE[s.phase as usize & 3];
    answer(|o| o.extend(pins));
    1
}
/// The quarter steps still waiting.
#[no_mangle]
pub extern "C" fn stm_obs_waiting(observed: *mut Observed) -> f64 {
    match &at!(observed).0 {
        Observer::Encoder(s) => s.scheduled,
        _ => 0.0,
    }
}
#[no_mangle]
pub extern "C" fn stm_bounce_new(ms: f64) -> *mut Bounce {
    Box::into_raw(Box::new(Bounce {
        ms,
        ..Bounce::default()
    }))
}
#[no_mangle]
pub extern "C" fn stm_bounce_free(bounce: *mut Bounce) {
    drop(unsafe { Box::from_raw(bounce) });
}
/// The user's buttons are now as the input says (button, pressed or not; those pressed before are all in it).
#[no_mangle]
pub extern "C" fn stm_bounce_press(bounce: *mut Bounce, now: f64) {
    input(|v| at!(bounce).press(v, now));
}
/// When the next queued flip is due (ms), or Infinity.
#[no_mangle]
pub extern "C" fn stm_bounce_next(bounce: *mut Bounce) -> f64 {
    at!(bounce).queue.front().map_or(f64::INFINITY, |f| f.0)
}
/// The flips due at `now` leave the queue: the output has button and state of each.
#[no_mangle]
pub extern "C" fn stm_bounce_apply(bounce: *mut Bounce, now: f64) -> u32 {
    let queue = &mut at!(bounce).queue;
    let mut n = 0;
    answer(|o| {
        while let Some((_, key, on)) = queue.front().copied().filter(|f| f.0 <= now + 1e-9) {
            queue.pop_front();
            o.extend([f64::from(key), flag(on)]);
            n += 1;
        }
    });
    n
}
/// The queued flips: the output has the time, the button and the state of each.
#[no_mangle]
pub extern "C" fn stm_bounce_queue(bounce: *mut Bounce) {
    answer(|o| {
        for (at, key, on) in &at!(bounce).queue {
            o.extend([*at, f64::from(*key), flag(*on)]);
        }
    });
}
#[no_mangle]
pub extern "C" fn stm_bounce_clear(bounce: *mut Bounce) {
    let b = at!(bounce);
    b.queue.clear();
    b.target.clear();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(ob: &mut Observer, v: &[f64], at: f64) -> Vec<f64> {
        let mut o = Vec::new();
        ob.step(v, at, &mut o);
        o
    }

    #[test]
    fn an_echo_follows_the_trigger() {
        let mut ob = Observer::new(0, 0.0, 0.0);
        run(&mut ob, &[1.0, 3.3, 0.0, 10.0], 100.0);
        run(&mut ob, &[1.0, 0.0, 0.0, 10.0], 112.0);
        let Observer::Ultrasonic(s) = &ob else {
            panic!()
        };
        assert_eq!(s.pulse, Some((580.0, 112.0)));
        run(&mut ob, &[0.0, 0.0, 0.0, 10.0], 120.0);
        let Observer::Ultrasonic(s) = &ob else {
            panic!()
        };
        assert_eq!(s.pulse, None);
    }

    #[test]
    fn a_buzzer_hears_a_square_wave_and_not_a_level() {
        let mut ob = Observer::new(1, 0.0, 0.0);
        for i in 0..4 {
            run(&mut ob, &[3.3], f64::from(i) * 1000.0);
            run(&mut ob, &[0.0], f64::from(i) * 1000.0 + 250.0);
        }
        assert_eq!(run(&mut ob, &[0.0], 3500.0), [1000.0, 0.25]);
        assert_eq!(run(&mut ob, &[0.0], 9000.0), [0.0, 0.0]);
    }

    #[test]
    fn steppers_count_their_phases() {
        let mut ob = Observer::new(5, 0.0, 0.0);
        run(&mut ob, &[1.0, 3.3, 0.0, 0.0, 0.0], 0.0);
        assert_eq!(
            run(&mut ob, &[1.0, 0.0, 3.3, 0.0, 0.0], 1.0),
            [1.0, 1.0, 1.8, 1.0, 0.0]
        );
        assert_eq!(
            run(&mut ob, &[1.0, 0.0, 0.0, 0.0, 3.3], 2.0),
            [1.0, 1.0, 1.8, 3.0, 1.0]
        );
    }

    #[test]
    fn a_bounce_ends_in_the_new_state() {
        let mut b = Bounce {
            ms: 5.0,
            ..Bounce::default()
        };
        b.press(&[0.0, 1.0], 100.0);
        let flips: Vec<(f64, bool)> = b.queue.iter().map(|f| (f.0, f.2)).collect();
        assert_eq!(
            flips,
            [(101.0, false), (102.0, true), (103.0, false), (104.0, true)]
        );
        assert_eq!(
            crc8(&[0x50, 0x05, 0x4b, 0x46, 0x7f, 0xff, 0x0c, 0x10]),
            0x1c
        );
    }
}
