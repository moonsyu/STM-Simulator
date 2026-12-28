//! The L298N module.

use super::*;

pub(super) struct Channel {
    pub(super) name: String,
    en: usize,
    pub(super) inputs: [usize; 2],
    pub(super) outputs: [usize; 2],
}
pub(super) static L298: LazyLock<Vec<Channel>> = LazyLock::new(|| {
    let pin = |v: &Value| v.as_u64().unwrap_or(0) as usize;
    crate::catalog::all()["L298_CHANNELS"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|c| Channel {
            name: text(c, "name").to_string(),
            en: pin(&c["en"]),
            inputs: [pin(&c["inputs"][0]), pin(&c["inputs"][1])],
            outputs: [pin(&c["outputs"][0]), pin(&c["outputs"][1])],
        })
        .collect()
});
/// What an L298N does with the voltages on its pins: (powered, per channel (enabled, the levels of its inputs,
/// mode)).
pub(super) type L298State = (bool, Vec<(bool, [Option<u8>; 2], &'static str)>);
/// `absent`: what a pin without a voltage counts as in the comparisons — not a number while the circuit is being
/// solved (the JavaScript read `undefined` there), 0 for the solved circuit (it read `null`).
pub(super) fn l298_state(
    v: &dyn Fn(usize) -> Option<f64>,
    grounded: bool,
    absent: f64,
) -> L298State {
    let (g, vm, logic) = (v(2), v(1), v(3));
    let powered = match (g, vm, logic) {
        (Some(g), Some(vm), Some(logic)) => {
            grounded
                && g.abs() < 0.1
                && vm - g >= 6.0
                && vm - g <= 24.0
                && logic - g >= 4.5
                && logic - g <= 5.5
        }
        _ => false,
    };
    let g0 = g.unwrap_or(absent);
    let top = logic.unwrap_or(absent) - g0;
    let level = |pin: usize| -> Option<u8> {
        let x = v(pin)?;
        let d = x - g0;
        if d >= 2.3 && d <= top + 0.01 {
            Some(1)
        } else if (-0.3..=1.5).contains(&d) {
            Some(0)
        } else {
            None
        }
    };
    let channels = L298
        .iter()
        .map(|c| {
            let (en, inputs) = (level(c.en), [level(c.inputs[0]), level(c.inputs[1])]);
            let valid = en.is_some() && (en == Some(0) || inputs.iter().all(Option::is_some));
            let enabled = powered && en == Some(1) && valid;
            let mode = if !powered {
                "unpowered"
            } else if !valid {
                "invalid"
            } else if !enabled {
                "coast"
            } else if inputs[0] == inputs[1] {
                "brake"
            } else if inputs[0] == Some(1) {
                "forward"
            } else {
                "reverse"
            };
            (enabled, inputs, mode)
        })
        .collect();
    (powered, channels)
}
