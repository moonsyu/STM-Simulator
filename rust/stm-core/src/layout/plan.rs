//! The plan of a complete example. Its netlist is rebuilt on a breadboard so that series parts sit in line with the
//! lead they serve, supplies come from the nearest header pin (a rail only when several strips share a supply), each
//! net gets one colour, and wires are routed on nested orthogonal paths by the lattice router. No plan when the circuit
//! cannot be laid out this way; the caller then keeps the general arranger.

use super::*;
use crate::parts::{fixed_lead_span, terminal_keys, terminal_label};
use std::collections::{HashMap, HashSet};

const SERIES_TYPES: [&str; 6] = [
    "resistor",
    "ref_resistor_axial_2",
    "diode",
    "ref_diode_axial_2",
    "capacitor",
    "ref_capacitor_ceramic_2",
];
fn is_series(kind: &str) -> bool {
    SERIES_TYPES.contains(&kind)
}
type Point = (f64, f64);
fn manhattan(a: Point, b: Point) -> f64 {
    (a.0 - b.0).abs() + (a.1 - b.1).abs()
}
/// `Math.round`.
fn round(v: f64) -> i64 {
    (v + 0.5).floor() as i64
}

struct Terminal {
    part: usize,
    key: String,
    id: String,
}
#[derive(Default)]
struct Net {
    terms: Vec<Terminal>,
    signals: Vec<String>,
}
impl Net {
    fn signal(&mut self, name: &str) {
        if !self.signals.iter().any(|s| s == name) {
            self.signals.push(name.to_string());
        }
    }
    fn only_supplies(&self) -> bool {
        self.signals.iter().all(|s| is_supply(s))
    }
}
struct Pin {
    id: String,
    signal: String,
    at: Point,
}
struct Strip {
    bus: String,
    holes: Vec<usize>,
    net: Option<usize>,
    rail: bool,
}
/// A part that sits in line with a lead of its host: a resistor of an LED.
#[derive(Clone)]
struct Series {
    part: usize,
    inner: String,
    outer: String,
    host: (usize, String, String),
}
struct Body {
    foot: Area,
    solid: Area,
}
/// A place for a part: where it stands and the hole of each lead.
#[derive(Clone)]
struct Place {
    cost: f64,
    foot: Area,
    solid: Area,
    cover: Vec<usize>,
    x: f64,
    y: f64,
    rotation: f64,
    span: Option<f64>,
    map: Vec<(String, usize)>,
}
/// What a commit changed, to take it back.
struct Undo {
    part: usize,
    saved: Value,
    holes: Vec<(String, String)>,
    used: Vec<usize>,
    covered: Vec<usize>,
    strips: Vec<usize>,
}
struct Plan {
    parts: Vec<Value>,
    nets: Vec<Net>,
    /// The nets with an end to join; the rest are single leads that own their strip.
    real: usize,
    net_of: HashMap<String, usize>,
    pins: Vec<Pin>,
    targets: Vec<Vec<Point>>,
    holes: Vec<Hole>,
    strip_of: Vec<usize>,
    strips: Vec<Strip>,
    /// The terminal holes in order, and by their place in half units.
    sockets: Vec<usize>,
    socket_at: HashMap<(i64, i64), usize>,
    socket_cells: HashMap<(i64, i64), Vec<usize>>,
    cells: HashMap<(i64, i64), Vec<usize>>,
    used: Vec<bool>,
    covered: Vec<bool>,
    lead_at: Vec<bool>,
    bodies: Vec<Body>,
    done: HashSet<usize>,
    series: Vec<Series>,
    board: Area,
    mcu: Area,
    /// The package and footprint of each part, as they were at its first place.
    local: HashMap<usize, (Area, Area)>,
}
fn cell(p: Point) -> (i64, i64) {
    ((p.0 / 14.0).floor() as i64, (p.1 / 14.0).floor() as i64)
}
fn half_units(p: Point) -> (i64, i64) {
    (round(p.0 * 2.0), round(p.1 * 2.0))
}

/// Netlist of the example: board-pin signals and part terminals per electrical net.
fn example_nets(c: &Circuit, parts: &[Value], pins: &[Pin]) -> R<Vec<Net>> {
    let mut uf = c.nets()?;
    let mut nets: Vec<Net> = Vec::new();
    let mut of: HashMap<usize, usize> = HashMap::new();
    let mut net = |nets: &mut Vec<Net>, root: usize| {
        *of.entry(root).or_insert_with(|| {
            nets.push(Net::default());
            nets.len() - 1
        })
    };
    let mut known: HashSet<usize> = HashSet::new();
    for (part, p) in parts.iter().enumerate() {
        for key in terminal_keys(p) {
            let id = end_name(p, &key);
            let root = uf.find(&id);
            known.insert(root);
            let n = net(&mut nets, root);
            nets[n].terms.push(Terminal { part, key, id });
        }
    }
    for pin in pins.iter().filter(|p| p.signal != "NC") {
        let root = uf.find(&pin.id);
        if known.contains(&root) {
            let n = net(&mut nets, root);
            nets[n].signal(plain(&pin.signal));
        }
    }
    // Pins wired only to each other (timer loopback) still form a net.
    for w in &c.wires {
        let [a, b] = ends_of(w).map(|id| pins.iter().find(|p| p.id == id));
        if let (Some(a), Some(b)) = (a, b) {
            let n = net(&mut nets, uf.find(&a.id));
            nets[n].signal(plain(&a.signal));
            nets[n].signal(plain(&b.signal));
        }
    }
    nets.retain(|n| n.terms.len() + n.signals.len() > 1 || n.signals.len() > 1);
    Ok(nets)
}

impl Plan {
    fn term(&self, part: usize, key: &str) -> String {
        end_name(&self.parts[part], key)
    }
    fn net(&self, part: usize, key: &str) -> usize {
        self.net_of[&self.term(part, key)]
    }
    fn pins_of<'a>(&'a self, signal: &'a str) -> impl Iterator<Item = &'a Pin> {
        self.pins.iter().filter(move |p| plain(&p.signal) == signal)
    }
    fn series_of(&self, part: usize) -> Option<&Series> {
        self.series.iter().find(|s| s.part == part)
    }
    fn covered_by(&self, b: &Area) -> Vec<usize> {
        let (low, high) = (
            cell((b.left - 2.0, b.top - 2.0)),
            cell((b.right + 2.0, b.bottom + 2.0)),
        );
        let mut out = Vec::new();
        for i in low.0..=high.0 {
            for j in low.1..=high.1 {
                for h in self.cells.get(&(i, j)).into_iter().flatten() {
                    let hole = &self.holes[*h];
                    if b.holds(hole.x, hole.y, 2.0) {
                        out.push(*h);
                    }
                }
            }
        }
        out
    }
    /// The free holes of a strip, with a part standing on `leads` and over `cover`.
    fn free<'a>(
        &'a self,
        strip: usize,
        leads: &'a [usize],
        cover: &'a [usize],
    ) -> impl Iterator<Item = usize> + 'a {
        self.strips[strip].holes.iter().copied().filter(move |h| {
            !self.used[*h] && !self.covered[*h] && !leads.contains(h) && !cover.contains(h)
        })
    }
    /// How far a lead on `strip` is from what its net wants to reach: header pins of its signals or strips of placed
    /// partners.
    fn lead_cost(
        &self,
        net: usize,
        strip: usize,
        leads: &[usize],
        cover: &[usize],
        foot: &Area,
        lead: &str,
    ) -> f64 {
        if self.strips[strip].net == Some(net) {
            return -260.0;
        }
        let via = self
            .series
            .iter()
            .find(|x| x.host.2 == lead && !self.done.contains(&x.part));
        let net = via.map_or(net, |x| self.net(x.part, &x.outer));
        let free: Vec<Point> = self
            .free(strip, leads, cover)
            .map(|h| self.holes[h].at())
            .collect();
        if free.is_empty() {
            return 0.0;
        }
        let mut targets: Vec<Point> = self.targets.get(net).cloned().unwrap_or_default();
        for (i, s) in self.strips.iter().enumerate() {
            if s.net == Some(net) {
                targets.extend(self.free(i, leads, cover).map(|h| self.holes[h].at()));
            }
        }
        if targets.is_empty() {
            return 0.0;
        }
        let mut best = f64::INFINITY;
        for h in &free {
            for t in &targets {
                let mut c = manhattan(*h, *t);
                if c >= best {
                    continue;
                }
                // A body between the socket and its target forces a detour.
                let blocks = |b: &Area| {
                    h.1 > b.top
                        && h.1 < b.bottom
                        && ((t.0 < h.0 && b.right <= h.0 && b.right > t.0)
                            || (t.0 > h.0 && b.left >= h.0 && b.left < t.0))
                };
                if self.bodies.iter().any(|b| blocks(&b.foot)) || blocks(foot) {
                    c += 160.0;
                }
                best = best.min(c);
            }
        }
        best
    }
    fn boxes(&mut self, part: usize, placed: &Value) -> (Area, Area) {
        let (package, foot) = *self
            .local
            .entry(part)
            .or_insert_with(|| (body(placed, true), body(placed, false)));
        (
            wires::turned(placed, &package),
            wires::turned(placed, &foot),
        )
    }
    /// What a place of a part costs, or none when it cannot stand there.
    fn evaluate(&mut self, part: usize, placed: &Value, map: &[(String, usize)]) -> Option<Place> {
        let (package, foot) = self.boxes(part, placed);
        let b = self.board;
        if !foot.meets(&b, 0.0)
            && !b.holds(
                (foot.left + foot.right) / 2.0,
                (foot.top + foot.bottom) / 2.0,
                0.0,
            )
        {
            return None;
        }
        if foot.left < b.left - 40.0
            || foot.right > b.right + 40.0
            || foot.top < b.top - 40.0
            || foot.bottom > b.bottom + 40.0
        {
            return None;
        }
        // Two-lead off-board parts (battery holder, DC motor) lie beside the breadboard on their wires, so only their
        // footprint has to stay clear; every other package keeps its real (datasheet) outline clear of the others.
        let own = kind(placed);
        let family = crate::catalog::entry(own).map_or(own, |v| text(v, "family"));
        let beside = terminal_keys(placed).len() == 2 && matches!(family, "dc_supply" | "dc_motor");
        let solid = if beside { foot } else { package };
        if solid.meets(&self.mcu, 6.0) || self.bodies.iter().any(|b| solid.meets(&b.solid, 3.0)) {
            return None;
        }
        // A package may sit over its own leads (a tactile switch, a module on its header); every other hole under its
        // footprint is covered.
        let leads: Vec<usize> = map.iter().map(|(_, h)| *h).collect();
        let mut cover = self.covered_by(&foot);
        cover.retain(|h| !leads.contains(h));
        if cover.iter().any(|h| self.used[*h]) {
            return None;
        }
        let mut nets: Vec<(usize, usize)> = Vec::new();
        for (key, h) in map {
            if self.used[*h] || self.covered[*h] {
                return None;
            }
            let (n, strip) = (self.net(part, key), self.strip_of[*h]);
            if self.strips[strip].net.is_some_and(|own| own != n) {
                return None;
            }
            match nets.iter().find(|(s, _)| *s == strip) {
                Some((_, other)) if *other != n => return None,
                Some(_) => {}
                None => nets.push((strip, n)),
            }
        }
        // Every strip in use keeps a free socket for its jumper.
        let mut affected: Vec<usize> = nets.iter().map(|(s, _)| *s).collect();
        for h in &cover {
            if !affected.contains(&self.strip_of[*h]) {
                affected.push(self.strip_of[*h]);
            }
        }
        for strip in affected {
            let s = &self.strips[strip];
            let net = s
                .net
                .or_else(|| nets.iter().find(|(own, _)| *own == strip).map(|(_, n)| *n));
            let Some(net) = net.filter(|_| !s.rail) else {
                continue;
            };
            let n = &self.nets[net];
            // Sockets this strip still needs: one for the header wire, one to join leads elsewhere.
            let here = s
                .holes
                .iter()
                .filter(|h| self.lead_at[**h] || leads.contains(h))
                .count();
            let elsewhere = usize::from(n.terms.len() > here);
            let need = if n.signals.is_empty() {
                elsewhere
            } else if n.only_supplies() {
                1
            } else {
                1 + elsewhere
            };
            if self.free(strip, &leads, &cover).count() < need {
                return None;
            }
        }
        let mut cost = 0.0;
        for (key, h) in map {
            let lead = self.term(part, key);
            cost += self.lead_cost(
                self.net(part, key),
                self.strip_of[*h],
                &leads,
                &cover,
                &foot,
                &lead,
            );
        }
        // Keep the order of signal leads in the order of the header pins they use.
        let signal: Vec<(f64, f64)> = map
            .iter()
            .filter_map(|(key, h)| {
                let n = self.net(part, key);
                let targets = self.targets.get(n).filter(|t| !t.is_empty())?;
                if self.nets[n].only_supplies() {
                    return None;
                }
                Some((self.holes[*h].y, least(targets.iter().map(|t| t.1))))
            })
            .collect();
        for (i, a) in signal.iter().enumerate() {
            for b in &signal[i + 1..] {
                if (a.0 - b.0) * (a.1 - b.1) < 0.0 {
                    cost += 40.0;
                }
            }
        }
        cost += cover.len() as f64 * 0.5;
        Some(Place {
            cost,
            foot,
            solid,
            cover,
            x: num(placed, "x"),
            y: num(placed, "y"),
            rotation: num(placed, "rotation"),
            span: placed
                .get("span")
                .filter(|v| !v.is_null())
                .map(|v| to_num(Some(v))),
            map: map.to_vec(),
        })
    }
    fn is_two_pin(&self, part: usize) -> bool {
        crate::place::two_pin_keys(kind(&self.parts[part])).is_some()
    }
    fn candidates(&mut self, part: usize) -> R<Vec<Place>> {
        if self.is_two_pin(part) {
            self.two_lead_places(part)
        } else {
            Ok(self.module_places(part))
        }
    }
    fn two_lead_places(&mut self, part: usize) -> R<Vec<Place>> {
        let p = self.parts[part].clone();
        let keys = terminal_keys(&p);
        let mut flat = p.clone();
        flat["rotation"] = json!(0);
        let own = body(&flat, true);
        let length = own.right - own.left;
        let fixed = fixed_lead_span(kind(&p)).map(f64::from);
        let span = p
            .get("span")
            .filter(|v| truthy(v))
            .map_or(70.0, |v| to_num(Some(v)));
        let shortest = fixed.unwrap_or(length + 6.0);
        let longest = fixed.unwrap_or_else(|| (shortest + 28.0).max((span + 42.0).min(112.0)));
        let series = self.series_of(part).cloned();
        let firsts: Vec<usize> = match &series {
            Some(s) => {
                let hole = mounted(&self.parts[s.host.0])
                    .into_iter()
                    .find(|(k, _)| *k == s.host.1)
                    .and_then(|(_, id)| self.holes.iter().position(|h| h.id == id))
                    .ok_or(BROKEN)?;
                self.free(self.strip_of[hole], &[], &[]).collect()
            }
            None => self
                .sockets
                .iter()
                .copied()
                .filter(|h| !self.used[*h] && !self.covered[*h])
                .collect(),
        };
        let sockets = self.sockets.clone();
        let mut out_places = Vec::new();
        let mut placed = p;
        for h1 in firsts {
            for h2 in &sockets {
                if h1 == *h2 || self.strip_of[h1] == self.strip_of[*h2] {
                    continue;
                }
                let (a, b) = (self.holes[h1].at(), self.holes[*h2].at());
                let (dx, dy) = (b.0 - a.0, b.1 - a.1);
                if dx.abs() > 0.5 && dy.abs() > 0.5 {
                    continue;
                }
                let span = crate::jsmath::hypot_fast(dx, dy);
                if span < shortest || span > longest {
                    continue;
                }
                let swap = series.as_ref().is_some_and(|s| s.inner != keys[0]);
                let (first, second) = if swap { (*h2, h1) } else { (h1, *h2) };
                let (a, b) = (self.holes[first].at(), self.holes[second].at());
                placed["x"] = json!((a.0 + b.0) / 2.0);
                placed["y"] = json!((a.1 + b.1) / 2.0);
                placed["rotation"] = json!(
                    (crate::jsmath::atan2(b.1 - a.1, b.0 - a.0) * 180.0 / std::f64::consts::PI
                        + 360.0)
                        % 360.0
                );
                placed["span"] = json!(span);
                let map = [(keys[0].clone(), first), (keys[1].clone(), second)];
                if let Some(mut place) = self.evaluate(part, &placed, &map) {
                    place.cost += span * 0.15;
                    out_places.push(place);
                }
            }
        }
        Ok(out_places)
    }
    fn module_places(&mut self, part: usize) -> Vec<Place> {
        let p = self.parts[part].clone();
        let sockets = self.sockets.clone();
        let mut out_places = Vec::new();
        for bend in [0.0, 22.0] {
            let mut offsets: Vec<Point> = vec![(0.0, 0.0)];
            if bend > 0.0 {
                offsets = [-21.0, -14.0, -7.0, 7.0, 14.0, 21.0]
                    .iter()
                    .flat_map(|v| [(*v, 0.0), (0.0, *v)])
                    .collect();
            }
            for rotation in [0.0, 90.0, 180.0, 270.0] {
                let mut placed = p.clone();
                placed["x"] = json!(0);
                placed["y"] = json!(0);
                placed["rotation"] = json!(rotation);
                let terms = nominal(&placed);
                let nets: Vec<usize> = terms.iter().map(|t| self.net(part, &t.0)).collect();
                let mut seen: HashSet<(i64, i64)> = HashSet::new();
                for anchor in &sockets {
                    for (ox, oy) in &offsets {
                        let at = self.holes[*anchor].at();
                        let (x, y) = (at.0 + ox - terms[0].1, at.1 + oy - terms[0].2);
                        if !seen.insert((round(x), round(y))) {
                            continue;
                        }
                        let Some((map, bent)) = self.sockets_for(&terms, &nets, (x, y), bend)
                        else {
                            continue;
                        };
                        placed["x"] = json!(x);
                        placed["y"] = json!(y);
                        if let Some(mut place) = self.evaluate(part, &placed, &map) {
                            let turned = f64::from(rotation != num(&p, "rotation"));
                            place.cost = place.cost + bent * 4.0 + turned;
                            out_places.push(place);
                        }
                    }
                }
            }
            if !out_places.is_empty() {
                break;
            }
        }
        out_places
    }
    /// The hole of each terminal of a module that stands at `at`, its leads bent by up to `bend`.
    fn sockets_for(
        &self,
        terms: &[(String, f64, f64)],
        nets: &[usize],
        at: Point,
        bend: f64,
    ) -> Option<(Vec<(String, usize)>, f64)> {
        let mut map: Vec<(String, usize)> = Vec::with_capacity(terms.len());
        let mut buses: Vec<(usize, usize)> = Vec::new();
        let mut bent = 0.0;
        for (t, n) in terms.iter().zip(nets) {
            let q = (at.0 + t.1, at.1 + t.2);
            let fits = |h: usize| {
                !map.iter().any(|(_, taken)| *taken == h)
                    && buses
                        .iter()
                        .find(|(s, _)| *s == self.strip_of[h])
                        .is_none_or(|(_, own)| own == n)
            };
            let mut hole = self
                .socket_at
                .get(&half_units(q))
                .copied()
                .filter(|h| fits(*h));
            if hole.is_none() && bend > 0.0 {
                let mut nearest = bend + 0.01;
                let (cx, cy) = cell(q);
                let n = (bend / 14.0).ceil() as i64;
                for i in -n..=n {
                    for j in -n..=n {
                        for h in self
                            .socket_cells
                            .get(&(cx + i, cy + j))
                            .into_iter()
                            .flatten()
                        {
                            let d = gap(self.holes[*h].at(), q);
                            if d < nearest - 0.01 && fits(*h) {
                                nearest = d;
                                hole = Some(*h);
                            }
                        }
                    }
                }
                if hole.is_some() {
                    bent += nearest;
                }
            }
            let hole = hole?;
            if !buses.iter().any(|(s, _)| *s == self.strip_of[hole]) {
                buses.push((self.strip_of[hole], *n));
            }
            map.push((t.0.clone(), hole));
        }
        Some((map, bent))
    }
    fn commit(&mut self, part: usize, place: &Place) -> Undo {
        let p = &self.parts[part];
        let mut undo = Undo {
            part,
            saved: json!({"x": p["x"], "y": p["y"], "rotation": p["rotation"], "span": p.get("span")}),
            holes: mounted(p),
            used: Vec::new(),
            covered: Vec::new(),
            strips: Vec::new(),
        };
        let two_pin = self.is_two_pin(part);
        let holes: Vec<(String, String)> = place
            .map
            .iter()
            .map(|(k, h)| (k.clone(), self.holes[*h].id.clone()))
            .collect();
        let p = &mut self.parts[part];
        p["x"] = out(place.x);
        p["y"] = out(place.y);
        p["rotation"] = out(place.rotation);
        if two_pin {
            p["span"] = out(place.span.unwrap_or(f64::NAN));
        }
        attach(p, holes);
        for (key, h) in &place.map {
            if !self.used[*h] {
                self.used[*h] = true;
                self.lead_at[*h] = true;
                undo.used.push(*h);
            }
            let n = self.net(part, key);
            let strip = &mut self.strips[self.strip_of[*h]];
            if strip.net.is_none() {
                strip.net = Some(n);
                undo.strips.push(self.strip_of[*h]);
            }
        }
        for h in &place.cover {
            if !self.covered[*h] {
                self.covered[*h] = true;
                undo.covered.push(*h);
            }
        }
        self.bodies.push(Body {
            foot: place.foot,
            solid: place.solid,
        });
        self.done.insert(part);
        undo
    }
    fn take_back(&mut self, undo: Undo) {
        for h in undo.used {
            self.used[h] = false;
            self.lead_at[h] = false;
        }
        for h in undo.covered {
            self.covered[h] = false;
        }
        for s in undo.strips {
            self.strips[s].net = None;
        }
        self.bodies.pop();
        self.done.remove(&undo.part);
        let p = &mut self.parts[undo.part];
        for key in ["x", "y", "rotation"] {
            p[key] = undo.saved[key].clone();
        }
        if !undo.saved["span"].is_null() {
            p["span"] = undo.saved["span"].clone();
        }
        attach(p, undo.holes);
    }
    /// The cheapest place of a part, the first of equals.
    fn cheapest(&mut self, part: usize) -> R<Option<Place>> {
        let mut places = self.candidates(part)?;
        places.sort_by(|a, b| by(a.cost - b.cost));
        Ok(places.into_iter().next())
    }

    /// Series parts and their hosts: a two-lead part whose one end reaches a single other lead and no board pin.
    fn find_series(&mut self) {
        for part in 0..self.parts.len() {
            let own = kind(&self.parts[part]).to_string();
            if !self.is_two_pin(part) || !is_series(&own) {
                continue;
            }
            let keys = terminal_keys(&self.parts[part]);
            let has_signals = |plan: &Plan, key: &str| {
                i32::from(!plan.nets[plan.net(part, key)].signals.is_empty())
            };
            let mut options = [(0, 1), (1, 0)];
            options.sort_by_key(|(_, outer)| -has_signals(self, &keys[*outer]));
            for (inner, outer) in options {
                let (ni, no) = (self.net(part, &keys[inner]), self.net(part, &keys[outer]));
                if ni == no {
                    continue;
                }
                let hosts: Vec<&Terminal> = self.nets[ni]
                    .terms
                    .iter()
                    .filter(|t| t.part != part)
                    .collect();
                if hosts.len() != 1
                    || !self.nets[ni].signals.is_empty()
                    || is_series(kind(&self.parts[hosts[0].part]))
                        && self.nets[no].signals.is_empty()
                {
                    continue;
                }
                let host = (hosts[0].part, hosts[0].key.clone(), hosts[0].id.clone());
                if self.series.iter().any(|x| x.host.2 == host.2) {
                    continue;
                }
                self.series.push(Series {
                    part,
                    inner: keys[inner].clone(),
                    outer: keys[outer].clone(),
                    host,
                });
                break;
            }
        }
    }
    /// The parts in the order they are placed: devices by the height of the header pins they use, series parts after
    /// their host.
    fn order(&self, hosted: &HashMap<usize, Vec<Series>>) -> Vec<usize> {
        let height = |part: usize| {
            least(terminal_keys(&self.parts[part]).iter().flat_map(|k| {
                self.nets[self.net(part, k)]
                    .signals
                    .iter()
                    .filter(|s| !is_supply(s))
                    .flat_map(|s| self.pins_of(s).map(|q| q.at.1))
                    .collect::<Vec<_>>()
            }))
        };
        let mut devices: Vec<(usize, f64, usize)> = (0..self.parts.len())
            .filter(|p| self.series_of(*p).is_none())
            .map(|p| (p, height(p), terminal_keys(&self.parts[p]).len()))
            .collect();
        devices.sort_by(|a, b| b.2.cmp(&a.2).then_with(|| by(a.1 - b.1)));
        devices.sort_by(|a, b| by(a.1 - b.1));
        let mut order = Vec::new();
        for (d, _, _) in devices {
            order.push(d);
            order.extend(hosted.get(&d).into_iter().flatten().map(|s| s.part));
        }
        for p in 0..self.parts.len() {
            if !order.contains(&p) {
                order.push(p);
            }
        }
        order
    }
    /// Places every part; false when one has no place.
    fn place_all(&mut self) -> R<bool> {
        let mut hosted: HashMap<usize, Vec<Series>> = HashMap::new();
        for s in &self.series {
            hosted.entry(s.host.0).or_default().push(s.clone());
        }
        let mut order = self.order(&hosted);
        let mut placed: HashSet<usize> = HashSet::new();
        let mut next = 0;
        while next < order.len() {
            let p = order[next];
            next += 1;
            if placed.contains(&p) {
                continue;
            }
            let own = hosted.get(&p).cloned().unwrap_or_default();
            let mut list = self.candidates(p)?;
            list.sort_by(|a, b| by(a.cost - b.cost));
            if list.is_empty() {
                return Ok(false);
            }
            list.truncate(if own.is_empty() { 1 } else { 16 });
            let mut best: Option<(f64, usize)> = None;
            for (i, c) in list.iter().enumerate() {
                if own.is_empty() {
                    best = Some((c.cost, i));
                    break;
                }
                let undo = self.commit(p, c);
                let (mut undos, mut total) = (Vec::new(), c.cost);
                for s in &own {
                    match self.cheapest(s.part)? {
                        Some(place) => {
                            total += place.cost;
                            undos.push(self.commit(s.part, &place));
                        }
                        None => total += 400.0,
                    }
                }
                for u in undos.into_iter().rev() {
                    self.take_back(u);
                }
                self.take_back(undo);
                if best.is_none_or(|(t, _)| total < t) {
                    best = Some((total, i));
                }
            }
            let Some((_, i)) = best else { return Ok(false) };
            self.commit(p, &list[i]);
            placed.insert(p);
            // Series parts in line with their host lead; one that does not fit is placed and wired like any other part.
            for s in &own {
                match self.cheapest(s.part)? {
                    Some(place) => {
                        self.commit(s.part, &place);
                        placed.insert(s.part);
                    }
                    None => {
                        self.series.retain(|x| x.part != s.part);
                        order.push(s.part);
                    }
                }
            }
        }
        Ok(true)
    }
}

/// The wiring of a placed plan.
struct Wiring<'a> {
    plan: &'a mut Plan,
    roots: Vec<usize>,
    used_pins: HashSet<usize>,
    colors: HashMap<usize, &'static str>,
    index: usize,
    wires: Vec<Value>,
}
impl Wiring<'_> {
    fn open(&self, h: usize) -> bool {
        !self.plan.used[h] && !self.plan.covered[h]
    }
    fn at(&self, h: usize) -> Point {
        self.plan.holes[h].at()
    }
    /// The free sockets of the strips that are on a net.
    fn group(&self, root: usize) -> Vec<usize> {
        self.plan
            .strips
            .iter()
            .filter(|s| !s.rail && s.holes.iter().any(|h| self.roots[*h] == root))
            .flat_map(|s| s.holes.iter().copied().filter(|h| self.open(*h)))
            .collect()
    }
    fn take(&mut self, h: usize) -> String {
        self.plan.used[h] = true;
        self.plan.holes[h].id.clone()
    }
    fn blocked(&self, h: Point, t: Point) -> f64 {
        let hit = self.plan.bodies.iter().any(|b| {
            let b = &b.foot;
            h.1 > b.top - 2.0
                && h.1 < b.bottom + 2.0
                && ((t.0 < h.0 && b.right <= h.0 + 1.0 && b.right > t.0)
                    || (t.0 > h.0 && b.left >= h.0 - 1.0 && b.left < t.0))
        });
        if hit {
            180.0
        } else {
            0.0
        }
    }
    fn free_pins(&self, signal: &str) -> Vec<usize> {
        (0..self.plan.pins.len())
            .filter(|i| plain(&self.plan.pins[*i].signal) == signal && !self.used_pins.contains(i))
            .collect()
    }
    fn nearest_pin(&self, signal: &str, target: Point) -> Option<usize> {
        let mut pins = self.free_pins(signal);
        let at = |i: &usize| self.plan.pins[*i].at;
        let behind = |p: Point| if p.0 < target.0 { 0.0 } else { 40.0 };
        pins.sort_by(|a, b| {
            let (a, b) = (at(a), at(b));
            by(manhattan(a, target) + behind(a) - manhattan(b, target) - behind(b))
        });
        pins.first().copied()
    }
    fn color(&mut self, n: usize, signal: &str) -> &'static str {
        if signal == "GND" {
            return GROUND;
        }
        if is_supply(signal) {
            return POWER;
        }
        if let Some(c) = self.colors.get(&n) {
            return c;
        }
        // Look through an in-line resistor to the lead it drives (RGB channels keep their own colour).
        let label = |part: usize, key: &str| {
            let name = terminal_label(kind(&self.plan.parts[part]), key).unwrap_or_default();
            match name.to_uppercase().as_str() {
                "R" | "RED" => Some("#dd654c"),
                "G" | "GREEN" => Some("#23a68a"),
                "B" | "BLUE" => Some("#2786d7"),
                _ => None,
            }
        };
        let named = self.plan.nets[n].terms.iter().find_map(|t| {
            let through = self
                .plan
                .series_of(t.part)
                .filter(|s| s.outer == t.key)
                .and_then(|s| label(s.host.0, &s.host.1));
            through.or_else(|| label(t.part, &t.key))
        });
        let c = named.unwrap_or_else(|| {
            self.index += 1;
            SIGNAL_COLORS[(self.index - 1) % SIGNAL_COLORS.len()]
        });
        self.colors.insert(n, c);
        c
    }
    fn add(&mut self, from: String, to: String, color: &str) {
        let id = format!("w{}", self.wires.len() + 1);
        self.wires
            .push(json!({"id": id, "from": from, "to": to, "color": color}));
    }
    /// Rail hub of a supply several strips share: the minus rail for ground, a plus rail per supply voltage.
    fn hub(&mut self, n: usize, roots: &[usize], taken: &mut Vec<usize>) -> bool {
        let signal = self.plan.nets[n].signals[0].clone();
        let want = if signal == "GND" { ":-" } else { ":+" };
        let rails: Vec<usize> = (0..self.plan.strips.len())
            .filter(|i| {
                let s = &self.plan.strips[*i];
                s.rail
                    && s.bus.contains(want)
                    && !taken.contains(i)
                    && s.holes.iter().any(|h| self.open(*h))
            })
            .collect();
        if rails.is_empty() {
            return false;
        }
        let groups: Vec<Vec<usize>> = roots.iter().map(|r| self.group(*r)).collect();
        let pins: Vec<Point> = self.plan.pins_of(&signal).map(|p| p.at).collect();
        let score = |rail: &usize| {
            let holes = &self.plan.strips[*rail].holes;
            let open: Vec<Point> = holes
                .iter()
                .filter(|h| self.open(**h))
                .map(|h| self.at(*h))
                .collect();
            let near = |p: Point| least(open.iter().map(|q| manhattan(p, *q)));
            groups.iter().fold(0.0, |sum, group| {
                sum + least(group.iter().map(|h| near(self.at(*h))))
            }) + least(
                holes
                    .iter()
                    .map(|q| least(pins.iter().map(|p| manhattan(*p, self.at(*q))))),
            ) * 0.5
        };
        let mut scored: Vec<(usize, f64)> = rails.iter().map(|r| (*r, score(r))).collect();
        scored.sort_by(|a, b| by(a.1 - b.1));
        let rail = scored[0].0;
        taken.push(rail);
        let color = self.color(n, &signal);
        let holes = self.plan.strips[rail].holes.clone();
        let mut feed: Option<(usize, usize)> = None;
        let mut nearest = f64::INFINITY;
        for pin in self.free_pins(&signal) {
            for q in holes.iter().filter(|q| self.open(**q)) {
                let (p, q_at) = (self.plan.pins[pin].at, self.at(*q));
                let d = manhattan(p, q_at) + if p.0 < q_at.0 { 0.0 } else { 60.0 };
                if d < nearest {
                    nearest = d;
                    feed = Some((pin, *q));
                }
            }
        }
        let Some((pin, hole)) = feed else {
            return false;
        };
        self.used_pins.insert(pin);
        let (from, to) = (self.plan.pins[pin].id.clone(), self.take(hole));
        self.add(from, to, color);
        for root in roots {
            let mut best: Option<(usize, usize)> = None;
            let mut nearest = f64::INFINITY;
            for h in self.group(*root) {
                for q in holes.iter().filter(|q| self.open(**q)) {
                    let (a, b) = (self.at(h), self.at(*q));
                    let d = (a.0 - b.0).abs() + (a.1 - b.1).abs() * 2.5 + self.blocked(a, b);
                    if d < nearest {
                        nearest = d;
                        best = Some((h, *q));
                    }
                }
            }
            let Some((h, q)) = best else { return false };
            let (from, to) = (self.take(h), self.take(q));
            self.add(from, to, color);
        }
        true
    }
    /// Joins the strips of a net (nearest free sockets), then brings each header signal to the nearest free socket
    /// anywhere on the joined net.
    fn join(&mut self, n: usize, roots: &[usize]) -> bool {
        let signals = self.plan.nets[n].signals.clone();
        let main = signals
            .iter()
            .find(|s| !is_supply(s))
            .or_else(|| signals.first());
        let color = self.color(n, &main.cloned().unwrap_or_default());
        let mut groups: Vec<Vec<usize>> = roots.iter().map(|r| self.group(*r)).collect();
        if groups.iter().any(Vec::is_empty) && roots.len() + signals.len() > 1 {
            return false;
        }
        if groups.is_empty() && signals.len() >= 2 {
            // Pins wired to each other run through one free terminal strip.
            let Some(target) = self.plan.pins_of(&signals[0]).next().map(|p| p.at) else {
                return false;
            };
            let mut strips: Vec<(usize, f64)> = (0..self.plan.strips.len())
                .filter(|i| {
                    let s = &self.plan.strips[*i];
                    !s.rail
                        && s.net.is_none()
                        && s.holes.iter().filter(|h| self.open(**h)).count() >= signals.len()
                })
                .map(|i| (i, manhattan(self.at(self.plan.strips[i].holes[0]), target)))
                .collect();
            strips.sort_by(|a, b| by(a.1 - b.1));
            let Some((strip, _)) = strips.first().copied() else {
                return false;
            };
            self.plan.strips[strip].net = Some(n);
            let holes = &self.plan.strips[strip].holes;
            groups.push(holes.iter().copied().filter(|h| self.open(*h)).collect());
        }
        let mut pending = groups;
        let mut connected = if pending.is_empty() {
            Vec::new()
        } else {
            pending.remove(0)
        };
        while !pending.is_empty() {
            let mut best: Option<(usize, usize, usize)> = None;
            let mut nearest = f64::INFINITY;
            for (g, holes) in pending.iter().enumerate() {
                for h in holes.iter().filter(|h| self.open(**h)) {
                    for q in connected.iter().filter(|q| self.open(**q)) {
                        let (a, b) = (self.at(*h), self.at(*q));
                        let d = manhattan(a, b) + self.blocked(a, b) + self.blocked(b, a);
                        if d < nearest {
                            nearest = d;
                            best = Some((g, *h, *q));
                        }
                    }
                }
            }
            let Some((g, h, q)) = best else { return false };
            let (from, to) = (self.take(q), self.take(h));
            self.add(from, to, color);
            connected.extend(pending.remove(g));
        }
        for signal in &signals {
            let mut best: Option<(usize, usize)> = None;
            let mut nearest = f64::INFINITY;
            for h in connected.iter().filter(|h| self.open(**h)) {
                let at = self.at(*h);
                let Some(pin) = self.nearest_pin(signal, at) else {
                    continue;
                };
                let p = self.plan.pins[pin].at;
                let d = manhattan(p, at) + self.blocked(at, p);
                if d < nearest {
                    nearest = d;
                    best = Some((*h, pin));
                }
            }
            let Some((h, pin)) = best else { return false };
            self.used_pins.insert(pin);
            let (from, to) = (self.plan.pins[pin].id.clone(), self.take(h));
            self.add(from, to, color);
        }
        true
    }
}

/// A planned circuit, with the footprint each part was planned at.
pub(crate) struct Planned {
    pub circuit: Circuit,
    pub feet: HashMap<String, Area>,
}
/// The layout of a complete example on a fresh breadboard beside the header that faces it, or none.
fn plan_on(source: &Circuit, full: bool) -> R<Option<Planned>> {
    if source.board_hidden() {
        return Ok(None);
    }
    let mut c = source.clone();
    let mut parts: Vec<Value> = c.parts().cloned().collect();
    let pins: Vec<Pin> = c
        .ends()
        .pins()
        .iter()
        .map(|e| Pin {
            id: e.id.clone(),
            signal: e.signal.clone().unwrap_or_default(),
            at: (e.x, e.y),
        })
        .collect();
    let mut nets = example_nets(&c, &parts, &pins)?;
    let real = nets.len();
    let mut net_of: HashMap<String, usize> = HashMap::new();
    for (i, n) in nets.iter().enumerate() {
        for t in &n.terms {
            net_of.insert(t.id.clone(), i);
        }
    }
    // Unconnected leads still own their strip, so no other net may share it.
    for (part, p) in parts.iter().enumerate() {
        for key in terminal_keys(p) {
            let id = end_name(p, &key);
            if !net_of.contains_key(&id) {
                net_of.insert(id.clone(), nets.len());
                nets.push(Net {
                    terms: vec![Terminal { part, key, id }],
                    signals: Vec::new(),
                });
            }
        }
    }
    c.wires.clear();
    for p in &mut parts {
        attach(p, Vec::new());
    }
    let right = c.main_board().right;
    if !c.surfaces.is_object() {
        c.surfaces = json!({});
    }
    let mut own_board = Vec::new();
    let holes = if full {
        c.surfaces["breadboard"] = json!({"hidden": true});
        let frame = crate::ends::board_frame(&c.active);
        own_board.push(
            json!({"id": "exampleBB1", "type": "breadboard", "variant": "full", "name": "BB1",
            "x": out(right + 68.0 + 152.0), "y": out(frame.1 + frame.3 / 2.0), "rotation": 90}),
        );
        holes_of(&own_board, &c.surfaces)
    } else {
        c.surfaces["breadboard"] = json!({"x": out(right + 68.0), "y": out(BB.1 + 42.0)});
        holes_of(&[], &c.surfaces)
    };
    let mut plan = Plan {
        targets: nets[..real]
            .iter()
            .map(|n| {
                n.signals
                    .iter()
                    .flat_map(|s| pins.iter().filter(move |p| plain(&p.signal) == s.as_str()))
                    .map(|p| p.at)
                    .collect()
            })
            .collect(),
        parts,
        nets,
        real,
        net_of,
        pins,
        strip_of: Vec::new(),
        strips: Vec::new(),
        sockets: Vec::new(),
        socket_at: HashMap::new(),
        socket_cells: HashMap::new(),
        cells: HashMap::new(),
        used: vec![false; holes.len()],
        covered: vec![false; holes.len()],
        lead_at: vec![false; holes.len()],
        bodies: Vec::new(),
        done: HashSet::new(),
        series: Vec::new(),
        board: Area {
            left: least(holes.iter().map(|h| h.x)) - 30.0,
            right: most(holes.iter().map(|h| h.x)) + 30.0,
            top: least(holes.iter().map(|h| h.y)) - 30.0,
            bottom: most(holes.iter().map(|h| h.y)) + 30.0,
        },
        mcu: c.main_board(),
        local: HashMap::new(),
        holes,
    };
    let mut strip_at: HashMap<String, usize> = HashMap::new();
    for (i, h) in plan.holes.iter().enumerate() {
        let strip = *strip_at.entry(h.bus.clone()).or_insert_with(|| {
            plan.strips.push(Strip {
                bus: h.bus.clone(),
                holes: Vec::new(),
                net: None,
                rail: h.rail(),
            });
            plan.strips.len() - 1
        });
        plan.strips[strip].holes.push(i);
        plan.strip_of.push(strip);
        plan.cells.entry(cell(h.at())).or_default().push(i);
        if !h.rail() {
            plan.sockets.push(i);
            plan.socket_at.insert(half_units(h.at()), i);
            plan.socket_cells.entry(cell(h.at())).or_default().push(i);
        }
    }
    plan.find_series();
    if !plan.place_all()? {
        return Ok(None);
    }
    c.components = own_board;
    c.components.extend(plan.parts.iter().cloned());
    let Some(wires) = wire_up(&mut plan, &c)? else {
        return Ok(None);
    };
    c.wires = wires;
    let feet: Vec<Area> = plan.bodies.iter().map(|b| b.foot).collect();
    let all: Vec<usize> = (0..c.wires.len()).collect();
    let Ok(routed) = wires::route(&c, &all, &feet, wires::origin_of(&plan.holes)) else {
        return Ok(None);
    };
    for (w, points) in c.wires.iter_mut().zip(&routed) {
        if points.len() > 32 {
            return Ok(None);
        }
        w["points"] = wires::points_json(points);
    }
    let feet = plan
        .local
        .iter()
        .map(|(part, (_, foot))| (text(&plan.parts[*part], "id").to_string(), *foot))
        .collect();
    Ok(Some(Planned { circuit: c, feet }))
}
/// The wires of a placed plan (`c`: the circuit with its parts in their holes, and no wires).
fn wire_up(plan: &mut Plan, c: &Circuit) -> R<Option<Vec<Value>>> {
    let mut uf = c.nets()?;
    let roots = plan.holes.iter().map(|h| uf.find(&h.id)).collect();
    let mut order: Vec<(usize, f64)> = (0..plan.real)
        .map(|n| (n, least(plan.targets[n].iter().map(|t| t.1))))
        .collect();
    order.sort_by(|a, b| by(a.1 - b.1));
    let mut wiring = Wiring {
        plan,
        roots,
        used_pins: HashSet::new(),
        colors: HashMap::new(),
        index: 0,
        wires: Vec::new(),
    };
    let mut rails = Vec::new();
    for (n, _) in order {
        let net = &wiring.plan.nets[n];
        let mut roots: Vec<usize> = Vec::new();
        for t in &net.terms {
            let root = uf.find(&t.id);
            if !roots.contains(&root) {
                roots.push(root);
            }
        }
        if roots.is_empty() && net.signals.len() < 2 {
            continue;
        }
        let supply = net.signals.len() == 1 && is_supply(&net.signals[0]);
        let done = if supply && roots.len() >= 2 {
            wiring.hub(n, &roots, &mut rails)
        } else {
            wiring.join(n, &roots)
        };
        if !done {
            return Ok(None);
        }
    }
    Ok(Some(wiring.wires))
}
/// Lays out a complete example; none when neither breadboard size works without changing its netlist.
pub(crate) fn layout(source: &Circuit) -> R<Option<Planned>> {
    let intended = wires::signature(source)?;
    let mut found: Vec<(Planned, u32)> = Vec::new();
    for full in [false, true] {
        if let Ok(Some(planned)) = plan_on(source, full) {
            if wires::signature(&planned.circuit)? == intended {
                let crossings = wires::crossings(&planned.circuit)?;
                found.push((planned, crossings));
            }
        }
        // A half-size layout without crossings is comfortable; the full-size board is not tried.
        if found.first().is_some_and(|(_, crossings)| *crossings == 0) {
            break;
        }
    }
    // The 830-point board is used only when the circuit does not sit comfortably on the half-size board, i.e. it can be
    // wired there with fewer crossings.
    if found.len() == 2 && found[1].1 < found[0].1 {
        return Ok(found.pop().map(|(p, _)| p));
    }
    Ok(found.into_iter().next().map(|(p, _)| p))
}
