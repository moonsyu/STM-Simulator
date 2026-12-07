//! Orthogonal wire router for generated example circuits (`wire-router.js` before 1.63.21; feature 62).
//!
//! Wires run on a lattice aligned to the breadboard pitch (half-pitch lanes) plus the exact endpoint coordinates. A
//! wire never runs collinearly on another wire, never turns or ends on another wire, never passes over a part body, a
//! lead, a header pin or a socket occupied by another wire. Crossing another wire is allowed only at a right angle and
//! costs as much as a long detour, so nested routes are preferred.
//!
//! The JavaScript side looks the endpoints up (`pins.js` `endpointInfo`) and sends their places as numbers; the
//! lattice, the search and the rip-up passes are here. The order of every sum, the heap's order among equal
//! priorities and the order the wires are tried in are those of the JavaScript, so the bends are the same numbers.

use crate::jsmath::hypot_fast;
use crate::raconfig::{js_round, to_num};
use serde_json::{json, Value};
use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};

const LANE: f64 = 7.0;
const CLEAR: f64 = 3.6;
const CROSS: f64 = 450.0;
const BEND: f64 = 5.0;
const DIRS: [(isize, isize); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];

type Point = (f64, f64);

/// Binary min-heap of (priority, state, cost): the same sifting as the JavaScript's, so states of equal priority leave
/// in the same order.
#[derive(Default)]
struct Heap {
    f: Vec<f64>,
    g: Vec<f64>,
    s: Vec<usize>,
}
impl Heap {
    fn swap(&mut self, i: usize, j: usize) {
        self.f.swap(i, j);
        self.g.swap(i, j);
        self.s.swap(i, j);
    }
    fn push(&mut self, f: f64, state: usize, g: f64) {
        let mut i = self.f.len();
        self.f.push(f);
        self.s.push(state);
        self.g.push(g);
        while i > 0 {
            let p = (i - 1) >> 1;
            if self.f[p] <= self.f[i] {
                break;
            }
            self.swap(p, i);
            i = p;
        }
    }
    fn pop(&mut self) -> Option<(usize, f64)> {
        if self.f.is_empty() {
            return None;
        }
        let (state, g) = (self.s[0], self.g[0]);
        let last = self.f.len() - 1;
        if last > 0 {
            self.swap(0, last);
        }
        self.f.pop();
        self.g.pop();
        self.s.pop();
        if last > 0 {
            let mut i = 0;
            loop {
                let (l, r) = (2 * i + 1, 2 * i + 2);
                let mut m = i;
                if l < last && self.f[l] < self.f[m] {
                    m = l;
                }
                if r < last && self.f[r] < self.f[m] {
                    m = r;
                }
                if m == i {
                    break;
                }
                self.swap(m, i);
                i = m;
            }
        }
        Some((state, g))
    }
}

/// `Math.round(v * 100) / 100`.
fn round(v: f64) -> f64 {
    js_round(v * 100.0) / 100.0
}
/// A number as a key: what `new Set` and a text of the number tell apart (-0 is 0, every NaN is one).
fn bits(v: f64) -> u64 {
    if v == 0.0 {
        0
    } else if v.is_nan() {
        f64::NAN.to_bits()
    } else {
        v.to_bits()
    }
}
/// `[...new Set(values)].sort((a, b) => a - b)`.
fn sorted_unique(values: impl IntoIterator<Item = f64>) -> Vec<f64> {
    let mut seen = HashSet::new();
    let mut out: Vec<f64> = values
        .into_iter()
        .filter(|v| seen.insert(bits(*v)))
        .collect();
    out.sort_by(|a, b| a.partial_cmp(b).unwrap_or(Ordering::Equal));
    out
}
fn lines(values: &[f64], origin: f64, min: f64, max: f64) -> Vec<f64> {
    let fixed = sorted_unique(values.iter().map(|v| round(*v)));
    let mut out = fixed.clone();
    let mut v = origin + ((min - origin) / LANE).ceil() * LANE;
    while v <= max {
        let r = round(v);
        if fixed.iter().all(|f| (f - r).abs() >= 3.0) {
            out.push(r);
        }
        v += LANE;
    }
    sorted_unique(out)
}
/// Lanes through the middle of the gaps between neighbouring header pins. On the real board the Arduino CN5 rows sit
/// 0.4 pitch off the morpho rows, so the only way between them is a narrow channel the half-pitch lattice can miss.
fn gap_lanes(values: impl IntoIterator<Item = f64>) -> Vec<f64> {
    let s = sorted_unique(values.into_iter().map(round));
    let mut out = Vec::new();
    for i in 1..s.len() {
        let gap = s[i] - s[i - 1];
        if (2.0 * CLEAR + 0.4..=28.0).contains(&gap) {
            out.push(round((s[i] + s[i - 1]) / 2.0));
        }
    }
    out
}
/// `Math.min(...values)` and `Math.max(...values)`.
fn least(values: impl IntoIterator<Item = f64>) -> f64 {
    let mut out = f64::INFINITY;
    for v in values {
        if v.is_nan() || out.is_nan() {
            out = f64::NAN;
        } else if v < out {
            out = v;
        }
    }
    out
}
fn most(values: impl IntoIterator<Item = f64>) -> f64 {
    let mut out = f64::NEG_INFINITY;
    for v in values {
        if v.is_nan() || out.is_nan() {
            out = f64::NAN;
        } else if v > out {
            out = v;
        }
    }
    out
}
/// `Math.max(0, Math.min(1, t))`.
fn unit(t: f64) -> f64 {
    if t.is_nan() {
        f64::NAN
    } else if t > 1.0 {
        1.0
    } else if t > 0.0 {
        t
    } else {
        0.0
    }
}
fn segment_distance(p: Point, a: Point, b: Point) -> f64 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let l = dx * dx + dy * dy;
    let t = if l != 0.0 && !l.is_nan() {
        unit(((p.0 - a.0) * dx + (p.1 - a.1) * dy) / l)
    } else {
        0.0
    };
    hypot_fast(a.0 + t * dx - p.0, a.1 + t * dy - p.1)
}
fn lower_bound(list: &[f64], v: f64) -> usize {
    let (mut lo, mut hi) = (0, list.len());
    while lo < hi {
        let m = (lo + hi) >> 1;
        if list[m] < v {
            lo = m + 1;
        } else {
            hi = m;
        }
    }
    lo
}

/// What a point keeps clear around it: lattice nodes, and edges as (axis, node) — axis 0 is the edge n → n+1 (x), axis
/// 1 the edge n → n+nx (y).
#[derive(Default)]
struct Zone {
    nodes: Vec<usize>,
    edges: Vec<(usize, usize)>,
}

/// What routing a set of wires answered.
pub enum Routed {
    /// The bends of each wire as x, y pairs, and the number of crossing wire pairs.
    Done(Vec<Vec<f64>>, usize),
    /// The wire (its place in the list) that found no path.
    Failed(usize),
}

struct Lattice {
    xs: Vec<f64>,
    ys: Vec<f64>,
    nx: usize,
    ny: usize,
    blocked: Vec<u8>,
    edge_blocked: [Vec<u8>; 2],
    zones: HashMap<(u64, u64), Zone>,
    terminals: Vec<(usize, usize)>,
    occ: [Vec<i32>; 2],
    hard: Vec<i32>,
    used: [Vec<i32>; 2],
}
impl Lattice {
    fn x(&self, n: usize) -> f64 {
        self.xs[n % self.nx]
    }
    fn y(&self, n: usize) -> f64 {
        self.ys[n / self.nx]
    }
    /// Wire ends are sockets: other wires may not touch them.
    fn reserve(&mut self) {
        for (k, (a, b)) in self.terminals.iter().enumerate() {
            self.hard[*a] += k as i32 + 1;
            self.hard[*b] += k as i32 + 1;
        }
    }
    fn search(&mut self, k: usize) -> Option<Vec<usize>> {
        let (s, t) = self.terminals[k];
        let (tx, ty) = (self.x(t), self.y(t));
        let (nx, ny, count) = (self.nx, self.ny, self.nx * self.ny);
        // Allow this wire through the protected zone around its own endpoints.
        let mut freed = Vec::new();
        let mut own_edges: HashSet<(usize, usize)> = HashSet::new();
        for end in [s, t] {
            let key = (bits(self.x(end)), bits(self.y(end)));
            if let Some(zone) = self.zones.get(&key) {
                for n in &zone.nodes {
                    if self.blocked[*n] == 1 {
                        self.blocked[*n] = 2;
                        freed.push(*n);
                    }
                }
                own_edges.extend(zone.edges.iter().copied());
            }
        }
        let mut best = vec![f64::INFINITY; count * 5];
        let mut prev = vec![usize::MAX; count * 5];
        let mut heap = Heap::default();
        let h = |lattice: &Lattice, n: usize| (lattice.x(n) - tx).abs() + (lattice.y(n) - ty).abs();
        best[s * 5 + 4] = 0.0;
        heap.push(h(self, s), s * 5 + 4, 0.0);
        let mut goal = None;
        while let Some((state, g)) = heap.pop() {
            if g > best[state] {
                continue;
            }
            let (n, din) = (state / 5, state % 5);
            if n == t {
                goal = Some(state);
                break;
            }
            let (i, j) = (n % nx, n / nx);
            for (d, step) in DIRS.iter().enumerate() {
                if din < 4 && (d ^ 1) == din {
                    continue;
                }
                let axis = usize::from(d >= 2);
                let mut cost = 0.0;
                if n != s {
                    let (axis_occ, cross_occ) = (self.occ[axis][n], self.occ[1 - axis][n]);
                    if din != d {
                        if axis_occ != 0 || cross_occ != 0 || self.hard[n] != 0 {
                            continue;
                        }
                        cost += BEND;
                    } else {
                        if self.hard[n] != 0 || axis_occ != 0 {
                            continue;
                        }
                        if cross_occ != 0 {
                            cost += CROSS;
                        }
                    }
                }
                let (ii, jj) = (i as isize + step.0, j as isize + step.1);
                if ii < 0 || jj < 0 || ii >= nx as isize || jj >= ny as isize {
                    continue;
                }
                let (ii, jj) = (ii as usize, jj as usize);
                let m = jj * nx + ii;
                let edge = if d == 0 || d == 2 { n } else { m };
                if self.used[axis][edge] != 0 {
                    continue;
                }
                if self.edge_blocked[axis][edge] != 0 && !own_edges.contains(&(axis, edge)) {
                    continue;
                }
                if m != t && (self.blocked[m] == 1 || self.hard[m] != 0) {
                    continue;
                }
                let ng =
                    g + cost + (self.xs[ii] - self.xs[i]).abs() + (self.ys[jj] - self.ys[j]).abs();
                let ms = m * 5 + d;
                if ng < best[ms] {
                    best[ms] = ng;
                    prev[ms] = state;
                    heap.push(ng + h(self, m), ms, ng);
                }
            }
        }
        for n in freed {
            self.blocked[n] = 1;
        }
        let mut path = Vec::new();
        let mut at = goal?;
        loop {
            path.push(at / 5);
            if prev[at] == usize::MAX {
                break;
            }
            at = prev[at];
        }
        path.reverse();
        Some(path)
    }
    fn crossings_of(&self, path: &[usize]) -> usize {
        let mut c = 0;
        for q in 1..path.len().saturating_sub(1) {
            let (a, n, b) = (path[q - 1], path[q], path[q + 1]);
            let horizontal = self.y(a) == self.y(n);
            if (self.y(a) == self.y(b) || self.x(a) == self.x(b))
                && self.occ[usize::from(horizontal)][n] != 0
            {
                c += 1;
            }
        }
        c
    }
    fn mark(&mut self, k: usize, path: &[usize], sign: i32) {
        let id = sign * (k as i32 + 1);
        for q in 1..path.len().saturating_sub(1) {
            let (a, n, b) = (path[q - 1], path[q], path[q + 1]);
            let straight_h = self.y(a) == self.y(n) && self.y(b) == self.y(n);
            let straight_v = self.x(a) == self.x(n) && self.x(b) == self.x(n);
            if straight_h {
                self.occ[0][n] += id;
            } else if straight_v {
                self.occ[1][n] += id;
            } else {
                self.hard[n] += id;
            }
        }
        for q in 1..path.len() {
            let (a, b) = (path[q - 1], path[q]);
            let axis = usize::from(self.y(a) != self.y(b));
            self.used[axis][a.min(b)] += sign;
        }
    }
    fn length_of(&self, path: &[usize]) -> f64 {
        let mut l = 0.0;
        for q in 1..path.len() {
            l += (self.x(path[q]) - self.x(path[q - 1])).abs()
                + (self.y(path[q]) - self.y(path[q - 1])).abs();
        }
        l
    }
}
fn count_cross(a: &[usize], b: &[usize]) -> usize {
    if a.len() < 3 || b.len() < 3 {
        return 0;
    }
    let set: HashSet<usize> = b[1..b.len() - 1].iter().copied().collect();
    a[1..a.len() - 1].iter().filter(|n| set.contains(n)).count()
}

struct Run {
    routes: Vec<Vec<usize>>,
    crossings: usize,
    score: f64,
}
/// Routes every wire in `order` (changed while a wire that finds no path is moved to the front); the wire that still
/// finds none is the error.
fn run_order(
    lattice: &mut Lattice,
    order: &mut Vec<usize>,
    wires: usize,
    passes: f64,
) -> Result<Run, usize> {
    for list in lattice.occ.iter_mut().chain(lattice.used.iter_mut()) {
        list.fill(0);
    }
    lattice.hard.fill(0);
    lattice.reserve();
    let mut routes: Vec<Option<Vec<usize>>> = vec![None; wires];
    // A wire that finds no path is moved to the front and the whole set is routed again.
    let mut attempt = 0;
    loop {
        let mut failed = None;
        for k in order.iter().copied() {
            match lattice.search(k) {
                Some(path) => {
                    lattice.mark(k, &path, 1);
                    routes[k] = Some(path);
                }
                None => {
                    failed = Some(k);
                    break;
                }
            }
        }
        let Some(failed) = failed else { break };
        for k in order.iter().copied() {
            if let Some(path) = routes[k].take() {
                lattice.mark(k, &path, -1);
            }
        }
        if attempt >= wires.min(8) {
            return Err(failed);
        }
        if let Some(at) = order.iter().position(|k| *k == failed) {
            order.remove(at);
        }
        order.insert(0, failed);
        attempt += 1;
    }
    let mut routes: Vec<Vec<usize>> = routes.into_iter().map(Option::unwrap_or_default).collect();
    // Rip up wires that cross others and route them again against the rest.
    let mut pass = 0.0;
    while pass < passes {
        let mut improved = false;
        for k in order.iter().copied() {
            let others: usize = (0..routes.len())
                .filter(|q| *q != k)
                .map(|q| count_cross(&routes[q], &routes[k]))
                .sum();
            if others == 0 {
                continue;
            }
            let current = std::mem::take(&mut routes[k]);
            lattice.mark(k, &current, -1);
            let path = lattice.search(k);
            let before = lattice.length_of(&current) + others as f64 * CROSS;
            let after = path.as_ref().map_or(f64::INFINITY, |p| {
                lattice.length_of(p) + lattice.crossings_of(p) as f64 * CROSS
            });
            routes[k] = match path {
                Some(path) if after < before - 1.0 => {
                    improved = true;
                    path
                }
                _ => current,
            };
            let chosen = std::mem::take(&mut routes[k]);
            lattice.mark(k, &chosen, 1);
            routes[k] = chosen;
        }
        if !improved {
            break;
        }
        pass += 1.0;
    }
    let mut crossings = 0;
    for a in 0..routes.len() {
        for b in a + 1..routes.len() {
            crossings += count_cross(&routes[a], &routes[b]);
        }
    }
    let mut length = 0.0;
    for path in &routes {
        length += lattice.length_of(path);
    }
    Ok(Run {
        score: crossings as f64 * CROSS + length,
        routes,
        crossings,
    })
}

/// Routes wires between `ends` (the two ends of each). `fixed` are the ends of the wires that stay as they are,
/// `pins` the header pins, `leads` the part terminals, `bodies` part body boxes as (left, right, top, bottom).
pub fn route_wires(
    ends: &[(Point, Point)],
    fixed: &[Point],
    pins: &[Point],
    leads: &[Point],
    bodies: &[(f64, f64, f64, f64)],
    origin: Point,
    passes: f64,
) -> Result<Routed, String> {
    let flat_ends: Vec<Point> = ends.iter().flat_map(|(a, b)| [*a, *b]).collect();
    let pts: Vec<Point> = flat_ends.iter().chain(fixed).copied().collect();
    let boxes: Vec<(f64, f64, f64, f64)> = bodies
        .iter()
        .map(|b| (b.0 - 3.0, b.1 + 3.0, b.2 - 3.0, b.3 + 3.0))
        .collect();
    let all: Vec<Point> = pts
        .iter()
        .copied()
        .chain(boxes.iter().flat_map(|b| [(b.0, b.2), (b.1, b.3)]))
        .collect();
    let (min_x, max_x) = (
        least(all.iter().map(|p| p.0)) - 70.0,
        most(all.iter().map(|p| p.0)) + 70.0,
    );
    let (min_y, max_y) = (
        least(all.iter().map(|p| p.1)) - 70.0,
        most(all.iter().map(|p| p.1)) + 70.0,
    );
    let along = |pick: fn(&Point) -> f64, origin: f64, min: f64, max: f64| {
        let values: Vec<f64> = pts
            .iter()
            .map(pick)
            .chain(gap_lanes(pins.iter().map(pick)))
            .collect();
        lines(&values, origin, min, max)
    };
    let xs = along(|p| p.0, origin.0, min_x, max_x);
    let ys = along(|p| p.1, origin.1, min_y, max_y);
    let (nx, ny) = (xs.len(), ys.len());
    let count = nx * ny;
    // Static obstacles: bodies, and the neighbourhood of every pin, lead and fixed wire end.
    let mut blocked = vec![0u8; count];
    let mut edge_blocked = [vec![0u8; count], vec![0u8; count]];
    for b in &boxes {
        let (i0, i1) = (lower_bound(&xs, b.0), lower_bound(&xs, b.1));
        let (j0, j1) = (lower_bound(&ys, b.2), lower_bound(&ys, b.3));
        for j in j0..j1 {
            for i in i0..i1 {
                if xs[i] > b.0 && ys[j] > b.2 {
                    blocked[j * nx + i] = 1;
                }
            }
        }
    }
    // Each foreign point blocks its surroundings except for wires that end exactly there.
    let mut zones: HashMap<(u64, u64), Zone> = HashMap::new();
    for p in pins.iter().chain(leads).chain(fixed).chain(&flat_ends) {
        let key = (bits(round(p.0)), bits(round(p.1)));
        if zones.contains_key(&key) {
            continue;
        }
        let mut zone = Zone::default();
        if nx > 0 && ny > 0 {
            let i0 = lower_bound(&xs, p.0 - 12.0).saturating_sub(1);
            let i1 = (nx - 1).min(lower_bound(&xs, p.0 + 12.0));
            let j0 = lower_bound(&ys, p.1 - 12.0).saturating_sub(1);
            let j1 = (ny - 1).min(lower_bound(&ys, p.1 + 12.0));
            for j in j0..=j1 {
                for i in i0..=i1 {
                    let (n, q) = (j * nx + i, (xs[i], ys[j]));
                    if hypot_fast(q.0 - p.0, q.1 - p.1) < CLEAR + 1.0 {
                        zone.nodes.push(n);
                    }
                    if i + 1 < nx && segment_distance(*p, q, (xs[i + 1], ys[j])) < CLEAR {
                        zone.edges.push((0, n));
                    }
                    if j + 1 < ny && segment_distance(*p, q, (xs[i], ys[j + 1])) < CLEAR {
                        zone.edges.push((1, n));
                    }
                }
            }
        }
        zones.insert(key, zone);
    }
    for zone in zones.values() {
        for n in &zone.nodes {
            blocked[*n] = 1;
        }
        for (axis, n) in &zone.edges {
            edge_blocked[*axis][*n] = 1;
        }
    }
    let node_of = |p: &Point| {
        let i = xs.iter().position(|v| *v == round(p.0))?;
        let j = ys.iter().position(|v| *v == round(p.1))?;
        Some(j * nx + i)
    };
    let terminals: Option<Vec<(usize, usize)>> = ends
        .iter()
        .map(|(a, b)| Some((node_of(a)?, node_of(b)?)))
        .collect();
    let Some(terminals) = terminals else {
        return Err("배선 격자를 만들지 못했습니다.".to_string());
    };
    let mut lattice = Lattice {
        nx,
        ny,
        blocked,
        edge_blocked,
        zones,
        terminals,
        // Dynamic occupancy from routed wires.
        occ: [vec![0; count], vec![0; count]],
        hard: vec![0; count],
        used: [vec![0; count], vec![0; count]],
        xs,
        ys,
    };
    let dist = |k: usize| (ends[k].0 .0 - ends[k].1 .0).abs() + (ends[k].0 .1 - ends[k].1 .1).abs();
    let top = |k: usize| {
        let (a, b) = (ends[k].0 .1, ends[k].1 .1);
        // Math.min(a, b)
        if a.is_nan() || b.is_nan() {
            f64::NAN
        } else if b < a {
            b
        } else {
            a
        }
    };
    let by = |key: &dyn Fn(usize) -> f64, descending: bool| {
        let mut order: Vec<usize> = (0..ends.len()).collect();
        order.sort_by(|a, b| {
            let (a, b) = if descending { (*b, *a) } else { (*a, *b) };
            (key(a) - key(b))
                .partial_cmp(&0.0)
                .unwrap_or(Ordering::Equal)
        });
        order
    };
    let orders = [by(&dist, false), by(&top, false), by(&dist, true)];
    let (mut best, mut failure): (Option<Run>, usize) = (None, 0);
    for mut order in orders {
        match run_order(&mut lattice, &mut order, ends.len(), passes) {
            Err(failed) => failure = failed,
            Ok(run) => {
                let clean = run.crossings == 0;
                if best.as_ref().is_none_or(|b| run.score < b.score) {
                    best = Some(run);
                }
                if clean {
                    break;
                }
            }
        }
    }
    let Some(best) = best else {
        return Ok(Routed::Failed(failure));
    };
    let points = best
        .routes
        .iter()
        .map(|path| {
            let mut bends = Vec::new();
            for q in 1..path.len().saturating_sub(1) {
                let (a, n, b) = (path[q - 1], path[q], path[q + 1]);
                let straight_h = lattice.y(a) == lattice.y(n) && lattice.y(n) == lattice.y(b);
                let straight_v = lattice.x(a) == lattice.x(n) && lattice.x(n) == lattice.x(b);
                if !(straight_h || straight_v) {
                    bends.push(lattice.x(n));
                    bends.push(lattice.y(n));
                }
            }
            bends
        })
        .collect();
    Ok(Routed::Done(points, best.crossings))
}

/// The answer as the JavaScript side reads it: `{points, crossings}` or `{failed}`.
pub fn answer(routed: Routed) -> Value {
    match routed {
        Routed::Done(points, crossings) => json!({"points": points, "crossings": crossings}),
        Routed::Failed(k) => json!({"failed": k}),
    }
}
fn numbers(v: Option<&Value>) -> Vec<f64> {
    v.and_then(Value::as_array)
        .map(|list| list.iter().map(|x| to_num(Some(x))).collect())
        .unwrap_or_default()
}
fn pairs(v: Option<&Value>) -> Vec<Point> {
    numbers(v).chunks_exact(2).map(|c| (c[0], c[1])).collect()
}

/// One of this module's functions by name, with its arguments in order (`src/rust-core.js` `rustExact`).
/// `route_wires(ends, fixed, pins, leads, bodies, origin x, origin y, passes)`: every list is flat numbers — ends as
/// ax, ay, bx, by for each wire, bodies as left, right, top, bottom — and the answer is `{points, crossings}` (the bends
/// of each wire as x, y pairs) or `{failed}` (the place of the wire that found no path).
pub fn call(name: &str, args: &[Value]) -> Option<Result<Value, String>> {
    if name != "route_wires" {
        return None;
    }
    let ends: Vec<(Point, Point)> = numbers(args.first())
        .chunks_exact(4)
        .map(|c| ((c[0], c[1]), (c[2], c[3])))
        .collect();
    let bodies: Vec<(f64, f64, f64, f64)> = numbers(args.get(4))
        .chunks_exact(4)
        .map(|c| (c[0], c[1], c[2], c[3]))
        .collect();
    Some(
        route_wires(
            &ends,
            &pairs(args.get(1)),
            &pairs(args.get(2)),
            &pairs(args.get(3)),
            &bodies,
            (to_num(args.get(5)), to_num(args.get(6))),
            to_num(args.get(7)),
        )
        .map(answer),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn done(routed: Result<Routed, String>) -> (Vec<Vec<f64>>, usize) {
        match routed {
            Ok(Routed::Done(points, crossings)) => (points, crossings),
            _ => panic!("no route"),
        }
    }

    #[test]
    fn lattice_lines() {
        assert_eq!(round(1.005), 1.0);
        assert_eq!(round(2.345), 2.35);
        assert_eq!(
            sorted_unique([3.0, 1.0, 3.0, -0.0, 0.0]),
            vec![-0.0, 1.0, 3.0]
        );
        // Lanes 7 apart from the origin, left out within 3 of an endpoint coordinate.
        assert_eq!(
            lines(&[10.0], 0.0, 0.0, 28.0),
            vec![0.0, 7.0, 10.0, 14.0, 21.0, 28.0]
        );
        assert_eq!(gap_lanes([0.0, 10.0, 12.0, 60.0]), vec![5.0]);
    }

    #[test]
    fn straight_and_bent_wires() {
        // Two ends on one line: no bends.
        let (points, crossings) = done(route_wires(
            &[((0.0, 0.0), (70.0, 0.0))],
            &[],
            &[],
            &[],
            &[],
            (0.0, 0.0),
            2.0,
        ));
        assert_eq!((points, crossings), (vec![vec![]], 0));
        // A body between the ends: the wire goes around it, bending an even number of times at right angles.
        let (points, _) = done(route_wires(
            &[((0.0, 0.0), (70.0, 0.0))],
            &[],
            &[],
            &[],
            &[(28.0, 42.0, -14.0, 14.0)],
            (0.0, 0.0),
            2.0,
        ));
        let bends = &points[0];
        assert!(bends.len() >= 4 && bends.len() % 4 == 0, "{bends:?}");
        assert!(bends
            .chunks(2)
            .all(|p| !(p[0] > 25.0 && p[0] < 45.0 && p[1] > -17.0 && p[1] < 17.0)));
    }

    #[test]
    fn a_wire_never_ends_on_another_wires_socket() {
        // The second wire's end lies between the first wire's ends: the first goes around it.
        let (points, crossings) = done(route_wires(
            &[((0.0, 0.0), (70.0, 0.0)), ((35.0, 0.0), (35.0, 70.0))],
            &[],
            &[],
            &[],
            &[],
            (0.0, 0.0),
            2.0,
        ));
        assert_eq!(crossings, 0);
        assert!(!points[0].is_empty());
        assert!(points[1].is_empty());
    }

    #[test]
    fn no_path_names_the_wire() {
        // The end is walled in by a body on every side.
        let routed = route_wires(
            &[((0.0, 0.0), (140.0, 0.0))],
            &[],
            &[],
            &[],
            &[(100.0, 180.0, -40.0, 40.0)],
            (0.0, 0.0),
            2.0,
        );
        assert!(matches!(routed, Ok(Routed::Failed(0))));
        let answer = call(
            "route_wires",
            &[
                json!([0, 0, 70, 0]),
                json!([]),
                json!([]),
                json!([]),
                json!([]),
                json!(0),
                json!(0),
                json!(2),
            ],
        );
        assert_eq!(answer, Some(Ok(json!({"points": [[]], "crossings": 0}))));
    }
}
