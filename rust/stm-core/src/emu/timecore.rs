//! The time of a chip model: `Scheduler` of `src/emu/stm32f446/core.js` and the time base of the chips (`now`,
//! `nowUs`, `cycleAtUs` of the three `soc.js`) before the move.
//!
//! The scheduler orders timed events by their core cycle, then by the order they were asked for. What an event
//! does is a function of the JavaScript side, kept there under the event's number; this side says which event is
//! due. A cancelled event stays in the heap until it reaches the top, as it did (the size counts it).
//!
//! The time base turns core cycles into microseconds across clock changes: a segment starts at a cycle and a time
//! and runs at one frequency. Cycles are counted from the last reset of the machine (`offset`).

use std::cell::{Cell, RefCell};
use std::cmp::Ordering;
use std::collections::{BinaryHeap, HashMap, HashSet};

/// An event of the heap: the earliest cycle first, then the earliest asked.
#[derive(PartialEq)]
struct Event {
    at: f64,
    seq: f64,
}
impl Eq for Event {}
impl Ord for Event {
    fn cmp(&self, other: &Self) -> Ordering {
        // `BinaryHeap` keeps the greatest on top: the order is reversed.
        other
            .at
            .total_cmp(&self.at)
            .then(other.seq.total_cmp(&self.seq))
    }
}
impl PartialOrd for Event {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

#[derive(Default)]
pub struct TimeCore {
    heap: RefCell<BinaryHeap<Event>>,
    cancelled: RefCell<HashSet<u64>>,
    /// The events that are a model's on this side: the model (its pointer) and the number its `event` is called
    /// with. The others are functions the JavaScript side keeps under the event's number.
    own: RefCell<HashMap<u64, (usize, u32)>>,
    seq: Cell<f64>,
    /// The segment of the time base: the cycle and the time it starts at, and its frequency.
    cycle: Cell<f64>,
    us: Cell<f64>,
    hz: Cell<f64>,
    /// The machine's cycle count at the last reset.
    offset: Cell<f64>,
}
impl TimeCore {
    pub fn new(hz: f64) -> TimeCore {
        let t = TimeCore::default();
        t.hz.set(hz);
        t
    }
    /// An event at `cycle` (not before 0); the answer is its number.
    pub fn at(&self, cycle: f64) -> f64 {
        let seq = self.seq.get();
        self.seq.set(seq + 1.0);
        self.heap.borrow_mut().push(Event {
            // `Math.max(0, cycle)`: a NaN stays a NaN there, and is never due.
            at: if cycle < 0.0 { 0.0 } else { cycle },
            seq,
        });
        seq
    }
    pub fn cancel(&self, seq: f64) {
        self.cancelled.borrow_mut().insert(seq as u64);
    }
    /// An event of the model at `model`: its `event(n)` is called when it is due.
    pub fn at_own(&self, cycle: f64, model: usize, n: u32) -> f64 {
        let seq = self.at(cycle);
        self.own.borrow_mut().insert(seq as u64, (model, n));
        seq
    }
    /// An event of a model is taken back; one that was already called (or dropped by `clear`) is left alone.
    pub fn cancel_own(&self, seq: f64) {
        if self.own.borrow_mut().remove(&(seq as u64)).is_some() {
            self.cancel(seq);
        }
    }
    /// As `take`, but the events of models on this side are called here and the search goes on: the answer is the
    /// number of the next due event of the JavaScript side, -1 when none is due, -2 when a million events of models
    /// were called in a row (the JavaScript side says the same as for its own).
    pub fn take_calling(&self, cycle: f64) -> f64 {
        let mut count = 0u32;
        loop {
            let seq = self.take(cycle);
            if seq < 0.0 {
                return seq;
            }
            let own = self.own.borrow_mut().remove(&(seq as u64));
            let Some((model, n)) = own else {
                return seq;
            };
            count += 1;
            if count > 1_000_000 {
                return -2.0;
            }
            super::periph::within(model as *const super::periph::Periph, |m| m.event(n));
        }
    }
    /// The cancelled events on top are dropped.
    fn settle(&self) {
        let mut heap = self.heap.borrow_mut();
        let mut cancelled = self.cancelled.borrow_mut();
        while let Some(top) = heap.peek() {
            if !cancelled.remove(&(top.seq as u64)) {
                break;
            }
            heap.pop();
        }
    }
    /// The cycle of the next event, infinity when there is none.
    pub fn next(&self) -> f64 {
        self.settle();
        self.heap.borrow().peek().map_or(f64::INFINITY, |e| e.at)
    }
    /// The next event due at or before `cycle` leaves the heap: its number, -1 when none is due.
    pub fn take(&self, cycle: f64) -> f64 {
        self.settle();
        let mut heap = self.heap.borrow_mut();
        match heap.peek() {
            // `top.at > cycle` ends the run: an event at NaN is taken, as it was.
            Some(top) if top.at > cycle => -1.0,
            Some(_) => heap.pop().map_or(-1.0, |e| e.seq),
            None => -1.0,
        }
    }
    pub fn size(&self) -> f64 {
        self.heap.borrow().len() as f64
    }
    pub fn clear(&self) {
        self.heap.borrow_mut().clear();
        self.cancelled.borrow_mut().clear();
        self.own.borrow_mut().clear();
    }
    /// The cycles since the last reset, of the machine's count (a count below the offset is of a machine that
    /// started again: the offset is dropped).
    pub fn now(&self, machine_cycles: f64) -> f64 {
        if machine_cycles < self.offset.get() {
            self.offset.set(0.0);
        }
        machine_cycles - self.offset.get()
    }
    /// `now` when an event is due at or before it, -1 otherwise (what `sync` of a chip asks on every access).
    pub fn due(&self, machine_cycles: f64) -> f64 {
        let now = self.now(machine_cycles);
        if self.next() > now {
            -1.0
        } else {
            now
        }
    }
    pub fn now_us(&self, cycle: f64) -> f64 {
        self.us.get() + (cycle - self.cycle.get()) * 1e6 / self.hz.get()
    }
    pub fn cycle_at_us(&self, us: f64) -> f64 {
        self.cycle.get() + (us - self.us.get()) * self.hz.get() / 1e6
    }
    /// The cycle an event asked for at `us` is put at: the first whole cycle at or after it.
    pub fn cycle_for_us(&self, us: f64) -> f64 {
        (self.cycle_at_us(us) - 1e-6).ceil()
    }
}

// SAFETY of every export below: the pointer is the one `stm_time_new` answered, kept by the JavaScript object and
// freed by `stm_time_free` only when that object is collected.
macro_rules! at {
    ($p:expr) => {
        unsafe { &*$p }
    };
}
#[no_mangle]
pub extern "C" fn stm_time_new(hz: f64) -> *mut TimeCore {
    Box::into_raw(Box::new(TimeCore::new(hz)))
}
#[no_mangle]
pub extern "C" fn stm_time_free(t: *mut TimeCore) {
    // SAFETY: see `at!`.
    drop(unsafe { Box::from_raw(t) });
}
#[no_mangle]
pub extern "C" fn stm_time_at(t: *const TimeCore, cycle: f64) -> f64 {
    at!(t).at(cycle)
}
#[no_mangle]
pub extern "C" fn stm_time_cancel(t: *const TimeCore, seq: f64) {
    at!(t).cancel(seq);
}
#[no_mangle]
pub extern "C" fn stm_time_next(t: *const TimeCore) -> f64 {
    at!(t).next()
}
#[no_mangle]
pub extern "C" fn stm_time_take(t: *const TimeCore, cycle: f64) -> f64 {
    at!(t).take_calling(cycle)
}
#[no_mangle]
pub extern "C" fn stm_time_size(t: *const TimeCore) -> f64 {
    at!(t).size()
}
#[no_mangle]
pub extern "C" fn stm_time_clear(t: *const TimeCore) {
    at!(t).clear();
}
#[no_mangle]
pub extern "C" fn stm_time_now(t: *const TimeCore, machine_cycles: f64) -> f64 {
    at!(t).now(machine_cycles)
}
#[no_mangle]
pub extern "C" fn stm_time_due(t: *const TimeCore, machine_cycles: f64) -> f64 {
    at!(t).due(machine_cycles)
}
#[no_mangle]
pub extern "C" fn stm_time_now_us(t: *const TimeCore, cycle: f64) -> f64 {
    at!(t).now_us(cycle)
}
#[no_mangle]
pub extern "C" fn stm_time_cycle_at_us(t: *const TimeCore, us: f64) -> f64 {
    at!(t).cycle_at_us(us)
}
#[no_mangle]
pub extern "C" fn stm_time_cycle_for_us(t: *const TimeCore, us: f64) -> f64 {
    at!(t).cycle_for_us(us)
}
/// A field of the time base: 0 the segment's cycle, 1 its time, 2 its frequency, 3 the offset.
#[no_mangle]
pub extern "C" fn stm_time_get(t: *const TimeCore, which: u32) -> f64 {
    let t = at!(t);
    match which {
        0 => t.cycle.get(),
        1 => t.us.get(),
        2 => t.hz.get(),
        _ => t.offset.get(),
    }
}
#[no_mangle]
pub extern "C" fn stm_time_segment(t: *const TimeCore, cycle: f64, us: f64, hz: f64) {
    let t = at!(t);
    t.cycle.set(cycle);
    t.us.set(us);
    t.hz.set(hz);
}
#[no_mangle]
pub extern "C" fn stm_time_set_offset(t: *const TimeCore, offset: f64) {
    at!(t).offset.set(offset);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn events_come_in_time_order_then_in_the_order_asked() {
        let t = TimeCore::new(16e6);
        let (a, b, c, d) = (t.at(30.0), t.at(10.0), t.at(10.0), t.at(-5.0));
        assert_eq!(t.size(), 4.0);
        assert_eq!(t.next(), 0.0);
        assert_eq!(t.due(0.0), 0.0);
        assert_eq!(t.take(5.0), d);
        assert_eq!(t.due(9.0), -1.0);
        assert_eq!(t.take(5.0), -1.0);
        assert_eq!(t.take(10.0), b);
        assert_eq!(t.take(10.0), c);
        assert_eq!(t.next(), 30.0);
        assert_eq!(t.take(100.0), a);
        assert_eq!(t.next(), f64::INFINITY);
    }

    #[test]
    fn a_cancelled_event_counts_until_it_reaches_the_top() {
        let t = TimeCore::new(16e6);
        let (a, b) = (t.at(10.0), t.at(20.0));
        t.cancel(b);
        assert_eq!(t.size(), 2.0, "still in the heap");
        assert_eq!(t.take(50.0), a);
        assert_eq!(t.size(), 1.0);
        assert_eq!(t.next(), f64::INFINITY);
        assert_eq!(t.size(), 0.0, "dropped when it was looked at");
        t.cancel(a); // of an event that fired: nothing
        let c = t.at(5.0);
        assert_eq!(t.take(5.0), c);
    }

    #[test]
    fn the_time_base_follows_a_clock_change_and_a_reset() {
        let t = TimeCore::new(16e6);
        assert_eq!(t.now_us(16_000.0), 1000.0);
        // The clock goes to 8 MHz at cycle 16 000 (1 ms).
        stm_time_segment(&t, 16_000.0, 1000.0, 8e6);
        assert_eq!(t.now_us(24_000.0), 2000.0);
        assert_eq!(t.cycle_at_us(1500.0), 20_000.0);
        assert_eq!(t.cycle_for_us(1500.0 + 0.01), 20_001.0);
        assert_eq!(t.cycle_for_us(1500.0), 20_000.0);
        t.offset.set(24_000.0);
        assert_eq!(t.now(25_000.0), 1000.0);
        assert_eq!(t.now(100.0), 100.0, "the machine started again");
        assert_eq!(t.offset.get(), 0.0);
    }
}
