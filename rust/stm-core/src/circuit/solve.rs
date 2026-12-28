//! Solving the circuit: the equations, the operating point and what the parts show.

use super::*;

fn gaussian(a: &mut [Vec<f64>], b: &mut [f64]) -> R<Vec<f64>> {
    let size = b.len();
    for k in 0..size {
        let mut p = k;
        for i in k + 1..size {
            if a[i][k].abs() > a[p][k].abs() {
                p = i;
            }
        }
        if a[p][k].abs() < 1e-18 {
            return Err("회로 해석이 수렴하지 않습니다.".into());
        }
        a.swap(p, k);
        b.swap(p, k);
        for i in k + 1..size {
            let f = a[i][k] / a[k][k];
            if f == 0.0 || f.is_nan() {
                continue;
            }
            let (upper, lower) = a.split_at_mut(i);
            let (pivot, row) = (&upper[k], &mut lower[0]);
            for j in k + 1..size {
                row[j] -= f * pivot[j];
            }
            b[i] -= f * b[k];
        }
    }
    let mut x = vec![0.0; size];
    for i in (0..size).rev() {
        let mut s = b[i];
        for j in i + 1..size {
            s -= a[i][j] * x[j];
        }
        x[i] = s / a[i][i];
    }
    Ok(x)
}
/// A value for some of the net roots, found by the root's number (the roots are places in `Nets::ids`).
#[derive(Clone)]
struct Slots<T>(Vec<Option<T>>);
impl<T: Copy> Slots<T> {
    fn new(size: usize) -> Self {
        Slots(vec![None; size])
    }
    fn get(&self, root: usize) -> Option<T> {
        self.0.get(root).copied().flatten()
    }
    fn contains(&self, root: usize) -> bool {
        self.get(root).is_some()
    }
    fn insert(&mut self, root: usize, value: T) {
        if root >= self.0.len() {
            self.0.resize(root + 1, None);
        }
        self.0[root] = Some(value);
    }
    fn places(&self) -> impl Iterator<Item = usize> + '_ {
        (0..self.0.len()).filter(|r| self.0[*r].is_some())
    }
}
/// One solution of a circuit.
pub(super) struct Solved {
    pub(super) fault: bool,
    /// The early answer of a short between supplies: only `fault`, `warnings` and no parts.
    pub(super) shorted: bool,
    pub(super) warnings: Vec<String>,
    pub(super) diagnostics: Vec<Value>,
    pub(super) parts: Map<String, Value>,
    pub(super) current: f64,
    pub(super) capacitors: Map<String, Value>,
    pub(super) has_led: bool,
    /// The voltage of each root that is tied to the circuit's ground (`voltage(id)`).
    pub(super) volts: Vec<(usize, f64)>,
}
/// Whether something is wired to an NRST header pin of the main board (CN6-3 RESET, CN7-14).
pub(super) fn nrst_wired(project: &Value) -> R<bool> {
    if get(project, "boardId").and_then(Value::as_str) == Some("fpb-ra6e1") {
        return Ok(false);
    }
    let nrst: Vec<&str> = board_pins(get(project, "boardId"))
        .iter()
        .filter(|p| p["signal"] == "NRST")
        .map(|p| text(p, "id"))
        .collect();
    let wires = project
        .get("wires")
        .and_then(Value::as_array)
        .ok_or(BROKEN)?;
    if nrst.is_empty() {
        return Ok(false);
    }
    for w in wires {
        if w.is_null() {
            return Err(BROKEN.into());
        }
        let at = |end: &str| {
            get(w, end)
                .and_then(Value::as_str)
                .is_some_and(|e| nrst.contains(&e))
        };
        if at("from") || at("to") {
            return Ok(true);
        }
    }
    Ok(false)
}
pub(super) struct Run<'a> {
    pub(super) project: &'a Value,
    /// Whether an NRST header pin of the main board is wired (its pull-up is then part of the circuit).
    pub(super) nrst: bool,
    /// The header pins of the board being edited (`boardPin` reads them, for the target of a GPIO warning).
    pub(super) active: &'a [Value],
}
impl Run<'_> {
    pub(super) fn part(&self, id: &str) -> Option<&Value> {
        components(self.project)
            .ok()?
            .iter()
            .find(|p| get(p, "id").and_then(Value::as_str) == Some(id))
    }
    /// `<board id>.<GPIO>` pins of other boards: the board name and its header pin for messages and issue links.
    fn gpio_name(&self, pin: &str) -> String {
        let mut split = pin.split('.');
        let (id, gpio) = (
            split.next().unwrap_or(""),
            split.next().filter(|g| !g.is_empty()),
        );
        match gpio {
            None => pin.to_string(),
            Some(gpio) => {
                let name = self
                    .part(id)
                    .and_then(|p| set(p, "name"))
                    .map_or_else(|| id.to_string(), |n| show(Some(n)));
                format!("{name} {gpio}")
            }
        }
    }
    fn gpio_endpoint(&self, pin: &str) -> Value {
        let mut split = pin.split('.');
        let (id, gpio) = (
            split.next().unwrap_or(""),
            split.next().filter(|g| !g.is_empty()),
        );
        let found = match gpio {
            None => {
                let wired = self.active.iter().find(|p| {
                    p["label"] == pin
                        && p["signal"] != "NC"
                        && ["CN5", "CN6", "CN8", "CN9"].contains(&text(p, "header"))
                });
                let signal = PINS["ALIASES"]
                    .get(pin)
                    .and_then(Value::as_str)
                    .filter(|a| !a.is_empty())
                    .unwrap_or(pin);
                wired
                    .or_else(|| self.active.iter().find(|p| p["signal"] == signal))
                    .map(|p| text(p, "id").to_string())
            }
            Some(gpio) => self.part(id).and_then(|part| {
                board_part(part)?
                    .iter()
                    .find(|(_, signal)| signal == gpio)
                    .map(|(key, _)| format!("devboard:{id}:{key}"))
            }),
        };
        found.map_or_else(undefined, |id| json!(id))
    }
}
fn solve_once(
    run: &Run,
    nets: &mut Nets,
    gpio: &Value,
    pressed: &Value,
    transient: &Value,
) -> R<Solved> {
    let project = run.project;
    let mut b = Builder {
        nets,
        known: Vec::new(),
        roots: Vec::new(),
        seen: HashSet::new(),
        branches: Vec::new(),
        drivers: Vec::new(),
        warnings: Vec::new(),
    };
    let mut diagnostics: Vec<Value> = Vec::new();
    b.fixed("signal:GND", 0.0);
    for p in ["3V3", "VDD", "AVDD", "IOREF"] {
        b.fixed(&format!("signal:{p}"), 3.3);
    }
    for p in ["5V", "U5V"] {
        b.fixed(&format!("signal:{p}"), 5.0);
    }
    if !b.warnings.is_empty() {
        return Ok(Solved {
            fault: true,
            shorted: true,
            warnings: unique(&b.warnings),
            diagnostics,
            parts: Map::new(),
            current: 0.0,
            capacitors: Map::new(),
            has_led: false,
            volts: Vec::new(),
        });
    }
    // A pin the program has not set is an input and adds nothing: only the pins that are set are gone through, in
    // the order of the pin table, then the pins of the other STM32 boards (keyed `<board id>.<pin>`) in their own.
    let set_pins = || gpio.as_object().into_iter().flat_map(|g| g.keys());
    let mut own: Vec<(usize, &String)> = set_pins()
        .filter_map(|k| GPIO_AT.get(k.as_str()).map(|at| (*at, k)))
        .collect();
    own.sort();
    let others = set_pins().filter(|k| k.contains('.'));
    for pin in own.into_iter().map(|(_, k)| k).chain(others) {
        let Some(g) = get(gpio, pin).filter(|g| truthy(g)) else {
            continue;
        };
        let (mode, signal) = (text(g, "mode"), format!("signal:{pin}"));
        if mode == "OUTPUT" && !(on(g, "openDrain") && n(g, "value") > 0.0) {
            let drive = format!("drive:{pin}");
            b.fixed(&drive, set(g, "value").map_or(0.0, |v| to_num(Some(v))));
            b.branch(
                &signal,
                &drive,
                40.0,
                Branch {
                    gpio: Some(pin.clone()),
                    ..Branch::default()
                },
            );
        } else if mode == "INPUT_PULLUP" {
            b.plain(&signal, "signal:3V3", 40000.0);
        } else if mode == "INPUT_PULLDOWN" {
            b.plain(&signal, "signal:GND", 40000.0);
        }
        if mode == "OUTPUT" && on(g, "pull") {
            let up = get(g, "pull").and_then(num) == Some(1.0);
            b.plain(
                &signal,
                if up { "signal:3V3" } else { "signal:GND" },
                40000.0,
            );
        }
    }
    // The on-board parts of the NUCLEO-64 (MB1136 C-04 sheets 3 and 5): B1 USER pulls PC13 LOW through R29 100 Ω
    // against R30 4.7 kΩ (C15 is not modeled), and the green LD2 loads PA5 through R31 510 Ω (SB21 closed).
    let onboard = |b: &mut Builder, prefix: &str, user: bool| {
        b.plain(&format!("{prefix}PC13"), "signal:3V3", 4700.0);
        if user {
            b.plain(&format!("{prefix}PC13"), "signal:GND", 100.0);
        }
        b.branch(
            &format!("{prefix}PA5"),
            "signal:GND",
            510.0,
            Branch {
                diode: true,
                vf: 2.1,
                ..Branch::default()
            },
        );
    };
    let parts = components(project)?;
    // FPB-RA6E1, from the board's schematic (Design Package D018122_04 Issue 2.0, BOM 2021-06-18): S1 shorts P205 to
    // GND and R17 10 kΩ pulls P205 up to 3.3 V; green LED1/LED2 on P408/P407 through R5/R11 10 kΩ to GND; the I2C
    // pull-ups R1/R2 2.2 kΩ on P400/P401 (E7/E8 closed); and P014 — the Arduino header's RESET pin (J2-3), not the
    // MCU's RES# — pulled up by R4 10 kΩ.
    if get(project, "boardId").and_then(Value::as_str) == Some("fpb-ra6e1") {
        if on(pressed, "SW1") {
            b.plain("signal:P205", "signal:GND", 100.0);
        }
        b.plain("signal:P205", "signal:3V3", 10000.0);
        for pin in ["P408", "P407"] {
            b.branch(
                &format!("signal:{pin}"),
                "signal:GND",
                10000.0,
                Branch {
                    diode: true,
                    vf: 2.1,
                    ..Branch::default()
                },
            );
        }
        for pin in ["P400", "P401"] {
            b.plain(&format!("signal:{pin}"), "signal:3V3", 2200.0);
        }
        b.plain("signal:P014", "signal:3V3", 10000.0);
    } else {
        onboard(&mut b, "signal:", on(pressed, "USER"));
        // NRST header pins (CN6-3 RESET, CN7-14): the MCU's internal pull-up (about 40 kΩ) once something is wired
        // to them, so a button to GND pulls the line LOW and the sessions reset the MCU.
        if run.nrst {
            b.plain("signal:NRST", "signal:3V3", 40000.0);
        }
    }
    // Other STM32 boards have the same B1 and LD2 (`<id>.USER` while pressed).
    for p in parts {
        if p.is_null() {
            return Err(BROKEN.into());
        }
        if text(p, "type") == "devboard" && board_part(p).is_some() {
            let id = part_id(p);
            onboard(
                &mut b,
                &format!("signal:{id}."),
                on(pressed, &format!("{id}.USER")),
            );
        }
    }
    for p in parts {
        part_branches(&mut b, p, transient)?;
    }
    // The pins of each L298N as roots (its state is read from the voltages while the circuit is solved).
    let mut at = 0;
    for p in parts {
        if text(p, "type") == "l298n" {
            let id = part_id(p);
            let mut pins = [0; 14];
            for (k, slot) in pins.iter_mut().enumerate().skip(1) {
                *slot = b.nets.find(&format!("part:{id}:p{k}"));
            }
            let grounded = pins[2] == b.nets.find("signal:GND");
            b.drivers[at] = Driver { pins, grounded };
            at += 1;
        }
    }
    let Builder {
        nets,
        known,
        roots,
        branches,
        drivers,
        mut warnings,
        ..
    } = b;
    let mut fixed = Slots::new(nets.ids.len());
    for (r, v) in &known {
        fixed.insert(*r, *v);
    }
    let unknown: Vec<usize> = roots
        .iter()
        .copied()
        .filter(|r| !fixed.contains(*r))
        .collect();
    let mut index = Slots::new(nets.ids.len());
    for (i, r) in unknown.iter().enumerate() {
        index.insert(*r, i);
    }
    let mut volt = fixed.clone();
    for r in &unknown {
        volt.insert(*r, 0.0);
    }
    // A voltage that is not there reads as JavaScript reads `undefined` in arithmetic: not a number.
    let at_root = |volt: &Slots<f64>, r: usize| volt.get(r).unwrap_or(f64::NAN);
    let or_zero = |volt: &Slots<f64>, r: usize| volt.get(r).unwrap_or(0.0);
    let l298_on = |volt: &Slots<f64>, br: &Branch| -> bool {
        let Some((driver, channel, input, high)) = br.l298 else {
            return true;
        };
        let d = &drivers[driver];
        let state = l298_state(&|k| volt.get(d.pins[k]), d.grounded, f64::NAN);
        let c = &state.1[channel];
        c.0 && c.1[input] == Some(u8::from(high))
    };
    let relay_on = |volt: &Slots<f64>, br: &Branch| -> bool {
        let Some((supply, ground, input, normally_open)) = br.relay else {
            return true;
        };
        let (s, g, i) = (
            at_root(volt, supply),
            at_root(volt, ground),
            at_root(volt, input),
        );
        (s - g >= 4.5 && s - g <= 5.5 && i - g >= 2.0) == normally_open
    };
    let supplied = |volt: &Slots<f64>, br: &Branch| -> bool {
        match br.sensor {
            None => true,
            Some((supply, ground, least, most)) => {
                let v = or_zero(volt, supply) - or_zero(volt, ground);
                v >= least && v <= most
            }
        }
    };
    let size = unknown.len();
    let mut converged = false;
    for _ in 0..80 {
        let mut a = vec![vec![0.0; size]; size];
        let mut z = vec![0.0; size];
        for (i, row) in a.iter_mut().enumerate() {
            row[i] = 1e-10; // Numerical shunt, 10 GΩ.
        }
        for br in &branches {
            let conducting = l298_on(&volt, br)
                && relay_on(&volt, br)
                && (!br.diode || at_root(&volt, br.a) - at_root(&volt, br.b) > br.vf)
                && supplied(&volt, br);
            let g = if conducting { 1.0 / br.r } else { 1e-10 };
            let offset = if !conducting {
                0.0
            } else if br.diode {
                br.vf
            } else {
                br.emf.unwrap_or(0.0)
            };
            let (i, j) = (index.get(br.a), index.get(br.b));
            if let Some(i) = i {
                a[i][i] += g;
                match j {
                    Some(j) => a[i][j] -= g,
                    None => z[i] += g * fixed.get(br.b).ok_or(BROKEN)?,
                }
                z[i] += g * offset;
            }
            if let Some(j) = j {
                a[j][j] += g;
                match i {
                    Some(i) => a[j][i] -= g,
                    None => z[j] += g * fixed.get(br.a).ok_or(BROKEN)?,
                }
                z[j] -= g * offset;
            }
        }
        let x = gaussian(&mut a, &mut z)?;
        let mut diff = 0.0;
        for (i, r) in unknown.iter().enumerate() {
            diff = most(diff, (volt.get(*r).unwrap_or(0.0) - x[i]).abs());
            volt.insert(*r, x[i]);
        }
        if diff < 1e-7 {
            converged = true;
            break;
        }
    }
    if !converged {
        warnings.push("회로가 수렴하지 않았습니다. LED 방향과 연결을 확인하세요.".into());
    }
    let mut warn = |warnings: &mut Vec<String>, message: String, target: Value| {
        diagnostics.push(json!({"message": message, "target": target}));
        warnings.push(message);
    };
    let mut reads: Map<String, Value> = Map::new();
    let mut max_current = 0.0;
    for br in &branches {
        let powered = supplied(&volt, br);
        let dv = at_root(&volt, br.a) - at_root(&volt, br.b);
        let i = if !l298_on(&volt, br) || !powered || !relay_on(&volt, br) {
            0.0
        } else if br.diode {
            most(0.0, (dv - br.vf) / br.r)
        } else {
            (dv - br.emf.unwrap_or(0.0)) / br.r
        };
        let lit = if br.buzzer {
            json!(dv >= 2.0)
        } else if br.led {
            json!(i > 0.00008)
        } else {
            undefined()
        };
        let mut read = Map::new();
        read.insert("voltage".into(), out(dv));
        read.insert("current".into(), out(i));
        read.insert("on".into(), lit.clone());
        read.insert("power".into(), out((dv * i).abs()));
        if br.sensor.is_some() {
            read.insert("powered".into(), json!(powered));
        }
        if br.led {
            read.insert("led".into(), json!(true));
        }
        if let Some(id) = &br.id {
            match &br.channel {
                Some(channel) => {
                    let total = reads.entry(id.clone()).or_insert_with(
                        || json!({"voltage": 0, "current": 0, "power": 0, "on": false, "channels": {}}),
                    );
                    let channels = total
                        .get_mut("channels")
                        .and_then(Value::as_object_mut)
                        .ok_or(BROKEN)?;
                    channels.insert(channel.clone(), Value::Object(read));
                    let (v, c, w) = (n(total, "voltage"), n(total, "current"), n(total, "power"));
                    total["voltage"] = out(most(v, dv));
                    total["current"] = out(if br.pot { most(c, i.abs()) } else { c + i });
                    total["power"] = out(w + (dv * i).abs());
                    if !get(total, "on").is_some_and(truthy) {
                        total["on"] = lit;
                    }
                }
                None => {
                    reads.insert(id.clone(), Value::Object(read));
                }
            }
        }
        if let Some(driver) = &br.driver {
            if i.abs() > 2.0 {
                let part = run.part(driver).ok_or(BROKEN)?;
                warn(
                    &mut warnings,
                    format!(
                        "{}: L298N 출력 전류 2 A 초과. 단락·부하를 확인하세요.",
                        show(get(part, "name"))
                    ),
                    json!({"type": "part", "id": driver}),
                );
            }
        }
        if let Some(name) = br.supply.as_ref().filter(|s| truthy(s)) {
            if i.abs() > 2.0 {
                warn(
                    &mut warnings,
                    format!(
                        "{}: 외부 전원 전류 2 A 초과. 단락·부하를 확인하세요.",
                        show(Some(name))
                    ),
                    json!({"type": "part", "id": br.id}),
                );
            }
        }
        if let Some((name, id)) = br.contact.as_ref().filter(|c| truthy(&c.0)) {
            if i.abs() > 1.0 {
                warn(
                    &mut warnings,
                    format!(
                        "{}: 접점 전류 1 A 초과. 부하와 전원 배선을 확인하세요.",
                        show(Some(name))
                    ),
                    json!({"type": "part", "id": id}),
                );
            }
        }
        if let Some(pin) = &br.gpio {
            if i.abs() > 0.02 {
                warn(
                    &mut warnings,
                    format!(
                        "{}: GPIO 전류 {} mA. 저항과 배선을 확인하세요.",
                        run.gpio_name(pin),
                        fixed1(i.abs() * 1000.0)
                    ),
                    json!({"type": "endpoint", "id": run.gpio_endpoint(pin)}),
                );
            }
        }
        if br.led && i > 0.02 {
            let id = br.id.clone().unwrap_or_default();
            let name = match br.id.as_deref().and_then(|id| run.part(id)) {
                Some(p) => show(get(p, "name")),
                None => "undefined".into(),
            };
            let channel = br
                .channel
                .as_ref()
                .map_or(String::new(), |c| format!(" {c}"));
            warn(
                &mut warnings,
                format!(
                    "{name}{channel}: LED 전류 {} mA. 직렬 저항을 늘리세요.",
                    fixed1(i * 1000.0)
                ),
                json!({"type": "part", "id": if br.id.is_some() { json!(id) } else { undefined() }}),
            );
        }
        if br.id.is_some() {
            max_current = most(max_current, i.abs());
        }
    }
    for p in parts {
        if text(p, "type") == "resistor" {
            let id = part_id(p);
            if reads.get(&id).is_some_and(|r| n(r, "power") > 0.25) {
                warn(
                    &mut warnings,
                    format!(
                        "{}: 저항 소비 전력이 0.25 W를 넘습니다.",
                        show(get(p, "name"))
                    ),
                    json!({"type": "part", "id": get(p, "id")}),
                );
            }
        }
    }
    // Only expose ground-referenced voltages. An isolated circuit must not read as ground.
    let mut anchored = Slots::new(nets.ids.len());
    for (r, _) in &known {
        anchored.insert(*r, ());
    }
    let mut changed = true;
    while changed {
        changed = false;
        for br in &branches {
            if !l298_on(&volt, br) {
                continue;
            }
            if anchored.contains(br.a) && !anchored.contains(br.b) {
                anchored.insert(br.b, ());
                changed = true;
            }
            if anchored.contains(br.b) && !anchored.contains(br.a) {
                anchored.insert(br.a, ());
                changed = true;
            }
        }
    }
    let voltage = |nets: &mut Nets, id: &str| -> Option<f64> {
        let r = nets.find(id);
        if anchored.contains(r) {
            volt.get(r)
        } else {
            None
        }
    };
    let mut capacitors = Map::new();
    let mut driver = 0;
    for p in parts {
        let id = part_id(p);
        match text(p, "type") {
            "l298n" => {
                let d = &drivers[driver];
                driver += 1;
                let pins: Vec<Option<f64>> = (0..14)
                    .map(|k| {
                        if k == 0 {
                            None
                        } else {
                            voltage(nets, &format!("part:{id}:p{k}"))
                        }
                    })
                    .collect();
                let state = l298_state(&|k| pins[k], d.grounded, 0.0);
                let read = reads
                    .get_mut(&id)
                    .and_then(Value::as_object_mut)
                    .ok_or(BROKEN)?;
                read.insert("powered".into(), json!(state.0));
                let channels: Map<String, Value> = L298
                    .iter()
                    .zip(&state.1)
                    .map(|(c, s)| {
                        let inputs: Vec<Value> =
                            s.1.iter()
                                .map(|l| l.map_or(Value::Null, |l| json!(l)))
                                .collect();
                        (
                            c.name.clone(),
                            json!({"enabled": s.0, "inputs": inputs, "mode": s.2}),
                        )
                    })
                    .collect();
                read.insert("channels".into(), Value::Object(channels));
                read.insert("on".into(), json!(state.0));
            }
            "capacitor" => {
                let (va, vb) = (
                    voltage(nets, &format!("part:{id}:a")),
                    voltage(nets, &format!("part:{id}:b")),
                );
                let charge = match (va, vb) {
                    (Some(va), Some(vb)) => out(va - vb),
                    _ => get(transient, "capacitors")
                        .filter(|c| !c.is_null())
                        .and_then(|c| set(c, &id))
                        .cloned()
                        .unwrap_or(json!(0)),
                };
                if !reads.get(&id).is_some_and(truthy) {
                    reads.insert(
                        id.clone(),
                        json!({"voltage": charge, "current": 0, "power": 0, "on": false}),
                    );
                }
                capacitors.insert(id, charge);
            }
            "potentiometer" => {
                let across = voltage(nets, &format!("part:{id}:p3")).unwrap_or(0.0)
                    - voltage(nets, &format!("part:{id}:p1")).unwrap_or(0.0);
                let read = reads.get_mut(&id).filter(|r| r.is_object()).ok_or(BROKEN)?;
                read["voltage"] = out(across);
            }
            _ => {}
        }
    }
    let volts = anchored
        .places()
        .filter_map(|r| volt.get(r).map(|v| (r, v)))
        .collect();
    Ok(Solved {
        fault: !converged,
        shorted: false,
        warnings: unique(&warnings),
        diagnostics,
        parts: reads,
        current: max_current,
        capacitors,
        has_led: branches.iter().any(|br| br.led),
        volts,
    })
}
/// `[...new Set(list)]`.
fn unique(list: &[String]) -> Vec<String> {
    let mut seen = Vec::new();
    for item in list {
        if !seen.contains(item) {
            seen.push(item.clone());
        }
    }
    seen
}
/// The current through a part (or one of its channels) of a solution, 0 when it has none.
fn current_of(s: &Solved, id: &str, channel: Option<&str>) -> f64 {
    if s.fault {
        return 0.0;
    }
    let part = s.parts.get(id);
    let read = match channel {
        Some(ch) => part
            .and_then(|p| get(p, "channels"))
            .and_then(|c| get(c, ch)),
        None => part,
    };
    read.and_then(|r| set(r, "current"))
        .map_or(0.0, |c| to_num(Some(c)))
}
/// The solution of a circuit for the pins a program drives. PWM outputs (`pwm: {duty}`) are solved at their
/// average voltage, which suits motors, filters and ADC reads. An LED only conducts above its forward voltage, so
/// its current is the average of the PWM high and low phases instead: for each PWM pin the circuit is also solved
/// with that pin high and low, and the LED current follows that pin's duty.
pub(super) fn solve_circuit(
    run: &Run,
    nets: &mut Nets,
    gpio: &Value,
    pressed: &Value,
    transient: &Value,
) -> R<Solved> {
    let mut result = solve_once(run, nets, gpio, pressed, transient)?;
    if result.fault || !result.has_led || on(transient, "pwmPhase") {
        return Ok(result);
    }
    let pwm: Vec<(&String, &Value, f64)> = gpio
        .as_object()
        .into_iter()
        .flatten()
        .filter(|(_, g)| text(g, "mode") == "OUTPUT" && on(g, "pwm"))
        .map(|(pin, g)| (pin, g, n(&g["pwm"], "duty")))
        .filter(|(_, _, duty)| *duty > 0.0 && *duty < 1.0)
        .collect();
    if pwm.is_empty() {
        return Ok(result);
    }
    let mut phase = transient.as_object().cloned().unwrap_or_default();
    phase.insert("pwmPhase".into(), json!(true));
    let phase = Value::Object(phase);
    // (part id, channel) of every LED read, in the order of the parts and their channels.
    let mut leds: Vec<(String, Option<String>)> = Vec::new();
    for (id, read) in &result.parts {
        if on(read, "led") {
            leds.push((id.clone(), None));
        }
        for (ch, c) in get(read, "channels")
            .and_then(Value::as_object)
            .into_iter()
            .flatten()
        {
            if on(c, "led") {
                leds.push((id.clone(), Some(ch.clone())));
            }
        }
    }
    let now = |s: &Solved, led: &(String, Option<String>)| -> f64 {
        let part = s.parts.get(&led.0);
        let read = match &led.1 {
            Some(ch) => part
                .and_then(|p| get(p, "channels"))
                .and_then(|c| get(c, ch)),
            None => part,
        };
        read.map_or(f64::NAN, |r| n(r, "current"))
    };
    let mut change = vec![0.0; leds.len()];
    for (pin, g, duty) in &pwm {
        let with = |value: Value| -> Value {
            let mut driven = g.as_object().cloned().unwrap_or_default();
            driven.insert("value".into(), value);
            driven.shift_remove("pwm");
            let mut all = gpio.as_object().cloned().unwrap_or_default();
            all.insert((*pin).clone(), Value::Object(driven));
            Value::Object(all)
        };
        let high = solve_once(run, nets, &with(out(n(g, "value") / duty)), pressed, &phase)?;
        let low = solve_once(run, nets, &with(json!(0)), pressed, &phase)?;
        for (i, led) in leds.iter().enumerate() {
            let (hi, lo) = (
                current_of(&high, &led.0, led.1.as_deref()),
                current_of(&low, &led.0, led.1.as_deref()),
            );
            change[i] += lo + duty * (hi - lo) - now(&result, led);
        }
    }
    for (i, led) in leds.iter().enumerate() {
        let current = most(0.0, now(&result, led) + change[i]);
        let part = result.parts.get_mut(&led.0).ok_or(BROKEN)?;
        let read = match &led.1 {
            Some(ch) => part
                .get_mut("channels")
                .and_then(|c| c.get_mut(ch))
                .ok_or(BROKEN)?,
            None => part,
        };
        read["current"] = out(current);
        read["on"] = json!(current > 0.00008);
    }
    for read in result.parts.values_mut() {
        if !get(read, "channels").is_some_and(truthy) || on(read, "led") {
            continue;
        }
        let channels: Vec<Value> = read["channels"]
            .as_object()
            .map(|c| c.values().cloned().collect())
            .unwrap_or_default();
        read["on"] = json!(channels.iter().any(|c| on(c, "on")));
        if channels.iter().all(|c| on(c, "led")) {
            read["current"] = out(channels.iter().fold(0.0, |a, c| a + n(c, "current")));
        }
    }
    Ok(result)
}
