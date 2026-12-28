//! The functions the JavaScript side calls.

use super::*;

// SAFETY of the uses: the address is the one `stm_air_new` answered, kept by the JavaScript hub and freed only when that
// is collected.
macro_rules! at {
    ($ptr:expr) => {
        unsafe { &mut *$ptr }
    };
}
#[no_mangle]
pub extern "C" fn stm_air_new() -> *mut Air {
    Box::into_raw(Box::new(Air::new()))
}
#[no_mangle]
pub extern "C" fn stm_air_free(air: *mut Air) {
    drop(unsafe { Box::from_raw(air) });
}
/// The modules in the circuit now: (module, the part's baud, its loss rate) of each in the input.
#[no_mangle]
pub extern "C" fn stm_air_parts(air: *mut Air) {
    let air = at!(air);
    input(|i| {
        air.order.clear();
        for x in i.chunks_exact(3) {
            let m = x[0] as usize;
            air.modules[m].part_baud = x[1];
            air.modules[m].loss = x[2];
            air.order.push(m);
        }
    });
}
/// Time goes on, with the four voltages of each module in the input: → powered 1 | connected 2 | LED 4 | another status
/// text 8 of each; answers whether something happened (`wireless_events`).
#[no_mangle]
pub extern "C" fn stm_air_advance(air: *mut Air, us: f64) -> u32 {
    let air = at!(air);
    let pins: Vec<Pins> = input(|i| {
        i.chunks_exact(4)
            .map(|x| [x[0], x[1], x[2], x[3]])
            .collect()
    });
    air.advance(us, &pins);
    let mut shown = VecDeque::new();
    for m in air.order.clone() {
        let status = air.status(m);
        let module = &mut air.modules[m];
        let other = module.status != status;
        module.status = status;
        let linked = module.bt().is_some_and(|b| b.peer.is_some());
        let flags = [module.powered, linked, module.led(us), other];
        shown.push_back(
            (0..4)
                .map(|i| f64::from(u8::from(flags[i]) << i))
                .sum::<f64>(),
        );
    }
    answer(|o| o.extend(shown));
    u32::from(!air.events.is_empty())
}
/// Bytes on a UART line: in the input whether each module's RXD is on it, then (when, byte) of each byte. → how many
/// modules took them.
#[no_mangle]
pub extern "C" fn stm_air_transmit(air: *mut Air, baud: f64) -> u32 {
    let air = at!(air);
    let modules = air.order.len();
    let (wired, frames) = input(|i| {
        let (wired, frames) = i.split_at(modules.min(i.len()));
        (
            wired.iter().map(|w| *w != 0.0).collect::<Vec<_>>(),
            frames
                .chunks_exact(2)
                .map(|f| (f[0], f[1] as u8))
                .collect::<Vec<_>>(),
        )
    });
    air.transmit(&frames, baud, &wired)
}
/// Whether something waits in `wireless_events`.
#[no_mangle]
pub extern "C" fn stm_air_waits(air: *mut Air) -> u32 {
    u32::from(!at!(air).events.is_empty())
}
/// A module's UART speed (0), or whether it has power (1).
#[no_mangle]
pub extern "C" fn stm_air_module(air: *mut Air, m: u32, what: u32) -> f64 {
    let module = &at!(air).modules[m as usize];
    if what == 0 {
        module.uart_baud()
    } else {
        f64::from(u8::from(module.powered))
    }
}

/// One of this module's functions by name (`src/rust-core.js` `rustFn`): the first argument is the hub's address.
pub fn call(name: &str, args: &[Value]) -> Option<Result<Value, String>> {
    if !name.starts_with("wireless_") {
        return None;
    }
    let text = |i: usize| args.get(i).and_then(Value::as_str).unwrap_or("");
    let number = |i: usize| args.get(i).and_then(Value::as_f64).unwrap_or(0.0);
    if name == "wireless_topic_matches" {
        return Some(Ok(json!(internet::topic_matches(text(0), text(1)))));
    }
    let at = args.first().and_then(Value::as_u64).unwrap_or(0) as usize as *mut Air;
    // SAFETY: see `at!`; null is no hub.
    let air = unsafe { at.as_mut() }?;
    Some(Ok(match name {
        "wireless_module" => json!(air.add(&args[1])),
        "wireless_describe" => air.describe(number(1) as usize),
        "wireless_events" => air.take_events(),
        "wireless_input" => match air.outside_input(text(1), text(2), number(3)) {
            Ok(n) => json!(n),
            Err(e) => return Some(Err(e)),
        },
        "wireless_output" => json!(match text(1) {
            "pc" => &air.pc_output,
            "broker" => &air.broker.output,
            "web" => &air.web.output,
            _ => &air.phone_output,
        }),
        "wireless_emit" => {
            let bytes: Vec<u8> = args
                .get(2)
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .map(|v| v.as_u64().unwrap_or(0) as u8)
                .collect();
            air.emit(number(1) as usize, &bytes, number(3));
            Value::Null
        }
        _ => return None,
    }))
}
