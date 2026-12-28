//! The UART, I2C and SPI lines between a program on the interpreter and the parts of the circuit (`src/buses.js` before
//! the move, feature 62 stage 7): what is on its way on a line and when it arrives, the transactions with their
//! recording and wire noise, the limits, and the generic 256-byte I2C / SPI memories.
//!
//! The JavaScript side finds the part a line reaches (it holds the circuit's nets), names the channels of the
//! recorder, and hands the bytes over to the parts and the other boards.

// The exports take the addresses the JavaScript classes keep; the caller is JavaScript.
#![allow(clippy::not_unsafe_ptr_arg_deref)]

use crate::devices::{bytes, result, R};
use crate::wave::{answer, draw_i2c, draw_uart, input, Drawn, Noise, Trace};
use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;

const QUEUE: usize = 4096;
const SENT: usize = 256;

/// A byte on its way to the program: when it has arrived, and the byte.
type Arrival = (f64, f64);
#[derive(Default)]
struct State {
    baud: f64,
    ready: bool,
    queue: Vec<Arrival>,
    /// When the last byte sent has left.
    sent_until: f64,
    clock: f64,
    wire_ready: bool,
    address: Option<f64>,
    tx: Vec<f64>,
    rx: VecDeque<f64>,
    /// When the I2C lines are idle again.
    free: Option<f64>,
    /// The end of the address phase of the read under way.
    head: f64,
}
/// The lines of one bus object. The HAL adapter's UARTs hold theirs too.
#[derive(Default)]
pub struct Bus(RefCell<State>);

/// A moment as the events keep it: they go through milliseconds and back, so a byte that is due now may be a hair late.
fn due(now: f64) -> f64 {
    now + 1e-6
}
impl State {
    fn waiting(&self, now: f64) -> usize {
        self.queue.iter().filter(|x| x.0 <= due(now)).count()
    }
    /// Takes the first byte that has arrived.
    fn take(&mut self, now: f64) -> Option<Arrival> {
        let i = self.queue.iter().position(|x| x.0 <= due(now))?;
        Some(self.queue.remove(i))
    }
    fn room(&self, more: usize) -> bool {
        self.queue.len() + more <= QUEUE
    }
    fn byte_us(&self) -> f64 {
        1e7 / self.baud
    }
    /// Bytes from outside, one after another behind what is on its way already.
    fn arrive(&mut self, values: &[u8], now: f64) {
        let mut at = self.queue.iter().map(|x| x.0).fold(now, f64::max);
        for v in values {
            at += self.byte_us();
            self.queue.push((at, f64::from(*v)));
        }
    }
    /// Sends bytes: what a receiver reads of each, and when it has.
    fn send(
        &mut self,
        values: &[u8],
        now: f64,
        loopback: bool,
        trace: *mut Trace,
        noise: *mut Noise,
    ) -> Vec<Arrival> {
        let start = now.max(self.sent_until);
        let seen: Vec<f64> = values
            .iter()
            .enumerate()
            .map(|(i, v)| {
                let at = start + i as f64 * 1e7 / self.baud;
                draw_uart(trace, noise, at, f64::from(*v), self.baud).0
            })
            .collect();
        let mut at = start;
        let frames: Vec<Arrival> = seen
            .into_iter()
            .map(|v| {
                at += self.byte_us();
                (at, v)
            })
            .collect();
        if loopback {
            self.queue.extend(&frames);
        }
        self.sent_until = at;
        frames
    }
    /// The phase of a transaction that starts it waits until the lines are idle.
    fn phase(&mut self, at: f64, draw: impl FnOnce(f64, f64) -> Drawn, starts: bool) -> Drawn {
        let at = match self.free {
            Some(free) if starts => at.max(free),
            _ => at,
        };
        let drawn = draw(at, self.clock);
        self.free = Some(drawn.end + 5e5 / self.clock);
        drawn
    }
}

/// `Number.isInteger(v)` within limits (what is no number comes as NaN).
fn within(v: f64, min: f64, max: f64) -> bool {
    v.fract() == 0.0 && v >= min && v <= max
}
/// What a program sets or asks for, checked.
fn set(s: &mut State, what: u32, v: f64) -> R<i32> {
    let limit = |min, max, message: &str| {
        if within(v, min, max) {
            Ok(())
        } else {
            Err(message.to_string())
        }
    };
    match what {
        0 => {
            limit(300.0, 2e6, "UART 속도 범위: 300~2000000 baud")?;
            s.baud = v;
            s.ready = true;
        }
        1 => {
            limit(1000.0, 1e6, "I²C 속도 범위: 1000~1000000 Hz")?;
            s.clock = v;
        }
        2 => limit(1000.0, 2e7, "SPI 속도 범위: 1000~20000000 Hz")?,
        3 => {
            limit(8.0, 119.0, "I²C 주소 범위: 0x08~0x77")?;
            s.address = Some(v);
            s.tx.clear();
        }
        4 => limit(8.0, 119.0, "I²C 주소를 확인하세요.")?,
        5 => limit(0.0, 256.0, "I²C 읽기 길이 범위: 0~256")?,
        // The settings of the JavaScript side, as they are.
        6 => s.baud = v,
        7 => s.ready = v != 0.0,
        8 => s.clock = v,
        9 => s.wire_ready = v != 0.0,
        // `Serial1.end()`.
        _ => {
            s.ready = false;
            s.queue.clear();
        }
    }
    Ok(0)
}
fn get(s: &State, what: u32, now: f64) -> f64 {
    match what {
        0 => s.baud,
        1 => f64::from(u8::from(s.ready)),
        2 => s.clock,
        3 => f64::from(u8::from(s.wire_ready)),
        4 => s.queue.len() as f64,
        5 => s.waiting(now) as f64,
        6 => s.address.unwrap_or(f64::NAN),
        7 => s.rx.len() as f64,
        _ => s.tx.len() as f64,
    }
}
impl Bus {
    /// Whether a byte has arrived; None while the line is not open.
    pub fn waits(&self, now: f64) -> Option<bool> {
        let s = self.0.borrow();
        s.ready.then(|| s.waiting(now) > 0)
    }
    /// Nobody reads while two bytes have come: the first stays in the data register, the others are lost.
    pub fn overrun(&self, now: f64) -> bool {
        let mut s = self.0.borrow_mut();
        if !s.ready || s.waiting(now) < 2 {
            return false;
        }
        let mut first = true;
        s.queue
            .retain(|x| x.0 > due(now) || std::mem::replace(&mut first, false));
        true
    }
}
/// The lines at an address the JavaScript side gave.
pub fn shared(at: usize) -> Option<Rc<Bus>> {
    let at = at as *const Bus;
    if at.is_null() {
        return None;
    }
    // SAFETY: `stm_bus_new` made it with `Rc::into_raw`, and the JavaScript object that gave the address is alive.
    unsafe {
        Rc::increment_strong_count(at);
        Some(Rc::from_raw(at))
    }
}

// ---------- the generic memories ----------

/// An SPI transfer while the chip is selected.
#[derive(Default)]
struct Session {
    phase: u8,
    command: u8,
    written: bool,
}
/// 256 bytes on I2C or SPI. An EEPROM on SPI takes writes after WREN only, and forgets it at the end of a write.
pub struct Memory {
    data: [u8; 256],
    address: u8,
    enabled: bool,
    session: Option<Session>,
}
impl Memory {
    fn write_i2c(&mut self, values: &[u8]) {
        let Some((first, rest)) = values.split_first() else {
            return;
        };
        self.address = *first;
        for v in rest {
            self.data[usize::from(self.address)] = *v;
            self.address = self.address.wrapping_add(1);
        }
    }
    fn next(&mut self) -> u8 {
        let v = self.data[usize::from(self.address)];
        self.address = self.address.wrapping_add(1);
        v
    }
    /// One byte of an SPI transfer: `idle` is what the master reads when the memory drives nothing.
    fn transfer(&mut self, value: u8, eeprom: bool, idle: u8) -> u8 {
        let s = self.session.get_or_insert_with(Session::default);
        if s.phase == 0 {
            s.command = value;
            s.phase = 1;
            if eeprom && (value == 6 || value == 4) {
                self.enabled = value == 6;
            }
            return 0;
        }
        if eeprom && s.command == 5 {
            return if self.enabled { 2 } else { 0 };
        }
        if s.phase == 1 {
            self.address = value;
            s.phase = 2;
            return 0;
        }
        let at = usize::from(self.address);
        self.address = self.address.wrapping_add(1);
        match s.command {
            3 => self.data[at],
            2 if !eeprom || self.enabled => {
                self.data[at] = value;
                s.written = true;
                0
            }
            _ => idle,
        }
    }
    /// The chip is not selected any more.
    fn release(&mut self, eeprom: bool) {
        if self.session.take().is_some_and(|s| s.written) && eeprom {
            self.enabled = false;
        }
    }
}

// ---------- the exports ----------
// SAFETY of the uses: the addresses are those the `_new` functions answered, kept by the JavaScript objects and freed
// only when those are collected.
fn with<T>(bus: *const Bus, run: impl FnOnce(&mut State) -> T) -> T {
    run(&mut unsafe { &*bus }.0.borrow_mut())
}
#[no_mangle]
pub extern "C" fn stm_bus_new() -> *const Bus {
    let bus = Bus::default();
    {
        let mut s = bus.0.borrow_mut();
        s.baud = 9600.0;
        s.clock = 100_000.0;
    }
    Rc::into_raw(Rc::new(bus))
}
#[no_mangle]
pub extern "C" fn stm_bus_free(bus: *const Bus) {
    drop(unsafe { Rc::from_raw(bus) });
}
/// Sets or checks a value (`set`): -1 with a message.
#[no_mangle]
pub extern "C" fn stm_bus_set(bus: *const Bus, what: u32, value: f64) -> i32 {
    result(with(bus, |s| set(s, what, value)))
}
#[no_mangle]
pub extern "C" fn stm_bus_get(bus: *const Bus, what: u32, now: f64) -> f64 {
    with(bus, |s| get(s, what, now))
}
/// `n` bytes of the input arrive from outside; `units` is how long the text they come from is.
#[no_mangle]
pub extern "C" fn stm_bus_arrive(bus: *const Bus, n: u32, units: u32, now: f64) -> i32 {
    let values = bytes(n);
    result(with(bus, |s| {
        if !s.room(units as usize) {
            return Err("UART 수신 버퍼가 가득 찼습니다.".into());
        }
        s.arrive(&values, now);
        Ok(0)
    }))
}
/// Pairs of the input (when, byte) that another board sent arrive; 0 when there is no room.
#[no_mangle]
pub extern "C" fn stm_bus_deliver(bus: *const Bus) -> u32 {
    input(|i| {
        with(bus, |s| {
            let room = s.room(i.len() / 2);
            if room {
                s.queue.extend(i.chunks_exact(2).map(|x| (x[0], x[1])));
            }
            u32::from(room)
        })
    })
}
/// Sends `n` bytes of the input: → (when, byte) of each as a receiver reads it.
#[no_mangle]
pub extern "C" fn stm_bus_send(
    bus: *const Bus,
    trace: *mut Trace,
    noise: *mut Noise,
    n: u32,
    now: f64,
    loopback: u32,
) {
    let values = bytes(n);
    let frames = with(bus, |s| s.send(&values, now, loopback != 0, trace, noise));
    answer(|o| o.extend(frames.iter().flat_map(|f| [f.0, f.1])));
}
/// Whether `n` more bytes can be sent now.
#[no_mangle]
pub extern "C" fn stm_bus_sendable(bus: *const Bus, n: u32) -> i32 {
    result(with(bus, |s| {
        if n as usize > SENT || !s.room(n as usize) {
            return Err("UART 버퍼 한도를 넘었습니다.".into());
        }
        Ok(0)
    }))
}
/// The first byte that has arrived, -1 without one.
#[no_mangle]
pub extern "C" fn stm_bus_read(bus: *const Bus, now: f64) -> f64 {
    with(bus, |s| s.take(now)).map_or(-1.0, |x| x.1)
}
/// The first byte that has arrived, over the wire: → (byte, parity 1 | noise 2 | framing 4, when); 0 without one.
#[no_mangle]
pub extern "C" fn stm_bus_receive(
    bus: *const Bus,
    trace: *mut Trace,
    noise: *mut Noise,
    now: f64,
) -> u32 {
    let Some(((at, value), baud)) = with(bus, |s| s.take(now).map(|x| (x, s.baud))) else {
        return 0;
    };
    let (seen, framing, parity, noisy) = draw_uart(trace, noise, at - 1e7 / baud, value, baud);
    let flags = u8::from(parity) | u8::from(noisy) << 1 | u8::from(framing) << 2;
    answer(|o| o.extend([seen, f64::from(flags), at]));
    1
}
/// When the last `n` bytes on their way arrive.
#[no_mangle]
pub extern "C" fn stm_bus_times(bus: *const Bus, n: u32) {
    let times: Vec<f64> = with(bus, |s| {
        let from = s.queue.len().saturating_sub(n as usize);
        s.queue[from..].iter().map(|x| x.0).collect()
    });
    answer(|o| o.extend(times));
}
/// `Wire.write`: `n` bytes of the input more to send.
#[no_mangle]
pub extern "C" fn stm_bus_wire_write(bus: *const Bus, n: u32) -> i32 {
    let values = bytes(n);
    result(with(bus, |s| {
        if s.tx.len() + values.len() > SENT {
            return Err("I²C 전송 버퍼는 256바이트입니다.".into());
        }
        s.tx.extend(values.iter().map(|v| f64::from(*v)));
        Ok(0)
    }))
}
/// `Wire.read`: -1 without a byte.
#[no_mangle]
pub extern "C" fn stm_bus_wire_read(bus: *const Bus) -> f64 {
    with(bus, |s| s.rx.pop_front()).unwrap_or(-1.0)
}
/// What a read gave is in the input: `Wire.read` takes it from here.
#[no_mangle]
pub extern "C" fn stm_bus_wire_keep(bus: *const Bus) {
    input(|i| with(bus, |s| s.rx = i.iter().copied().collect()));
}
/// The bytes to send are taken: → them. The transmission is over.
#[no_mangle]
pub extern "C" fn stm_bus_wire_take(bus: *const Bus) {
    let tx = with(bus, |s| {
        s.address = None;
        std::mem::take(&mut s.tx)
    });
    answer(|o| o.extend(tx));
}
fn head(
    s: &mut State,
    (scl, sda, noise): (*mut Trace, *mut Trace, *mut Noise),
    address: f64,
    read: bool,
    (at, connected, stop): (f64, bool, bool),
) -> (u32, f64) {
    let first = f64::from(((address as i32) << 1) | i32::from(read));
    let mine = |_: usize, v: i32| connected && f64::from(v >> 1) == address && (v & 1 != 0) == read;
    let d = s.phase(
        at,
        |at, clock| {
            draw_i2c(
                (scl, sda),
                noise,
                (at, clock),
                &[first],
                false,
                mine,
                (true, stop),
            )
        },
        true,
    );
    let state = if d.bus_error {
        1
    } else if d.acks.first() != Some(&true) {
        2
    } else {
        0
    };
    (state, d.end)
}
/// A write of `n` bytes of the input to an address: → (0 the bytes went over, 1 a bus error in the address, 2 no
/// answer to it), whether all bytes were taken, whether a bus error cut them, the bytes the device saw.
#[allow(clippy::too_many_arguments)]
#[no_mangle]
pub extern "C" fn stm_bus_i2c_write(
    bus: *const Bus,
    scl: *mut Trace,
    sda: *mut Trace,
    noise: *mut Noise,
    address: f64,
    n: u32,
    at: f64,
    connected: u32,
) {
    let values: Vec<f64> = input(|i| i.iter().take(n as usize).copied().collect());
    let connected = connected != 0;
    let lines = (scl, sda, noise);
    with(bus, |s| {
        let (state, end) = head(s, lines, address, false, (at, connected, values.is_empty()));
        if state != 0 {
            return answer(|o| o.push(f64::from(state)));
        }
        let d = s.phase(
            end,
            |at, clock| {
                draw_i2c(
                    (scl, sda),
                    noise,
                    (at, clock),
                    &values,
                    false,
                    |_, _| connected,
                    (false, true),
                )
            },
            false,
        );
        let taken = !d.bus_error && d.acks.len() == values.len() && d.acks.iter().all(|a| *a);
        answer(|o| {
            o.extend([
                0.0,
                f64::from(u8::from(taken)),
                f64::from(u8::from(d.bus_error)),
            ]);
            o.extend(d.seen.iter().take(d.acks.len()));
        });
    });
}
/// The address of a read of `count` bytes: 0 answered, 1 a bus error, 2 no answer.
#[allow(clippy::too_many_arguments)]
#[no_mangle]
pub extern "C" fn stm_bus_i2c_ask(
    bus: *const Bus,
    scl: *mut Trace,
    sda: *mut Trace,
    noise: *mut Noise,
    address: f64,
    count: f64,
    at: f64,
    connected: u32,
) -> u32 {
    with(bus, |s| {
        let when = (at, connected != 0, count == 0.0);
        let (state, end) = head(s, (scl, sda, noise), address, true, when);
        s.head = end;
        state
    })
}
/// The bytes of the input the device answers with, the last of `count` not acknowledged: → whether a bus error cut
/// them, what the master saw.
#[no_mangle]
pub extern "C" fn stm_bus_i2c_data(
    bus: *const Bus,
    scl: *mut Trace,
    sda: *mut Trace,
    noise: *mut Noise,
    count: f64,
) {
    let values: Vec<f64> = input(<[f64]>::to_vec);
    let d = with(bus, |s| {
        let head = s.head;
        let more = |i: usize, _: i32| (i as f64) < count - 1.0;
        s.phase(
            head,
            |at, clock| {
                draw_i2c(
                    (scl, sda),
                    noise,
                    (at, clock),
                    &values,
                    true,
                    more,
                    (false, true),
                )
            },
            false,
        )
    });
    answer(|o| {
        o.push(f64::from(u8::from(d.bus_error)));
        o.extend(&d.seen);
    });
}
#[no_mangle]
pub extern "C" fn stm_mem_new() -> *mut Memory {
    Box::into_raw(Box::new(Memory {
        data: [0; 256],
        address: 0,
        enabled: false,
        session: None,
    }))
}
#[no_mangle]
pub extern "C" fn stm_mem_free(memory: *mut Memory) {
    drop(unsafe { Box::from_raw(memory) });
}
#[no_mangle]
pub extern "C" fn stm_mem_data(memory: *mut Memory) -> *const u8 {
    unsafe { &*memory }.data.as_ptr()
}
#[no_mangle]
pub extern "C" fn stm_mem_write(memory: *mut Memory, n: u32) {
    unsafe { &mut *memory }.write_i2c(&bytes(n));
}
/// → the next `count` bytes.
#[no_mangle]
pub extern "C" fn stm_mem_read(memory: *mut Memory, count: u32) {
    let m = unsafe { &mut *memory };
    answer(|o| o.extend((0..count).map(|_| f64::from(m.next()))));
}
#[no_mangle]
pub extern "C" fn stm_mem_transfer(memory: *mut Memory, value: u32, eeprom: u32, idle: u32) -> u32 {
    let m = unsafe { &mut *memory };
    u32::from(m.transfer(value as u8, eeprom != 0, idle as u8))
}
/// The chip select is high again (`stop` 0: `SPI.end()` forgets the transfer).
#[no_mangle]
pub extern "C" fn stm_mem_release(memory: *mut Memory, eeprom: u32, stop: u32) {
    let m = unsafe { &mut *memory };
    if stop == 0 {
        m.session = None;
    } else {
        m.release(eeprom != 0);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::ptr::null_mut;

    fn state() -> State {
        State {
            baud: 1e6,
            clock: 1e5,
            ready: true,
            ..State::default()
        }
    }
    #[test]
    fn bytes_arrive_one_after_another() {
        let mut s = state();
        s.arrive(&[65, 66], 100.0);
        assert_eq!(
            (s.waiting(109.0), s.waiting(110.0), s.waiting(120.0)),
            (0, 1, 2)
        );
        assert_eq!(s.take(200.0), Some((110.0, 65.0)));
        let sent = s.send(&[1, 2], 50.0, true, null_mut(), null_mut());
        assert_eq!(sent, vec![(60.0, 1.0), (70.0, 2.0)]);
        assert_eq!(s.send(&[3], 55.0, false, null_mut(), null_mut())[0].0, 80.0);
        assert_eq!(s.queue.len(), 3);
        let bus = Bus(RefCell::new(s));
        assert!(bus.overrun(200.0) && !bus.overrun(200.0));
        assert_eq!(bus.0.borrow().queue, vec![(120.0, 66.0)]);
    }
    #[test]
    fn limits_have_their_messages() {
        let mut s = state();
        assert!(set(&mut s, 0, f64::NAN).is_err());
        assert!(set(&mut s, 0, 9600.5).is_err());
        assert!(set(&mut s, 0, 9600.0).is_ok());
        assert_eq!(
            set(&mut s, 3, 120.0),
            Err("I²C 주소 범위: 0x08~0x77".into())
        );
        assert!(!s.room(4097) && s.room(4096));
    }
    #[test]
    fn an_eeprom_writes_after_wren_only() {
        let mut m = Memory {
            data: [0; 256],
            address: 0,
            enabled: false,
            session: None,
        };
        let run = |m: &mut Memory, list: &[u8]| {
            let out: Vec<u8> = list.iter().map(|v| m.transfer(*v, true, 255)).collect();
            m.release(true);
            out
        };
        assert_eq!(run(&mut m, &[2, 16, 9]), vec![0, 0, 255]);
        run(&mut m, &[6]);
        assert_eq!(run(&mut m, &[5, 0]), vec![0, 2]);
        assert_eq!(run(&mut m, &[2, 255, 9, 8]), vec![0, 0, 0, 0]);
        assert_eq!(run(&mut m, &[5, 0]), vec![0, 0]);
        assert_eq!(run(&mut m, &[3, 255, 0, 0]), vec![0, 0, 9, 8]);
    }
}
