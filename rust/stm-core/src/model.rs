//! How big a part is on the workspace: the painted package of each catalog part, its datasheet size, and where it
//! stands over its pins (`src/model-geometry.js`, feature 62 stage 8). What draws the package stays on the JavaScript
//! side; the example layout (`exlayout.rs`) reads the same boxes.

use crate::catalog::{self, catalog_type, UNITS_PER_MM};
use crate::parts::part_shape;
use crate::place::kind;
use crate::raconfig::{out, to_num};
use serde_json::{json, Value};

/// Longest visible lead between a package edge and its pin: two thirds of an OLED module's header lead (14).
pub const LEAD_GAP: f64 = 14.0 * 2.0 / 3.0;
/// Families drawn as the bare part, without a circuit board under it.
const BARE_FAMILIES: [&str; 8] = [
    "resistor",
    "led",
    "capacitor",
    "diode",
    "dc_motor",
    "dc_supply",
    "uart",
    "servo",
];
const BARE: [&str; 14] = [
    "button-2",
    "button-4",
    "rgb-common-anode-4",
    "rgb-neopixel-4",
    "buzzer-active-2",
    "buzzer-passive-2",
    "slide-spdt-3",
    "slide-dpdt-6",
    "slide-dp3t-8",
    "sevenseg-common-cathode-10",
    "sevenseg-common-anode-10",
    "sevenseg-4digit-12",
    "stepper-bipolar-4",
    "stepper-unipolar-5",
];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bounds {
    pub left: f64,
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
}
const fn bounds(left: f64, top: f64, right: f64, bottom: f64) -> Bounds {
    Bounds {
        left,
        top,
        right,
        bottom,
    }
}
impl Bounds {
    pub fn json(&self) -> Value {
        json!({"left": out(self.left), "top": out(self.top), "right": out(self.right), "bottom": out(self.bottom)})
    }
}
fn word<'a>(v: &'a Value, key: &str) -> &'a str {
    v[key].as_str().unwrap_or("")
}
/// Whether a catalog part is drawn on a circuit board of its own.
pub fn has_board(kind: &str) -> bool {
    let Some(v) = catalog::entry(kind) else {
        return false;
    };
    let id = word(v, "id");
    !BARE_FAMILIES.contains(&word(v, "family"))
        && !["bare-", "to92", "probe", "eeprom"]
            .iter()
            .any(|part| id.contains(part))
        && !BARE.contains(&id)
}
/// Painted package bounds, excluding glow, invisible hit areas and terminal labels.
pub fn body_bounds(kind: &str) -> Option<Bounds> {
    let v = catalog::entry(kind)?;
    let (f, id) = (word(v, "family"), word(v, "id"));
    let body = &catalog::all()["CATALOG_DEFS"][kind]["body"];
    let (w, h) = (to_num(body.get("width")), to_num(body.get("height")));
    let middle = |x: f64, y: f64| bounds(-x, -y, x, y);
    if f == "slide" {
        return Some(bounds(-w / 2.0, -14.0, w / 2.0, 14.0));
    }
    if has_board(kind) {
        let right = if f == "relay" {
            (w / 2.0).max(59.0)
        } else {
            w / 2.0
        };
        return Some(bounds(-w / 2.0, -h / 2.0, right, h / 2.0));
    }
    Some(match f {
        "resistor" => middle(25.0, 10.0),
        "led" | "rgb" => bounds(-18.0, -23.0, 18.0, 13.0),
        "button" => middle(21.0, 14.0),
        "ldr" => middle(18.0, 18.0),
        "ntc" => middle(12.0, 12.0),
        "capacitor" if id.contains("electrolytic") => middle(22.0, 22.0),
        "capacitor" => middle(17.0, 15.0),
        "diode" => middle(23.0, 8.0),
        "buzzer" | "passive_buzzer" => bounds(-24.0, -28.0, 24.0, 20.0),
        "temperature" if id.contains("probe") => middle(38.0, 10.0),
        "temperature" => bounds(-20.0, -30.0, 20.0, 14.0),
        "potentiometer" => bounds(-22.0, -23.0, 22.0, 19.0),
        "dc_motor" => bounds(-36.0, -23.0, 62.0, 23.0),
        "dc_supply" => middle(42.0, 26.0),
        "servo" => bounds(-46.0, -26.0, 46.0, 24.0),
        "stepper" => middle(38.0, 32.0),
        "uart" => bounds(-18.0, -26.0, 18.0, h / 2.0 - 5.0),
        "sevenseg" => bounds(-w / 2.0 + 4.0, -h / 2.0 + 4.0, w / 2.0 - 4.0, h / 2.0 - 4.0),
        "l298n" => middle((w - 24.0).min(95.0) / 2.0, 16.0),
        _ if id.contains("eeprom") => bounds(
            -(w - 18.0) / 2.0,
            -(h - 16.0) / 2.0,
            (w - 18.0) / 2.0,
            (h - 16.0) / 2.0,
        ),
        "encoder" => middle(25.0, 23.0),
        _ => bounds(-w / 2.0, -h / 2.0, w / 2.0, h / 2.0),
    })
}
/// The catalog id a basic part is drawn as.
fn legacy(kind: &str) -> Option<&'static str> {
    catalog::all()["LEGACY_PHYSICAL"]
        .get(kind)
        .and_then(Value::as_str)
        .filter(|id| !id.is_empty())
}
/// Catalog (physical) part type a basic part is drawn as.
pub fn physical_type(kind: &str) -> Option<String> {
    legacy(kind).map(catalog_type)
}
/// Catalog id whose datasheet describes a part type (a basic part uses the package it is drawn as).
pub fn datasheet_id(kind: &str) -> Option<&'static str> {
    catalog::entry(kind)
        .and_then(|v| v["id"].as_str())
        .or_else(|| legacy(kind))
}
/// Body scale that makes the drawn package exactly the size its datasheet gives, so every part has its real size next
/// to the breadboard. The longer datasheet side goes along the drawing's longer side; a square drawing, or a size
/// marked xy, keeps the datasheet's width and height as they are.
pub fn datasheet_scale(kind: &str) -> Option<(f64, f64)> {
    let id = word(catalog::entry(kind)?, "id");
    let size = catalog::all()["PART_DATASHEETS"].get(id)?.get("size")?;
    let side = |key: &str| size.get(key).and_then(Value::as_f64).filter(|n| *n != 0.0);
    let (sw, sh) = (side("w")?, side("h")?);
    let b = body_bounds(kind)?;
    let (w, h) = (b.right - b.left, b.bottom - b.top);
    let (long, short) = (sw.max(sh) * UNITS_PER_MM, sw.min(sh) * UNITS_PER_MM);
    if size.get("xy").is_some_and(crate::raconfig::truthy) || w.max(h) / w.min(h) < 1.1 {
        return Some((sw * UNITS_PER_MM / w, sh * UNITS_PER_MM / h));
    }
    Some(if w >= h {
        (long / w, short / h)
    } else {
        (short / w, long / h)
    })
}
/// A part's body as it is displayed: how the drawing is scaled and shifted, and the box it takes from its centre.
#[derive(Clone, Debug)]
pub struct Model {
    pub reference: String,
    pub sx: f64,
    pub sy: f64,
    pub dx: f64,
    pub dy: f64,
    pub bounds: Bounds,
}
fn least(values: impl Iterator<Item = f64>) -> f64 {
    values.fold(f64::INFINITY, f64::min)
}
fn most(values: impl Iterator<Item = f64>) -> f64 {
    values.fold(f64::NEG_INFINITY, f64::max)
}
/// Which side of the part all its pins are on.
#[derive(Clone, Copy, PartialEq)]
enum Side {
    Below,
    Above,
    Right,
    Left,
    Around,
}
/// `datasheet` false gives the package at its drawing size: the footprint on the breadboard of a module raised on its
/// header.
pub fn display_model(p: &Value, datasheet: bool) -> Option<Model> {
    let kind = kind(p);
    let own = catalog::entry(kind);
    let reference = if own.is_some() {
        kind.to_string()
    } else {
        physical_type(kind)?
    };
    let b = body_bounds(&reference)?;
    let mut plain = p.clone();
    for (key, value) in [("scale", 1), ("scaleX", 1), ("scaleY", 1), ("skewX", 0)] {
        plain[key] = json!(value);
    }
    let shape = part_shape(&plain);
    let flat: Vec<f64> = shape["local"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|v| to_num(Some(v)))
        .collect();
    let terms: Vec<(f64, f64)> = flat.chunks_exact(2).map(|t| (t[0], t[1])).collect();
    let (xs, ys) = (|| terms.iter().map(|t| t.0), || terms.iter().map(|t| t.1));
    let sheet = if datasheet {
        datasheet_scale(&reference)
    } else {
        None
    };
    let (mut sx, mut sy) = sheet.unwrap_or_else(|| {
        let s = match kind {
            _ if own.is_some() => 1.0,
            "led" | "rgb" | "button" | "temperature" | "potentiometer" => 0.65,
            "resistor" | "diode" | "capacitor" => 0.7,
            _ => 0.8,
        };
        (s, s)
    });
    // Without a datasheet size, a two-lead part's body still fits between its leads (a datasheet-sized body keeps its
    // real size: radial parts and off-board parts such as a battery holder sit over their leads).
    if sheet.is_none() {
        let mut fit = 1.0;
        if terms.len() == 2 && ys().all(|y| y == 0.0) {
            let (left, right) = (least(xs()).abs(), most(xs()));
            fit = f64::min(
                1.0,
                f64::min(
                    f64::max(0.01, left - 4.0) / (b.left * sx).abs(),
                    f64::max(0.01, right - 4.0) / (b.right * sx),
                ),
            );
        } else if own.is_none() && ys().all(|y| y > 0.0) {
            fit = f64::min(1.0, f64::max(1.0, least(ys()) - 8.0) / (b.bottom * sy));
        }
        sx *= fit;
        sy *= fit;
    }
    let side = if ys().all(|y| y > 0.0) {
        Side::Below
    } else if ys().all(|y| y < 0.0) {
        Side::Above
    } else if xs().all(|x| x > 0.0) {
        Side::Right
    } else if xs().all(|x| x < 0.0) {
        Side::Left
    } else {
        Side::Around
    };
    // Pins on one side only (a module's header): that edge of the datasheet-sized package stays where the pins are.
    // A module standing on pins under its own contacts stays centred over them.
    let under = sheet.is_some()
        && own.is_some_and(|v| {
            catalog::all()["ON_CONTACT_PINS"]
                .get(word(v, "id"))
                .is_some()
        });
    let (mut dx, mut dy) = (0.0, 0.0);
    if sheet.is_some() && !under && !terms.is_empty() {
        match side {
            Side::Below => dy = b.bottom * (1.0 - sy),
            Side::Above => dy = b.top * (1.0 - sy),
            Side::Right => dx = b.right * (1.0 - sx),
            Side::Left => dx = b.left * (1.0 - sx),
            Side::Around => {}
        }
    }
    let family = catalog::entry(&reference).map_or("", |v| word(v, "family"));
    if under {
    } else if terms.len() == 2 && family == "dc_motor" {
        // A DC motor stands over its two leads, which leave it at the end with its tabs (also its drawing-size
        // footprint).
        dy = -LEAD_GAP - b.bottom * sy;
    } else if sheet.is_some() && !terms.is_empty() {
        // Pins on one side stand out of the package by at most LEAD_GAP: the body moves up to its pins.
        let gap = match side {
            Side::Below => least(ys()) - (b.bottom * sy + dy),
            Side::Above => (b.top * sy + dy) - most(ys()),
            Side::Right => least(xs()) - (b.right * sx + dx),
            Side::Left => (b.left * sx + dx) - most(xs()),
            Side::Around => 0.0,
        };
        if gap > LEAD_GAP {
            let k = gap - LEAD_GAP;
            match side {
                Side::Below => dy += k,
                Side::Above => dy -= k,
                Side::Right => dx += k,
                _ => dx -= k,
            }
        }
    }
    Some(Model {
        reference,
        sx,
        sy,
        dx,
        dy,
        bounds: bounds(
            b.left * sx + dx,
            b.top * sy + dy,
            b.right * sx + dx,
            b.bottom * sy + dy,
        ),
    })
}

/// One of this module's functions by name, with its arguments in order.
pub fn call(name: &str, args: &[Value]) -> Option<Result<Value, String>> {
    let null = Value::Null;
    let v = |i: usize| args.get(i).unwrap_or(&null);
    let said = |i: usize| v(i).as_str().unwrap_or("");
    Some(Ok(match name {
        "model_has_board" => json!(has_board(said(0))),
        "model_body_bounds" => body_bounds(said(0)).map_or(Value::Null, |b| b.json()),
        "model_datasheet_scale" => datasheet_scale(said(0))
            .map_or(Value::Null, |(x, y)| json!({"x": out(x), "y": out(y)})),
        "model_datasheet_id" => json!(datasheet_id(said(0))),
        "model_physical_type" => json!(physical_type(said(0))),
        "model_display" => display_model(v(0), v(1) != &json!(false)).map_or(Value::Null, |m| {
            json!({"referenceType": m.reference, "scale": out(m.sx), "scaleX": out(m.sx), "scaleY": out(m.sy),
                "dx": out(m.dx), "dy": out(m.dy), "bounds": m.bounds.json()})
        }),
        _ => return None,
    }))
}
