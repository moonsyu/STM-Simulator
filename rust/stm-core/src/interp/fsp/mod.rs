//! The FSP adapter of the built-in interpreter on this side (`src/fsp-*.js`; feature 62 stage 6): the drivers of a
//! Renesas FSP project (FPB-RA6E1), function by function as r_*.c of FSP 6.x have them.
//!
//! This file: the project's settings, the instances behind the control structures, reading and writing the program's
//! structures, the interrupt jobs and the callbacks. The interrupt queue itself (with the low power modes) and the
//! models of the hardware are still on the JavaScript side (`fsp.*`, `faci.*`, `can0.*`, `usbfs.*` of the host functions).

pub mod can;
pub mod flash;
pub mod usb;

use super::exec::{invoke, Run};
use super::{abi, fail, new_cell, Fault, Machine, NativeJob, Pointer, StructObj, Value, R};
use crate::cparse::to_int32;
use serde_json::Value as Json;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

// fsp_err_t (fsp_common_api.h).
pub const SUCCESS: f64 = 0.0;
pub const ASSERTION: f64 = 1.0;
pub const INVALID_ARGUMENT: f64 = 3.0;
pub const UNSUPPORTED: f64 = 6.0;
pub const NOT_OPEN: f64 = 7.0;
pub const IN_USE: f64 = 8.0;
pub const IRQ_BSP_DISABLED: f64 = 11.0;
pub const ALREADY_OPEN: f64 = 14.0;

pub struct Fsp {
    /// The project's settings (checked).
    config: Json,
    /// The interrupt vectors: name → IRQ number.
    vectors: HashMap<String, f64>,
    /// The names of the globals, by where their cells are (made when a driver first asks).
    names: RefCell<HashMap<*const super::CellData, Rc<str>>>,
    pub flash: Rc<flash::Flash>,
    pub can: Rc<can::Can>,
    pub usb: Rc<usb::Usb>,
}
pub fn num(n: f64) -> Value {
    Value::Num(n)
}
pub fn text(s: &str) -> Value {
    Value::Str(Rc::from(s))
}
pub fn arg(args: &[Value], i: usize) -> Value {
    args.get(i).cloned().unwrap_or(Value::Undefined)
}
/// `Number(value)` of what a cell holds.
pub fn number(v: &Value) -> f64 {
    match v {
        Value::Num(n) => *n,
        Value::Bool(b) => f64::from(u8::from(*b)),
        Value::Null => 0.0,
        _ => f64::NAN,
    }
}
/// `Number(value) >>> 0`
pub fn u32_of(v: &Value) -> u32 {
    to_int32(number(v)) as u32
}
/// `value === 0`
pub fn is_zero(v: &Value) -> bool {
    matches!(v, Value::Num(n) if *n == 0.0)
}
pub fn is_null(v: &Value) -> bool {
    matches!(v, Value::Null | Value::Undefined) || is_zero(v)
}
/// The message of an error on this side (None: an error of the JavaScript side, which goes on as it is).
pub fn message(fault: &Fault) -> Option<&str> {
    match fault {
        Fault::Error(message) => Some(message),
        Fault::Host => None,
    }
}
pub fn warn_once(m: &Machine, key: &str, message: &str) -> R<()> {
    abi::host_fn(m, "fsp.warn", &[text(key), text(message)]).map(|_| ())
}
/// A structure of the program, with the type `ty`, behind a pointer.
pub fn struct_at(m: &Machine, ptr: &Value, ty: &str, function: &str) -> R<Rc<StructObj>> {
    let found = m
        .pointer_cell(ptr.clone(), &num(0.0))
        .and_then(|c| m.get(&c));
    match found {
        Ok(Value::Struct(s)) if &*s.ty == ty => Ok(s),
        _ => fail(format!("{function}: {ty} 구조체의 주소가 필요합니다.")),
    }
}
/// The structure element `index` of a pointer, whatever its type.
pub fn element(m: &Machine, ptr: &Value, index: f64) -> R<Rc<StructObj>> {
    match m.get(&m.pointer_cell(ptr.clone(), &num(index))?)? {
        Value::Struct(s) => Ok(s),
        _ => fail("구조체가 필요합니다."),
    }
}
/// What a member holds (`fields[key].value`).
pub fn member(s: &StructObj, key: &str) -> Value {
    s.field(key)
        .map_or(Value::Undefined, |c| c.value.borrow().clone())
}
/// Puts a value in a member as it is (`fields[key].value = …`).
pub fn put(s: &StructObj, key: &str, value: Value) {
    if let Some(cell) = s.field(key) {
        *cell.value.borrow_mut() = value;
    }
}
/// Writes a member as the program would; a member that is not there is left out.
pub fn set_field(m: &Machine, s: &StructObj, key: &str, value: f64) -> R<()> {
    match s.field(key) {
        Some(cell) => m.set(&cell, num(value)).map(|_| ()),
        None => Ok(()),
    }
}
/// A result through a pointer the program gave.
pub fn out(m: &Machine, ptr: &Value, value: f64, function: &str) -> R<()> {
    let wrote = m
        .pointer_cell(ptr.clone(), &num(0.0))
        .and_then(|c| m.set(&c, num(value)));
    match wrote {
        Ok(_) => Ok(()),
        Err(fault) => match message(&fault) {
            Some(text) => fail(format!(
                "{function}: 결과를 받을 변수의 주소를 넘기세요 ({text})"
            )),
            None => Err(fault),
        },
    }
}
/// A pointer to a value of its own (the argument structure of a callback).
pub fn pointer_to(m: &Machine, value: Value, ty: &str) -> Value {
    let cell = new_cell(value, false, Some(&m.global_scope()));
    cell.set_ty(&Rc::from(ty));
    Value::Pointer(Pointer {
        array: None,
        index: 0.0,
        cell: Some(cell),
    })
}
/// The name of a function the program gives as a callback.
pub fn callback_name(m: &Machine, value: &Value) -> R<Rc<str>> {
    match value {
        Value::Func(name) if m.program.functions.contains_key(name) => Ok(name.clone()),
        _ => fail("사용자 함수 이름을 콜백으로 지정하세요."),
    }
}
/// A callback the code does not define does nothing: the ARM GCC build stops at the link instead.
pub fn defined(m: &Machine, name: &str) -> R<bool> {
    if m.program.functions.contains_key(name) {
        return Ok(true);
    }
    let message = format!("[FSP] 콜백 {name}()이 hal_entry.c에 없어 인터럽트에서 부르지 않습니다. ARM GCC 빌드에서는 링크 오류(undefined reference)가 납니다.");
    warn_once(m, &format!("cb:{name}"), &message)?;
    Ok(false)
}
/// A user callback with its argument structure, as the driver's ISR calls it.
pub async fn callback(m: &Rc<Machine>, name: &str, ty: &str, fields: Vec<(&str, Value)>) -> R<()> {
    if name.is_empty() || !defined(m, name)? {
        return Ok(());
    }
    let value = m.default_value(ty, Some(&m.global_scope()), 0)?;
    if let Value::Struct(s) = &value {
        for (key, v) in fields {
            put(s, key, v);
        }
    }
    let given = pointer_to(m, value, ty);
    invoke(m, Rc::from(name), vec![given]).await.map(|_| ())
}
/// Puts the interrupt `irq` into the queue at a priority: `isr` is its name, `run` what it does. A job with a `key`
/// that waits already is not put twice.
pub fn queue(m: &Machine, irq: &str, priority: f64, isr: &str, key: &str, run: NativeJob) -> R<()> {
    let token = {
        let mut natives = m.natives.borrow_mut();
        natives.next += 1;
        let token = natives.next;
        natives.jobs.insert(token, run);
        token
    };
    let args = [
        text(irq),
        num(priority),
        text(isr),
        text(key),
        num(f64::from(token)),
    ];
    abi::host_fn(m, "fsp.queue", &args).map(|_| ())
}
/// Takes the jobs that wait out of the queue whose key begins with `prefix`.
pub fn drop_jobs(m: &Machine, prefix: &str) -> R<()> {
    abi::host_fn(m, "fsp.drop", &[text(prefix)]).map(|_| ())
}
impl Fsp {
    /// `config`: the checked settings; `stacks`: `callback` of the flash, `fclk` and `pclkb` in Hz, `vectors` (name →
    /// IRQ number).
    pub fn new(config: Json, stacks: &Json) -> Rc<Fsp> {
        let hz = |key: &str| stacks[key].as_f64().unwrap_or(0.0);
        let vectors = stacks["vectors"].as_object().into_iter().flatten();
        Rc::new(Fsp {
            vectors: vectors
                .map(|(name, irq)| (name.clone(), irq.as_f64().unwrap_or(-1.0)))
                .collect(),
            names: RefCell::default(),
            flash: flash::Flash::new(stacks["callback"].as_str().unwrap_or(""), hz("fclk")),
            can: can::Can::new(hz("pclkb")),
            usb: Rc::default(),
            config,
        })
    }
    pub fn enabled(&self, id: &str) -> bool {
        self.config["peripherals"][id]["enabled"] == true
    }
    /// The IRQ number of an event, when the project has a vector for it.
    pub fn vector(&self, event: &str) -> Option<f64> {
        self.vectors.get(event).copied()
    }
    /// The global a control-structure pointer names (&g_uart9_ctrl, g_uart9.p_ctrl).
    pub fn global_name(&self, m: &Machine, ptr: &Value) -> Option<Rc<str>> {
        let cell = m.pointer_cell(ptr.clone(), &num(0.0)).ok()?;
        let at = Rc::as_ptr(&cell);
        if let Some(name) = self.names.borrow().get(&at) {
            return Some(name.clone());
        }
        let globals = m.global_scope();
        let names: HashMap<_, _> = globals
            .cells
            .borrow()
            .iter()
            .map(|(name, c)| (Rc::as_ptr(c), name.clone()))
            .collect();
        let name = names.get(&at).cloned();
        *self.names.borrow_mut() = names;
        name
    }
    /// A call of a driver on this side (a call may wait), or None for another name.
    pub fn start(
        self: &Rc<Self>,
        m: &Rc<Machine>,
        name: &str,
        args: Vec<Value>,
    ) -> Option<Run<Value>> {
        if name.starts_with("R_FLASH_HP_") {
            return flash::start(self, m, name, args);
        }
        if name.starts_with("R_CAN_") && self.enabled("CAN0") {
            return can::start(self, m, name, args);
        }
        if name.starts_with("R_USB_") && self.enabled("USB") {
            return usb::start(self, m, name, args);
        }
        None
    }
    /// An event of a model the JavaScript side keeps.
    pub fn event(&self, m: &Rc<Machine>, event: u32) -> R<()> {
        match event {
            flash::FIFERR | flash::FRDYI => self.flash.event(m, event),
            usb::INTERRUPT => self.usb.raise(m),
            _ => self.can.raise(self, m, event),
        }
    }
}
