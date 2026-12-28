//! The general arranger: every part on free strips of the breadboards with its jumpers beside it, for a circuit the
//! plan cannot lay out and for parts added to a circuit that stays as it is; and the contacts that cannot go into a
//! breadboard (screw terminals, JST connectors), wired directly.

use super::*;
use crate::parts::terminal_keys;
use std::collections::{HashMap, HashSet};

#[derive(Default)]
pub struct Report {
    pub added_wires: u32,
    pub mounted_parts: u32,
}
/// Lays a circuit out: the whole of it as an example, or only the parts `partIds`.
pub fn arrange(mut c: Circuit, options: &Value) -> R<(Circuit, Report)> {
    let mut report = Report::default();
    let preferred = options.get("preferredBoard").and_then(Value::as_str);
    if let Some(ids) = options.get("partIds").and_then(Value::as_array) {
        let ids: Vec<String> = ids
            .iter()
            .map(|id| id.as_str().unwrap_or("").to_string())
            .collect();
        arrange_parts(&mut c, Some(&ids), preferred, &mut report)?;
        wire_direct(&mut c, Some(&ids), &mut report)?;
        return Ok((c, report));
    }
    // A complete example is planned from its netlist: in-line series parts, nearest supply pins, nested routes.
    // Modules wired only through their own terminals stay out of that plan and are wired to it afterwards.
    let off = take_off(&mut c)?;
    let mut feet = HashMap::new();
    if let Some(planned) = plan::layout(&c)? {
        c = planned.circuit;
        feet = planned.feet;
    } else {
        arrange_parts(&mut c, None, preferred, &mut report)?;
        wires::recolor(&mut c)?;
        wires::reroute(&mut c, &feet);
    }
    wire_direct(&mut c, None, &mut Report::default())?;
    if let Some(off) = off {
        wire_off(&mut c, off, &feet)?;
    }
    Ok((c, report))
}

fn inside(outer: &Area, inner: &Area) -> bool {
    inner.left >= outer.left + 10.0
        && inner.right <= outer.right - 10.0
        && inner.top >= outer.top + 10.0
        && inner.bottom <= outer.bottom - 10.0
}
fn held(bodies: &[Area], h: &Hole, margin: f64) -> bool {
    bodies.iter().any(|b| b.holds(h.x, h.y, margin))
}
/// The element nearest to a point, the first of equals.
fn nearest<T>(list: impl Iterator<Item = (T, (f64, f64))>, to: (f64, f64)) -> Option<T> {
    let mut best: Option<(T, f64)> = None;
    for (item, at) in list {
        let d = gap(at, to);
        if best.as_ref().is_none_or(|(_, own)| d < *own) {
            best = Some((item, d));
        }
    }
    best.map(|(item, _)| item)
}
fn wire(id: String, from: &str, to: &str, color: &str) -> Value {
    json!({"id": id, "from": from, "to": to, "color": color})
}
/// The holes the leads of the parts stand in.
fn legs_of(c: &Circuit) -> HashSet<String> {
    c.components
        .iter()
        .flat_map(|p| mounted(p).into_iter().map(|(_, hole)| hole))
        .collect()
}
fn wire_ends(c: &Circuit) -> HashSet<String> {
    c.wires
        .iter()
        .flat_map(|w| ends_of(w).map(str::to_string))
        .collect()
}
fn bodies_of(c: &Circuit) -> Vec<Area> {
    c.parts().map(body_bounds).collect()
}
/// The boxes of the breadboards, the main board and the parts, but for the part `except`.
fn boxes_of(c: &Circuit, except: Option<&str>) -> Vec<Area> {
    let mut boxes: Vec<Area> = c.breadboards().iter().map(|b| b.bounds).collect();
    if !c.board_hidden() {
        boxes.push(c.main_board());
    }
    boxes.extend(
        c.parts()
            .filter(|p| Some(text(p, "id")) != except)
            .map(body_bounds),
    );
    boxes
}
/// The body box of a part that is going to stand upright, around its own centre, and its size.
fn upright(p: &mut Value) -> Area {
    p["rotation"] = json!(0);
    body(p, true)
}

/// Modules taken off the circuit, and the nets they were on: (their contacts, the other ends).
struct Off {
    parts: Vec<Value>,
    peers: Vec<(Vec<String>, Vec<String>)>,
}
/// Modules whose contacts are all wired directly (L298N, HAT, JST-connector modules) leave the circuit with the wires
/// that end on them; for each used contact the other ends of its net are remembered.
fn take_off(c: &mut Circuit) -> R<Option<Off>> {
    let is_off = |p: &Value| {
        let (wired, plugged) = contacts(p);
        !is_breadboard(p) && !wired.is_empty() && plugged.is_empty()
    };
    let (parts, stay): (Vec<Value>, Vec<Value>) = c.components.iter().cloned().partition(is_off);
    if parts.is_empty() {
        return Ok(None);
    }
    let mut uf = c.nets()?;
    let mut ends: Vec<String> = c
        .header()
        .into_iter()
        .filter(|(_, signal)| signal != "NC")
        .map(|(id, _)| id)
        .collect();
    for p in stay.iter().filter(|p| !is_breadboard(p)) {
        ends.extend(terminal_keys(p).iter().map(|k| end_name(p, k)));
    }
    // One entry per net: the module contacts on it and the other ends (board pins, terminals of parts that stay).
    let mut nets: Vec<(usize, Vec<String>)> = Vec::new();
    for p in &parts {
        for key in terminal_keys(p) {
            let id = end_name(p, &key);
            let root = uf.find(&id);
            match nets.iter_mut().find(|(own, _)| *own == root) {
                Some((_, list)) => list.push(id),
                None => nets.push((root, vec![id])),
            }
        }
    }
    let mut peers = Vec::new();
    for (root, contacts) in nets {
        let others: Vec<String> = ends
            .iter()
            .filter(|e| uf.find(e) == root)
            .cloned()
            .collect();
        if contacts.len() + others.len() > 1 {
            peers.push((contacts, others));
        }
    }
    let prefixes: Vec<String> = parts.iter().map(|p| end_name(p, "")).collect();
    c.wires.retain(|w| {
        !ends_of(w)
            .iter()
            .any(|e| prefixes.iter().any(|own| e.starts_with(own)))
    });
    c.components = stay;
    Ok(Some(Off { parts, peers }))
}

/// Wires added to a circuit whose parts all stand in their places.
struct Direct<'a> {
    c: &'a mut Circuit,
    at: HashMap<String, (f64, f64)>,
    header: Vec<(String, String)>,
    holes: Vec<Hole>,
    /// Whether a leg or a body is on each hole.
    taken: Vec<bool>,
    ends: HashSet<String>,
    net: Nets,
    /// The wires added or changed, by their place in the circuit.
    added: Vec<usize>,
}
impl Direct<'_> {
    fn is_pin(&self, id: &str) -> bool {
        self.header.iter().any(|(own, _)| own == id)
    }
    fn place(&self, id: &str) -> R<(f64, f64)> {
        self.at.get(id).copied().ok_or_else(|| BROKEN.into())
    }
    fn free(&self, h: usize) -> bool {
        !self.taken[h] && !self.ends.contains(&self.holes[h].id)
    }
    /// A free end on a net (a breadboard hole of its strips, else a free header pin of the board), nearest to a point.
    fn free_end(&mut self, root: usize, to: (f64, f64)) -> Option<String> {
        let mut own = Vec::new();
        for h in 0..self.holes.len() {
            if self.net.find(&self.holes[h].id) == root && self.free(h) {
                own.push((h, self.holes[h].at()));
            }
        }
        if let Some(h) = nearest(own.into_iter(), to) {
            return Some(self.holes[h].id.clone());
        }
        if self.c.board_hidden() {
            return None;
        }
        let mut pins = Vec::new();
        for (id, _) in &self.header {
            if self.net.find(id) == root && !self.ends.contains(id) {
                pins.push((id.clone(), *self.at.get(id)?));
            }
        }
        nearest(pins.into_iter(), to)
    }
    fn connect(&mut self, from: &str, to: &str, roots: &[usize]) {
        let mut color = None;
        for (id, signal) in &self.header {
            if roots.contains(&self.net.find(id)) {
                color = match signal.as_str() {
                    "GND" => Some(GROUND.to_string()),
                    "3V3" | "5V" | "VIN" | "E5V" => Some(POWER.to_string()),
                    _ => None,
                };
                break;
            }
        }
        if color.is_none() {
            let net = &mut self.net;
            let same = self
                .c
                .wires
                .iter()
                .find(|w| roots.contains(&net.find(text(w, "from"))));
            color = same
                .map(|w| text(w, "color").to_string())
                .filter(|c| !c.is_empty());
        }
        let color = color.unwrap_or_else(|| SIGNAL_COLORS[self.added.len() % 7].to_string());
        let id = self.c.next_id("direct");
        self.c.wires.push(wire(id, from, to, &color));
        self.added.push(self.c.wires.len() - 1);
        self.ends.insert(from.to_string());
        self.ends.insert(to.to_string());
        self.net.join(from, to);
    }
    /// A net whose header pins are all taken gets a breadboard strip as its hub: the wire from one of its header pins
    /// is led through an empty strip, which then has free holes for more wires.
    fn hub(&mut self, root: usize) -> Option<String> {
        let mut found = None;
        for (i, w) in self.c.wires.iter().enumerate() {
            let net = &mut self.net;
            let on = |e: &str| self.header.iter().any(|(own, _)| own == e) && net.find(e) == root;
            if ends_of(w).into_iter().any(on) {
                found = Some(i);
                break;
            }
        }
        let w = found?;
        let mut buses: Vec<(&str, Vec<usize>)> = Vec::new();
        let mut of: HashMap<&str, usize> = HashMap::new();
        for (i, h) in self.holes.iter().enumerate() {
            if h.id.contains("bb:") {
                let k = *of.entry(&h.bus).or_insert_with(|| {
                    buses.push((&h.bus, Vec::new()));
                    buses.len() - 1
                });
                buses[k].1.push(i);
            }
        }
        let strip = buses
            .into_iter()
            .map(|(_, list)| list)
            .find(|list| list.iter().all(|h| self.free(*h)) && list.len() >= 3)?;
        let id = |k: usize| self.holes[strip[k]].id.clone();
        let (first, second, third) = (id(0), id(1), id(2));
        let end = if self.is_pin(text(&self.c.wires[w], "from")) {
            "to"
        } else {
            "from"
        };
        let other = text(&self.c.wires[w], end).to_string();
        self.c.wires[w][end] = json!(first);
        if let Some(fields) = self.c.wires[w].as_object_mut() {
            fields.shift_remove("points");
        }
        self.connect(&second, &other, &[root]);
        self.ends.insert(first);
        if !self.added.contains(&w) {
            self.added.push(w);
        }
        Some(third)
    }
    fn end_of(&mut self, root: usize, to: (f64, f64)) -> Option<String> {
        self.free_end(root, to).or_else(|| self.hub(root))
    }
    /// Joins the contacts of one net to its other ends.
    fn join(&mut self, contacts: &[String], others: &[String]) -> R<()> {
        let mut roots: Vec<usize> = Vec::new();
        for e in others {
            let root = self.net.find(e);
            if !roots.contains(&root) {
                roots.push(root);
            }
        }
        // A net only between modules off the board (an L298N output and its motor): contact to contact. Contacts tied
        // inside a module (a HAT's header pins and its power pins) count once; each joins the chain with a free one.
        let Some(main) = roots.first().copied() else {
            let mut chain: Vec<String> = Vec::new();
            for id in contacts {
                let root = self.net.find(id);
                if chain.iter().any(|own| self.net.find(own) == root) {
                    continue;
                }
                let free = contacts
                    .iter()
                    .find(|own| self.net.find(own) == root && !self.ends.contains(*own));
                chain.push(free.unwrap_or(id).clone());
            }
            for pair in chain.windows(2) {
                let root = self.net.find(&pair[1]);
                if self.net.find(&pair[0]) != root {
                    self.connect(&pair[0], &pair[1], &[root]);
                }
            }
            return Ok(());
        };
        // The roots move as wires join them: each is asked again through an end that was on it.
        let name = |d: &Self, root: usize| d.net.name(root).to_string();
        let main = name(self, main);
        let rest: Vec<String> = roots[1..].iter().map(|r| name(self, *r)).collect();
        // Parts of the net that were joined only through a module are joined on the breadboard first.
        for part in rest {
            if self.net.find(&part) == self.net.find(&main) {
                continue;
            }
            let near = self.place(&others[0])?;
            let own = self.net.find(&part);
            let Some(to) = self.end_of(own, near) else {
                continue;
            };
            let near = self.place(&to)?;
            let own = self.net.find(&main);
            if let Some(from) = self.end_of(own, near) {
                let roots = [self.net.find(&part), self.net.find(&main)];
                self.connect(&from, &to, &roots);
            }
        }
        // Each contact then gets its own wire to a free end of the net.
        for id in contacts {
            let root = self.net.find(&main);
            if self.net.find(id) == root {
                continue;
            }
            let near = self.place(id)?;
            if let Some(to) = self.end_of(root, near) {
                self.connect(id, &to, &[root]);
            }
        }
        Ok(())
    }
}
/// Puts the modules taken off back beside the breadboards and wires each used contact directly to its net.
fn wire_off(c: &mut Circuit, off: Off, feet: &HashMap<String, Area>) -> R<()> {
    let mut boxes = boxes_of(c, None);
    // Each module goes right of everything or below everything, whichever is nearer to the ends it is wired to.
    for mut p in off.parts {
        let b = upright(&mut p);
        attach(&mut p, Vec::new());
        let (w, h) = (b.right - b.left, b.bottom - b.top);
        let prefix = end_name(&p, "");
        let ends: Vec<(f64, f64)> = {
            let all = c.ends();
            off.peers
                .iter()
                .filter(|(contacts, _)| contacts.iter().any(|id| id.starts_with(&prefix)))
                .flat_map(|(_, others)| others.iter().filter_map(|id| all.info(id)))
                .map(|e| (e.x, e.y))
                .collect()
        };
        let mean = |pick: fn(&(f64, f64)) -> f64| {
            if ends.is_empty() {
                0.0
            } else {
                ends.iter().fold(0.0, |s, q| s + pick(q)) / ends.len() as f64
            }
        };
        let (cx, cy) = (mean(|q| q.0), mean(|q| q.1));
        let right = most(boxes.iter().map(|o| o.right)) + 48.0;
        let bottom = most(boxes.iter().map(|o| o.bottom)) + 48.0;
        let top = least(boxes.iter().map(|o| o.top));
        let left = least(boxes.iter().map(|o| o.left));
        let options = [
            (right, top.max(cy - h / 2.0)),
            (left.max(cx - w / 2.0), bottom),
        ];
        let far = |o: (f64, f64)| gap((o.0 + w / 2.0, o.1 + h / 2.0), (cx, cy));
        let best = if far(options[1]) < far(options[0]) {
            options[1]
        } else {
            options[0]
        };
        p["x"] = out(best.0 - b.left);
        p["y"] = out(best.1 - b.top);
        boxes.push(body_bounds(&p));
        c.components.push(p);
    }
    let (legs, bodies, holes) = (legs_of(c), bodies_of(c), c.holes());
    let at = c
        .ends()
        .all()
        .into_iter()
        .map(|e| (e.id, (e.x, e.y)))
        .collect();
    let mut direct = Direct {
        at,
        header: c.header(),
        taken: holes
            .iter()
            .map(|h| legs.contains(&h.id) || held(&bodies, h, 4.0))
            .collect(),
        holes,
        ends: wire_ends(c),
        net: c.nets()?,
        added: Vec::new(),
        c,
    };
    for (contacts, others) in &off.peers {
        direct.join(contacts, others)?;
    }
    // All wires are routed again together, so the new ones run beside the planned ones rather than over them.
    if !direct.added.is_empty() {
        wires::reroute(c, feet);
    }
    Ok(())
}

/// Contacts that cannot go into a breadboard (screw terminals, JST connectors, sockets) are wired directly: each one
/// gets a wire from the contact to a free hole of the strip it was planned on. A module with only such contacts moves
/// off the breadboards, beside them, and is wired from there.
fn wire_direct(c: &mut Circuit, only: Option<&[String]>, report: &mut Report) -> R<()> {
    let chosen: Vec<(usize, Vec<String>, Vec<String>)> = c
        .components
        .iter()
        .enumerate()
        .filter(|(_, p)| !is_breadboard(p))
        .filter(|(_, p)| only.is_none_or(|ids| ids.iter().any(|id| id == text(p, "id"))))
        .map(|(i, p)| {
            let (wired, plugged) = contacts(p);
            (i, wired, plugged)
        })
        .filter(|(_, wired, _)| !wired.is_empty())
        .collect();
    if chosen.is_empty() {
        return Ok(());
    }
    let mut beside: Vec<usize> = Vec::new();
    let mut ends: Vec<(String, String)> = Vec::new();
    for (i, wired, plugged) in chosen {
        let mut map = mounted(&c.components[i]);
        for key in wired {
            if let Some(k) = map.iter().position(|(own, _)| *own == key) {
                let (_, hole) = map.remove(k);
                ends.push((end_name(&c.components[i], &key), hole));
            }
        }
        attach(&mut c.components[i], map);
        if plugged.is_empty() {
            // Beside everything else: right of the breadboards, from their top edge down.
            let b = upright(&mut c.components[i]);
            let others = boxes_of(c, Some(text(&c.components[i], "id")));
            c.components[i]["x"] = out(most(others.iter().map(|o| o.right)) + 48.0 - b.left);
            let top = if beside.is_empty() {
                least(c.breadboards().iter().map(|o| o.bounds.top)) - b.top
            } else {
                most(beside.iter().map(|k| body_bounds(&c.components[*k]).bottom)) + 36.0 - b.top
            };
            c.components[i]["y"] = out(top);
            beside.push(i);
        }
    }
    let (legs, mut taken, bodies, holes) = (legs_of(c), wire_ends(c), bodies_of(c), c.holes());
    let index = by_id(&holes);
    // Contacts the example does not use (spare header pins) get no wire.
    let mut net = c.nets()?;
    let used: HashSet<usize> = taken.iter().chain(&legs).map(|id| net.find(id)).collect();
    let mut added: Vec<usize> = Vec::new();
    for (contact, hole) in ends {
        let root = net.find(&hole);
        if !used.contains(&root) {
            continue;
        }
        let bus = &holes[*index.get(hole.as_str()).ok_or(BROKEN)?].bus;
        let near = spot(&c.ends().info(&contact))?;
        let free = holes.iter().filter(|q| {
            q.bus == *bus
                && !legs.contains(&q.id)
                && !taken.contains(&q.id)
                && !held(&bodies, q, 4.0)
        });
        let to = nearest(free.map(|q| (&q.id, q.at())), near)
            .unwrap_or(&hole)
            .clone();
        let color = c
            .wires
            .iter()
            .find(|w| ends_of(w).iter().any(|id| net.find(id) == root))
            .map(|w| text(w, "color"))
            .filter(|color| !color.is_empty())
            .unwrap_or(SIGNAL)
            .to_string();
        c.wires
            .push(wire(c.next_id("direct"), &contact, &to, &color));
        taken.insert(to);
        added.push(c.wires.len() - 1);
        report.added_wires += 1;
    }
    if let Ok(routed) = wires::route(c, &added, &bodies, wires::origin_of(&holes)) {
        wires::put_points(c, &added, &routed);
    }
    Ok(())
}

/// What stands on the breadboards while parts are mounted.
struct State {
    net: Nets,
    boxes: Vec<Area>,
    contacts: Vec<(f64, f64)>,
    used: HashSet<String>,
    labels: HashMap<String, usize>,
}
impl State {
    fn remember(&mut self, id: &str, label: usize, holes: &[Hole], index: &HashMap<&str, usize>) {
        if let Some(i) = index.get(id) {
            let h = &holes[*i];
            self.used.insert(id.to_string());
            self.labels.insert(h.bus.clone(), label);
            self.contacts.push(h.at());
        }
    }
    /// Whether a body may stand there: 16 px from every other, 8 px from every contact.
    fn clear(&self, area: &Area) -> bool {
        !self.boxes.iter().any(|b| area.meets(b, 16.0))
            && !self.contacts.iter().any(|p| area.holds(p.0, p.1, 8.0))
    }
}
struct Mount {
    x: f64,
    y: f64,
    rotation: Option<f64>,
    map: Vec<(String, String)>,
    cost: f64,
}
/// The best place of a part on distinct five-hole strips of a breadboard. A hole occupied by a leg is never also used
/// by a jumper, and every strip keeps an exposed hole for its jumpers.
fn mount(p: &Value, board: &Board, state: &mut State, bend: f64) -> Option<Mount> {
    let own = p
        .get("rotation")
        .filter(|v| !v.is_null())
        .map(|v| to_num(Some(v)));
    let mut turns = vec![own];
    for r in [90.0, 0.0, 270.0, 180.0].map(Some) {
        if !turns.contains(&r) {
            turns.push(r);
        }
    }
    let sockets: Vec<&Hole> = board
        .holes
        .iter()
        .filter(|h| h.id.contains("bb:"))
        .collect();
    let row = |h: &Hole| {
        h.id.match_indices("bb:").any(|(i, _)| {
            matches!(
                h.id.as_bytes().get(i + 3..i + 5),
                Some([b'b' | b'e' | b'f' | b'i', b':'])
            )
        })
    };
    // What does not depend on where the part stands: which sockets are free of the others.
    let open: Vec<&Hole> = sockets
        .iter()
        .copied()
        .filter(|h| !state.used.contains(&h.id) && !held(&state.boxes, h, 8.0))
        .collect();
    let local = body(p, false);
    let mut best: Option<Mount> = None;
    for rotation in turns {
        let mut proto = p.clone();
        proto["x"] = json!(0);
        proto["y"] = json!(0);
        proto["rotation"] = rotation.map_or(Value::Null, out);
        let terms = nominal(&proto);
        let labels: Vec<usize> = terms
            .iter()
            .map(|t| state.net.find(&end_name(p, &t.0)))
            .collect();
        let first = terms.first()?;
        for anchor in sockets.iter().filter(|h| row(h)) {
            let (x, y) = (anchor.x - first.1, anchor.y - first.2);
            let area = body_at(&proto, &local, x, y);
            if !inside(&board.bounds, &area) || !state.clear(&area) {
                continue;
            }
            let available: Vec<&Hole> = open
                .iter()
                .copied()
                .filter(|h| !area.holds(h.x, h.y, 8.0))
                .collect();
            let Some((taken, mut cost)) =
                sockets_near(&terms, &labels, (x, y), &available, &state.labels, bend)
            else {
                continue;
            };
            // Keep exact mounts ahead of bent leads, then fill from top to bottom.
            let middle = (board.bounds.left + board.bounds.right) / 2.0;
            let turned = if rotation == own { 0.0 } else { 2.0 };
            cost += (y - board.bounds.top).abs() * 0.1 + (x - middle).abs() * 0.1 + turned;
            if best.as_ref().is_none_or(|b| cost < b.cost) {
                best = Some(Mount {
                    x,
                    y,
                    rotation,
                    map: terms
                        .iter()
                        .zip(&taken)
                        .map(|(t, h)| (t.0.clone(), available[*h].id.clone()))
                        .collect(),
                    cost,
                });
            }
        }
    }
    best
}
/// The hole of each lead of a part standing at `at`, and how far the leads bend in all.
fn sockets_near(
    terms: &[(String, f64, f64)],
    labels: &[usize],
    at: (f64, f64),
    available: &[&Hole],
    known: &HashMap<String, usize>,
    bend: f64,
) -> Option<(Vec<usize>, f64)> {
    let mut taken: Vec<usize> = Vec::with_capacity(terms.len());
    let mut buses: Vec<(&str, usize)> = Vec::new();
    let mut cost = 0.0;
    for (t, label) in terms.iter().zip(labels) {
        let q = (at.0 + t.1, at.1 + t.2);
        let fits = |h: &Hole| {
            let own = buses.iter().find(|(bus, _)| *bus == h.bus);
            own.map(|(_, l)| l)
                .or_else(|| known.get(&h.bus))
                .is_none_or(|l| l == label)
        };
        let mut choices: Vec<(usize, f64)> = available
            .iter()
            .enumerate()
            .filter(|(i, _)| !taken.contains(i))
            .map(|(i, h)| (i, gap(h.at(), q)))
            .filter(|(i, d)| *d <= bend && fits(available[*i]))
            .collect();
        choices.sort_by(|a, b| by(a.1 - b.1));
        let spare = |h: usize| {
            available
                .iter()
                .enumerate()
                .any(|(i, s)| i != h && s.bus == available[h].bus && !taken.contains(&i))
        };
        let (h, _) = choices.into_iter().find(|(h, _)| spare(*h))?;
        taken.push(h);
        let hole = available[h];
        match buses.iter_mut().find(|(bus, _)| *bus == hole.bus) {
            Some((_, own)) => *own = *label,
            None => buses.push((&hole.bus, *label)),
        }
        let (dx, dy) = (hole.x - q.0, hole.y - q.1);
        cost += dx * dx + dy * dy;
    }
    let open = |bus: &str| {
        available
            .iter()
            .enumerate()
            .any(|(i, h)| h.bus == bus && !taken.contains(&i))
    };
    buses
        .iter()
        .all(|(bus, _)| open(bus))
        .then_some((taken, cost))
}
/// Puts one more breadboard into the circuit and returns its id.
fn add_breadboard(c: &mut Circuit, scale: f64) -> R<String> {
    let boards = c.breadboards();
    let main = c.main_board().right;
    let parts = c.parts().map(|p| body_bounds(p).right);
    let right = most(
        boards
            .iter()
            .map(|b| b.bounds.right)
            .chain(parts)
            .chain([560.0, main]),
    );
    if boards.is_empty() && c.hidden("breadboard") {
        c.surfaces["breadboard"] = json!({"hidden": false, "x": out(BB.0.max(main + 72.0)), "y": out(BB.1), "scale": out(scale)});
        return Ok("surface".into());
    }
    if c.components.iter().filter(|p| is_breadboard(p)).count() >= 8 {
        return Err(
            "예제 부품을 놓을 빵판 공간이 부족합니다. 사용하지 않는 부품이나 빵판을 정리해 주세요."
                .into(),
        );
    }
    let id = c.next_id("exampleBB");
    c.components.push(json!({"id": id, "type": "breadboard", "name": format!("BB{}", boards.len() + 1),
        "x": out(right + 72.0 + BB.2 * scale / 2.0), "y": out(68.0 + BB.3 * scale / 2.0), "rotation": 0, "scale": out(scale)}));
    Ok(id)
}
/// Whether a part already stands on a breadboard as this arranger would leave it.
fn stands(p: &Value, boards: &[Board], state: &mut State, fixed: &HashSet<String>) -> bool {
    let (map, area) = (mounted(p), body_bounds(p));
    let board = boards.iter().find(|b| {
        inside(&b.bounds, &area)
            && map
                .iter()
                .all(|(_, id)| b.holes.iter().any(|h| h.id == *id))
    });
    let Some(board) = board.filter(|_| state.clear(&area)) else {
        return false;
    };
    let mut occupied: HashSet<&str> = HashSet::new();
    let mut points: Vec<&Hole> = Vec::new();
    for key in terminal_keys(p) {
        let hole = map
            .iter()
            .find(|(k, _)| *k == key)
            .and_then(|(_, id)| board.holes.iter().find(|h| h.id == *id));
        let Some(h) = hole else { return false };
        let root = state.net.find(&end_name(p, &key));
        if state.used.contains(&h.id)
            || !occupied.insert(&h.id)
            || area.holds(h.x, h.y, 8.0)
            || held(&state.boxes, h, 8.0)
            || state.labels.get(&h.bus).is_some_and(|own| *own != root)
        {
            return false;
        }
        points.push(h);
    }
    points.iter().all(|h| {
        board.holes.iter().any(|q| {
            q.bus == h.bus
                && !occupied.contains(q.id.as_str())
                && !fixed.contains(&q.id)
                && !area.holds(q.x, q.y, 8.0)
                && !held(&state.boxes, q, 8.0)
        })
    })
}
/// Finds a place for a part on the breadboards, or on a new one, and mounts it.
fn mount_part(c: &mut Circuit, i: usize, state: &mut State, preferred: Option<&str>) -> R<()> {
    attach(&mut c.components[i], Vec::new());
    let p = c.components[i].clone();
    let mut boards = c.breadboards();
    boards.sort_by_key(|b| Some(b.id.as_str()) != preferred);
    let mut found = None;
    for bend in [22.0, 70.0] {
        for b in &boards {
            found = found.or_else(|| mount(&p, b, state, bend));
        }
    }
    let size = body_bounds(&p);
    let fit = 1.0f64
        .max((size.right - size.left + 60.0) / BB.2)
        .max((size.bottom - size.top + 100.0) / BB.3);
    for factor in [1.0, 1.5, 2.0, 3.0] {
        if found.is_some() {
            break;
        }
        let scale = (fit * factor).min(1000.0);
        let id = add_breadboard(c, scale)?;
        let boards = c.breadboards();
        let new = if id == "surface" {
            boards.first()
        } else {
            boards.last()
        };
        found = mount(&p, new.ok_or(BROKEN)?, state, (140.0 * scale).max(70.0));
        if found.is_none() {
            c.components.retain(|p| text(p, "id") != id);
        }
    }
    let Some(place) = found else {
        return Err(format!(
            "{}: 다른 부품의 접점을 가리지 않는 빵판 위치를 찾지 못했습니다.",
            crate::jsval::js_display(p.get("name"))
        ));
    };
    let p = &mut c.components[i];
    p["x"] = out(place.x);
    p["y"] = out(place.y);
    if let Some(r) = place.rotation {
        p["rotation"] = out(r);
    }
    attach(p, place.map);
    Ok(())
}

/// The jumpers of a circuit whose parts are mounted.
struct Jumpers<'a> {
    c: &'a mut Circuit,
    selected: &'a HashSet<String>,
    state: State,
    holes: Vec<Hole>,
    index: HashMap<String, usize>,
    legs: HashSet<String>,
    /// Holes with a wire in them.
    wired: HashSet<String>,
    bodies: Vec<Area>,
    covered: Vec<bool>,
    changed: HashSet<String>,
    extensions: HashMap<String, String>,
    report: &'a mut Report,
}
impl Jumpers<'_> {
    fn hole(&self, id: &str) -> Option<&Hole> {
        self.index.get(id).map(|i| &self.holes[*i])
    }
    fn free(&self, h: usize) -> bool {
        let id = &self.holes[h].id;
        !self.covered[h] && !self.legs.contains(id) && !self.wired.contains(id)
    }
    fn free_holes(&self) -> impl Iterator<Item = usize> + '_ {
        (0..self.holes.len()).filter(|h| self.free(*h))
    }
    fn free_on(&self, bus: &str) -> Vec<usize> {
        self.free_holes()
            .filter(|h| self.holes[*h].bus == bus)
            .collect()
    }
    /// How many free holes each strip has.
    fn counts(&self) -> HashMap<&str, usize> {
        let mut counts = HashMap::new();
        for h in self.free_holes() {
            *counts.entry(self.holes[h].bus.as_str()).or_insert(0) += 1;
        }
        counts
    }
    fn add(&mut self, prefix: &str, from: &str, to: &str, color: &str) {
        let id = self.c.next_id(prefix);
        self.changed.insert(id.clone());
        self.c.wires.push(wire(id, from, to, color));
    }
    /// The part a wire end is on, when it is one of the parts being arranged: its place and the terminal.
    fn lead<'b>(&self, id: &'b str) -> Option<(usize, &'b str)> {
        let (owner, key) = id.strip_prefix("part:")?.split_once(':')?;
        if key.is_empty() || !self.selected.contains(owner) {
            return None;
        }
        Some((self.c.part(owner)?, key))
    }
    /// Where a jumper to a device lead goes: a free hole on the lead's strip.
    fn jumper_end(&mut self, id: &str) -> R<String> {
        let Some((part, key)) = self.lead(id) else {
            return Ok(id.to_string());
        };
        let p = &self.c.components[part];
        let mount = mounted(p)
            .into_iter()
            .find(|(k, _)| k == key)
            .and_then(|(_, hole)| self.hole(&hole).cloned());
        let Some(mount) = mount else {
            return Ok(id.to_string());
        };
        let bus = self
            .extensions
            .get(&mount.bus)
            .unwrap_or(&mount.bus)
            .clone();
        let x = num(p, "x");
        let mut choices = self.free_on(&bus);
        choices.sort_by(|a, b| by((self.holes[*b].x - x).abs() - (self.holes[*a].x - x).abs()));
        if choices.is_empty() {
            // A previous apply may already have extended this strip. Recover that physical network without counting the
            // temporary direct repair leads.
            let repair = |id: &str| {
                id.strip_prefix("part:").is_some_and(|rest| {
                    self.selected
                        .contains(rest.split(':').next().unwrap_or_default())
                })
            };
            let kept = self
                .c
                .wires
                .iter()
                .filter(|w| !ends_of(w).into_iter().any(repair))
                .cloned()
                .collect();
            let mut physical = self.c.nets_with(kept)?;
            let root = physical.find(&mount.id);
            choices = self
                .free_holes()
                .filter(|h| physical.find(&self.holes[*h].id) == root)
                .collect();
            choices.sort_by(|a, b| {
                by(gap(self.holes[*a].at(), mount.at()) - gap(self.holes[*b].at(), mount.at()))
            });
        }
        if choices.len() == 1 {
            // Reserve the last free hole for an extension strip instead of stacking several jumpers in one socket when a
            // supply fans out to many devices.
            let counts = self.counts();
            let spare = self
                .free_holes()
                .map(|h| (h, &self.holes[h]))
                .filter(|(_, h)| {
                    h.id.contains("bb:")
                        && !self.state.labels.contains_key(&h.bus)
                        && counts[h.bus.as_str()] >= 3
                })
                .map(|(i, h)| (i, h.at()));
            if let Some(spare) = nearest(spare, mount.at()) {
                let (from, to) = (self.holes[choices[0]].id.clone(), self.holes[spare].clone());
                self.add("bbJunction", &from, &to.id, SIGNAL);
                self.wired.insert(from);
                self.wired.insert(to.id);
                let label = self.state.net.find(id);
                self.state.labels.insert(to.bus.clone(), label);
                choices = self.free_on(&to.bus);
                self.extensions.insert(mount.bus, to.bus);
                self.report.added_wires += 1;
            }
        }
        let Some(h) = choices.first() else {
            return Err(format!(
                "{} 접점 옆에 점퍼를 꽂을 빈 구멍이 없습니다.",
                crate::jsval::js_display(self.c.components[part].get("name"))
            ));
        };
        let id = self.holes[*h].id.clone();
        self.wired.insert(id.clone());
        Ok(id)
    }
    /// Converts explicit device leads to free holes on the same strip. Existing unrelated wiring and its ids, colors and
    /// bends remain intact.
    fn move_leads(&mut self) -> R<()> {
        for i in 0..self.c.wires.len() {
            let [from, to] = ends_of(&self.c.wires[i]).map(str::to_string);
            let (a, b) = (self.jumper_end(&from)?, self.jumper_end(&to)?);
            if a != from || b != to {
                let w = &mut self.c.wires[i];
                w["from"] = json!(a);
                w["to"] = json!(b);
                self.changed.insert(text(w, "id").to_string());
            }
        }
        Ok(())
    }
    /// Joins again what a net held together before its parts moved.
    fn join(&mut self, groups: &[Vec<String>], header: &[(String, String)]) -> R<()> {
        let mut current = self.c.nets()?;
        for group in groups {
            for id in &group[1..] {
                let main = current.find(&group[0]);
                if main == current.find(id) {
                    continue;
                }
                let mut anchor = None;
                for other in group {
                    let Some(bus) = self.hole(other).map(|h| h.bus.clone()) else {
                        continue;
                    };
                    if current.find(other) == main {
                        anchor = self.free_on(&bus).first().copied();
                    }
                    if anchor.is_some() {
                        break;
                    }
                }
                let anchor = anchor.map(|h| self.holes[h].id.clone());
                let from = match &anchor {
                    Some(id) => id.clone(),
                    None => self.jumper_end(&group[0])?,
                };
                let to = self.jumper_end(id)?;
                self.wired.extend(anchor);
                if from == to {
                    continue;
                }
                let roots = [current.find(&from), current.find(&to)];
                let color = header
                    .iter()
                    .find(|(pin, _)| roots.contains(&current.find(pin)))
                    .map_or(SIGNAL, |(_, signal)| match signal.as_str() {
                        "GND" => GROUND,
                        "3V3" | "5V" | "VDD" | "U5V" => POWER,
                        _ => SIGNAL,
                    });
                self.add("bbWire", &from, &to, color);
                current.join(&from, &to);
                self.report.added_wires += 1;
            }
        }
        Ok(())
    }
    /// One wire end or lead per hole: the others move to a free hole of the same strip.
    fn spread(&mut self, all: bool, roots: &HashSet<usize>) -> R<()> {
        let mut sockets = self.legs.clone();
        let mut connected = self.c.nets()?;
        for i in 0..self.c.wires.len() {
            for end in ["from", "to"] {
                let own = text(&self.c.wires[i], end).to_string();
                let Some(h) = self.hole(&own).cloned() else {
                    continue;
                };
                let wire_id = text(&self.c.wires[i], "id").to_string();
                let ours = sockets.contains(&h.id)
                    && (all
                        || roots.contains(&self.state.net.find(&own))
                        || self.changed.contains(&wire_id));
                if ours {
                    let root = connected.find(&h.id);
                    let spare = self
                        .free_holes()
                        .filter(|q| {
                            let id = &self.holes[*q].id;
                            !sockets.contains(id) && connected.find(id) == root
                        })
                        .map(|q| (q, self.holes[q].at()));
                    let Some(spare) = nearest(spare, h.at()) else {
                        return Err("점퍼가 겹치지 않도록 연결할 빵판 구멍이 부족합니다.".into());
                    };
                    let id = self.holes[spare].id.clone();
                    self.c.wires[i][end] = json!(id);
                    self.wired.insert(id);
                    self.changed.insert(wire_id);
                }
                sockets.insert(text(&self.c.wires[i], end).to_string());
            }
        }
        Ok(())
    }
    /// Even a timer loopback goes through a terminal strip, rather than bypassing the breadboard with a board-to-board
    /// jumper.
    fn loopbacks(&mut self) -> R<()> {
        for i in 0..self.c.wires.len() {
            let [from, to] = ends_of(&self.c.wires[i]).map(str::to_string);
            if !from.starts_with("board:") || !to.starts_with("board:") {
                continue;
            }
            let pair: Vec<&Hole> = self
                .free_holes()
                .map(|h| &self.holes[h])
                .filter(|h| h.id.contains("bb:") && !self.state.labels.contains_key(&h.bus))
                .collect();
            let found = pair.iter().find_map(|a| {
                let b = pair.iter().find(|b| b.bus == a.bus && b.id != a.id)?;
                Some(((*a).clone(), (*b).clone()))
            });
            let Some((a, b)) = found else {
                return Err("보드 신호를 연결할 빈 빵판 행이 없습니다.".into());
            };
            let id = self.c.next_id("bbLoop");
            let mut next = json!({"id": id, "from": b.id, "to": to});
            if let Some(color) = self.c.wires[i].get("color") {
                next["color"] = color.clone();
            }
            self.c.wires[i]["to"] = json!(a.id);
            self.changed.insert(id);
            self.changed
                .insert(text(&self.c.wires[i], "id").to_string());
            self.c.wires.push(next);
            let label = self.state.net.find(&from);
            self.state.labels.insert(a.bus, label);
            self.wired.insert(a.id);
            self.wired.insert(b.id);
        }
        Ok(())
    }
    /// Separate 3.3 V and 5 V rails; ground gets its own minus rail. Every jumper occupies a different hole, including
    /// the board's rail feed.
    fn rails(&mut self, all: bool, header: &[(String, String)]) -> R<()> {
        let boards = self.c.breadboards();
        let mut feeds: HashSet<String> = HashSet::new();
        for i in 0..self.c.wires.len() {
            let [from, to] = ends_of(&self.c.wires[i]).map(str::to_string);
            let signal_of = |id: &str| header.iter().find(|(own, _)| own == id).map(|(_, s)| s);
            let at_from = signal_of(&from);
            let Some(signal) = at_from.or_else(|| signal_of(&to)).map(|s| plain(s)) else {
                continue;
            };
            let (end, other) = if at_from.is_some() {
                ("from", &to)
            } else {
                ("to", &from)
            };
            let Some(near) = self.hole(other).map(Hole::at) else {
                continue;
            };
            let wire_id = text(&self.c.wires[i], "id").to_string();
            if !["GND", "3V3", "5V"].contains(&signal)
                || other.contains("rail:")
                || !all && !self.changed.contains(&wire_id)
            {
                continue;
            }
            let board = boards
                .iter()
                .find(|b| b.holes.iter().any(|h| h.id == *other))
                .ok_or(BROKEN)?;
            let rail = rail_prefix(board.full, signal);
            let key = format!("{}{signal}", board.id);
            let on_rail: Vec<&Hole> = board.holes.iter().filter(|h| h.id.contains(rail)).collect();
            let first = on_rail.first().ok_or(BROKEN)?;
            let supply = board_pin(&self.c.active, signal).ok_or(BROKEN)?;
            let mut live = self.c.nets()?;
            let root = live.find(&first.id);
            if root != live.find(&supply)
                && self
                    .c
                    .wires
                    .iter()
                    .any(|v| ends_of(v).into_iter().any(|id| live.find(id) == root))
            {
                continue;
            }
            let mut candidates: Vec<&Hole> = on_rail
                .iter()
                .copied()
                .filter(|h| self.index.get(&h.id).is_some_and(|k| self.free(*k)))
                .collect();
            let existing = self.c.wires.iter().any(|v| {
                let [a, b] = ends_of(v);
                let fed =
                    |pin: &str, hole: &str| pin == supply && on_rail.iter().any(|h| h.id == hole);
                fed(a, b) || fed(b, a)
            });
            let color = if signal == "GND" { GROUND } else { POWER };
            if !feeds.contains(&key) && !existing {
                if candidates.is_empty() {
                    continue;
                }
                let hole = candidates.remove(0).id.clone();
                self.add("bbPower", &supply, &hole, color);
                self.wired.insert(hole);
                feeds.insert(key);
                self.report.added_wires += 1;
            }
            let Some(h) = nearest(candidates.iter().map(|h| (*h, h.at())), near) else {
                continue;
            };
            let w = &mut self.c.wires[i];
            // The end that was on the header pin moves to the rail.
            w[end] = json!(h.id);
            w["color"] = json!(color);
            self.wired.insert(h.id.clone());
            self.changed.insert(wire_id);
        }
        Ok(())
    }
    /// Routes the wires that changed, and those a body has come to stand on.
    fn route(&mut self, all: bool, roots: &HashSet<usize>) -> R<()> {
        let parts = self.c.components.clone();
        let ends = Ends::new(&parts, &self.c.surfaces, &self.c.active);
        let leads: Vec<(f64, f64)> = ends.leads().iter().map(|e| (e.x, e.y)).collect();
        for w in &mut self.c.wires {
            let ids = ends_of(w).map(str::to_string);
            let a = spot(&ends.info(&ids[0]))?;
            let b = spot(&ends.info(&ids[1]))?;
            let changed = self.changed.contains(text(w, "id"));
            let net = &mut self.state.net;
            let involved = ids.iter().any(|id| roots.contains(&net.find(id)));
            let unrelated = !all
                && ids.iter().any(|id| {
                    id.strip_prefix("part:").is_some_and(|rest| {
                        !self
                            .selected
                            .contains(rest.split(':').next().unwrap_or_default())
                    })
                });
            let again = changed
                || !unrelated && (all || involved) && {
                    let mut path = vec![a];
                    match w.get("points").and_then(Value::as_array) {
                        Some(points) => {
                            path.extend(points.iter().map(|p| (num(p, "x"), num(p, "y"))));
                        }
                        None => {
                            let middle = a.0 + (b.0 - a.0) * 0.47;
                            path.extend([(middle, a.1), (middle, b.1)]);
                        }
                    }
                    path.push(b);
                    let boxes = wires::obstacles(&leads, a, b, &self.bodies, true);
                    path.windows(2)
                        .any(|q| boxes.iter().any(|r| wires::segment_hits(q[0], q[1], r)))
                };
            if again {
                let points = wires::route_around(&leads, a, b, &self.bodies, true)?;
                w["points"] = wires::points_json(&points);
            }
        }
        Ok(())
    }
}
/// Rail used for each supply: ground on a minus rail, 3.3 V and 5 V on separate plus rails.
fn rail_prefix(full: bool, signal: &str) -> &'static str {
    match (full, signal) {
        (true, "GND") => "rail:B:-:",
        (true, "3V3") => "rail:B:+:",
        (true, _) => "rail:T:+:",
        (false, "GND") => "rail:L:-:",
        (false, "3V3") => "rail:L:+:",
        (false, _) => "rail:R:+:",
    }
}
/// A header pin wired to `name` (`boardPin` of pins.js).
pub(crate) fn board_pin(board: &str, name: &str) -> Option<String> {
    let pins = crate::ends::board_pins(board);
    let own = |p: &&Value| {
        text(p, "label") == name
            && text(p, "signal") != "NC"
            && ["CN5", "CN6", "CN8", "CN9"].contains(&text(p, "header"))
    };
    pins.iter()
        .find(own)
        .or_else(|| pins.iter().find(|p| text(p, "signal") == name))
        .map(|p| text(p, "id").to_string())
}

/// Mounts the parts `only` (every part without it) on the breadboards and wires them through free holes.
fn arrange_parts(
    c: &mut Circuit,
    only: Option<&[String]>,
    preferred: Option<&str>,
    report: &mut Report,
) -> R<()> {
    let all = only.is_none();
    let selected: HashSet<String> = match only {
        Some(ids) => ids.iter().cloned().collect(),
        None => c.parts().map(|p| text(p, "id").to_string()).collect(),
    };
    let (mut parts, mut fixed) = (Vec::new(), Vec::new());
    for (i, p) in c.components.iter().enumerate() {
        if !is_breadboard(p) {
            if selected.contains(text(p, "id")) {
                parts.push(i);
            } else {
                fixed.push(i);
            }
        }
    }
    if c.breadboards().is_empty() {
        add_breadboard(c, 1.0)?;
    }
    let header = c.header();
    let mut net = c.nets()?;
    let mut roots: HashSet<usize> = HashSet::new();
    for i in &parts {
        let p = &c.components[*i];
        roots.extend(terminal_keys(p).iter().map(|k| net.find(&end_name(p, k))));
    }
    // The ends of each net the parts are on, as the circuit has them now.
    let mut ends: Vec<String> = header
        .iter()
        .filter(|(_, signal)| signal != "NC")
        .map(|(id, _)| id.clone())
        .collect();
    for p in &c.components {
        ends.extend(terminal_keys(p).iter().map(|k| end_name(p, k)));
    }
    ends.extend(c.wires.iter().flat_map(|w| ends_of(w).map(str::to_string)));
    let (mut groups, mut group_of, mut seen) = (
        Vec::<Vec<String>>::new(),
        HashMap::<usize, usize>::new(),
        HashSet::new(),
    );
    for id in ends {
        let root = net.find(&id);
        if roots.contains(&root) && seen.insert(id.clone()) {
            let g = *group_of.entry(root).or_insert_with(|| {
                groups.push(Vec::new());
                groups.len() - 1
            });
            groups[g].push(id);
        }
    }

    let mut state = State {
        net,
        boxes: fixed
            .iter()
            .map(|i| body_bounds(&c.components[*i]))
            .collect(),
        contacts: Vec::new(),
        used: HashSet::new(),
        labels: HashMap::new(),
    };
    if !c.board_hidden() {
        state.boxes.push(c.main_board());
    }
    let mut fixed_legs: HashSet<String> = HashSet::new();
    {
        let holes = c.holes();
        let index = by_id(&holes);
        let all_ends = c.ends();
        for i in &fixed {
            let p = &c.components[*i];
            let map = mounted(p);
            for key in terminal_keys(p) {
                let id = end_name(p, &key);
                match map.iter().find(|(k, _)| *k == key) {
                    Some((_, hole)) => {
                        let label = state.net.find(&id);
                        state.remember(hole, label, &holes, &index);
                    }
                    None => state.contacts.push(spot(&all_ends.info(&id))?),
                }
            }
            fixed_legs.extend(map.into_iter().map(|(_, hole)| hole));
        }
        for w in &c.wires {
            for id in ends_of(w) {
                let label = state.net.find(id);
                state.remember(id, label, &holes, &index);
            }
        }
    }
    for i in &parts {
        if !stands(&c.components[*i], &c.breadboards(), &mut state, &fixed_legs) {
            mount_part(c, *i, &mut state, preferred)?;
            report.mounted_parts += 1;
        }
        let p = &c.components[*i];
        let (holes, map) = (c.holes(), mounted(p));
        let index = by_id(&holes);
        state.boxes.push(body_bounds(p));
        for key in terminal_keys(p) {
            if let Some((_, hole)) = map.iter().find(|(k, _)| *k == key) {
                let label = state.net.find(&end_name(p, &key));
                state.remember(hole, label, &holes, &index);
            }
        }
        // The holes left on its strips are for its jumpers: no later part may cover them.
        let mut buses: Vec<&str> = Vec::new();
        for (_, hole) in &map {
            let bus = holes[*index.get(hole.as_str()).ok_or(BROKEN)?].bus.as_str();
            if !buses.contains(&bus) {
                buses.push(bus);
            }
        }
        let spare = holes.iter().filter(|h| {
            buses.contains(&h.bus.as_str())
                && !state.used.contains(&h.id)
                && !held(&state.boxes, h, 8.0)
        });
        state
            .contacts
            .extend(spare.map(Hole::at).collect::<Vec<_>>());
    }

    let (holes, bodies) = (c.holes(), bodies_of(c));
    let index: HashMap<String, usize> = holes
        .iter()
        .enumerate()
        .map(|(i, h)| (h.id.clone(), i))
        .collect();
    let mut wired = wire_ends(c);
    wired.retain(|id| index.contains_key(id));
    let mut jumpers = Jumpers {
        legs: legs_of(c),
        wired,
        covered: holes.iter().map(|h| held(&bodies, h, 8.0)).collect(),
        holes,
        index,
        bodies,
        c,
        selected: &selected,
        state,
        changed: HashSet::new(),
        extensions: HashMap::new(),
        report,
    };
    jumpers.move_leads()?;
    jumpers.join(&groups, &header)?;
    jumpers.spread(all, &roots)?;
    jumpers.loopbacks()?;
    jumpers.rails(all, &header)?;
    jumpers.route(all, &roots)
}
