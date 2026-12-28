//! What a run records for the graphs: the pin voltages of the wave view and the variables of the variable graph
//! (`src/trace.js` and `src/variable-graph.js` before the move, feature 62 stage 7). The JavaScript classes keep the
//! address of a recorder here and draw the SVG; the samples, the intervals, the limits, the CSV text and the value
//! axis are here.
//!
//! A number that is not there (a pin that floats, a variable that could not be read) is NaN in the lists.

// The exports take the addresses the JavaScript classes keep; the caller is JavaScript.
#![allow(clippy::not_unsafe_ptr_arg_deref)]

use crate::jsmath;
use crate::jsval::js_number;
use crate::wave::{answer, input};
use serde_json::{json, Value};

/// `v.toFixed(digits)`: halves away from zero, as JavaScript rounds them.
pub fn to_fixed(v: f64, digits: usize) -> String {
    if !v.is_finite() || v.abs() >= 1e21 {
        return js_number(v);
    }
    let size = v.abs();
    // Exactly half-way between two of them, a double has one decimal more, a 5: it is a whole number of
    // 1 / 2^(digits + 1), and written out with that decimal it ends in the 5.
    let whole = (size * f64::from(1u32 << (digits + 1))).fract() == 0.0;
    let longer = if whole {
        format!("{size:.*}", digits + 1)
    } else {
        String::new()
    };
    let text = if longer.ends_with('5') {
        up(&longer[..longer.len() - 1])
    } else {
        format!("{size:.digits$}")
    };
    if v < 0.0 {
        format!("-{text}")
    } else {
        text
    }
}
/// A decimal text with one more in its last digit.
fn up(text: &str) -> String {
    let mut digits: Vec<u8> = text.trim_end_matches('.').bytes().collect();
    for d in digits.iter_mut().rev() {
        match *d {
            b'.' => {}
            b'9' => *d = b'0',
            _ => {
                *d += 1;
                return String::from_utf8(digits).unwrap_or_default();
            }
        }
    }
    format!("1{}", String::from_utf8(digits).unwrap_or_default())
}

// ---------- the pin voltages ----------

/// The voltages of a few pins at every change.
pub struct Waves {
    channels: usize,
    limit: usize,
    micros: Vec<f64>,
    /// `channels` numbers for each sample.
    values: Vec<f64>,
    dropped: f64,
}
/// Two readings are the same: equal numbers, or both not there.
fn same(a: f64, b: f64) -> bool {
    a == b || (a.is_nan() && b.is_nan())
}
impl Waves {
    fn clear(&mut self, channels: usize) {
        self.channels = channels;
        self.micros.clear();
        self.values.clear();
        self.dropped = 0.0;
    }
    fn record(&mut self, micros: f64, values: &[f64]) {
        if let Some(&last) = self.micros.last() {
            if micros < last {
                return;
            }
            let before = &self.values[self.values.len() - self.channels..];
            if micros == last && values.iter().zip(before).all(|(a, b)| same(*a, *b)) {
                return;
            }
        }
        self.micros.push(micros);
        self.values.extend(values);
        if self.micros.len() > self.limit {
            let count = (self.limit / 10).max(1);
            self.micros.drain(..count);
            self.values.drain(..count * self.channels);
            self.dropped += count as f64;
        }
    }
    fn csv(&self, names: &[&str]) -> String {
        let mut text = String::from("time_ms,");
        let head: Vec<String> = names.iter().map(|n| format!("{n}_V")).collect();
        text.push_str(&head.join(","));
        for (i, micros) in self.micros.iter().enumerate() {
            text.push('\n');
            text.push_str(&to_fixed(micros / 1000.0, 6));
            for v in &self.values[i * self.channels..(i + 1) * self.channels] {
                text.push(',');
                if !v.is_nan() {
                    text.push_str(&to_fixed(*v, 6));
                }
            }
        }
        text.push('\n');
        text
    }
}

// ---------- the variables ----------

const MAX_PLOTS: usize = 8;

#[derive(Default, Clone)]
struct Series {
    name: String,
    points: Vec<[f64; 2]>,
    /// The value read last (NaN: none).
    value: f64,
}
/// The variables of the graph, each read once per interval of simulation time.
pub struct Variables {
    interval_us: f64,
    limit: usize,
    series: Vec<Series>,
    last: f64,
    micros: f64,
}
impl Variables {
    /// Keeps the samples of names already plotted; new names start empty.
    fn set_names(&mut self, names: &[&str]) {
        let mut next: Vec<Series> = Vec::new();
        for name in names {
            if next.iter().any(|s| s.name == *name) {
                continue;
            }
            if next.len() == MAX_PLOTS {
                break;
            }
            let old = self.series.iter().find(|s| s.name == *name).cloned();
            next.push(old.unwrap_or_else(|| Series {
                name: (*name).to_string(),
                points: Vec::new(),
                value: f64::NAN,
            }));
        }
        self.series = next;
    }
    fn clear(&mut self) {
        for s in &mut self.series {
            s.points.clear();
            s.value = f64::NAN;
        }
        self.last = f64::NEG_INFINITY;
        self.micros = 0.0;
    }
    /// Whether the variables are to be read now.
    fn due(&mut self, micros: f64) -> bool {
        if micros < self.micros {
            return false;
        }
        self.micros = micros;
        if self.series.is_empty() || micros - self.last < self.interval_us {
            return false;
        }
        self.last = micros;
        true
    }
    fn put(&mut self, i: usize, value: f64) {
        let (at, limit) = (self.last, self.limit);
        let Some(s) = self.series.get_mut(i) else {
            return;
        };
        s.value = if value.is_finite() { value } else { f64::NAN };
        if s.value.is_nan() {
            return;
        }
        s.points.push([at, value]);
        if s.points.len() > limit {
            s.points.drain(..limit / 10);
        }
    }
    fn csv(&self) -> String {
        let mut times: Vec<f64> = self
            .series
            .iter()
            .flat_map(|s| s.points.iter().map(|p| p[0]))
            .collect();
        times.sort_by(f64::total_cmp);
        times.dedup();
        let field = |t: &str| {
            if t.contains(['"', ',', '\n']) {
                format!("\"{}\"", t.replace('"', "\"\""))
            } else {
                t.to_string()
            }
        };
        let head: Vec<String> = self.series.iter().map(|s| field(&s.name)).collect();
        let mut text = format!("time_ms,{}", head.join(","));
        // The points of a variable are in the order of time: one walk over all of them.
        let mut next = vec![0; self.series.len()];
        for t in times {
            text.push('\n');
            text.push_str(&to_fixed(t / 1000.0, 3));
            for (s, at) in self.series.iter().zip(next.iter_mut()) {
                text.push(',');
                let mut value = None;
                while let Some(p) = s.points.get(*at).filter(|p| p[0] <= t) {
                    value = Some(p[1]);
                    *at += 1;
                }
                if let Some(v) = value {
                    text.push_str(&js_number(v));
                }
            }
        }
        text.push('\n');
        text
    }
}

/// The step of an axis: 1, 2, 5 or 10 times a power of ten.
fn nice_step(raw: f64) -> f64 {
    let power = jsmath::pow(10.0, jsmath::log10(raw.abs().max(1e-9)).floor());
    let n = raw / power;
    let step = if n < 1.5 {
        1.0
    } else if n < 3.5 {
        2.0
    } else if n < 7.5 {
        5.0
    } else {
        10.0
    };
    step * power
}
/// Value axis over the visible points: nice ticks, a little room above and below, ±1 around a flat line.
fn value_axis(values: &[f64]) -> [f64; 3] {
    if values.is_empty() {
        return [0.0, 1.0, 0.25];
    }
    let mut lo = values.iter().copied().fold(f64::INFINITY, f64::min);
    let mut hi = values.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let pad = if hi - lo < 1e-9 {
        (hi.abs() * 0.1).max(1.0)
    } else {
        (hi - lo) * 0.08
    };
    lo -= pad;
    hi += pad;
    let step = nice_step((hi - lo) / 6.0);
    [(lo / step).floor() * step, (hi / step).ceil() * step, step]
}

/// One of this module's functions by name: the texts (`src/rust-core.js` `rustFn`). The first argument is the
/// address of the recorder.
pub fn call(name: &str, args: &[Value]) -> Option<Result<Value, String>> {
    let at = || args.first().and_then(Value::as_u64).unwrap_or(0) as usize;
    let names: Vec<&str> = args
        .get(1)
        .and_then(Value::as_array)
        .map(|list| list.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default();
    // SAFETY: the address of a recorder the JavaScript class holds.
    Some(Ok(match name {
        "waves_csv" => json!(unsafe { &*(at() as *const Waves) }.csv(&names)),
        "vars_csv" => json!(unsafe { &*(at() as *const Variables) }.csv()),
        "vars_names" => {
            unsafe { &mut *(at() as *mut Variables) }.set_names(&names);
            let all = unsafe { &*(at() as *const Variables) };
            json!(all.series.iter().map(|s| &s.name).collect::<Vec<_>>())
        }
        _ => return None,
    }))
}

// ---------- the exports ----------

#[no_mangle]
pub extern "C" fn stm_waves_new(channels: u32, limit: f64) -> *mut Waves {
    Box::into_raw(Box::new(Waves {
        channels: channels as usize,
        limit: limit as usize,
        micros: Vec::new(),
        values: Vec::new(),
        dropped: 0.0,
    }))
}
#[no_mangle]
pub extern "C" fn stm_waves_free(waves: *mut Waves) {
    // SAFETY: made by `stm_waves_new`; freed once, when its JavaScript object is gone.
    drop(unsafe { Box::from_raw(waves) });
}
#[no_mangle]
pub extern "C" fn stm_waves_clear(waves: *mut Waves, channels: u32) {
    // SAFETY: the address of a recorder the JavaScript class holds, as in the other exports.
    unsafe { &mut *waves }.clear(channels as usize);
}
/// A sample: the voltages are in the input list.
#[no_mangle]
pub extern "C" fn stm_waves_record(waves: *mut Waves, micros: f64) {
    input(|values| unsafe { &mut *waves }.record(micros, values));
}
/// 0: the samples kept, 1: the ones dropped, 2: the time of the last one (NaN: none).
#[no_mangle]
pub extern "C" fn stm_waves_get(waves: *mut Waves, what: u32) -> f64 {
    let w = unsafe { &*waves };
    match what {
        0 => w.micros.len() as f64,
        1 => w.dropped,
        _ => w.micros.last().copied().unwrap_or(f64::NAN),
    }
}
/// The samples from a time on, each as its time and its voltages.
#[no_mangle]
pub extern "C" fn stm_waves_read(waves: *mut Waves, from: f64) {
    let w = unsafe { &*waves };
    let first = w.micros.partition_point(|t| *t < from);
    answer(|out| {
        for i in first..w.micros.len() {
            out.push(w.micros[i]);
            out.extend(&w.values[i * w.channels..(i + 1) * w.channels]);
        }
    });
}
#[no_mangle]
pub extern "C" fn stm_vars_new(interval_us: f64, limit: f64) -> *mut Variables {
    Box::into_raw(Box::new(Variables {
        interval_us,
        limit: limit as usize,
        series: Vec::new(),
        last: f64::NEG_INFINITY,
        micros: 0.0,
    }))
}
#[no_mangle]
pub extern "C" fn stm_vars_free(vars: *mut Variables) {
    // SAFETY: made by `stm_vars_new`; freed once, when its JavaScript object is gone.
    drop(unsafe { Box::from_raw(vars) });
}
#[no_mangle]
pub extern "C" fn stm_vars_interval(vars: *mut Variables, interval_us: f64) {
    unsafe { &mut *vars }.interval_us = interval_us;
}
#[no_mangle]
pub extern "C" fn stm_vars_clear(vars: *mut Variables) {
    unsafe { &mut *vars }.clear();
}
#[no_mangle]
pub extern "C" fn stm_vars_due(vars: *mut Variables, micros: f64) -> u32 {
    u32::from(unsafe { &mut *vars }.due(micros))
}
/// The value of variable `i` at the time `stm_vars_due` said (NaN: it could not be read).
#[no_mangle]
pub extern "C" fn stm_vars_put(vars: *mut Variables, i: u32, value: f64) {
    unsafe { &mut *vars }.put(i as usize, value);
}
/// 0: the points of all variables, 1: the newest time, 2: the last value of variable `i` (NaN: none).
#[no_mangle]
pub extern "C" fn stm_vars_get(vars: *mut Variables, what: u32, i: u32) -> f64 {
    let v = unsafe { &*vars };
    match what {
        0 => v.series.iter().map(|s| s.points.len()).sum::<usize>() as f64,
        1 => v.micros,
        _ => v.series.get(i as usize).map_or(f64::NAN, |s| s.value),
    }
}
/// The points of variable `i` between two times, and with `before` the last one before them (the line comes in from
/// it).
#[no_mangle]
pub extern "C" fn stm_vars_points(vars: *mut Variables, i: u32, from: f64, to: f64, before: u32) {
    let v = unsafe { &*vars };
    answer(|out| {
        if let Some(s) = v.series.get(i as usize) {
            let first = s.points.partition_point(|p| p[0] < from);
            let first = first.saturating_sub(usize::from(before != 0));
            let points = s.points[first..].iter().take_while(|p| p[0] <= to);
            out.extend(points.flatten());
        }
    });
}
#[no_mangle]
pub extern "C" fn stm_nice_step(raw: f64) -> f64 {
    nice_step(raw)
}
/// The axis of the values in the input list: [min, max, step].
#[no_mangle]
pub extern "C" fn stm_value_axis() {
    let axis = input(value_axis);
    answer(|out| out.extend(axis));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fixed_decimals_round_halves_up() {
        assert_eq!(to_fixed(0.007_812_5, 6), "0.007813");
        assert_eq!(to_fixed(2.5, 0), "3");
        assert_eq!(to_fixed(9.5, 0), "10");
        assert_eq!(to_fixed(0.996_093_75, 7), "0.9960938");
        assert_eq!(to_fixed(1.005, 2), "1.00");
        assert_eq!(to_fixed(-0.000_000_1, 6), "-0.000000");
        assert_eq!(to_fixed(-0.0, 2), "0.00");
        assert_eq!(to_fixed(1e21, 2), "1e+21");
    }
    #[test]
    fn waves_drop_a_tenth_at_the_limit() {
        let mut w = Waves {
            channels: 1,
            limit: 20,
            micros: Vec::new(),
            values: Vec::new(),
            dropped: 0.0,
        };
        for i in 0..21 {
            w.record(f64::from(i), &[f64::NAN]);
        }
        w.record(20.0, &[f64::NAN]);
        assert_eq!((w.micros.len(), w.dropped), (19, 2.0));
        w.record(20.0, &[1.5]);
        w.record(3.0, &[2.0]);
        assert_eq!(w.micros.len(), 20);
        assert!(w.csv(&["PA5"]).ends_with("0.020000,\n0.020000,1.500000\n"));
    }
    #[test]
    fn variables_keep_the_points_of_a_name_that_stays() {
        let mut v = Variables {
            interval_us: 1000.0,
            limit: 100,
            series: Vec::new(),
            last: f64::NEG_INFINITY,
            micros: 0.0,
        };
        v.set_names(&["a", "b,c", "a"]);
        assert!(v.due(0.0) && !v.due(500.0));
        v.put(0, 2.0);
        assert!(v.due(1000.0));
        v.put(1, 0.5);
        assert_eq!(v.csv(), "time_ms,a,\"b,c\"\n0.000,2,\n1.000,,0.5\n");
        v.set_names(&["x", "a"]);
        assert_eq!(v.series[1].points, vec![[0.0, 2.0]]);
    }
}
