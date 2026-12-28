//! The transcendental functions of JavaScript's `Math`, with JavaScript's own results.
//!
//! Rust's `powf` and the engine's `Math.pow` are both within a unit in the last place of the true value, but not
//! always the same one (about 3 in 100 results differ in the last digit). Code moved from JavaScript must give the
//! same numbers as before (feature 63), so in the WebAssembly build these functions are the host's `Math` functions,
//! imported under the module name `math` (`src/rust-core.js` passes them). In a native build (cargo test) they are
//! Rust's own.

#[cfg(target_arch = "wasm32")]
mod host {
    #[link(wasm_import_module = "math")]
    extern "C" {
        pub fn pow(x: f64, y: f64) -> f64;
        pub fn exp(x: f64) -> f64;
        pub fn sin(x: f64) -> f64;
        pub fn cos(x: f64) -> f64;
        pub fn tan(x: f64) -> f64;
        pub fn atan(x: f64) -> f64;
        pub fn atan2(y: f64, x: f64) -> f64;
        pub fn hypot(x: f64, y: f64) -> f64;
        pub fn log10(x: f64) -> f64;
        pub fn asin(x: f64) -> f64;
        pub fn acos(x: f64) -> f64;
        pub fn sinh(x: f64) -> f64;
        pub fn cosh(x: f64) -> f64;
        pub fn tanh(x: f64) -> f64;
        pub fn cbrt(x: f64) -> f64;
        pub fn log(x: f64) -> f64;
        pub fn log2(x: f64) -> f64;
    }
}

/// `Math.pow(x, y)`.
pub fn pow(x: f64, y: f64) -> f64 {
    #[cfg(target_arch = "wasm32")]
    // SAFETY: a host function of two numbers that answers a number; it reads and writes no memory of this module.
    unsafe {
        host::pow(x, y)
    }
    #[cfg(not(target_arch = "wasm32"))]
    x.powf(y)
}
/// `Math.exp(x)`.
pub fn exp(x: f64) -> f64 {
    #[cfg(target_arch = "wasm32")]
    // SAFETY: as for `pow`.
    unsafe {
        host::exp(x)
    }
    #[cfg(not(target_arch = "wasm32"))]
    x.exp()
}
/// `Math.sin(x)`.
pub fn sin(x: f64) -> f64 {
    #[cfg(target_arch = "wasm32")]
    // SAFETY: as for `pow`.
    unsafe {
        host::sin(x)
    }
    #[cfg(not(target_arch = "wasm32"))]
    x.sin()
}
/// `Math.cos(x)`.
pub fn cos(x: f64) -> f64 {
    #[cfg(target_arch = "wasm32")]
    // SAFETY: as for `pow`.
    unsafe {
        host::cos(x)
    }
    #[cfg(not(target_arch = "wasm32"))]
    x.cos()
}
/// `Math.tan(x)`.
pub fn tan(x: f64) -> f64 {
    #[cfg(target_arch = "wasm32")]
    // SAFETY: as for `pow`.
    unsafe {
        host::tan(x)
    }
    #[cfg(not(target_arch = "wasm32"))]
    x.tan()
}
/// `Math.atan(x)`.
pub fn atan(x: f64) -> f64 {
    #[cfg(target_arch = "wasm32")]
    // SAFETY: as for `pow`.
    unsafe {
        host::atan(x)
    }
    #[cfg(not(target_arch = "wasm32"))]
    x.atan()
}
/// `Math.atan2(y, x)`.
pub fn atan2(y: f64, x: f64) -> f64 {
    #[cfg(target_arch = "wasm32")]
    // SAFETY: as for `pow`.
    unsafe {
        host::atan2(y, x)
    }
    #[cfg(not(target_arch = "wasm32"))]
    y.atan2(x)
}
/// `Math.hypot(x, y)`.
pub fn hypot(x: f64, y: f64) -> f64 {
    #[cfg(target_arch = "wasm32")]
    // SAFETY: as for `pow`.
    unsafe {
        host::hypot(x, y)
    }
    #[cfg(not(target_arch = "wasm32"))]
    x.hypot(y)
}
/// `Math.log10(x)`.
pub fn log10(x: f64) -> f64 {
    #[cfg(target_arch = "wasm32")]
    // SAFETY: as for `pow`.
    unsafe {
        host::log10(x)
    }
    #[cfg(not(target_arch = "wasm32"))]
    x.log10()
}
/// `Math.asin(x)`.
pub fn asin(x: f64) -> f64 {
    #[cfg(target_arch = "wasm32")]
    // SAFETY: as for `pow`.
    unsafe {
        host::asin(x)
    }
    #[cfg(not(target_arch = "wasm32"))]
    x.asin()
}
/// `Math.acos(x)`.
pub fn acos(x: f64) -> f64 {
    #[cfg(target_arch = "wasm32")]
    // SAFETY: as for `pow`.
    unsafe {
        host::acos(x)
    }
    #[cfg(not(target_arch = "wasm32"))]
    x.acos()
}
/// `Math.sinh(x)`.
pub fn sinh(x: f64) -> f64 {
    #[cfg(target_arch = "wasm32")]
    // SAFETY: as for `pow`.
    unsafe {
        host::sinh(x)
    }
    #[cfg(not(target_arch = "wasm32"))]
    x.sinh()
}
/// `Math.cosh(x)`.
pub fn cosh(x: f64) -> f64 {
    #[cfg(target_arch = "wasm32")]
    // SAFETY: as for `pow`.
    unsafe {
        host::cosh(x)
    }
    #[cfg(not(target_arch = "wasm32"))]
    x.cosh()
}
/// `Math.tanh(x)`.
pub fn tanh(x: f64) -> f64 {
    #[cfg(target_arch = "wasm32")]
    // SAFETY: as for `pow`.
    unsafe {
        host::tanh(x)
    }
    #[cfg(not(target_arch = "wasm32"))]
    x.tanh()
}
/// `Math.cbrt(x)`.
pub fn cbrt(x: f64) -> f64 {
    #[cfg(target_arch = "wasm32")]
    // SAFETY: as for `pow`.
    unsafe {
        host::cbrt(x)
    }
    #[cfg(not(target_arch = "wasm32"))]
    x.cbrt()
}
/// `Math.log(x)`.
pub fn log(x: f64) -> f64 {
    #[cfg(target_arch = "wasm32")]
    // SAFETY: as for `pow`.
    unsafe {
        host::log(x)
    }
    #[cfg(not(target_arch = "wasm32"))]
    x.ln()
}
/// `Math.log2(x)`.
pub fn log2(x: f64) -> f64 {
    #[cfg(target_arch = "wasm32")]
    // SAFETY: as for `pow`.
    unsafe {
        host::log2(x)
    }
    #[cfg(not(target_arch = "wasm32"))]
    x.log2()
}
/// `Math.hypot(x, y)` without the call to the host, for loops that ask it very often: the engine's own method (the
/// larger magnitude taken out, the squares summed with Kahan's compensation). `tests/unit/js-math.test.js` holds it
/// against `Math.hypot`.
pub fn hypot_fast(x: f64, y: f64) -> f64 {
    let (a, b) = (x.abs(), y.abs());
    if a.is_infinite() || b.is_infinite() {
        return f64::INFINITY;
    }
    if a.is_nan() || b.is_nan() {
        return f64::NAN;
    }
    let max = a.max(b);
    if max == 0.0 {
        return 0.0;
    }
    let (mut sum, mut compensation) = (0.0f64, 0.0f64);
    for v in [a, b] {
        let n = v / max;
        let summand = n * n - compensation;
        let preliminary = sum + summand;
        compensation = (preliminary - sum) - summand;
        sum = preliminary;
    }
    sum.sqrt() * max
}
/// `Math.hypot(...values)` of finite numbers, however many: the same method.
pub fn hypot_all(values: &[f64]) -> f64 {
    let max = values.iter().fold(0.0f64, |max, v| max.max(v.abs()));
    if max == 0.0 {
        return 0.0;
    }
    let (mut sum, mut compensation) = (0.0f64, 0.0f64);
    for v in values {
        let n = v.abs() / max;
        let summand = n * n - compensation;
        let preliminary = sum + summand;
        compensation = (preliminary - sum) - summand;
        sum = preliminary;
    }
    sum.sqrt() * max
}
#[no_mangle]
pub extern "C" fn stm_hypot_fast(x: f64, y: f64) -> f64 {
    hypot_fast(x, y)
}
