//! What the JavaScript side calls and is called for.
//!
//! Values cross in a transfer list: the caller puts the arguments in, the callee reads them and puts the results in.
//! A number or a text crosses as itself; a cell, an array, a structure, a scope or a device crosses as a handle — a
//! number under which this side keeps it alive for as long as the JavaScript object that stands for it (its "face")
//! exists. The JavaScript side reads the list completely before it runs anything and writes it last, so a call made
//! in the middle of another does not disturb it.

use super::board;
use super::exec::{self, Run};
use super::tree::{self, Loc};
use super::{
    fail, new_array, new_cell, ArrayObj, CellRef, Designated, Device, Fault, Machine, Pointer,
    Request, Scope, StructObj, Value, R,
};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::task::{Context, Poll, RawWaker, RawWakerVTable, Waker};

/// An entry of the transfer list.
#[derive(Clone)]
pub enum Item {
    V(Value),
    Cell(CellRef),
    Scope(Rc<Scope>),
}
#[derive(Clone)]
enum Kept {
    Cell(CellRef),
    Array(Rc<ArrayObj>),
    Struct(Rc<StructObj>),
    Scope(Rc<Scope>),
    Device(Rc<Device>),
}
struct Coroutine {
    machine: Rc<Machine>,
    future: Option<Run<Value>>,
}
#[derive(Default)]
struct State {
    transfer: Vec<Item>,
    handles: Vec<Option<Kept>>,
    free: Vec<u32>,
    machines: Vec<Option<Rc<Machine>>>,
    coroutines: Vec<Option<Coroutine>>,
    /// The expressions the outside has had evaluated (the debugger's watches), by the text of their tree.
    watched: Vec<(String, Rc<tree::Node>)>,
}
thread_local! {
    static STATE: RefCell<State> = RefCell::new(State::default());
}
fn with<T>(f: impl FnOnce(&mut State) -> T) -> T {
    STATE.with(|s| f(&mut s.borrow_mut()))
}
fn keep(kept: Kept, face: &Cell<u32>) -> u32 {
    if face.get() != 0 {
        return face.get();
    }
    let id = with(|s| match s.free.pop() {
        Some(id) => {
            s.handles[id as usize] = Some(kept);
            id
        }
        None => {
            if s.handles.is_empty() {
                s.handles.push(None);
            }
            s.handles.push(Some(kept));
            (s.handles.len() - 1) as u32
        }
    });
    face.set(id);
    id
}
fn kept(id: f64) -> Option<Kept> {
    with(|s| s.handles.get(id as usize).cloned().flatten())
}
fn kept_cell(id: f64) -> R<CellRef> {
    match kept(id) {
        Some(Kept::Cell(c)) => Ok(c),
        _ => fail("실행기: 셀이 아닙니다."),
    }
}
fn kept_array(id: f64) -> R<Rc<ArrayObj>> {
    match kept(id) {
        Some(Kept::Array(a)) => Ok(a),
        _ => fail("실행기: 배열이 아닙니다."),
    }
}
fn kept_struct(id: f64) -> R<Rc<StructObj>> {
    match kept(id) {
        Some(Kept::Struct(s)) => Ok(s),
        _ => fail("실행기: 구조체가 아닙니다."),
    }
}
fn kept_scope(id: f64) -> R<Rc<Scope>> {
    match kept(id) {
        Some(Kept::Scope(s)) => Ok(s),
        _ => fail("실행기: 범위가 아닙니다."),
    }
}
fn machine(id: u32) -> Option<Rc<Machine>> {
    with(|s| s.machines.get(id as usize).cloned().flatten())
}
fn put(items: Vec<Item>) {
    with(|s| s.transfer = items);
}
fn put_values(values: &[Value]) {
    put(values.iter().cloned().map(Item::V).collect());
}
fn take() -> Vec<Item> {
    with(|s| std::mem::take(&mut s.transfer))
}
fn value_of(item: Option<&Item>) -> Value {
    match item {
        Some(Item::V(v)) => v.clone(),
        _ => Value::Undefined,
    }
}
fn text_of(item: Option<&Item>) -> Rc<str> {
    match item {
        Some(Item::V(Value::Str(s) | Value::Func(s) | Value::Library(s))) => s.clone(),
        _ => Rc::from(""),
    }
}
fn scope_of(item: Option<&Item>) -> Option<Rc<Scope>> {
    match item {
        Some(Item::Scope(s)) => Some(s.clone()),
        _ => None,
    }
}
fn cell_of(item: Option<&Item>) -> R<CellRef> {
    match item {
        Some(Item::Cell(c)) => Ok(c.clone()),
        _ => fail("실행기: 셀이 아닙니다."),
    }
}
fn first_value() -> Value {
    with(|s| value_of(s.transfer.first()))
}
/// A JSON value of the program (an argument of a start-up call) as a value.
pub fn json_value(v: &serde_json::Value) -> Value {
    match v {
        serde_json::Value::Number(n) => Value::Num(n.as_f64().unwrap_or(f64::NAN)),
        serde_json::Value::String(s) => Value::Str(Rc::from(s.as_str())),
        serde_json::Value::Bool(b) => Value::Bool(*b),
        serde_json::Value::Null => Value::Null,
        _ => Value::Undefined,
    }
}

// ------------------------------------------------------------------------------------- calls to the JavaScript side
const H_INVOKE: u32 = 1;
const H_CALL: u32 = 2;
const H_DEVICE_CALL: u32 = 3;
const H_REGISTER: u32 = 4;
const H_MEMORY: u32 = 5;
const H_PREEMPT: u32 = 6;
const H_DECLARE_GLOBALS: u32 = 7;
const H_CELL_GET: u32 = 8;
const H_CELL_SET: u32 = 9;
const H_OUTSIDE: u32 = 10;
const H_FN: u32 = 11;

#[cfg(target_arch = "wasm32")]
mod import {
    #[link(wasm_import_module = "interp")]
    extern "C" {
        pub fn host(machine: u32, op: u32, a: f64, b: f64) -> f64;
    }
}
#[cfg(not(target_arch = "wasm32"))]
pub mod mock {
    //! The outside of the tests: what a call by name answers, and what was printed.
    use super::*;
    thread_local! {
        pub static PRINTED: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    }
    pub fn host(_machine: u32, op: u32, a: f64, _b: f64) -> f64 {
        match op {
            H_CALL | H_FN => {
                let items = take();
                let name = text_of(items.first());
                let args: Vec<Value> = items[1..].iter().map(|i| value_of(Some(i))).collect();
                match &*name {
                    "board.print" => {
                        PRINTED.with(|p| p.borrow_mut().push(args[0].text()));
                        put_values(&[Value::Num(0.0)]);
                        1.0
                    }
                    _ => {
                        let _ = a;
                        put_values(&[Value::Str(Rc::from(format!("지원하지 않는 함수: {name}")))]);
                        -3.0
                    }
                }
            }
            _ => 0.0,
        }
    }
}
fn host(m: &Machine, op: u32, a: f64, b: f64) -> R<f64> {
    #[cfg(target_arch = "wasm32")]
    // SAFETY: the import takes and returns numbers only; the JavaScript side catches its own errors.
    let answer = unsafe { import::host(m.id, op, a, b) };
    #[cfg(not(target_arch = "wasm32"))]
    let answer = mock::host(m.id, op, a, b);
    if answer == -3.0 {
        // An error of the tests' outside: its message is the first entry.
        return Err(Fault::Error(first_value().text()));
    }
    if answer < 0.0 {
        return Err(Fault::Host);
    }
    Ok(answer)
}
fn call_items(name: &str, args: &[Value]) -> Vec<Item> {
    let mut items = Vec::with_capacity(args.len() + 1);
    items.push(Item::V(Value::Str(Rc::from(name))));
    items.extend(args.iter().cloned().map(Item::V));
    items
}
pub enum Invoked {
    No,
    Done(Value),
    /// The adapter's function waits (a delay, a transfer): the program stops until it has its result.
    Waiting,
}
pub fn host_invoke(m: &Machine, name: &str, args: &[Value]) -> R<Invoked> {
    put(call_items(name, args));
    Ok(match host(m, H_INVOKE, 0.0, 0.0)? as u32 {
        0 => Invoked::No,
        1 => Invoked::Done(first_value()),
        _ => Invoked::Waiting,
    })
}
/// The result the JavaScript side has put in for the call a program waited for.
pub fn host_result(_m: &Machine) -> R<Value> {
    Ok(first_value())
}
/// A function of the board (board.rs), else one of the adapter on the JavaScript side. `null_pointer`: the name is a variable that holds 0, so a
/// function that does not exist is a call of a NULL function pointer.
pub fn host_call(m: &Machine, name: &str, args: &[Value], null_pointer: bool) -> R<Value> {
    if let Some(value) = m.board_call(name, args)? {
        return Ok(value);
    }
    put(call_items(name, args));
    host(m, H_CALL, f64::from(u8::from(null_pointer)), 0.0)?;
    Ok(first_value())
}
pub fn host_device_call(m: &Machine, device: &Value, key: &str, args: &[Value]) -> R<Value> {
    let mut items = vec![Item::V(device.clone())];
    items.extend(call_items(key, args));
    put(items);
    host(m, H_DEVICE_CALL, 0.0, 0.0)?;
    Ok(first_value())
}
pub fn host_register(m: &Machine, object: &str, key: &str) -> R<Option<CellRef>> {
    put_values(&[Value::Str(Rc::from(object)), Value::Str(Rc::from(key))]);
    if host(m, H_REGISTER, 0.0, 0.0)? == 0.0 {
        return Ok(None);
    }
    Ok(with(|s| match s.transfer.first() {
        Some(Item::Cell(c)) => Some(c.clone()),
        _ => None,
    }))
}
pub fn host_memory(m: &Machine, address: f64, t: &str) -> R<Option<Value>> {
    put_values(&[Value::Str(Rc::from(t))]);
    if host(m, H_MEMORY, address, 0.0)? == 0.0 {
        return Ok(None);
    }
    Ok(Some(first_value()))
}
impl Machine {
    /// Whether an interrupt that waits can come in now.
    pub fn preempts(&self) -> R<bool> {
        let queue = self.irq.borrow().clone();
        match queue {
            Some(queue) => Ok(queue.preempts(self)),
            None => match self.fsp.borrow().clone() {
                Some(fsp) => Ok(fsp.irq.preempts(self)),
                None => host_preempt(self),
            },
        }
    }
}
fn host_preempt(m: &Machine) -> R<bool> {
    Ok(host(m, H_PREEMPT, 0.0, 0.0)? != 0.0)
}
pub fn host_declare_globals(m: &Machine) -> R<()> {
    host(m, H_DECLARE_GLOBALS, 0.0, 0.0).map(|_| ())
}
pub fn host_cell_get(m: &Machine, cell: &CellRef) -> R<Value> {
    host(m, H_CELL_GET, f64::from(cell.host.get()), 0.0)?;
    Ok(first_value())
}
pub fn host_cell_set(m: &Machine, cell: &CellRef, value: &Value) -> R<()> {
    put_values(std::slice::from_ref(value));
    host(m, H_CELL_SET, f64::from(cell.host.get()), 0.0).map(|_| ())
}
/// A function the JavaScript side keeps by name (the runtime's own, or one an adapter there has put in): its answer.
pub fn host_fn(m: &Machine, name: &str, args: &[Value]) -> R<Value> {
    put(call_items(name, args));
    host(m, H_FN, 0.0, 0.0)?;
    Ok(first_value())
}
pub fn host_outside(m: &Machine, array: &ArrayObj, index: f64) -> R<Option<String>> {
    if host(m, H_OUTSIDE, f64::from(array.outside.get()), index)? == 0.0 {
        return Ok(None);
    }
    Ok(Some(first_value().text()))
}

// -------------------------------------------------------------------------------------------- the transfer list
const T_UNDEFINED: u32 = 0;
const T_NULL: u32 = 1;
const T_FALSE: u32 = 2;
const T_TRUE: u32 = 3;
const T_NUM: u32 = 4;
const T_STR: u32 = 5;
const T_FUNC: u32 = 6;
const T_LIBRARY: u32 = 7;
const T_DEVICE: u32 = 8;
const T_INIT: u32 = 9;
const T_DESIGNATED: u32 = 10;
const T_ARRAY: u32 = 11;
const T_STRUCT: u32 = 12;
const T_POINTER: u32 = 13;
const T_HOST: u32 = 14;
const T_CELL: u32 = 15;
const T_SCOPE: u32 = 16;

fn item(i: u32) -> Option<Item> {
    with(|s| s.transfer.get(i as usize).cloned())
}
#[no_mangle]
pub extern "C" fn ivm_x_clear() {
    with(|s| s.transfer.clear());
}
#[no_mangle]
pub extern "C" fn ivm_x_len() -> u32 {
    with(|s| s.transfer.len() as u32)
}
#[no_mangle]
pub extern "C" fn ivm_x_tag(i: u32) -> u32 {
    match item(i) {
        None | Some(Item::V(Value::Undefined)) => T_UNDEFINED,
        Some(Item::Cell(_)) => T_CELL,
        Some(Item::Scope(_)) => T_SCOPE,
        Some(Item::V(v)) => match v {
            Value::Undefined => T_UNDEFINED,
            Value::Null => T_NULL,
            Value::Bool(false) => T_FALSE,
            Value::Bool(true) => T_TRUE,
            Value::Num(_) => T_NUM,
            Value::Str(_) => T_STR,
            Value::Func(_) => T_FUNC,
            Value::Library(_) => T_LIBRARY,
            Value::Device(_) => T_DEVICE,
            Value::Init(_) => T_INIT,
            Value::Designated(_) => T_DESIGNATED,
            Value::Array(_) => T_ARRAY,
            Value::Struct(_) => T_STRUCT,
            Value::Pointer(_) => T_POINTER,
            Value::Host(_) => T_HOST,
        },
    }
}
/// The number of an entry: a number itself, the index of a pointer, the number of a value of the JavaScript side.
#[no_mangle]
pub extern "C" fn ivm_x_num(i: u32) -> f64 {
    match item(i) {
        Some(Item::V(Value::Num(n))) => n,
        Some(Item::V(Value::Pointer(p))) => p.index,
        Some(Item::V(Value::Host(id))) => f64::from(id),
        _ => 0.0,
    }
}
fn text_at(i: u32) -> Option<Rc<str>> {
    match item(i) {
        Some(Item::V(Value::Str(s) | Value::Func(s) | Value::Library(s))) => Some(s),
        _ => None,
    }
}
/// Where the bytes of a text entry are (they stay while the entry is in the list).
#[no_mangle]
pub extern "C" fn ivm_x_str_ptr(i: u32) -> *const u8 {
    text_at(i).map_or(std::ptr::null(), |s| s.as_ptr())
}
#[no_mangle]
pub extern "C" fn ivm_x_str_len(i: u32) -> u32 {
    text_at(i).map_or(0, |s| s.len() as u32)
}
/// The handle of an entry: of a cell, a scope, an array, a structure or a device; of the array of a pointer
/// (`which` 0) or of its cell (`which` 1). 0: none.
#[no_mangle]
pub extern "C" fn ivm_x_handle(i: u32, which: u32) -> u32 {
    match item(i) {
        Some(Item::Cell(c)) => keep(Kept::Cell(c.clone()), &c.face),
        Some(Item::Scope(s)) => keep(Kept::Scope(s.clone()), &s.face),
        Some(Item::V(Value::Array(a))) => keep(Kept::Array(a.clone()), &a.face),
        Some(Item::V(Value::Struct(s))) => keep(Kept::Struct(s.clone()), &s.face),
        Some(Item::V(Value::Device(d))) => keep(Kept::Device(d.clone()), &d.face),
        Some(Item::V(Value::Pointer(p))) => match (which, &p.array, &p.cell) {
            (0, Some(a), _) => keep(Kept::Array(a.clone()), &a.face),
            (1, _, Some(c)) => keep(Kept::Cell(c.clone()), &c.face),
            _ => 0,
        },
        _ => 0,
    }
}
/// Puts what an entry holds at the end of the list and says how many entries that is: the values of an initializer
/// list, or the key, the index and the value of a designated one.
#[no_mangle]
pub extern "C" fn ivm_x_open(i: u32) -> u32 {
    let inner: Vec<Value> = match item(i) {
        Some(Item::V(Value::Init(values))) => values.to_vec(),
        Some(Item::V(Value::Designated(d))) => vec![
            d.key.clone().map_or(Value::Undefined, Value::Str),
            d.index.map_or(Value::Undefined, Value::Num),
            d.value.clone(),
        ],
        _ => Vec::new(),
    };
    let count = inner.len() as u32;
    with(|s| s.transfer.extend(inner.into_iter().map(Item::V)));
    count
}
fn push(item: Item) {
    with(|s| s.transfer.push(item));
}
/// Puts a value without a payload at the end: undefined, null, false or true (by its tag).
#[no_mangle]
pub extern "C" fn ivm_x_push(tag: u32) {
    push(Item::V(match tag {
        T_NULL => Value::Null,
        T_FALSE => Value::Bool(false),
        T_TRUE => Value::Bool(true),
        _ => Value::Undefined,
    }));
}
#[no_mangle]
pub extern "C" fn ivm_x_push_num(tag: u32, n: f64) {
    push(Item::V(if tag == T_HOST {
        Value::Host(n as u32)
    } else {
        Value::Num(n)
    }));
}
/// Puts a text at the end (`tag`: a text, the name of a function or of a library).
///
/// # Safety
/// `pointer` and `len` are a buffer of `stm_alloc` holding UTF-8.
#[no_mangle]
pub unsafe extern "C" fn ivm_x_push_str(tag: u32, pointer: *const u8, len: usize) {
    let bytes = if len == 0 {
        &[][..]
    } else {
        std::slice::from_raw_parts(pointer, len)
    };
    let text: Rc<str> = Rc::from(String::from_utf8_lossy(bytes).as_ref());
    push(Item::V(match tag {
        T_FUNC => Value::Func(text),
        T_LIBRARY => Value::Library(text),
        _ => Value::Str(text),
    }));
}
/// Puts what a handle stands for at the end.
#[no_mangle]
pub extern "C" fn ivm_x_push_handle(id: u32) {
    push(match kept(f64::from(id)) {
        Some(Kept::Cell(c)) => Item::Cell(c),
        Some(Kept::Scope(s)) => Item::Scope(s),
        Some(Kept::Array(a)) => Item::V(Value::Array(a)),
        Some(Kept::Struct(s)) => Item::V(Value::Struct(s)),
        Some(Kept::Device(d)) => Item::V(Value::Device(d)),
        None => Item::V(Value::Undefined),
    });
}
/// Puts a pointer at the end: into an array (its handle and an index) or to a cell (its handle); 0 for neither.
#[no_mangle]
pub extern "C" fn ivm_x_push_pointer(array: u32, index: f64, cell: u32) {
    let array = match kept(f64::from(array)) {
        Some(Kept::Array(a)) => Some(a),
        _ => None,
    };
    let cell = match kept(f64::from(cell)) {
        Some(Kept::Cell(c)) => Some(c),
        _ => None,
    };
    push(Item::V(Value::Pointer(Pointer { array, index, cell })));
}
/// Makes one value of the last `count` entries: an initializer list (`tag` 9), a designated value (10: key, index,
/// value) or a device (8: name, arguments).
#[no_mangle]
pub extern "C" fn ivm_x_close(tag: u32, count: u32) {
    with(|s| {
        let from = s.transfer.len().saturating_sub(count as usize);
        let inner: Vec<Value> = s
            .transfer
            .drain(from..)
            .map(|i| value_of(Some(&i)))
            .collect();
        let value = match tag {
            T_DESIGNATED => Value::Designated(Rc::new(Designated {
                key: match inner.first() {
                    Some(Value::Str(k)) => Some(k.clone()),
                    _ => None,
                },
                index: inner.get(1).and_then(Value::num),
                value: inner.get(2).cloned().unwrap_or(Value::Undefined),
            })),
            T_DEVICE => Value::Device(Rc::new(Device {
                name: match inner.first() {
                    Some(Value::Str(n)) => n.clone(),
                    _ => Rc::from(""),
                },
                args: inner.iter().skip(1).cloned().collect(),
                face: Cell::new(0),
            })),
            _ => Value::Init(Rc::new(inner)),
        };
        s.transfer.push(Item::V(value));
    });
}
/// The face of a handle is gone: this side no longer keeps what it stood for.
#[no_mangle]
pub extern "C" fn ivm_release(id: u32) {
    let kept = with(|s| {
        let slot = s.handles.get_mut(id as usize)?;
        let kept = slot.take()?;
        s.free.push(id);
        Some(kept)
    });
    match kept {
        Some(Kept::Cell(c)) => c.face.set(0),
        Some(Kept::Array(a)) => a.face.set(0),
        Some(Kept::Struct(s)) => s.face.set(0),
        Some(Kept::Scope(s)) => s.face.set(0),
        Some(Kept::Device(d)) => d.face.set(0),
        None => {}
    }
}

// ------------------------------------------------------------------------------------------------- the machines
/// A machine for a program (the JSON text of the parser's program). 0: the text is not a program.
///
/// # Safety
/// `pointer` and `len` are a buffer of `stm_alloc` holding UTF-8.
#[no_mangle]
pub unsafe extern "C" fn ivm_new(pointer: *const u8, len: usize) -> u32 {
    let bytes = if len == 0 {
        &[][..]
    } else {
        std::slice::from_raw_parts(pointer, len)
    };
    let Ok(json) = serde_json::from_slice::<serde_json::Value>(bytes) else {
        return 0;
    };
    new_machine(&json)
}
pub fn new_machine(json: &serde_json::Value) -> u32 {
    let program = tree::program(json);
    with(|s| {
        if s.machines.is_empty() {
            s.machines.push(None);
        }
        let id = s.machines.len() as u32;
        s.machines.push(Some(Machine::new(program, id)));
        id
    })
}
#[no_mangle]
pub extern "C" fn ivm_free(id: u32) {
    let (machine, coroutines) = with(|s| {
        let machine = s.machines.get_mut(id as usize).and_then(Option::take);
        let mut gone = Vec::new();
        for slot in s.coroutines.iter_mut() {
            if slot.as_ref().is_some_and(|c| c.machine.id == id) {
                gone.push(slot.take());
            }
        }
        (machine, gone)
    });
    // Dropped outside the borrow: a program that is dropped gives its scopes back.
    drop(coroutines);
    drop(machine);
}
fn field(m: &Machine, which: u32) -> Option<&Cell<f64>> {
    Some(match which {
        0 => &m.steps,
        1 => &m.depth,
        2 => &m.loop_depth,
        3 => &m.allocations,
        4 => &m.max_array,
        5 => &m.max_allocations,
        6 => &m.micro_time,
        7 => &m.polls,
        8 => &m.busy_us,
        9 => &m.atomic,
        10 => &m.contexts,
        _ => return None,
    })
}
fn switch(m: &Machine, which: u32) -> Option<&Cell<bool>> {
    Some(match which {
        20 => &m.interrupts_enabled,
        21 => &m.pin_pending,
        22 => &m.idle_main,
        23 => &m.debug_enabled,
        24 => &m.precise_timing,
        25 => &m.has_invoke,
        26 => &m.has_memory,
        27 => &m.has_register,
        28 => &m.has_preempt,
        29 => &m.has_declare_globals,
        31 => &m.waveform,
        _ => return None,
    })
}
#[no_mangle]
pub extern "C" fn ivm_get(id: u32, which: u32) -> f64 {
    let Some(m) = machine(id) else {
        return 0.0;
    };
    match (field(&m, which), switch(&m, which)) {
        (Some(cell), _) => cell.get(),
        (_, Some(cell)) => f64::from(u8::from(cell.get())),
        _ if which == 32 => m.board.waiting() as f64,
        _ if which == 33 => m.board.watching() as f64,
        _ => 0.0,
    }
}
#[no_mangle]
pub extern "C" fn ivm_set(id: u32, which: u32, value: f64) {
    let Some(m) = machine(id) else {
        return;
    };
    if let Some(cell) = field(&m, which) {
        cell.set(value);
    } else if let Some(cell) = switch(&m, which) {
        cell.set(value != 0.0);
    }
}

// --------------------------------------------------------------------------------------------------- the programs
const S_DONE: u32 = 0;
const S_WAIT: u32 = 1;
const S_PREEMPT: u32 = 2;
/// The program is reset.
const S_RESET: u32 = 7;
const S_DEBUG: u32 = 3;
const S_HOST: u32 = 4;
const S_ERROR: u32 = 5;
const S_HOST_ERROR: u32 = 6;

pub(super) fn waker() -> Waker {
    fn clone(_: *const ()) -> RawWaker {
        RawWaker::new(std::ptr::null(), &VTABLE)
    }
    fn nothing(_: *const ()) {}
    static VTABLE: RawWakerVTable = RawWakerVTable::new(clone, nothing, nothing, nothing);
    // SAFETY: the waker does nothing and holds nothing: a program is polled again when the outside says so.
    unsafe { Waker::from_raw(RawWaker::new(std::ptr::null(), &VTABLE)) }
}
fn spawn(m: &Rc<Machine>, future: Run<Value>) -> u32 {
    with(|s| {
        if s.coroutines.is_empty() {
            s.coroutines.push(None);
        }
        let entry = Some(Coroutine {
            machine: m.clone(),
            future: Some(future),
        });
        match s.coroutines.iter().skip(1).position(Option::is_none) {
            Some(i) => {
                s.coroutines[i + 1] = entry;
                (i + 1) as u32
            }
            None => {
                s.coroutines.push(entry);
                (s.coroutines.len() - 1) as u32
            }
        }
    })
}
fn failed(fault: Fault) -> u32 {
    match fault {
        Fault::Error(message) => {
            put_values(&[Value::Str(Rc::from(message))]);
            S_ERROR
        }
        Fault::Host => S_HOST_ERROR,
    }
}
/// Runs a program until it is done or has something for the outside. The status says which; the list holds the
/// value it returned, the time it waits, the place it is at (file, line, depth) or the message of its error.
#[no_mangle]
pub extern "C" fn ivm_resume(co: u32) -> u32 {
    // The future is taken out while it runs: the program may start and run others meanwhile.
    let taken = with(|s| {
        let slot = s.coroutines.get_mut(co as usize)?.as_mut()?;
        Some((slot.machine.clone(), slot.future.take()?))
    });
    let Some((m, mut future)) = taken else {
        put_values(&[Value::Str(Rc::from("실행기: 끝난 실행을 다시 이었습니다."))]);
        return S_ERROR;
    };
    let waker = waker();
    let mut context = Context::from_waker(&waker);
    match future.as_mut().poll(&mut context) {
        Poll::Ready(result) => {
            drop(future);
            with(|s| {
                if let Some(slot) = s.coroutines.get_mut(co as usize) {
                    *slot = None;
                }
            });
            match result {
                Ok(value) => {
                    put_values(&[value]);
                    S_DONE
                }
                Err(fault) => failed(fault),
            }
        }
        Poll::Pending => {
            with(|s| {
                if let Some(Some(slot)) = s.coroutines.get_mut(co as usize) {
                    slot.future = Some(future);
                }
            });
            let request = m.request.borrow_mut().take();
            match request {
                Some(Request::Wait(ms)) => {
                    put_values(&[Value::Num(ms)]);
                    S_WAIT
                }
                Some(Request::Preempt) => S_PREEMPT,
                Some(Request::Reset) => S_RESET,
                Some(Request::DebugLocation(loc, depth)) => {
                    put_values(&[
                        Value::Str(loc.file.clone()),
                        Value::Num(loc.line),
                        Value::Num(depth),
                    ]);
                    S_DEBUG
                }
                Some(Request::HostPending) | None => S_HOST,
            }
        }
    }
}
/// Ends a program where it is (an error of the outside, a callback that tried to wait): its blocks and calls are
/// left as an error would leave them.
#[no_mangle]
pub extern "C" fn ivm_drop(co: u32) {
    let gone = with(|s| s.coroutines.get_mut(co as usize).and_then(Option::take));
    drop(gone);
}

// ----------------------------------------------------------------------------------------------- the operations
fn loc_values(loc: Option<&Loc>) -> [Value; 2] {
    match loc {
        Some(l) => [Value::Str(l.file.clone()), Value::Num(l.line)],
        None => [Value::Undefined, Value::Undefined],
    }
}
fn optional_text(item: Option<&Item>) -> Option<Rc<str>> {
    match item {
        Some(Item::V(Value::Str(s))) => Some(s.clone()),
        _ => None,
    }
}
fn values(v: Vec<Value>) -> Vec<Item> {
    v.into_iter().map(Item::V).collect()
}
fn operate(m: &Rc<Machine>, op: u32, a: f64, b: f64, x: &[Item]) -> R<Vec<Item>> {
    let v = |i: usize| value_of(x.get(i));
    let one = |value: Value| Ok(vec![Item::V(value)]);
    match op {
        1 => Ok(vec![Item::Cell(m.declare_cell(
            &text_of(x.first()),
            &v(1),
            a != 0.0,
        )?)]),
        2 => Ok(vec![Item::Cell(m.cell(&text_of(x.first()))?)]),
        3 => one(m.get(&kept_cell(a)?)?),
        4 => one(m.set(&kept_cell(a)?, v(0))?),
        5 => one(m.coerce(optional_text(x.first()).as_deref(), v(1))),
        6 => {
            let owner = scope_of(x.first()).unwrap_or_else(|| m.scope());
            let list = x.iter().skip(1).map(|i| value_of(Some(i))).collect();
            one(Value::Array(m.array(list, Some(&owner))?))
        }
        7 => one(m.pointer(v(0))),
        8 => one(m.literal(v(0))?),
        9 => {
            let offset = if x.len() > 1 { v(1) } else { Value::Num(0.0) };
            Ok(vec![Item::Cell(m.pointer_cell(v(0), &offset)?)])
        }
        10 => {
            let layout = m.type_layout(&text_of(x.first()), 0)?;
            Ok(values(vec![
                Value::Num(layout.size),
                Value::Num(layout.alignment),
            ]))
        }
        11 => {
            let owner = scope_of(x.get(1)).unwrap_or_else(|| m.scope());
            one(m.default_value(&text_of(x.first()), Some(&owner), 0)?)
        }
        12 => one(m.initialize(&text_of(x.first()), v(1), scope_of(x.get(2)).as_ref())?),
        13 => one(m.clone_value(&v(0), scope_of(x.get(1)).as_ref(), 0)?),
        14 => one(m.retype(v(0), optional_text(x.get(1)).as_deref())?),
        15 => one(m.memory_address(&v(0)).map_or(Value::Null, Value::Num)),
        16 => {
            if let Value::Struct(s) = v(0) {
                m.union_field(&s, &text_of(x.get(1)))?;
            }
            Ok(Vec::new())
        }
        17 => one(m.binary(
            &text_of(x.first()),
            v(1),
            v(2),
            optional_text(x.get(3)).as_deref(),
            optional_text(x.get(4)).as_deref(),
        )?),
        18 => Ok(vec![Item::Scope(m.push_scope())]),
        19 => {
            m.pop_scope();
            Ok(Vec::new())
        }
        20 => Ok(vec![Item::Scope(m.scope())]),
        21 => Ok(vec![Item::Scope(m.global_scope())]),
        22 => Ok(m
            .scopes
            .borrow()
            .borrow()
            .iter()
            .cloned()
            .map(Item::Scope)
            .collect()),
        23 => {
            let list = x.iter().filter_map(|i| scope_of(Some(i))).collect();
            *m.scopes.borrow_mut() = exec::scope_list(list);
            Ok(Vec::new())
        }
        24 => one(Value::Num(m.frames.borrow().len() as f64)),
        25 => {
            let frame = m.frames.borrow().get(a as usize).cloned();
            let Some(frame) = frame else {
                return Ok(Vec::new());
            };
            let [file, line] = loc_values(frame.loc.borrow().as_ref());
            let mut out = values(vec![Value::Str(frame.name.clone()), file, line]);
            out.extend(frame.scopes.borrow().iter().cloned().map(Item::Scope));
            Ok(out)
        }
        26 => Ok(values(loc_values(m.location.borrow().as_ref()).to_vec())),
        27 => {
            let c = kept_cell(a)?;
            let text = |t: Option<Rc<str>>| t.map_or(Value::Undefined, Value::Str);
            Ok(vec![match b as u32 {
                0 => Item::V(c.value.borrow().clone()),
                1 => Item::V(Value::Bool(c.constant.get())),
                2 => Item::V(text(c.ty())),
                3 => Item::V(text(c.pointee.borrow().clone())),
                4 => Item::V(Value::Bool(c.volatile.get())),
                5 => Item::V(Value::Bool(c.written_async.get())),
                6 => Item::V(if c.cols.get() == 0.0 {
                    Value::Undefined
                } else {
                    Value::Num(c.cols.get())
                }),
                7 => Item::V(text(c.read_only.borrow().clone())),
                _ => match c.owner_scope() {
                    Some(scope) => Item::Scope(scope),
                    None => Item::V(Value::Undefined),
                },
            }])
        }
        28 => {
            let c = kept_cell(a)?;
            match b as u32 {
                0 => *c.value.borrow_mut() = v(0),
                1 => c.constant.set(v(0).truthy()),
                2 => *c.data_type.borrow_mut() = optional_text(x.first()),
                3 => *c.pointee.borrow_mut() = optional_text(x.first()),
                4 => c.volatile.set(v(0).truthy()),
                5 => c.written_async.set(v(0).truthy()),
                6 => c.cols.set(v(0).num().unwrap_or(0.0)),
                7 => *c.read_only.borrow_mut() = optional_text(x.first()),
                _ => *c.owner.borrow_mut() = scope_of(x.first()).as_ref().map(Rc::downgrade),
            }
            Ok(Vec::new())
        }
        29 => one(Value::Num(kept_array(a)?.len() as f64)),
        30 => match kept_array(a)?.at(b as usize) {
            Some(cell) => Ok(vec![Item::Cell(cell)]),
            None => Ok(Vec::new()),
        },
        31 => {
            let array = kept_array(a)?;
            let memory = array.memory.get();
            one(match b as u32 {
                0 if array.cols.get() != 0.0 => Value::Num(array.cols.get()),
                1 => memory.map_or(Value::Undefined, |m| Value::Num(m.0)),
                2 => memory.map_or(Value::Undefined, |m| Value::Num(m.1)),
                3 => Value::Num(f64::from(array.outside.get())),
                _ => Value::Undefined,
            })
        }
        32 => {
            let array = kept_array(a)?;
            match b as u32 {
                0 => array.cols.set(v(0).num().unwrap_or(0.0)),
                1 => array.memory.set(match (v(0).num(), v(1).num()) {
                    (Some(base), Some(size)) => Some((base, size)),
                    _ => None,
                }),
                _ => array.outside.set(v(0).num().unwrap_or(0.0) as u32),
            }
            Ok(Vec::new())
        }
        33 => {
            let mut cells = Vec::with_capacity(x.len());
            for i in x {
                cells.push(cell_of(Some(i))?);
            }
            one(Value::Array(new_array(cells)))
        }
        34 => {
            let s = kept_struct(a)?;
            let mut out = vec![
                Value::Str(s.ty.clone()),
                Value::Bool(s.union),
                s.last.borrow().clone().map_or(Value::Undefined, Value::Str),
            ];
            out.extend(s.fields.iter().map(|(name, _)| Value::Str(name.clone())));
            Ok(values(out))
        }
        35 => match kept_struct(a)?.field(&text_of(x.first())) {
            Some(cell) => Ok(vec![Item::Cell(cell)]),
            None => Ok(Vec::new()),
        },
        36 => {
            *kept_struct(a)?.last.borrow_mut() = optional_text(x.first());
            Ok(Vec::new())
        }
        37 => Ok(match kept_struct(a)?.bytes.borrow().as_ref() {
            Some(bytes) => values(bytes.iter().map(|b| Value::Num(*b)).collect()),
            None => vec![Item::V(Value::Undefined)],
        }),
        38 => {
            let bytes = if matches!(x.first(), Some(Item::V(Value::Undefined))) && x.len() == 1 {
                None
            } else {
                Some(
                    x.iter()
                        .map(|i| value_of(Some(i)).num().unwrap_or(0.0))
                        .collect(),
                )
            };
            *kept_struct(a)?.bytes.borrow_mut() = bytes;
            Ok(Vec::new())
        }
        39 => {
            // type, union?, last, then a name and a cell for each field.
            let mut fields = Vec::new();
            let mut i = 3;
            while i + 1 < x.len() {
                fields.push((text_of(x.get(i)), cell_of(x.get(i + 1))?));
                i += 2;
            }
            one(Value::Struct(Rc::new(StructObj {
                ty: text_of(x.first()),
                fields,
                union: v(1).truthy(),
                last: RefCell::new(optional_text(x.get(2))),
                bytes: RefCell::new(None),
                face: Cell::new(0),
            })))
        }
        40 => {
            let cell = new_cell(v(0), a != 0.0, scope_of(x.get(1)).as_ref());
            cell.host.set(b as u32);
            Ok(vec![Item::Cell(cell)])
        }
        41 => Ok(values(
            kept_scope(a)?
                .cells
                .borrow()
                .iter()
                .map(|(name, _)| Value::Str(name.clone()))
                .collect(),
        )),
        42 => match kept_scope(a)?.find(&text_of(x.first())) {
            Some(cell) => Ok(vec![Item::Cell(cell)]),
            None => Ok(Vec::new()),
        },
        43 => {
            kept_scope(a)?.put(&text_of(x.first()), cell_of(x.get(1))?);
            Ok(Vec::new())
        }
        44 => one(Value::Bool(kept_scope(a)?.alive.get())),
        45 => match kept(a) {
            Some(Kept::Device(d)) => {
                let mut out = vec![Value::Str(d.name.clone())];
                out.extend(d.args.iter().cloned());
                Ok(values(out))
            }
            _ => Ok(Vec::new()),
        },
        46 => one(Value::Num(f64::from(spawn(m, exec::run(m))))),
        47 => {
            let args = x.iter().skip(1).map(|i| value_of(Some(i))).collect();
            one(Value::Num(f64::from(spawn(
                m,
                exec::invoke(m, text_of(x.first()), args),
            ))))
        }
        48 => {
            // An expression of the outside (the debugger's watch), as the JSON text of its tree.
            let text = text_of(x.first());
            let known = with(|s| {
                s.watched
                    .iter()
                    .find(|(t, _)| **t == *text)
                    .map(|(_, n)| n.clone())
            });
            let node = match known {
                Some(node) => node,
                None => {
                    let Ok(json) = serde_json::from_str::<serde_json::Value>(&text) else {
                        return fail("실행기: 식을 읽을 수 없습니다.");
                    };
                    let node = tree::node(&json);
                    with(|s| {
                        if s.watched.len() > 200 {
                            s.watched.clear();
                        }
                        s.watched.push((text.to_string(), node.clone()));
                    });
                    node
                }
            };
            one(Value::Num(f64::from(spawn(m, exec::evaluate(m, &node)))))
        }
        49 => {
            m.reset_state();
            Ok(Vec::new())
        }
        50 => one(Value::Num(exec::interval(&v(0), a)?)),
        51 => {
            *m.location.borrow_mut() = match (optional_text(x.first()), v(1).num()) {
                (Some(file), Some(line)) => Some(Loc { file, line }),
                _ => None,
            };
            Ok(Vec::new())
        }
        52 => {
            let t = m.expression_type(None)?;
            one(Value::Str(t.ty))
        }
        // ---- the debugger and the variable graph (inspect.rs) ----
        53 => Ok(values(super::inspect::variables(m, a as usize)?)),
        54 => {
            let text = super::inspect::watch(m, &text_of(x.first()), a as usize)?;
            one(Value::Str(text.into()))
        }
        55 => one(Value::Num(super::inspect::plotted(m, &text_of(x.first()))?)),
        // ---- the C library (stdio.rs) ----
        60 => {
            let args: Vec<Value> = x.iter().skip(1).map(|i| value_of(Some(i))).collect();
            Ok(match m.string_call(&text_of(x.first()), &args)? {
                Some(value) => vec![Item::V(value)],
                None => Vec::new(),
            })
        }
        61 => {
            let args: Vec<Value> = x.iter().map(|i| value_of(Some(i))).collect();
            one(Value::Str(Rc::from(String::from_utf16_lossy(
                &m.format_printf(&args)?,
            ))))
        }
        62 => {
            let bytes = m.value_bytes(&v(0), &text_of(x.get(1)), &text_of(x.get(2)))?;
            Ok(values(bytes.into_iter().map(Value::Num).collect()))
        }
        63 => {
            // type, owner, name, unsigned char?, then the bytes.
            let bytes: Vec<f64> = x
                .iter()
                .skip(4)
                .map(|i| value_of(Some(i)).num().unwrap_or(0.0))
                .collect();
            one(m.bytes_value(
                &bytes,
                &text_of(x.first()),
                scope_of(x.get(1)).as_ref(),
                &text_of(x.get(2)),
                v(3).truthy(),
            )?)
        }
        64 => {
            let bytes = m.read_bytes(&v(0), a as usize, &text_of(x.get(1)))?;
            Ok(values(bytes.into_iter().map(Value::Num).collect()))
        }
        65 => {
            let text: Vec<u16> = text_of(x.get(1)).encode_utf16().collect();
            m.write_c_string(&v(0), &text)?;
            Ok(Vec::new())
        }
        66 => one(Value::Str(Rc::from(if b == 0.0 {
            super::stdio::c_fixed(v(0).num().unwrap_or(f64::NAN), a as usize)
        } else {
            super::stdio::c_exponential(v(0).num().unwrap_or(f64::NAN), a as usize)
        }))),
        67 => one(Value::Str(Rc::from(String::from_utf16_lossy(
            &m.c_text(&v(0))?,
        )))),
        // ---- a buffer as bytes (bytes.rs) ----
        70 => one(Value::Num(m.buffer_element_size(&v(0))?)),
        71 => one(Value::Num(m.buffer_byte_length(&v(0))?)),
        72 => Ok(values(
            m.buffer_read(&v(0), a, b.max(0.0) as usize)?
                .into_iter()
                .map(Value::Num)
                .collect(),
        )),
        73 => {
            let bytes: Vec<f64> = x
                .iter()
                .skip(1)
                .map(|i| value_of(Some(i)).num().unwrap_or(f64::NAN))
                .collect();
            m.buffer_write(&v(0), a, &bytes)?;
            Ok(Vec::new())
        }
        74 => one(Value::Num(m.buffer_read_element(&v(0), a, b)?)),
        75 => {
            m.buffer_write_element(&v(0), a, b, &v(1))?;
            Ok(Vec::new())
        }
        76 => {
            m.buffer_check_range(&v(0), a, &text_of(x.get(1)))?;
            Ok(Vec::new())
        }
        // ---- adapters on this side ----
        80 => {
            *m.wdg.borrow_mut() = Some(super::halwdg::Wdg::new(
                v(0).num().unwrap_or(f64::NAN),
                v(1).num().unwrap_or(f64::NAN),
                v(2).truthy(),
                v(3).truthy(),
            ));
            Ok(Vec::new())
        }
        82 => {
            let run = m.natives.borrow_mut().jobs.remove(&(a as u32));
            match run {
                Some(run) => one(Value::Num(f64::from(spawn(m, run(m))))),
                None => fail("실행기: 없는 인터럽트 작업입니다."),
            }
        }
        83 | 84 => {
            let wdg = m.wdg.borrow().clone();
            let Some(wdg) = wdg else {
                return Ok(Vec::new());
            };
            let args: Vec<Value> = x.iter().skip(1).map(|i| value_of(Some(i))).collect();
            let name = text_of(x.first());
            if op == 83 {
                return Ok(wdg
                    .call(m, &name, &args)?
                    .map_or_else(Vec::new, |value| vec![Item::V(value)]));
            }
            Ok(wdg
                .invoke(m, &name, &args)?
                .map_or_else(Vec::new, |what| vec![Item::V(Value::Str(Rc::from(what)))]))
        }
        85 => {
            // f1?, enabled?, the clock in Hz, the name of its source.
            *m.rtc.borrow_mut() = Some(super::halrtc::Rtc::new(
                v(0).truthy(),
                v(1).truthy(),
                v(2).num().unwrap_or(f64::NAN),
                &v(3).text(),
            ));
            Ok(Vec::new())
        }
        86 | 87 => {
            let rtc = m.rtc.borrow().clone();
            let Some(rtc) = rtc else {
                return Ok(Vec::new());
            };
            let args: Vec<Value> = x.iter().skip(1).map(|i| value_of(Some(i))).collect();
            let name = text_of(x.first());
            if op == 86 {
                return Ok(rtc
                    .call(m, &name, &args)?
                    .map_or_else(Vec::new, |value| vec![Item::V(value)]));
            }
            Ok(rtc
                .invoke(m, &name, &args)?
                .map_or_else(Vec::new, |irq| vec![Item::V(Value::Str(Rc::from(irq)))]))
        }
        // ---- the timers (haltim.rs) ----
        90 => {
            *m.tim.borrow_mut() = Some(super::haltim::Timers::new(&v(0).text(), v(1).truthy()));
            Ok(Vec::new())
        }
        91..=99 => {
            let tim = m.tim.borrow().clone();
            let Some(tim) = tim else {
                return Ok(Vec::new());
            };
            let name = text_of(x.first());
            match op {
                // ptr, kind, the encoder's settings
                91 => {
                    tim.init(m, &v(0), &v(1).text(), &v(2))?;
                    Ok(Vec::new())
                }
                92 => {
                    let args: Vec<Value> = x.iter().skip(1).map(|i| value_of(Some(i))).collect();
                    Ok(tim
                        .call(m, &name, &args)?
                        .map_or_else(Vec::new, |value| vec![Item::V(value)]))
                }
                93 => {
                    tim.observe(m, a)?;
                    Ok(Vec::new())
                }
                94 => one(tim.state_value(&name, a as u32)?),
                95 => one(Value::Str(tim.get(m, &v(0))?.id())),
                96 => one(tim.channel_value(&name, &Value::Num(a), b as u32)?),
                97 => {
                    tim.channel_set(&name, &Value::Num(a), b as u32, &v(1))?;
                    Ok(Vec::new())
                }
                _ => {
                    tim.state_do(m, &name, a as u32, &Value::Num(b))?;
                    Ok(Vec::new())
                }
            }
        }
        // ---- the DMA streams (haldma.rs) ----
        100 => {
            let made = super::haldma::Dma::new(
                &v(0).text(),
                v(1).truthy(),
                v(2).num().unwrap_or(f64::NAN),
            )?;
            *m.dma.borrow_mut() = Some(made);
            Ok(Vec::new())
        }
        101..=103 => {
            let dma = m.dma.borrow().clone();
            let Some(dma) = dma else {
                return Ok(Vec::new());
            };
            let name = text_of(x.first());
            match op {
                101 => {
                    let args: Vec<Value> = x.iter().skip(1).map(|i| value_of(Some(i))).collect();
                    Ok(dma
                        .call(m, &name, &args)?
                        .map_or_else(Vec::new, |value| vec![Item::V(value)]))
                }
                102 => {
                    let args: Vec<Value> = x.iter().map(|i| value_of(Some(i))).collect();
                    one(Value::Num(f64::from(spawn(m, dma.poll(m, args)))))
                }
                // The interrupt of the stream of a DMA handle.
                _ => {
                    let h = dma.handle(m, &v(0))?;
                    one(Value::Str(Rc::from(dma.state(&h)?.irq())))
                }
            }
        }
        // ---- the DAC (haldac.rs) ----
        120 => {
            *m.dac.borrow_mut() = Some(super::haldac::Dac::new(v(0).truthy()));
            Ok(Vec::new())
        }
        121..=123 => {
            let dac = m.dac.borrow().clone();
            let Some(dac) = dac else {
                return Ok(Vec::new());
            };
            match op {
                121 => {
                    let args: Vec<Value> = x.iter().skip(1).map(|i| value_of(Some(i))).collect();
                    one(dac.call(m, &text_of(x.first()), &args)?)
                }
                122 => {
                    dac.poll(m)?;
                    Ok(Vec::new())
                }
                _ => {
                    dac.handle(m, &v(0))?;
                    Ok(Vec::new())
                }
            }
        }
        // ---- the synchronous USARTs (halusart.rs) ----
        130 => {
            let args: Vec<Value> = x.iter().skip(1).map(|i| value_of(Some(i))).collect();
            one(m
                .usart
                .borrow()
                .clone()
                .call(m, &text_of(x.first()), &args)?)
        }
        131 => {
            let args: Vec<Value> = x.iter().skip(1).map(|i| value_of(Some(i))).collect();
            let run = m.usart.borrow().blocking(m, &text_of(x.first()), args);
            one(Value::Num(f64::from(spawn(m, run))))
        }
        // A new adapter: no port is initialized.
        133 => {
            *m.usart.borrow_mut() = Rc::default();
            Ok(Vec::new())
        }
        // The peripheral of a handle, by its name.
        132 => one(Value::Str(Rc::from(m.usart.borrow().handle(m, &v(0))?.1))),
        // ---- the CAN controllers (halcan.rs) ----
        140 => {
            let made = super::halcan::Can::new(&v(0).text(), &v(1).text(), &v(2).text());
            *m.can.borrow_mut() = Some(made);
            Ok(Vec::new())
        }
        141..=143 => {
            let can = m.can.borrow().clone();
            let Some(can) = can else {
                return Ok(Vec::new());
            };
            let name = text_of(x.first());
            let run = match op {
                141 => {
                    let args: Vec<Value> = x.iter().skip(1).map(|i| value_of(Some(i))).collect();
                    return one(can.call(m, &name, &args)?);
                }
                142 => can.run(m, &name, v(1)),
                _ => can.line(m, &name),
            };
            one(Value::Num(f64::from(spawn(m, run))))
        }
        // ---- the DCMI (haldcmi.rs) ----
        150 => {
            let period = v(1).num().unwrap_or(f64::NAN);
            *m.dcmi.borrow_mut() = Some(super::haldcmi::Dcmi::new(v(0).truthy(), period));
            Ok(Vec::new())
        }
        151..=153 => {
            let dcmi = m.dcmi.borrow().clone();
            let Some(dcmi) = dcmi else {
                return Ok(Vec::new());
            };
            match op {
                151 => {
                    let args: Vec<Value> = x.iter().skip(1).map(|i| value_of(Some(i))).collect();
                    one(dcmi.call(m, &text_of(x.first()), &args)?)
                }
                152 => {
                    dcmi.handle(m, &v(0))?;
                    Ok(Vec::new())
                }
                _ => one(Value::Bool(dcmi.capturing())),
            }
        }
        // ---- the CAN and I2S of the catalog's examples (halroutes.rs) ----
        156 | 157 => {
            let core = m.core.borrow().clone();
            let Some(core) = core else {
                return Ok(Vec::new());
            };
            let routes = m.routes.borrow().clone();
            let args: Vec<Value> = x.iter().skip(1).map(|i| value_of(Some(i))).collect();
            if op == 157 {
                return one(Value::Num(f64::from(spawn(m, routes.transmit(m, args)))));
            }
            let modern = core.can_enabled();
            let answer = routes.call(m, &core, &text_of(x.first()), &args, modern)?;
            Ok(answer.map_or_else(Vec::new, |v| vec![Item::V(v)]))
        }
        // ---- the SD card: SDIO and FatFs (halsd.rs) ----
        160 => {
            *m.storage.borrow_mut() = super::halsd::Storage::new(v(0).truthy());
            Ok(Vec::new())
        }
        161..=165 => {
            let sd = m.storage.borrow().clone();
            let name = text_of(x.first());
            let args = || {
                x.iter()
                    .skip(1)
                    .map(|i| value_of(Some(i)))
                    .collect::<Vec<Value>>()
            };
            match op {
                161 => Ok(sd
                    .call(m, &name, &args())?
                    .map_or_else(Vec::new, |value| vec![Item::V(value)])),
                162 => one(Value::Num(f64::from(spawn(m, sd.run(m, &name, args()))))),
                163 => one(Value::Num(f64::from(spawn(m, sd.blocks(m, &name, args()))))),
                164 => {
                    sd.sd_handle(m, &v(0))?;
                    Ok(Vec::new())
                }
                _ => {
                    sd.replaced(&v(0));
                    Ok(Vec::new())
                }
            }
        }
        // ---- the core of the HAL (halcore.rs) ----
        170 => {
            // The MCU settings as JSON, then HCLK, SYSCLK, PCLK1 and PCLK2 when there is a clock tree.
            let config = serde_json::from_str(&v(0).text()).unwrap_or_default();
            let n = |i: usize| v(i).num().unwrap_or(f64::NAN);
            let tree = (x.len() > 1).then(|| [n(1), n(2), n(3), n(4)]);
            *m.core.borrow_mut() = Some(super::halcore::Core::new(&config, tree)?);
            *m.routes.borrow_mut() = Rc::default();
            Ok(Vec::new())
        }
        171..=174 => {
            let core = m.core.borrow().clone();
            let Some(core) = core else {
                return Ok(Vec::new());
            };
            let some = |v: Option<Value>| Ok(v.map_or_else(Vec::new, |v| vec![Item::V(v)]));
            match op {
                171 => {
                    let args: Vec<Value> = x.iter().skip(1).map(|i| value_of(Some(i))).collect();
                    some(core.call(m, &text_of(x.first()), &args)?)
                }
                172 => some(core.call_f1(m, &text_of(x.first()), &v(1))?),
                _ => one(Value::Num(core.conversion_us(a as usize))),
            }
        }
        // ---- the UART, I2C and SPI (halbus.rs) ----
        180 => {
            *m.buses.borrow_mut() = Rc::default();
            Ok(Vec::new())
        }
        181..=190 => {
            let bus = m.buses.borrow().clone();
            let name = text_of(x.first());
            let args = || {
                x.iter()
                    .skip(1)
                    .map(|i| value_of(Some(i)))
                    .collect::<Vec<Value>>()
            };
            let given = || {
                x.iter()
                    .map(|i| value_of(Some(i)).num().unwrap_or(0.0))
                    .collect::<Vec<f64>>()
            };
            match op {
                181 => Ok(bus
                    .call(m, &name, &args())?
                    .map_or_else(Vec::new, |v| vec![Item::V(v)])),
                182 => one(Value::Num(f64::from(spawn(
                    m,
                    bus.blocking(m, &name, args()),
                )))),
                183 => {
                    bus.poll(m, a != 0.0)?;
                    Ok(Vec::new())
                }
                184 => {
                    bus.poll_dma(m)?;
                    Ok(Vec::new())
                }
                185 => {
                    bus.uart_ready(&name, a);
                    Ok(Vec::new())
                }
                // The own address of the I2C slave (a), or whether the SPI is a slave (b).
                186 => {
                    bus.slave_is((a >= 0.0).then_some(a), (b >= 0.0).then_some(b != 0.0));
                    Ok(Vec::new())
                }
                187 => one(Value::Bool(bus.i2c_receive(m, &given())?)),
                188 => Ok(values(
                    bus.i2c_request(m, a as usize)?
                        .into_iter()
                        .map(Value::Num)
                        .collect(),
                )),
                189 => one(Value::Num(bus.spi_exchange(m, a)?)),
                _ => one(Value::Num(bus.uart_busy(&name))),
            }
        }
        // ---- the project's own stdin and stdout hooks (newlib.rs) ----
        212 => {
            *m.newlib.borrow_mut() = super::newlib::Newlib::new(a as u32);
            Ok(Vec::new())
        }
        213 => {
            let args: Vec<Value> = x.iter().skip(1).map(|i| value_of(Some(i))).collect();
            let run = m.newlib.borrow().start(m, &text_of(x.first()), args);
            one(Value::Num(f64::from(spawn(m, run))))
        }
        214 => one(Value::Bool(m.newlib.borrow().in_hook())),
        // ---- the FSP adapter (fsp/) ----
        215 => {
            // The settings as JSON; after a reset (a): its cause.
            let old = m.fsp.borrow().clone().filter(|_| a != 0.0);
            let config = serde_json::from_str(&v(0).text()).unwrap_or_default();
            let made = super::fsp::Fsp::new(config, old.as_deref(), &v(1).text());
            *m.fsp.borrow_mut() = Some(made);
            Ok(Vec::new())
        }
        216..=231 => {
            let fsp = m.fsp.borrow().clone();
            let Some(fsp) = fsp else {
                return Ok(Vec::new());
            };
            let args = |skip: usize| -> Vec<Value> {
                x.iter().skip(skip).map(|i| value_of(Some(i))).collect()
            };
            let running = |run: super::exec::Run<Value>| one(Value::Num(f64::from(spawn(m, run))));
            match op {
                // A call by its name: what it answers, or nothing for a name that is not here.
                216 => Ok(fsp
                    .call(m, &text_of(x.first()), &args(1))?
                    .map_or_else(Vec::new, |v| vec![Item::V(v)])),
                // An event (a) of a model.
                217 => {
                    fsp.model_event(m, a as u32)?;
                    Ok(Vec::new())
                }
                // The program starts.
                218 => {
                    fsp.power_on(m)?;
                    Ok(Vec::new())
                }
                // The bytes that have come on the UART lines.
                219 => {
                    fsp.poll_uarts(m)?;
                    Ok(Vec::new())
                }
                // The next interrupt among the jobs up to number a (negative: those that are there now): that number,
                // the number of the job, its interrupt and its routine.
                220 => {
                    let last = if a < 0.0 { fsp.irq.last() } else { a as u32 };
                    if m.atomic.get() != 0.0 {
                        return Ok(Vec::new());
                    }
                    Ok(fsp
                        .irq
                        .next(m, last)
                        .map_or_else(Vec::new, |(id, irq, isr)| {
                            values(vec![
                                Value::Num(f64::from(last)),
                                Value::Num(f64::from(id)),
                                Value::Str(irq),
                                Value::Str(isr),
                            ])
                        }))
                }
                // What that interrupt runs, and its end.
                221 => match fsp.irq.serve(m, v(0).num().unwrap_or(0.0) as u32) {
                    Some(run) => running(run),
                    None => fail("실행기: 없는 인터럽트 작업입니다."),
                },
                222 => {
                    fsp.irq.leave(a as u32);
                    Ok(Vec::new())
                }
                223 => {
                    fsp.pin_edge(m, &text_of(x.first()))?;
                    Ok(Vec::new())
                }
                // A reset status register (a: 0 RSTSR1, 1 RSTSR0, 2 DPSIFR) and writing one (b).
                224 => one(Value::Num(fsp.status(a as u32))),
                225 => {
                    fsp.set_status(a as u32, b);
                    Ok(Vec::new())
                }
                226 => one(Value::Num(fsp.adc.register(a as usize))),
                // The I2C slave: its address and pins; what a master writes and reads.
                227 => Ok(fsp
                    .slaves
                    .info()
                    .map_or_else(Vec::new, |(address, sda, scl)| {
                        values(vec![
                            Value::Num(address),
                            Value::Str(Rc::from(sda)),
                            Value::Str(Rc::from(scl)),
                        ])
                    })),
                228 => {
                    let bytes: Vec<f64> = args(0).iter().map(|v| v.num().unwrap_or(0.0)).collect();
                    one(Value::Bool(fsp.slaves.receive(m, &bytes)?))
                }
                229 => Ok(values(
                    fsp.slaves
                        .request(m, a as usize)?
                        .into_iter()
                        .map(Value::Num)
                        .collect(),
                )),
                230 => one(Value::Bool(fsp.irq.preempts(m))),
                // A driver's call by its name from the JavaScript side: what runs, or nothing for another name.
                _ => match fsp.start(m, &text_of(x.first()), &args(1))? {
                    Some(run) => running(run),
                    None => Ok(Vec::new()),
                },
            }
        }
        // ---- the interrupts (halirq.rs) and the PWM DMA (halpwm.rs) ----
        200 => {
            // The MCU settings as JSON; the NVIC model (a).
            let config = serde_json::from_str(&v(0).text()).unwrap_or_default();
            *m.irq.borrow_mut() = Some(super::halirq::Irq::new(a as u32, &config));
            *m.playing.borrow_mut() = Rc::default();
            Ok(Vec::new())
        }
        201..=211 => {
            let irq = m.irq.borrow().clone();
            let Some(irq) = irq else {
                return Ok(Vec::new());
            };
            let name = text_of(x.first());
            let args = || {
                x.iter()
                    .skip(1)
                    .map(|i| value_of(Some(i)))
                    .collect::<Vec<Value>>()
            };
            let some = |v: Option<Value>| Ok(v.map_or_else(Vec::new, |v| vec![Item::V(v)]));
            let running = |run: super::exec::Run<Value>| one(Value::Num(f64::from(spawn(m, run))));
            match op {
                201 => some(irq.call(m, &name, &args())?),
                202 => running(irq.start(m, &name, args())),
                // The next line to serve among the jobs up to number a (negative: those that are there now): that
                // number, the line, and the numbers of its jobs.
                203 => {
                    let last = if a < 0.0 { irq.last() } else { a as u32 };
                    Ok(irq.next(m, last).map_or_else(Vec::new, |(line, ids)| {
                        let mut out = vec![Value::Num(f64::from(last)), Value::Str(line)];
                        out.extend(ids.into_iter().map(|id| Value::Num(f64::from(id))));
                        values(out)
                    }))
                }
                204 => {
                    let ids = args()
                        .iter()
                        .map(|v| v.num().unwrap_or(0.0) as u32)
                        .collect();
                    running(irq.serve(m, &name, ids))
                }
                205 => one(Value::Bool(irq.preempts(m))),
                206 => {
                    irq.edge(m, &name)?;
                    Ok(Vec::new())
                }
                207 => running(irq.drain(m, &name)),
                208 => one(Value::Num(super::halpwm::call(m, &name, &args())?)),
                209 => {
                    m.hal_core()?.init_peripheral(m, &name, &args())?;
                    Ok(Vec::new())
                }
                // A line of a CAN controller (by its name) is raised.
                _ => {
                    let can = m.can.borrow().clone();
                    if let Some(can) = can {
                        can.raise(m, &irq, &name, a as usize)?;
                    }
                    Ok(Vec::new())
                }
            }
        }
        // ---- the board's functions and events (board.rs) ----
        240 => {
            let args: Vec<Value> = x.iter().skip(1).map(|i| value_of(Some(i))).collect();
            Ok(m.board_call(&text_of(x.first()), &args)?
                .map_or_else(Vec::new, |value| vec![Item::V(value)]))
        }
        241 => {
            // An event at a time (a): nothing but the time itself (b: 0), or a function kept outside.
            let work = if b == 0.0 {
                board::Work::Wake
            } else {
                board::Work::Outside(b)
            };
            m.board.event(a, work)?;
            Ok(Vec::new())
        }
        242 => Ok(m.board.next().map_or_else(Vec::new, |(at, order)| {
            values(vec![Value::Num(at), Value::Num(order)])
        })),
        243 => m.happen(a).map(|()| Vec::new()),
        // The levels of the watched pins; the edges that wait are told (a: only the adapters').
        244 => m.poll_pins().map(|()| Vec::new()),
        245 => m.tell_pins(a != 0.0).map(|()| Vec::new()),
        246 => {
            let args = x.iter().skip(1).map(|i| value_of(Some(i))).collect();
            m.run_callback(&text_of(x.first()), args)?;
            Ok(Vec::new())
        }
        247 => {
            let args: Vec<Value> = x.iter().map(|i| value_of(Some(i))).collect();
            one(Value::Str(Rc::from(m.format(&args)?)))
        }
        248 => one(Value::Str(m.pin(&v(0))?)),
        249 => {
            m.board.wave_off(&text_of(x.first()));
            Ok(Vec::new())
        }
        250 => one(m
            .board
            .frequency(&text_of(x.first()))
            .map_or(Value::Undefined, Value::Num)),
        _ => fail("실행기: 모르는 요청입니다."),
    }
}
/// One operation of a machine on the transfer list. 0: done, the list holds the results; 5: an error, the list
/// holds its message; 6: an error of the JavaScript side.
#[no_mangle]
pub extern "C" fn ivm_op(id: u32, op: u32, a: f64, b: f64) -> u32 {
    let Some(m) = machine(id) else {
        put_values(&[Value::Str(Rc::from("실행기: 없는 실행입니다."))]);
        return S_ERROR;
    };
    let x = take();
    match operate(&m, op, a, b, &x) {
        Ok(items) => {
            put(items);
            S_DONE
        }
        Err(fault) => failed(fault),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cparse::{compile, Options};

    /// Runs a sketch until it has waited `rounds` times; what it printed.
    fn printed(source: &str, rounds: usize) -> Result<Vec<String>, String> {
        mock::PRINTED.with(|p| p.borrow_mut().clear());
        let program = match compile(source, &Options::default()) {
            Ok(p) => p,
            Err(_) => return Err("parse".into()),
        };
        let id = new_machine(&program);
        // The names the JavaScript side declares before a program starts.
        if let Some(m) = machine(id) {
            let serial: Rc<str> = Rc::from("Serial");
            assert!(m
                .declare_cell(&serial, &Value::Library(serial.clone()), true)
                .is_ok());
        }
        ivm_x_clear();
        assert_eq!(ivm_op(id, 46, 0.0, 0.0), S_DONE);
        let co = ivm_x_num(0) as u32;
        let mut waits = 0;
        loop {
            ivm_set(id, 0, 0.0);
            match ivm_resume(co) {
                S_WAIT => {
                    waits += 1;
                    if waits >= rounds {
                        break;
                    }
                }
                S_ERROR => {
                    let message = first_value().text();
                    ivm_free(id);
                    return Err(message);
                }
                S_DONE => break,
                _ => {}
            }
        }
        ivm_drop(co);
        ivm_free(id);
        Ok(mock::PRINTED.with(|p| p.borrow().clone()))
    }
    #[test]
    fn a_sketch_runs_its_setup_and_loops() {
        let out = printed(
            "int n = 0;\nint twice(int v) { return v * 2; }\nvoid setup() { Serial.println(twice(21)); }\nvoid loop() { n++; if (n == 2) Serial.println(\"two\"); delay(10); }",
            5,
        );
        assert_eq!(out, Ok(vec!["42".to_string(), "two".to_string()]));
    }
    #[test]
    fn arrays_structures_pointers_and_loops() {
        let source = "struct P { int x; int y; };\nint sum(int *p, int n) { int t = 0; for (int i = 0; i < n; i++) t += p[i]; return t; }\nvoid setup() {\n  int a[4] = {1, 2, 3};\n  struct P p = {5, 6};\n  struct P *q = &p;\n  q->y += a[1];\n  int *e = &a[3];\n  *e = 10;\n  Serial.println(sum(a, 4) + p.x + q->y);\n  char *s = \"hi\";\n  Serial.println(s[1]);\n  int k = 0;\n  while (1) { k++; if (k > 3) break; }\n  switch (k) { case 4: Serial.println(\"four\"); break; default: Serial.println(\"no\"); }\n  do { k--; } while (k > 0);\n  Serial.println(k ? 1 : 2);\n}\nvoid loop() { delay(1); }";
        assert_eq!(
            printed(source, 2),
            Ok(vec![
                "29".to_string(),
                "105".to_string(),
                "four".to_string(),
                "2".to_string()
            ])
        );
    }
    #[test]
    fn an_error_has_its_message_and_leaves_the_machine_usable() {
        assert_eq!(
            printed("void setup() { int a[2]; a[2] = 1; }\nvoid loop() { }", 2),
            Err("배열 인덱스가 범위를 벗어났습니다.".to_string())
        );
        assert_eq!(
            printed("void setup() { while (1) { } }\nvoid loop() { }", 2),
            Err("실행 한도를 넘었습니다. 반복문 안에 delay()를 넣으세요.".to_string())
        );
        assert_eq!(
            printed(
                "int f(int n) { return f(n + 1); }\nvoid setup() { f(0); }\nvoid loop() { }",
                2
            ),
            Err("함수 호출 깊이 한도를 넘었습니다.".to_string())
        );
    }
}
