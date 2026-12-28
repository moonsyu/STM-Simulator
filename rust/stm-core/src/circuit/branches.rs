//! The branches (resistances, sources, drivers) each part puts between its pins.

use super::*;

#[derive(Clone, Default)]
pub(super) struct Branch {
    pub(super) a: usize,
    pub(super) b: usize,
    pub(super) r: f64,
    pub(super) id: Option<String>,
    pub(super) emf: Option<f64>,
    pub(super) vf: f64,
    pub(super) diode: bool,
    pub(super) led: bool,
    pub(super) buzzer: bool,
    pub(super) pot: bool,
    pub(super) channel: Option<String>,
    pub(super) gpio: Option<String>,
    /// (supply, ground, least, most): on only while the supply is in range.
    pub(super) sensor: Option<(usize, usize, f64, f64)>,
    /// (supply, ground, input, normally open).
    pub(super) relay: Option<(usize, usize, usize, bool)>,
    pub(super) contact: Option<(Value, Value)>,
    pub(super) supply: Option<Value>,
    /// (the roots of the module's pins 1 – 13, grounded, channel, input, high) and the part that drives.
    pub(super) l298: Option<(usize, usize, usize, bool)>,
    pub(super) driver: Option<String>,
}
/// The pins of an L298N as the roots they are on, and whether its ground pin is on the circuit's ground.
pub(super) struct Driver {
    pub(super) pins: [usize; 14],
    pub(super) grounded: bool,
}
pub(super) struct Builder<'a> {
    pub(super) nets: &'a mut Nets,
    pub(super) known: Vec<(usize, f64)>,
    pub(super) roots: Vec<usize>,
    pub(super) seen: HashSet<usize>,
    pub(super) branches: Vec<Branch>,
    pub(super) drivers: Vec<Driver>,
    pub(super) warnings: Vec<String>,
}
impl Builder<'_> {
    fn note(&mut self, root: usize) {
        if self.seen.insert(root) {
            self.roots.push(root);
        }
    }
    pub(super) fn value(&self, root: usize) -> Option<f64> {
        self.known.iter().find(|k| k.0 == root).map(|k| k.1)
    }
    pub(super) fn fixed(&mut self, id: &str, v: f64) {
        let r = self.nets.find(id);
        match self.value(r) {
            Some(had) if (had - v).abs() > 0.01 => self
                .warnings
                .push("전원 단락: 서로 다른 전압의 전원 또는 GND가 직접 연결되었습니다.".into()),
            Some(_) => {
                if let Some(k) = self.known.iter_mut().find(|k| k.0 == r) {
                    k.1 = v;
                }
            }
            None => self.known.push((r, v)),
        }
        self.note(r);
    }
    pub(super) fn branch(&mut self, a: &str, b: &str, r: f64, mut extra: Branch) {
        let (aa, bb) = (self.nets.find(a), self.nets.find(b));
        self.note(aa);
        self.note(bb);
        extra.a = aa;
        extra.b = bb;
        extra.r = r;
        self.branches.push(extra);
    }
    pub(super) fn plain(&mut self, a: &str, b: &str, r: f64) {
        self.branch(a, b, r, Branch::default());
    }
    pub(super) fn sensor(
        &mut self,
        supply: &str,
        ground: &str,
        least: f64,
        most: f64,
    ) -> Option<(usize, usize, f64, f64)> {
        Some((self.nets.find(supply), self.nets.find(ground), least, most))
    }
}
pub(super) fn of(id: &str) -> Branch {
    Branch {
        id: Some(id.to_string()),
        ..Branch::default()
    }
}
static MODULES: LazyLock<(Vec<String>, Vec<String>)> = LazyLock::new(|| {
    let list = |key: &str| {
        crate::devdefs::tables()[key]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|k| k.as_str().map(String::from))
            .collect()
    };
    (list("MODULE_DEVICES"), list("I2C_DEVICES"))
});
static SEGMENTS: LazyLock<Vec<String>> = LazyLock::new(|| {
    crate::parts::tables()["PART_DEFS"]["sevenseg"]["labels"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|l| l.as_str().map(String::from))
        .collect()
});
pub(super) static GPIO: LazyLock<Vec<String>> = LazyLock::new(|| {
    PINS["ALL_GPIO_PINS"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|l| l.as_str().map(String::from))
        .collect()
});
/// Where each GPIO name is in the pin table.
pub(super) static GPIO_AT: LazyLock<HashMap<String, usize>> = LazyLock::new(|| {
    GPIO.iter()
        .enumerate()
        .map(|(i, pin)| (pin.clone(), i))
        .collect()
});

/// Additional catalog device branches use the same net solver as legacy parts (`catalogBranches`).
fn catalog_branches(b: &mut Builder, p: &Value) -> R<()> {
    let id = part_id(p);
    let pin = |n: usize| format!("part:{id}:p{n}");
    let (kind, variant) = (text(p, "type"), text(p, "catalogVariant"));
    let state = |key: &str| -> R<Option<&Value>> {
        let s = get(p, "catalogState")
            .filter(|s| !s.is_null())
            .ok_or(BROKEN)?;
        Ok(get(s, key))
    };
    if ["catalog_can", "catalog_i2s", "wireless"].contains(&kind) {
        b.branch(&pin(1), &pin(2), 10000.0, of(&id));
    }
    // HC-05 STATE: low before pairing, high once paired.
    if variant == "hc05-bluetooth-6" {
        let sensor = b.sensor(&pin(1), &pin(2), 3.3, 6.0);
        let emf = Some(if on(p, "linked") { 3.3 } else { 0.0 });
        b.branch(
            &pin(6),
            &pin(2),
            100.0,
            Branch {
                sensor,
                emf,
                ..Branch::default()
            },
        );
    }
    match kind {
        "catalog_i2s" => {
            b.plain(&pin(7), &pin(1), 1_000_000.0);
            b.plain(&pin(7), &pin(2), 100_000.0);
        }
        "catalog_singlewire" => {
            b.branch(&pin(1), &pin(2), 10000.0, of(&id));
            if variant == "urm09-trig-3" {
                b.plain(&pin(3), &pin(2), 100_000.0);
            }
            if state("low")?.is_some_and(truthy) {
                b.plain(&pin(3), &pin(2), 30.0);
            }
            if state("high")?.is_some_and(truthy) {
                b.branch(
                    &pin(3),
                    &pin(2),
                    40.0,
                    Branch {
                        emf: Some(3.3),
                        ..Branch::default()
                    },
                );
            }
        }
        "catalog_tm1637" => {
            b.branch(&pin(1), &pin(2), 10000.0, of(&id));
            for n in [3, 4] {
                b.plain(&pin(n), &pin(1), 10000.0);
            }
            if state("ack")?.is_some_and(truthy) {
                b.plain(&pin(4), &pin(2), 20.0);
            }
        }
        "catalog_encoder" => {
            let quad = state("quad")?.filter(|q| truthy(q));
            for (i, n) in [1, 3].into_iter().enumerate() {
                let level = match quad {
                    Some(q) => there(q.get(i)).is_some_and(truthy),
                    None => true,
                };
                if !level {
                    b.plain(&pin(n), &pin(2), 1.0);
                }
            }
            if on(p, "switch") {
                b.plain(&pin(4), &pin(5), 1.0);
            }
        }
        "catalog_stepper" => {
            if variant.contains("bipolar") {
                b.branch(&pin(1), &pin(2), 68.0, of(&id));
                b.plain(&pin(3), &pin(4), 68.0);
            } else {
                for n in 2..=5 {
                    b.branch(&pin(1), &pin(n), 50.0, of(&id));
                }
            }
        }
        "catalog_uln" => {
            b.branch(&pin(5), &pin(6), 10000.0, of(&id));
            for i in 0..4 {
                b.plain(&pin(i + 1), &pin(6), 10000.0);
                let sensor = b.sensor(&pin(i + 1), &pin(6), 2.0, 5.5);
                b.branch(
                    &pin(i + 8),
                    &pin(6),
                    4.0,
                    Branch {
                        sensor,
                        ..Branch::default()
                    },
                );
            }
        }
        "catalog_digits" => {
            for d in 0..4 {
                for (seg, letter) in "abcdefg.".chars().enumerate() {
                    b.branch(
                        &pin(seg + 1),
                        &pin(d + 9),
                        12.0,
                        Branch {
                            diode: true,
                            led: true,
                            vf: 1.8,
                            channel: Some(format!("{d}:{letter}")),
                            ..of(&id)
                        },
                    );
                }
            }
        }
        _ => {}
    }
    if variant == "servo-feedback-4" {
        let sensor = b.sensor(&pin(1), &pin(2), 4.5, 5.5);
        let angle = state("angle")?
            .filter(|a| !a.is_null())
            .map_or(90.0, |a| to_num(Some(a)));
        b.branch(
            &pin(4),
            &pin(2),
            100.0,
            Branch {
                sensor,
                emf: Some(angle / 180.0 * 3.3),
                ..Branch::default()
            },
        );
    }
    if variant == "motor-driver-hat" {
        let outputs = state("outputs")?.filter(|o| !o.is_null());
        for n in [6, 7, 8, 9] {
            let sensor = b.sensor(&pin(5), &pin(2), 6.0, 12.0);
            let emf = outputs
                .and_then(|o| there(o.get(n - 6)))
                .filter(|v| !v.is_null())
                .map_or(0.0, |v| to_num(Some(v)));
            b.branch(
                &pin(n),
                &pin(2),
                0.5,
                Branch {
                    sensor,
                    emf: Some(emf),
                    ..Branch::default()
                },
            );
        }
    }
    Ok(())
}
/// The branches of one part (the body of the loop over the parts in `solveOnce`).
pub(super) fn part_branches(b: &mut Builder, p: &Value, transient: &Value) -> R<()> {
    if p.is_null() {
        return Err(BROKEN.into());
    }
    let id = part_id(p);
    let (a, bb) = (format!("part:{id}:a"), format!("part:{id}:b"));
    let pin = |n: usize| format!("part:{id}:p{n}");
    let (kind, variant) = (text(p, "type"), text(p, "catalogVariant"));
    catalog_branches(b, p)?;
    if kind == "catalog_analog" {
        b.plain(&pin(1), &pin(2), 10000.0);
        let variant = get(p, "catalogVariant")
            .and_then(Value::as_str)
            .ok_or(BROKEN)?;
        let resistance = if variant.starts_with("ntc") {
            ntc_resistance(n(p, "temperature"))
        } else {
            ldr_resistance(n(p, "lux"))
        };
        b.plain(&pin(3), &pin(1), resistance);
        b.plain(&pin(3), &pin(2), 10000.0);
        if variant == "ldr-comparator-4" {
            let sensor = b.sensor(&pin(1), &pin(2), 2.7, 5.5);
            let lux = set(p, "lux").map_or(100.0, |v| to_num(Some(v)));
            b.branch(
                &pin(4),
                &pin(2),
                100.0,
                Branch {
                    sensor,
                    emf: Some(if lux > 100.0 { 3.3 } else { 0.0 }),
                    ..Branch::default()
                },
            );
        }
    }
    if variant == "mcp4725-6" {
        let state = get(p, "catalogState")
            .filter(|s| !s.is_null())
            .ok_or(BROKEN)?;
        let emf = set(state, "voltage").map_or(0.0, |v| to_num(Some(v)));
        b.branch(
            &pin(5),
            &pin(2),
            1.0,
            Branch {
                emf: Some(emf),
                ..Branch::default()
            },
        );
    }
    if kind == "l298n" {
        b.plain(&pin(1), &pin(2), 10000.0);
        b.branch(&pin(3), &pin(2), 1000.0, of(&id));
        for k in [4, 5, 6, 7, 8, 9] {
            b.plain(&pin(k), &pin(2), 1_000_000.0);
        }
        let driver = b.drivers.len();
        b.drivers.push(Driver {
            pins: [0; 14],
            grounded: false,
        });
        for (c, channel) in L298.iter().enumerate() {
            for (i, output) in channel.outputs.iter().enumerate() {
                for high in [false, true] {
                    b.branch(
                        &pin(*output),
                        &pin(if high { 1 } else { 2 }),
                        0.5,
                        Branch {
                            emf: Some(if high { -1.0 } else { 1.0 }),
                            l298: Some((driver, c, i, high)),
                            driver: Some(id.clone()),
                            ..Branch::default()
                        },
                    );
                }
            }
        }
    }
    match kind {
        "dc_supply" => b.branch(
            &a,
            &bb,
            0.1,
            Branch {
                emf: Some(n(p, "voltage")),
                supply: Some(crate::project::raw(get(p, "name"))),
                ..of(&id)
            },
        ),
        "dc_motor" => b.branch(&a, &bb, 24.0, of(&id)),
        "resistor" => b.branch(&a, &bb, n(p, "value"), of(&id)),
        "ldr" => b.branch(&a, &bb, ldr_resistance(n(p, "lux")), of(&id)),
        "ntc" => b.branch(&a, &bb, ntc_resistance(n(p, "temperature")), of(&id)),
        _ => {}
    }
    if MODULES.0.iter().any(|m| m == kind) {
        b.branch(&pin(1), &pin(2), 10000.0, of(&id));
        if MODULES.1.iter().any(|m| m == kind) {
            for k in [3, 4] {
                b.plain(&pin(k), &pin(1), 10000.0);
            }
        }
        if kind == "joystick" {
            for (k, pos) in [(3, n(p, "axisX")), (4, n(p, "axisY"))] {
                b.plain(&pin(k), &pin(2), most(0.01, 10000.0 * pos / 100.0));
                b.plain(&pin(k), &pin(1), most(0.01, 10000.0 * (1.0 - pos / 100.0)));
            }
        }
        if kind == "joystick" || kind == "encoder" {
            b.plain(&pin(5), &pin(1), 10000.0);
            if on(p, "switch") {
                b.plain(&pin(5), &pin(2), 1.0);
            }
        }
        if kind == "encoder" {
            let signals = get(transient, "deviceSignals")
                .filter(|s| !s.is_null())
                .and_then(|s| set(s, &id));
            for k in [3, 4] {
                b.plain(&pin(k), &pin(1), 10000.0);
                let low = match signals {
                    Some(s) => there(s.get(k - 3)).and_then(num) == Some(0.0),
                    None => false,
                };
                if low {
                    b.plain(&pin(k), &pin(2), 1.0);
                }
            }
        }
        if kind == "pir" {
            let sensor = b.sensor(&pin(1), &pin(2), 4.5, 5.5);
            b.branch(
                &pin(3),
                &pin(2),
                100.0,
                Branch {
                    sensor,
                    emf: Some(if on(p, "motion") { 3.3 } else { 0.0 }),
                    ..Branch::default()
                },
            );
        }
        if kind == "relay" {
            for (k, normally_open) in [(5, true), (6, false)] {
                let relay = Some((
                    b.nets.find(&pin(1)),
                    b.nets.find(&pin(2)),
                    b.nets.find(&pin(3)),
                    normally_open,
                ));
                let contact = Some((
                    crate::project::raw(get(p, "name")),
                    crate::project::raw(get(p, "id")),
                ));
                b.branch(
                    &pin(4),
                    &pin(k),
                    0.1,
                    Branch {
                        relay,
                        contact,
                        ..Branch::default()
                    },
                );
            }
        }
        let inputs: &[usize] = match kind {
            "servo" | "relay" => &[3],
            "motor" | "matrix" => &[3, 4, 5],
            "stepper" => &[3, 4, 5, 6],
            "tft" => &[3, 4, 5, 6, 7],
            _ => &[],
        };
        for k in inputs {
            if *k == 3 && (kind == "tft" || kind == "matrix") {
                b.plain(&pin(*k), &pin(1), 100_000.0);
            } else {
                b.plain(&pin(*k), &pin(2), 1_000_000.0);
            }
        }
    }
    match kind {
        "led" => {
            let vf = match text(p, "color") {
                "green" => 2.1,
                "blue" => 2.8,
                "yellow" => 2.0,
                _ => 1.8,
            };
            b.branch(
                &a,
                &bb,
                12.0,
                Branch {
                    diode: true,
                    led: true,
                    vf,
                    ..of(&id)
                },
            );
        }
        "diode" => b.branch(
            &a,
            &bb,
            1.0,
            Branch {
                diode: true,
                vf: 0.7,
                ..of(&id)
            },
        ),
        "buzzer" => b.branch(
            &a,
            &bb,
            1000.0,
            Branch {
                buzzer: true,
                ..of(&id)
            },
        ),
        "passive_buzzer" => b.branch(&a, &bb, 1e6, of(&id)),
        _ => {}
    }
    if kind == "capacitor" && n(transient, "dt") > 0.0 {
        let charge = get(transient, "capacitors")
            .filter(|c| !c.is_null())
            .and_then(|c| set(c, &id))
            .map_or(0.0, |v| to_num(Some(v)));
        b.branch(
            &a,
            &bb,
            n(transient, "dt") / (n(p, "value") * 1e-6),
            Branch {
                emf: Some(charge),
                ..of(&id)
            },
        );
    }
    if kind == "potentiometer" {
        let (value, position) = (n(p, "value"), n(p, "position"));
        b.branch(
            &pin(1),
            &pin(2),
            most(0.01, value * position / 100.0),
            Branch {
                channel: Some("1–2".into()),
                pot: true,
                ..of(&id)
            },
        );
        b.branch(
            &pin(2),
            &pin(3),
            most(0.01, value * (1.0 - position / 100.0)),
            Branch {
                channel: Some("2–3".into()),
                pot: true,
                ..of(&id)
            },
        );
    }
    let anode = on(p, "commonAnode");
    if kind == "rgb" {
        for (k, channel, vf) in [(1, "r", 1.8), (3, "g", 2.1), (4, "b", 2.8)] {
            let (from, to) = if anode { (2, k) } else { (k, 2) };
            b.branch(
                &pin(from),
                &pin(to),
                12.0,
                Branch {
                    diode: true,
                    led: true,
                    vf,
                    channel: Some(channel.into()),
                    ..of(&id)
                },
            );
        }
    }
    if kind == "sevenseg" {
        for (i, label) in SEGMENTS.iter().enumerate() {
            if !label.starts_with('K') {
                let (from, to) = if anode { (3, i + 1) } else { (i + 1, 3) };
                b.branch(
                    &pin(from),
                    &pin(to),
                    12.0,
                    Branch {
                        diode: true,
                        led: true,
                        vf: 1.8,
                        channel: Some(label.clone()),
                        ..of(&id)
                    },
                );
            }
        }
    }
    if kind == "lcd" {
        b.branch(&pin(2), &pin(1), 4200.0, of(&id));
        b.branch(
            &pin(15),
            &pin(16),
            220.0,
            Branch {
                diode: true,
                vf: 2.1,
                ..Branch::default()
            },
        );
    }
    if ["uart", "i2c", "spi"].contains(&kind) {
        b.branch(&pin(1), &pin(2), 10000.0, of(&id));
    }
    if kind == "i2c" {
        b.plain(&pin(3), &pin(1), 10000.0);
        b.plain(&pin(4), &pin(1), 10000.0);
    }
    if kind == "temperature" || kind == "ultrasonic" {
        let temp = kind == "temperature";
        let (gnd, output) = (pin(if temp { 3 } else { 4 }), pin(if temp { 2 } else { 3 }));
        b.plain(&pin(1), &gnd, if temp { 200_000.0 } else { 2500.0 });
        let sensor = b.sensor(&pin(1), &gnd, if temp { 2.7 } else { 4.5 }, 5.5);
        let echo = get(transient, "echoHigh")
            .filter(|e| !e.is_null())
            .and_then(|e| get(e, &id))
            .is_some_and(truthy);
        let emf = if temp {
            0.5 + 0.01 * n(p, "temperature")
        } else if echo {
            5.0
        } else {
            0.0
        };
        b.branch(
            &output,
            &gnd,
            100.0,
            Branch {
                sensor,
                emf: Some(emf),
                ..of(&id)
            },
        );
    }
    Ok(())
}
