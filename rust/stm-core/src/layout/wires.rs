//! The wires of a layout: the routes around part bodies, one colour per net, and how good a layout is.

use super::*;
use crate::parts::terminal_keys;
use std::collections::HashMap;

pub(crate) type Bends = Vec<(f64, f64)>;
pub(crate) fn points_json(points: &[(f64, f64)]) -> Value {
    Value::Array(
        points
            .iter()
            .map(|p| json!({"x": out(p.0), "y": out(p.1)}))
            .collect(),
    )
}
/// The bends of the wires `chosen` (indices) on the lattice router; the other wires stay as they are.
pub(crate) fn route(
    c: &Circuit,
    chosen: &[usize],
    bodies: &[Area],
    origin: (f64, f64),
) -> R<Vec<Bends>> {
    let picked: Vec<Value> = chosen.iter().map(|i| c.wires[*i].clone()).collect();
    let stay: Vec<Value> = (0..c.wires.len())
        .filter(|i| !chosen.contains(i))
        .map(|i| c.wires[i].clone())
        .collect();
    let bodies: Vec<_> = bodies.iter().map(Area::sides).collect();
    match crate::ends::route_project(&c.ends(), &picked, &stay, &bodies, origin, 2.0)? {
        crate::route::Routed::Done(points, _) => Ok(points
            .iter()
            .map(|flat| flat.chunks_exact(2).map(|q| (q[0], q[1])).collect())
            .collect()),
        crate::route::Routed::Failed(_) => {
            Err("부품을 가리지 않는 배선 경로를 찾지 못했습니다.".into())
        }
    }
}
/// The first terminal hole: where the router's lattice starts.
pub(crate) fn origin_of(holes: &[Hole]) -> (f64, f64) {
    holes
        .iter()
        .find(|h| !h.rail())
        .map_or((0.0, 0.0), Hole::at)
}
/// Re-routes the wires of an arranged circuit on the lattice router; keeps the old bends where it fails. `feet`: the
/// footprints the plan worked with, by part.
pub(crate) fn reroute(c: &mut Circuit, feet: &HashMap<String, Area>) {
    // Wires end on the terminals of a module wired directly, on top of it: such a module is no obstacle.
    let bodies: Vec<Area> = c
        .parts()
        .filter(|p| contacts(p).0.is_empty())
        .map(|p| {
            let local = feet
                .get(text(p, "id"))
                .copied()
                .unwrap_or_else(|| body(p, false));
            turned(p, &local)
        })
        .collect();
    let origin = origin_of(&c.holes());
    let all: Vec<usize> = (0..c.wires.len()).collect();
    if let Ok(routed) = route(c, &all, &bodies, origin) {
        put_points(c, &all, &routed);
    }
}
/// Writes the bends into the wires, as long as there are not too many.
pub(crate) fn put_points(c: &mut Circuit, chosen: &[usize], routed: &[Bends]) {
    let mut of: HashMap<String, usize> = HashMap::new();
    for (k, i) in chosen.iter().enumerate() {
        of.insert(text(&c.wires[*i], "id").to_string(), k);
    }
    for i in chosen {
        let points = &routed[of[text(&c.wires[*i], "id")]];
        if points.len() <= 32 {
            c.wires[*i]["points"] = points_json(points);
        }
    }
}
/// A body box turned with its part (a part has no scale of its own in an example).
pub(crate) fn turned(p: &Value, local: &Area) -> Area {
    let turn = p
        .get("rotation")
        .filter(|v| truthy(v))
        .map_or(0.0, |v| to_num(Some(v)));
    let r = turn * std::f64::consts::PI / 180.0;
    let (cos, sin) = (crate::jsmath::cos(r), crate::jsmath::sin(r));
    let (px, py) = (num(p, "x"), num(p, "y"));
    Area::of(
        &local
            .corners()
            .map(|(x, y)| (px + x * cos - y * sin, py + x * sin + y * cos)),
    )
}
/// One colour per net on an arranged circuit: black ground, red supplies, distinct signal colours.
pub(crate) fn recolor(c: &mut Circuit) -> R<()> {
    let mut nets = c.nets()?;
    let header = c.header();
    let ys: HashMap<String, f64> = crate::ends::board_pins(&c.active)
        .iter()
        .map(|p| (text(p, "id").to_string(), num(p, "y")))
        .collect();
    let mut roots: Vec<usize> = Vec::new();
    for w in &c.wires {
        let root = nets.find(text(w, "from"));
        if !roots.contains(&root) {
            roots.push(root);
        }
    }
    let mut rows: Vec<(usize, f64)> = Vec::new();
    for root in roots {
        let own = header.iter().filter(|(id, _)| nets.find(id) == root);
        rows.push((root, least(own.map(|(id, _)| ys[id]))));
    }
    rows.sort_by(|a, b| by(a.1 - b.1));
    let mut colors: HashMap<usize, &str> = HashMap::new();
    let mut index = 0;
    for (root, _) in rows {
        let signals: Vec<&str> = header
            .iter()
            .filter(|(id, signal)| signal != "NC" && nets.find(id) == root)
            .map(|(_, signal)| plain(signal))
            .collect();
        let color = if signals.contains(&"GND") {
            GROUND
        } else if signals.iter().any(|s| is_supply(s)) {
            POWER
        } else {
            index += 1;
            SIGNAL_COLORS[(index - 1) % SIGNAL_COLORS.len()]
        };
        colors.insert(root, color);
    }
    for w in &mut c.wires {
        if let Some(color) = colors.get(&nets.find(text(w, "from"))) {
            w["color"] = json!(color);
        }
    }
    Ok(())
}

/// Canonical netlist (board pins and part terminals grouped by net) for comparing layouts.
pub(crate) fn signature(c: &Circuit) -> R<Vec<Vec<String>>> {
    let mut nets = c.nets()?;
    let mut ids: Vec<String> = Vec::new();
    if !c.board_hidden() {
        ids.extend(
            c.header()
                .into_iter()
                .filter(|(_, signal)| signal != "NC")
                .map(|(id, _)| id),
        );
    }
    for p in c.parts() {
        ids.extend(terminal_keys(p).iter().map(|k| end_name(p, k)));
    }
    let mut groups: HashMap<usize, Vec<String>> = HashMap::new();
    for id in ids {
        groups.entry(nets.find(&id)).or_default().push(id);
    }
    let mut all: Vec<Vec<String>> = groups.into_values().filter(|g| g.len() > 1).collect();
    for group in &mut all {
        group.sort();
    }
    all.sort();
    Ok(all)
}
/// Right-angle crossings of a layout's wires.
pub(crate) fn crossings(c: &Circuit) -> R<u32> {
    type Segment = ((f64, f64), (f64, f64));
    let ends = c.ends();
    let mut wires: Vec<Vec<Segment>> = Vec::new();
    for w in &c.wires {
        let [from, to] = ends_of(w);
        let mut path = vec![spot(&ends.info(from))?];
        for p in w
            .get("points")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            path.push((num(p, "x"), num(p, "y")));
        }
        path.push(spot(&ends.info(to))?);
        wires.push(path.windows(2).map(|q| (q[0], q[1])).collect());
    }
    let mut count = 0;
    for (i, one) in wires.iter().enumerate() {
        for other in &wires[i + 1..] {
            for s in one {
                for t in other {
                    let (level, other_level) = (s.0 .1 == s.1 .1, t.0 .1 == t.1 .1);
                    if level == other_level {
                        continue;
                    }
                    let (h, v) = if level { (s, t) } else { (t, s) };
                    let (x, y) = (v.0 .0, h.0 .1);
                    if x > h.0 .0.min(h.1 .0)
                        && x < h.0 .0.max(h.1 .0)
                        && y > v.0 .1.min(v.1 .1)
                        && y < v.0 .1.max(v.1 .1)
                    {
                        count += 1;
                    }
                }
            }
        }
    }
    Ok(count)
}

pub(crate) fn segment_hits(a: (f64, f64), b: (f64, f64), r: &Area) -> bool {
    if a.0 == b.0 {
        return a.0 > r.left && a.0 < r.right && a.1.max(b.1) > r.top && a.1.min(b.1) < r.bottom;
    }
    if a.1 == b.1 {
        return a.1 > r.top && a.1 < r.bottom && a.0.max(b.0) > r.left && a.0.min(b.0) < r.right;
    }
    let (mut low, mut high) = (0.0f64, 1.0f64);
    for (start, end, min, max) in [(a.0, b.0, r.left, r.right), (a.1, b.1, r.top, r.bottom)] {
        let delta = end - start;
        if delta.abs() < 1e-10 {
            if start <= min || start >= max {
                return false;
            }
            continue;
        }
        let (t1, t2) = ((min - start) / delta, (max - start) / delta);
        low = low.max(t1.min(t2));
        high = high.min(t1.max(t2));
        if low >= high {
            return false;
        }
    }
    low < high
}
/// What a wire has to go around: the bodies, and the terminals of every part.
pub(crate) fn obstacles(
    leads: &[(f64, f64)],
    a: (f64, f64),
    b: (f64, f64),
    bodies: &[Area],
    terminals: bool,
) -> Vec<Area> {
    // A wire end in a body's 6 px margin keeps the bare body as obstacle; one under the body ignores it (else no route
    // can leave that hole).
    let inside = |r: &Area, m: f64| [a, b].iter().any(|p| r.holds(p.0, p.1, m));
    let mut boxes: Vec<Area> = bodies
        .iter()
        .filter(|r| !inside(r, 0.0))
        .map(|r| {
            let m = if inside(r, 6.0) { 0.0 } else { 6.0 };
            Area {
                left: r.left - m,
                right: r.right + m,
                top: r.top - m,
                bottom: r.bottom + m,
            }
        })
        .collect();
    if terminals {
        for q in leads {
            if gap(*q, a) < 0.01 || gap(*q, b) < 0.01 {
                continue;
            }
            boxes.push(Area {
                left: q.0 - 4.0,
                right: q.0 + 4.0,
                top: q.1 - 4.0,
                bottom: q.1 + 4.0,
            });
        }
    }
    boxes
}
fn unique_sorted(values: Vec<f64>) -> Vec<f64> {
    let mut all = values;
    all.sort_by(|a, b| by(a - b));
    all.dedup();
    all
}
/// The bends of one wire around the bodies and terminals: a path of two or three legs where one is clear, else the
/// shortest way through the lanes beside them.
pub(crate) fn route_around(
    leads: &[(f64, f64)],
    a: (f64, f64),
    b: (f64, f64),
    bodies: &[Area],
    terminals: bool,
) -> R<Bends> {
    let boxes = obstacles(leads, a, b, bodies, terminals);
    let clear = |p: (f64, f64), q: (f64, f64)| !boxes.iter().any(|r| segment_hits(p, q, r));
    let mut routes: Vec<Bends> = Vec::new();
    let mut add = |points: Bends| {
        if points.windows(2).all(|p| clear(p[0], p[1])) {
            routes.push(points);
        }
    };
    add(vec![a, (a.0, b.1), b]);
    add(vec![a, (b.0, a.1), b]);
    let middle = a.0 + (b.0 - a.0) * 0.47;
    for x in std::iter::once(middle).chain(boxes.iter().flat_map(|r| [r.left - 2.0, r.right + 2.0]))
    {
        add(vec![a, (x, a.1), (x, b.1), b]);
    }
    for y in boxes.iter().flat_map(|r| [r.top - 2.0, r.bottom + 2.0]) {
        add(vec![a, (a.0, y), (b.0, y), b]);
    }
    let length = |ps: &Bends| {
        ps.windows(2).fold(0.0, |n, p| {
            n + (p[1].0 - p[0].0).abs() + (p[1].1 - p[0].1).abs()
        }) + ps.len() as f64 * 5.0
    };
    routes.sort_by(|x, y| by(length(x) - length(y)));
    if let Some(best) = routes.first() {
        return Ok(best[1..best.len() - 1].to_vec());
    }
    // Visibility-grid fallback for a crowded board. Edges lie outside package bounds, so an automatically generated
    // wire never disappears under a part.
    let along = |ends: [f64; 2], sides: fn(&Area) -> [f64; 2]| {
        unique_sorted(
            ends.into_iter()
                .chain(boxes.iter().flat_map(|r| {
                    let [low, high] = sides(r);
                    [low - 2.0, high + 2.0]
                }))
                .collect(),
        )
    };
    let xs = along([a.0, b.0], |r| [r.left, r.right]);
    let ys = along([a.1, b.1], |r| [r.top, r.bottom]);
    let (nx, ny) = (xs.len(), ys.len());
    let node = |p: (f64, f64)| {
        let i = xs.iter().position(|x| *x == p.0)?;
        Some(ys.iter().position(|y| *y == p.1)? * nx + i)
    };
    let (Some(start), Some(end)) = (node(a), node(b)) else {
        return Err(BROKEN.into());
    };
    let place = |id: usize| (xs[id % nx], ys[id / nx]);
    let mut dist = vec![f64::INFINITY; nx * ny];
    let mut previous = vec![usize::MAX; nx * ny];
    let mut done = vec![false; nx * ny];
    dist[start] = 0.0;
    let mut queue = vec![start];
    while !queue.is_empty() {
        queue.sort_by(|x, y| by(dist[*y] - dist[*x]));
        let Some(id) = queue.pop() else { break };
        if done[id] {
            continue;
        }
        done[id] = true;
        if id == end {
            break;
        }
        let (x, y, p) = (id % nx, id / nx, place(id));
        let next = [
            (x > 0).then(|| id - 1),
            (x + 1 < nx).then(|| id + 1),
            (y > 0).then(|| id - nx),
            (y + 1 < ny).then(|| id + nx),
        ];
        for n in next.into_iter().flatten() {
            let q = place(n);
            if done[n] || !clear(p, q) {
                continue;
            }
            let cost = dist[id] + (p.0 - q.0).abs() + (p.1 - q.1).abs();
            if cost < dist[n] {
                dist[n] = cost;
                previous[n] = id;
                queue.push(n);
            }
        }
    }
    // A lead boxed in by neighbouring pins (relay, 7-segment rows) may pass between pins, never through a body.
    if dist[end].is_infinite() {
        if terminals {
            return route_around(leads, a, b, bodies, false);
        }
        return Err("부품을 가리지 않는 예제 배선 경로를 찾지 못했습니다.".into());
    }
    let mut path = Vec::new();
    let mut id = end;
    while id != usize::MAX {
        path.push(place(id));
        id = previous[id];
    }
    path.reverse();
    let last = path.len() - 1;
    let simple: Bends = (0..path.len())
        .filter(|i| {
            *i == 0 || *i == last || {
                let (before, p, after) = (path[i - 1], path[*i], path[i + 1]);
                (p.0 != before.0 || p.0 != after.0) && (p.1 != before.1 || p.1 != after.1)
            }
        })
        .map(|i| path[i])
        .collect();
    if simple.len() > 34 {
        return Err(
            "예제 배선 경로가 너무 복잡합니다. 빵판 주변에 여유 공간을 확보해 주세요.".into(),
        );
    }
    Ok(simple[1..simple.len() - 1].to_vec())
}
