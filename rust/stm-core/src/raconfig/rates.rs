//! Clocks, bit rates and timer counts.

use super::*;

fn pow2(n: u32) -> f64 {
    (1u64 << n) as f64
}
/// A clock of an RA MCU configuration in Hz: the family's default clock with the configuration's own values.
pub(super) fn clock_hz_of(clock: Option<&Value>, key: &str) -> f64 {
    let own = clock.and_then(Value::as_object);
    let field = |name: &str| -> f64 {
        match own.and_then(|o| o.get(name)) {
            Some(v) => to_num(Some(v)),
            None => CLOCK_DEFAULT
                .iter()
                .find(|(k, _)| *k == name)
                .map_or(f64::NAN, |(_, v)| *v),
        }
    };
    field("hocoMHz") * 1e6 / field("pllDiv") * field("pllMul") / field(&format!("{key}Div"))
}
pub fn clock_hz(mcu: &Value, key: Option<&Value>) -> Result<f64, String> {
    family_check(mcu.get("family"))?;
    let key = match there(key) {
        None => "pclkd".to_string(),
        Some(k) => show(Some(k)),
    };
    Ok(clock_hz_of(mcu.get("clock").filter(|c| truthy(c)), &key))
}
/// RSPI bit-rate settings (SPBR, SPCMD0.BRDV) for `rate` from PCLKA, as R_SPI_CalculateBitrate and RASC compute
/// them: the smallest divider PCLKA / (2 x (SPBR + 1) x 2^BRDV) not faster than the rate.
pub fn spi_bitrate(pclka: f64, rate: f64, shown_rate: &str) -> Result<Value, String> {
    let divider = (pclka / rate).ceil();
    if rate.is_nan() || rate <= 0.0 || divider > 4096.0 {
        return Err(format!(
            "SPI {shown_rate} bps: PCLKA {} MHz로 만들 수 없는 속도입니다(최저 {} bps).",
            js_number(pclka / 1e6),
            js_number((pclka / 4096.0).ceil())
        ));
    }
    if divider < 2.0 {
        return Ok(json!({"spbr": 0, "brdv": 0, "actual": out(pclka / 2.0)}));
    }
    let mut brdv = 0u32;
    while brdv < 3 && divider > f64::from(512u32 << brdv) {
        brdv += 1;
    }
    let step = 2.0 * pow2(brdv);
    let spbr = (divider / step).ceil() - 1.0;
    Ok(json!({"spbr": out(spbr), "brdv": brdv, "actual": out(pclka / (step * (spbr + 1.0)))}))
}
/// SCI simple SPI (clock synchronous) bit-rate settings, as R_SCI_SPI_CalculateBitrate computes them without MDDR:
/// PCLKA / (4 x 4^CKS x (BRR + 1)), the largest rate not above `rate`.
pub fn sci_spi_bitrate(pclka: f64, rate: f64, shown_rate: &str) -> Result<Value, String> {
    if rate.is_nan() || rate <= 0.0 || rate < (pclka / 65536.0).ceil() {
        return Err(format!(
            "Simple SPI {shown_rate} bps: PCLKA {} MHz로 만들 수 없는 속도입니다(최저 {} bps).",
            js_number(pclka / 1e6),
            js_number((pclka / 65536.0).ceil())
        ));
    }
    let (mut cks, mut brr) = (0u32, 0.0);
    while cks < 4 {
        brr = (pclka / (pow2(2 * (cks + 1)) * rate)).ceil() - 1.0;
        if brr <= 255.0 {
            break;
        }
        cks += 1;
    }
    Ok(
        json!({"cks": cks, "brr": out(brr), "actual": out(pclka / (pow2(2 * (cks + 1)) * (brr + 1.0)))}),
    )
}
/// (cks, brh, brl, actual, duty) of the RIIC bit rate: 50 % duty with 120 ns rise and fall, as RASC computes them.
pub(super) fn iic_clock_parts(
    pclkb: f64,
    rate: Option<&Value>,
) -> Result<(u32, f64, f64, f64, f64), String> {
    let table = rate
        .and_then(Value::as_str)
        .and_then(|r| IIC_RATES.iter().find(|(k, _)| *k == r))
        .map(|(_, hz)| *hz);
    let hz = table.unwrap_or_else(|| to_num(rate));
    for cks in 0..8u32 {
        let reference = pclkb / pow2(cks);
        let counts = js_round((1.0 / hz - 240e-9) * reference) - 2.0;
        if (2.0..=62.0).contains(&counts) {
            let brl = (counts / 2.0).ceil();
            let brh = counts - brl;
            return Ok((
                cks,
                brh,
                brl,
                1.0 / ((brh + brl + 2.0) / reference + 240e-9),
                (brh + 1.0) / (brh + brl + 2.0) * 100.0,
            ));
        }
    }
    let shown = match table {
        Some(hz) => js_number(hz),
        None => show(rate),
    };
    Err(format!(
        "I²C {shown} Hz: PCLKB {} MHz로 만들 수 없는 속도입니다.",
        js_number(pclkb / 1e6)
    ))
}
pub fn iic_clock(pclkb: f64, rate: Option<&Value>) -> Result<Value, String> {
    let (cks, brh, brl, actual, duty) = iic_clock_parts(pclkb, rate)?;
    Ok(
        json!({"cks": cks, "brh": out(brh), "brl": out(brl), "actual": out(actual), "duty": out(duty)}),
    )
}
/// r_iic_slave clock settings: the master drives SCL, so the slave uses only the reference clock and the low width —
/// the same CKS and ICBRL as the master at that rate, and no noise filter stages.
pub fn iic_slave_clock(pclkb: f64, rate: Option<&Value>) -> Result<Value, String> {
    let (cks, _, brl, _, _) = iic_clock_parts(pclkb, rate)?;
    Ok(json!({"cks": cks, "brl": out(brl), "filter": 0}))
}
/// Seconds of a period in a unit (`{Hz: 1/period, …}[unit]`); a unit that is not one gives NaN.
fn seconds_of(period: f64, unit: &str) -> f64 {
    match unit {
        "Hz" => 1.0 / period,
        "kHz" => 1.0 / (period * 1e3),
        "s" => period,
        "ms" => period / 1e3,
        "us" => period / 1e6,
        _ => f64::NAN,
    }
}
/// AGT count source, divider and period counts for a period, PCLKB first, then LOCO (as RASC offers them).
pub fn agt_counts(pclkb: f64, channel: &str, period: f64, unit: &str) -> Result<Value, String> {
    let seconds = seconds_of(period, unit);
    let mut options: Vec<(&str, f64, u32)> = vec![
        ("PCLKB", pclkb, 0),
        ("PCLKB", pclkb / 2.0, 1),
        ("PCLKB", pclkb / 8.0, 3),
    ];
    options.extend((0..8u32).map(|d| ("LOCO", LOCO_HZ / pow2(d), d)));
    for (source, hz, div) in options {
        let counts = js_round(seconds * hz);
        if counts.is_finite() && (2.0..=65536.0).contains(&counts) {
            return Ok(
                json!({"source": source, "div": div, "counts": out(counts), "hz": out(hz / counts)}),
            );
        }
    }
    Err(format!("AGT{channel}: 주기는 PCLKB 2카운트 이상, LOCO/128로 65536카운트(약 256초) 이하로 정하세요."))
}
/// GPT period/duty in counts with the smallest clock divider that fits, as RASC computes it.
pub fn gpt_counts(
    pclkd: f64,
    channel: &str,
    wide: bool,
    period: f64,
    unit: &str,
    duty: f64,
) -> Result<Value, String> {
    let raw = pclkd * seconds_of(period, unit);
    let max = if wide { 4_294_967_296.0 } else { 65536.0 };
    if !raw.is_finite() || raw < 2.0 {
        return Err(format!(
            "GPT{channel}: 주기가 너무 짧습니다(PCLKD {} MHz).",
            js_number(pclkd / 1e6)
        ));
    }
    for div in GPT_DIVIDERS {
        let counts = js_round(raw / pow2(div));
        if counts <= max {
            return Ok(
                json!({"div": div, "counts": out(counts), "duty": out(js_round(counts * duty / 100.0)), "hz": out(pclkd / pow2(div) / counts)}),
            );
        }
    }
    Err(format!(
        "GPT{channel}: 주기가 너무 깁니다({}비트, 최대 분주 1024).",
        if wide { 32 } else { 16 }
    ))
}
/// The CAN bit timing (r_can can_bit_timing_cfg_t) that gives `kbps` exactly from `pclkb_hz`: bit rate = PCLKB / (BRP
/// × (1 + TSEG1 + TSEG2)) with 8-25 time quanta, TSEG1 1-16, TSEG2 1-8, TSEG1 > TSEG2 >= SJW; the sample point
/// (1 + TSEG1) / TQ nearest 80 % (on a tie the larger TQ count), SJW = min(4, TSEG2). Null when no setting gives the
/// rate exactly.
pub fn can_timing(pclkb_hz: f64, kbps: f64) -> Value {
    let rate = kbps * 1000.0;
    if !rate.is_finite() || rate.fract() != 0.0 || rate <= 0.0 {
        return Value::Null;
    }
    // (brp, tseg1, tseg2, tq, sample, off)
    let mut best: Option<(f64, u32, u32, u32, f64, f64)> = None;
    for tq in 8..=25u32 {
        let brp = pclkb_hz / (rate * f64::from(tq));
        if !brp.is_finite() || brp.fract() != 0.0 || !(1.0..=1024.0).contains(&brp) {
            continue;
        }
        for tseg2 in 1..=8u32 {
            let Some(tseg1) = (tq - 1)
                .checked_sub(tseg2)
                .filter(|t| (1..=16).contains(t) && *t > tseg2)
            else {
                continue;
            };
            let sample = f64::from(1 + tseg1) / f64::from(tq);
            let off = (sample - 0.8).abs();
            let better = match best {
                None => true,
                Some(b) => off < b.5 - 1e-12 || ((off - b.5).abs() <= 1e-12 && tq > b.3),
            };
            if better {
                best = Some((brp, tseg1, tseg2, tq, sample, off));
            }
        }
    }
    match best {
        None => Value::Null,
        Some((brp, tseg1, tseg2, tq, sample, _)) => {
            json!({"brp": out(brp), "tseg1": tseg1, "tseg2": tseg2, "sjw": tseg2.min(4), "tq": tq, "sample": out(sample)})
        }
    }
}
