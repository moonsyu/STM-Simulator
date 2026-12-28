//! The built-in interpreter: runs the program the parser makes (`src/runtime.js` before the move; feature 62
//! stage 6).
//!
//! How it is put together:
//! - `tree`: the program as Rust structures.
//! - this file: the values of a running program (cells, arrays, structures, pointers), the scopes, and what the
//!   JavaScript runtime did with them without running code (declaring, copying, converting, laying out, initializing).
//! - `exec`: running expressions and statements. The JavaScript runtime was a tree of generator functions (a program
//!   stops in the middle of an expression for a delay, an interrupt or the debugger and goes on later); here the same
//!   tree of functions is `async`, and a program is a future that is polled until it has something for the outside:
//!   a time to wait, a place the debugger may stop at, or a call only the JavaScript side can make.
//! - `abi`: what the JavaScript side calls and is called for (`src/runtime.js` keeps the scheduling of a program —
//!   time, interrupts, timers, the Arduino functions — and is the object the HAL / FSP adapters work with).
//!
//! The order in which things are evaluated and counted (`budget`) is the order of the JavaScript code: the time a loop
//! takes and where a run is cut off come from those counts.

pub mod abi;
pub mod board;
pub mod bytes;
pub mod exec;
pub mod fsp;
pub mod halbus;
pub mod halcan;
pub mod halcore;
pub mod haldac;
pub mod haldcmi;
pub mod haldma;
pub mod halirq;
pub mod halpwm;
pub mod halroutes;
pub mod halrtc;
pub mod halsd;
pub mod haltim;
pub mod halusart;
pub mod halwdg;
pub mod inspect;
pub mod newlib;
pub mod stdio;
pub mod tree;

use crate::cparse::{convert, to_int32};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::{Rc, Weak};
use tree::{Decl, Loc, Program};

/// What stops a program: an error with its message, or an error of the JavaScript side (kept there; `abi`).
#[derive(Debug, Clone, PartialEq)]
pub enum Fault {
    Error(String),
    Host,
}
pub type R<T> = Result<T, Fault>;
pub fn fail<T>(message: impl Into<String>) -> R<T> {
    Err(Fault::Error(message.into()))
}

pub struct Scope {
    pub cells: RefCell<Vec<(Rc<str>, CellRef)>>,
    /// The cells by name, once there are many of them (the constants of a HAL program).
    index: RefCell<Option<HashMap<Rc<str>, usize>>>,
    pub alive: Cell<bool>,
    pub face: Cell<u32>,
}
impl Scope {
    pub fn new() -> Rc<Scope> {
        Rc::new(Scope {
            cells: RefCell::new(Vec::new()),
            index: RefCell::new(None),
            alive: Cell::new(true),
            face: Cell::new(0),
        })
    }
    pub fn find(&self, name: &str) -> Option<CellRef> {
        if let Some(index) = self.index.borrow().as_ref() {
            return index.get(name).map(|&i| self.cells.borrow()[i].1.clone());
        }
        self.cells
            .borrow()
            .iter()
            .rev()
            .find(|(n, _)| &**n == name)
            .map(|(_, c)| c.clone())
    }
    /// Puts a cell under a name (a name that is there already keeps its place).
    pub fn put(&self, name: &Rc<str>, cell: CellRef) {
        let mut cells = self.cells.borrow_mut();
        if let Some(slot) = cells.iter_mut().find(|(n, _)| n == name) {
            slot.1 = cell;
            return;
        }
        cells.push((name.clone(), cell));
        let mut index = self.index.borrow_mut();
        match index.as_mut() {
            Some(map) => {
                map.insert(name.clone(), cells.len() - 1);
            }
            None if cells.len() > 24 => {
                *index = Some(
                    cells
                        .iter()
                        .enumerate()
                        .map(|(i, (n, _))| (n.clone(), i))
                        .collect(),
                );
            }
            None => {}
        }
    }
}
pub struct CellData {
    pub value: RefCell<Value>,
    pub constant: Cell<bool>,
    /// The scope the cell lives in: a cell of a scope that has ended cannot be read or written.
    pub owner: RefCell<Option<Weak<Scope>>>,
    pub data_type: RefCell<Option<Rc<str>>>,
    pub pointee: RefCell<Option<Rc<str>>>,
    pub volatile: Cell<bool>,
    /// Written by an interrupt handler.
    pub written_async: Cell<bool>,
    pub cols: Cell<f64>,
    /// The message of a cell that cannot be written.
    pub read_only: RefCell<Option<Rc<str>>>,
    /// A cell of the JavaScript side (memory an adapter stands in for): its value is read and written there.
    pub host: Cell<u32>,
    pub face: Cell<u32>,
}
pub type CellRef = Rc<CellData>;
pub fn new_cell(value: Value, constant: bool, owner: Option<&Rc<Scope>>) -> CellRef {
    Rc::new(CellData {
        value: RefCell::new(value),
        constant: Cell::new(constant),
        owner: RefCell::new(owner.map(Rc::downgrade)),
        data_type: RefCell::new(None),
        pointee: RefCell::new(None),
        volatile: Cell::new(false),
        written_async: Cell::new(false),
        cols: Cell::new(0.0),
        read_only: RefCell::new(None),
        host: Cell::new(0),
        face: Cell::new(0),
    })
}
impl CellData {
    pub fn ty(&self) -> Option<Rc<str>> {
        self.data_type.borrow().clone()
    }
    pub fn set_ty(&self, t: &Rc<str>) {
        *self.data_type.borrow_mut() = Some(t.clone());
    }
    pub fn is_ty(&self, t: &str) -> bool {
        self.data_type.borrow().as_deref() == Some(t)
    }
    /// Whether the scope of the cell has ended.
    pub fn dead(&self) -> bool {
        match self.owner.borrow().as_ref() {
            None => false,
            Some(owner) => !owner.upgrade().is_some_and(|scope| scope.alive.get()),
        }
    }
    pub fn owner_scope(&self) -> Option<Rc<Scope>> {
        self.owner.borrow().as_ref().and_then(Weak::upgrade)
    }
    /// A copy of the cell's settings with another value and owner (`{...cell, owner, value}`).
    fn copy_with(&self, value: Value, owner: Option<&Rc<Scope>>) -> CellRef {
        let cell = new_cell(value, self.constant.get(), owner);
        *cell.data_type.borrow_mut() = self.data_type.borrow().clone();
        *cell.pointee.borrow_mut() = self.pointee.borrow().clone();
        cell.volatile.set(self.volatile.get());
        cell.written_async.set(self.written_async.get());
        cell.cols.set(self.cols.get());
        *cell.read_only.borrow_mut() = self.read_only.borrow().clone();
        cell.host.set(self.host.get());
        cell
    }
}
pub struct ArrayObj {
    pub cells: RefCell<Vec<CellRef>>,
    pub cols: Cell<f64>,
    /// Memory an adapter stands in for: the address of element 0 and the size of an element.
    pub memory: Cell<Option<(f64, f64)>>,
    /// The JavaScript function that says what is past the array (the message of the bus error), or 0.
    pub outside: Cell<u32>,
    pub face: Cell<u32>,
}
pub fn new_array(cells: Vec<CellRef>) -> Rc<ArrayObj> {
    Rc::new(ArrayObj {
        cells: RefCell::new(cells),
        cols: Cell::new(0.0),
        memory: Cell::new(None),
        outside: Cell::new(0),
        face: Cell::new(0),
    })
}
impl ArrayObj {
    pub fn len(&self) -> usize {
        self.cells.borrow().len()
    }
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
    pub fn at(&self, i: usize) -> Option<CellRef> {
        self.cells.borrow().get(i).cloned()
    }
}
pub struct StructObj {
    pub ty: Rc<str>,
    pub fields: Vec<(Rc<str>, CellRef)>,
    /// A union: the member used last (its bytes are the union's).
    pub union: bool,
    pub last: RefCell<Option<Rc<str>>>,
    pub bytes: RefCell<Option<Vec<f64>>>,
    pub face: Cell<u32>,
}
impl StructObj {
    pub fn field(&self, key: &str) -> Option<CellRef> {
        self.fields
            .iter()
            .find(|(n, _)| &**n == key)
            .map(|(_, c)| c.clone())
    }
}
pub struct Device {
    pub name: Rc<str>,
    pub args: Vec<Value>,
    pub face: Cell<u32>,
}
#[derive(Clone)]
pub struct Designated {
    pub key: Option<Rc<str>>,
    pub index: Option<f64>,
    pub value: Value,
}
#[derive(Clone)]
pub struct Pointer {
    pub array: Option<Rc<ArrayObj>>,
    pub index: f64,
    pub cell: Option<CellRef>,
}
/// A value of a running program, as the JavaScript runtime kept it.
#[derive(Clone)]
pub enum Value {
    Undefined,
    Null,
    Bool(bool),
    Num(f64),
    Str(Rc<str>),
    Func(Rc<str>),
    Library(Rc<str>),
    Device(Rc<Device>),
    /// `{ … }`: the values of an initializer list.
    Init(Rc<Vec<Value>>),
    Designated(Rc<Designated>),
    Array(Rc<ArrayObj>),
    Struct(Rc<StructObj>),
    Pointer(Pointer),
    /// A value only the JavaScript side knows (kept there under this number).
    Host(u32),
}
impl Value {
    pub fn truthy(&self) -> bool {
        match self {
            Value::Undefined | Value::Null => false,
            Value::Bool(b) => *b,
            Value::Num(n) => *n != 0.0 && !n.is_nan(),
            Value::Str(s) => !s.is_empty(),
            _ => true,
        }
    }
    pub fn num(&self) -> Option<f64> {
        match self {
            Value::Num(n) => Some(*n),
            _ => None,
        }
    }
    pub fn is_array(&self) -> bool {
        matches!(self, Value::Array(_))
    }
    pub fn is_pointer(&self) -> bool {
        matches!(self, Value::Pointer(_))
    }
    /// `a === b` of JavaScript.
    pub fn same(&self, other: &Value) -> bool {
        match (self, other) {
            (Value::Undefined, Value::Undefined) | (Value::Null, Value::Null) => true,
            (Value::Bool(a), Value::Bool(b)) => a == b,
            (Value::Num(a), Value::Num(b)) => a == b,
            (Value::Str(a), Value::Str(b)) => a == b,
            (Value::Array(a), Value::Array(b)) => Rc::ptr_eq(a, b),
            (Value::Struct(a), Value::Struct(b)) => Rc::ptr_eq(a, b),
            (Value::Device(a), Value::Device(b)) => Rc::ptr_eq(a, b),
            (Value::Host(a), Value::Host(b)) => a == b,
            // A function, a library or a pointer is a new object each time it is made.
            _ => false,
        }
    }
    /// `String(value)`.
    pub fn text(&self) -> String {
        match self {
            Value::Undefined => "undefined".into(),
            Value::Null => "null".into(),
            Value::Bool(b) => b.to_string(),
            Value::Num(n) => crate::jsval::js_number(*n),
            Value::Str(s) => s.to_string(),
            Value::Init(values) => values.iter().map(Value::text).collect::<Vec<_>>().join(","),
            _ => "[object Object]".into(),
        }
    }
}
/// `checkedNumber(v)`.
pub fn checked(v: &Value) -> R<f64> {
    match v {
        Value::Num(n) if n.is_finite() => Ok(*n),
        _ => fail("유한한 숫자가 필요합니다."),
    }
}
/// `integer(v)`: a finite number without its fraction.
pub fn integer(v: &Value) -> R<f64> {
    checked(v).map(f64::trunc)
}
/// The UTF-16 units of a text, one for each character (`[...text].map(c => c.charCodeAt(0))`).
pub fn char_codes(text: &str) -> Vec<f64> {
    text.chars()
        .map(|c| {
            let mut units = [0u16; 2];
            f64::from(c.encode_utf16(&mut units)[0])
        })
        .collect()
}

#[derive(Clone, Copy, PartialEq)]
pub struct Layout {
    pub size: f64,
    pub alignment: f64,
}
/// A function a program is in (for the call stack of the debugger).
pub struct Frame {
    pub name: Rc<str>,
    pub scopes: Rc<ScopeList>,
    pub loc: RefCell<Option<Loc>>,
}
pub type ScopeList = RefCell<Vec<Rc<Scope>>>;
/// What a program has for the outside when it stops.
pub enum Request {
    /// A wait of so many milliseconds (infinite: the program idles until something wakes it).
    Wait(f64),
    Preempt,
    /// The program starts over (a system reset).
    Reset,
    DebugLocation(Loc, f64),
    /// A call the JavaScript side is in the middle of (its iterator waits there): go on when it has a result.
    HostPending,
}
/// The declared type of an expression (`expressionType`).
#[derive(Clone, Default)]
pub struct TypeInfo {
    pub ty: Rc<str>,
    pub pointer: bool,
    pub array: bool,
    pub length: f64,
    pub row_length: f64,
    pub pointer_elements: bool,
}

/// A timed event of an adapter on this side: what it does when its time comes.
pub type NativeEvent = Rc<dyn Fn(&Rc<Machine>) -> R<()>>;
/// An interrupt job of an adapter on this side: the program it runs when its interrupt is served.
pub type NativeJob = Rc<dyn Fn(&Rc<Machine>) -> exec::Run<Value>>;
/// The events and jobs that wait, by the number the JavaScript side holds for each.
#[derive(Default)]
pub struct Natives {
    next: u32,
    pub events: HashMap<u32, NativeEvent>,
    pub jobs: HashMap<u32, NativeJob>,
}
pub struct Machine {
    pub natives: RefCell<Natives>,
    /// The watchdogs of the HAL adapter (one set for each adapter: a reset makes a new one).
    pub wdg: RefCell<Option<Rc<halwdg::Wdg>>>,
    /// The RTC of the HAL adapter.
    pub rtc: RefCell<Option<Rc<halrtc::Rtc>>>,
    /// The timers of the HAL adapter.
    pub tim: RefCell<Option<Rc<haltim::Timers>>>,
    /// The CAN controllers of the HAL adapter.
    pub can: RefCell<Option<Rc<halcan::Can>>>,
    /// The DAC of the HAL adapter.
    pub dac: RefCell<Option<Rc<haldac::Dac>>>,
    /// The synchronous USARTs of the HAL adapter.
    pub usart: RefCell<Rc<halusart::Usart>>,
    /// The camera interface of the HAL adapter.
    pub dcmi: RefCell<Option<Rc<haldcmi::Dcmi>>>,
    /// The CAN and I2S of the catalog's examples on Reserved pins.
    pub routes: RefCell<Rc<halroutes::Routes>>,
    /// The SD card (SDIO and FatFs) of the HAL adapter.
    pub storage: RefCell<Rc<halsd::Storage>>,
    /// The GPIO, the clocks and the ADC of the HAL adapter.
    pub core: RefCell<Option<Rc<halcore::Core>>>,
    /// The UART, I2C and SPI of the HAL adapter.
    pub buses: RefCell<Rc<halbus::Buses>>,
    /// The interrupt queue of the HAL adapter, and what its PWM DMA plays.
    pub irq: RefCell<Option<Rc<halirq::Irq>>>,
    pub playing: RefCell<Rc<halpwm::Playing>>,
    /// The FSP adapter (an RA project).
    pub fsp: RefCell<Option<Rc<fsp::Fsp>>>,
    /// The project's own stdin and stdout hooks.
    pub newlib: RefCell<Rc<newlib::Newlib>>,
    /// The DMA streams of the HAL adapter.
    pub dma: RefCell<Option<Rc<haldma::Dma>>>,
    /// When the last watchdog resets were: the machine outlives the resets.
    pub wdg_resets: RefCell<Vec<f64>>,
    pub program: Program,
    pub globals: RefCell<Rc<Scope>>,
    /// The globals of before a reset: what was made for them (a literal, an array an adapter keeps) stays usable.
    retired: RefCell<Vec<Rc<Scope>>>,
    pub scopes: RefCell<Rc<ScopeList>>,
    pub frames: RefCell<Vec<Rc<Frame>>>,
    pub location: RefCell<Option<Loc>>,
    pub steps: Cell<f64>,
    pub depth: Cell<f64>,
    pub loop_depth: Cell<f64>,
    pub allocations: Cell<f64>,
    pub max_array: Cell<f64>,
    pub max_allocations: Cell<f64>,
    pub micro_time: Cell<f64>,
    pub polls: Cell<f64>,
    pub busy_us: Cell<f64>,
    /// Callbacks of the host that are running (they cannot wait).
    pub atomic: Cell<f64>,
    /// The execution contexts: 1 is main alone, more are nested interrupt handlers.
    pub contexts: Cell<f64>,
    /// The board's functions, and what they and the adapters left to happen later.
    pub board: board::Board,
    /// A PWM output toggles edge by edge (the simulation's waveform option).
    pub waveform: Cell<bool>,
    pub interrupts_enabled: Cell<bool>,
    pub pin_pending: Cell<bool>,
    pub idle_main: Cell<bool>,
    pub debug_enabled: Cell<bool>,
    pub precise_timing: Cell<bool>,
    /// What the JavaScript side takes part in: a call by name (`api.invoke`), memory, registers, preemption, globals.
    pub has_invoke: Cell<bool>,
    pub has_memory: Cell<bool>,
    pub has_register: Cell<bool>,
    pub has_preempt: Cell<bool>,
    pub has_declare_globals: Cell<bool>,
    pub static_cells: RefCell<HashMap<*const Decl, CellRef>>,
    pub literals: RefCell<HashMap<Rc<str>, Rc<ArrayObj>>>,
    layouts: RefCell<HashMap<Rc<str>, Layout>>,
    pub request: RefCell<Option<Request>>,
    /// The number of this machine on the JavaScript side (the calls out name it).
    pub id: u32,
}
impl Machine {
    pub fn new(program: Program, id: u32) -> Rc<Machine> {
        let globals = Scope::new();
        let hal = program.hal;
        Rc::new(Machine {
            natives: RefCell::new(Natives::default()),
            wdg: RefCell::new(None),
            rtc: RefCell::new(None),
            tim: RefCell::new(None),
            dma: RefCell::new(None),
            irq: RefCell::new(None),
            playing: RefCell::default(),
            fsp: RefCell::new(None),
            newlib: RefCell::default(),
            buses: RefCell::default(),
            core: RefCell::new(None),
            storage: RefCell::default(),
            dcmi: RefCell::new(None),
            routes: RefCell::default(),
            can: RefCell::new(None),
            usart: RefCell::default(),
            dac: RefCell::new(None),
            wdg_resets: RefCell::new(Vec::new()),
            program,
            scopes: RefCell::new(Rc::new(RefCell::new(vec![globals.clone()]))),
            globals: RefCell::new(globals),
            retired: RefCell::new(Vec::new()),
            frames: RefCell::new(Vec::new()),
            location: RefCell::new(None),
            steps: Cell::new(0.0),
            depth: Cell::new(0.0),
            loop_depth: Cell::new(0.0),
            allocations: Cell::new(0.0),
            // HAL arrays may hold camera frames / SD sectors; sketches keep the original bound.
            max_array: Cell::new(if hal { 131_072.0 } else { 4096.0 }),
            max_allocations: Cell::new(if hal { 400_000.0 } else { 50_000.0 }),
            micro_time: Cell::new(0.0),
            polls: Cell::new(0.0),
            busy_us: Cell::new(0.0),
            atomic: Cell::new(0.0),
            contexts: Cell::new(1.0),
            board: board::Board::default(),
            waveform: Cell::new(false),
            interrupts_enabled: Cell::new(true),
            pin_pending: Cell::new(false),
            idle_main: Cell::new(false),
            debug_enabled: Cell::new(false),
            precise_timing: Cell::new(false),
            has_invoke: Cell::new(false),
            has_memory: Cell::new(false),
            has_register: Cell::new(false),
            has_preempt: Cell::new(false),
            has_declare_globals: Cell::new(false),
            static_cells: RefCell::new(HashMap::new()),
            literals: RefCell::new(HashMap::new()),
            layouts: RefCell::new(HashMap::new()),
            request: RefCell::new(None),
            id,
        })
    }
    /// NVIC_SystemReset: the program's own state starts over (`restart` of the JavaScript side does the rest).
    pub fn reset_state(&self) {
        let globals = Scope::new();
        *self.scopes.borrow_mut() = Rc::new(RefCell::new(vec![globals.clone()]));
        let old = self.globals.replace(globals);
        self.retired.borrow_mut().push(old);
        self.frames.borrow_mut().clear();
        // The events of before the reset are gone.
        self.board.clear();
        let old = std::mem::take(&mut *self.natives.borrow_mut());
        self.natives.borrow_mut().next = old.next;
        drop(old);
        self.depth.set(0.0);
        self.loop_depth.set(0.0);
        self.layouts.borrow_mut().clear();
        self.static_cells.borrow_mut().clear();
        // What waited for an interrupt is gone with the program.
        self.irq.borrow_mut().take();
        self.interrupts_enabled.set(true);
        self.atomic.set(0.0);
        self.pin_pending.set(false);
        self.idle_main.set(false);
    }
    /// Sets a timed event of an adapter on this side: `run` is called at `at_ms` of the program's time.
    pub fn native_event(self: &Rc<Self>, at_ms: f64, run: NativeEvent) -> R<()> {
        let token = {
            let mut natives = self.natives.borrow_mut();
            natives.next += 1;
            let token = natives.next;
            natives.events.insert(token, run);
            token
        };
        self.board.event(at_ms, board::Work::Native(token))
    }
    /// Puts an interrupt job of an adapter on this side into the queue: `run` is the program the job runs when the
    /// interrupt `irq` is served. A job with a `key` that waits already is not put twice.
    pub fn native_job(self: &Rc<Self>, irq: &str, key: &str, run: NativeJob) -> R<()> {
        let queue = self.irq.borrow().clone();
        match queue {
            Some(queue) => queue.queue(self, irq, key, run),
            None => Ok(()),
        }
    }
    /// An adapter will interrupt on a line: told of when the line is off and something waits for it.
    pub fn watch(&self, irq: &str) -> R<()> {
        if let Some(queue) = self.irq.borrow().as_ref() {
            queue.watch(irq);
        }
        Ok(())
    }
    /// The core of the HAL adapter, which keeps the handles.
    pub fn hal_core(&self) -> R<Rc<halcore::Core>> {
        self.core
            .borrow()
            .clone()
            .map_or_else(|| fail("HAL이 준비되지 않았습니다."), Ok)
    }
    pub fn hal(&self) -> bool {
        self.program.hal
    }
    pub fn in_isr(&self) -> bool {
        self.contexts.get() > 1.0
    }
    pub fn in_callback(&self) -> bool {
        self.atomic.get() > 0.0 || self.contexts.get() > 1.0
    }
    pub fn budget(&self) -> R<()> {
        let steps = self.steps.get() + 1.0;
        self.steps.set(steps);
        if steps > 30000.0 {
            return fail("실행 한도를 넘었습니다. 반복문 안에 delay()를 넣으세요.");
        }
        Ok(())
    }
    fn allocate(&self, message: &str) -> R<()> {
        let n = self.allocations.get() + 1.0;
        self.allocations.set(n);
        if n > self.max_allocations.get() {
            return fail(message);
        }
        Ok(())
    }
    pub fn scope(&self) -> Rc<Scope> {
        let scopes = self.scopes.borrow();
        let list = scopes.borrow();
        list.last()
            .cloned()
            .unwrap_or_else(|| self.globals.borrow().clone())
    }
    pub fn global_scope(&self) -> Rc<Scope> {
        self.globals.borrow().clone()
    }
    pub fn push_scope(&self) -> Rc<Scope> {
        let scope = Scope::new();
        self.scopes.borrow().borrow_mut().push(scope.clone());
        scope
    }
    pub fn pop_scope(&self) {
        if let Some(scope) = self.scopes.borrow().borrow_mut().pop() {
            scope.alive.set(false);
        }
    }
    /// A copy of a value for a cell of `owner`: a structure is copied field by field, an array inside one too.
    pub fn clone_value(&self, value: &Value, owner: Option<&Rc<Scope>>, depth: u32) -> R<Value> {
        match value {
            Value::Array(array) if depth > 0 => {
                let mut cells = Vec::with_capacity(array.len());
                for c in array.cells.borrow().iter() {
                    let inner = self.clone_value(&c.value.borrow(), owner, depth + 1)?;
                    cells.push(c.copy_with(inner, owner));
                }
                Ok(Value::Array(new_array(cells)))
            }
            Value::Struct(s) => {
                if depth > 80 {
                    return fail("구조체 중첩 한도를 넘었습니다.");
                }
                let mut fields = Vec::with_capacity(s.fields.len());
                for (key, cell) in &s.fields {
                    self.budget()?;
                    self.allocate("구조체 복사 한도를 넘었습니다.")?;
                    let inner = self.clone_value(&cell.value.borrow(), owner, depth + 1)?;
                    fields.push((key.clone(), cell.copy_with(inner, owner)));
                }
                Ok(Value::Struct(Rc::new(StructObj {
                    ty: s.ty.clone(),
                    fields,
                    union: s.union,
                    last: RefCell::new(s.last.borrow().clone()),
                    bytes: RefCell::new(if s.union {
                        s.bytes.borrow().clone()
                    } else {
                        None
                    }),
                    face: Cell::new(0),
                })))
            }
            other => Ok(other.clone()),
        }
    }
    pub fn declare_cell(&self, name: &Rc<str>, value: &Value, constant: bool) -> R<CellRef> {
        let scope = self.scope();
        if scope.find(name).is_some() {
            return fail(format!("같은 범위에 중복된 변수: {name}"));
        }
        self.allocate("한 단계의 메모리 할당 한도를 넘었습니다.")?;
        let cell = new_cell(
            self.clone_value(value, Some(&scope), 0)?,
            constant,
            Some(&scope),
        );
        scope.put(name, cell.clone());
        Ok(cell)
    }
    pub fn cell(&self, name: &str) -> R<CellRef> {
        let scopes = self.scopes.borrow();
        for scope in scopes.borrow().iter().rev() {
            if let Some(cell) = scope.find(name) {
                return Ok(cell);
            }
        }
        fail(format!("정의되지 않은 이름: {name}"))
    }
    pub fn get(&self, cell: &CellRef) -> R<Value> {
        if cell.dead() {
            return fail("유효기간이 끝난 지역 변수를 참조했습니다.");
        }
        if cell.host.get() != 0 {
            return abi::host_cell_get(self, cell);
        }
        Ok(cell.value.borrow().clone())
    }
    pub fn coerce(&self, t: Option<&str>, value: Value) -> Value {
        match (&value, t) {
            (Value::Num(n), Some(t)) if self.hal() => Value::Num(convert(t, *n)),
            _ => value,
        }
    }
    pub fn set(&self, cell: &CellRef, value: Value) -> R<Value> {
        if cell.dead() {
            return fail("유효기간이 끝난 지역 변수를 참조했습니다.");
        }
        if cell.constant.get() {
            let message = cell.read_only.borrow().clone();
            return fail(
                message
                    .as_deref()
                    .filter(|m| !m.is_empty())
                    .unwrap_or("const 값은 변경할 수 없습니다."),
            );
        }
        if self.contexts.get() > 1.0 {
            cell.written_async.set(true);
        }
        let t = cell.ty();
        let owner = cell.owner_scope();
        let stored = self.clone_value(&self.coerce(t.as_deref(), value), owner.as_ref(), 0)?;
        if cell.host.get() != 0 {
            abi::host_cell_set(self, cell, &stored)?;
        } else {
            *cell.value.borrow_mut() = stored.clone();
        }
        Ok(stored)
    }
    pub fn array(&self, values: Vec<Value>, owner: Option<&Rc<Scope>>) -> R<Rc<ArrayObj>> {
        if values.len() as f64 > self.max_array.get() {
            return fail(format!(
                "배열은 {}개 이하로 선언하세요.",
                crate::jsval::js_number(self.max_array.get())
            ));
        }
        self.allocations
            .set(self.allocations.get() + values.len() as f64);
        if self.allocations.get() > self.max_allocations.get() {
            return fail("한 단계의 메모리 할당 한도를 넘었습니다.");
        }
        let mut cells = Vec::with_capacity(values.len());
        for value in &values {
            cells.push(new_cell(self.clone_value(value, owner, 0)?, false, owner));
        }
        Ok(new_array(cells))
    }
    /// An array as the pointer to its first element; other values as they are.
    pub fn pointer(&self, value: Value) -> Value {
        match value {
            Value::Array(array) => Value::Pointer(Pointer {
                array: Some(array),
                index: 0.0,
                cell: None,
            }),
            other => other,
        }
    }
    /// The address of a pointer into memory the adapter stands in for, else None.
    pub fn memory_address(&self, p: &Value) -> Option<f64> {
        let Value::Pointer(p) = p else {
            return None;
        };
        let (base, size) = p.array.as_ref()?.memory.get()?;
        Some(base + p.index * size)
    }
    /// A pointer into such memory read as another type; other values as they are.
    pub fn retype(&self, p: Value, t: Option<&str>) -> R<Value> {
        let (Some(address), Some(t)) = (self.memory_address(&p), t.filter(|t| !t.is_empty()))
        else {
            return Ok(p);
        };
        if !self.has_memory.get() {
            return Ok(p);
        }
        Ok(abi::host_memory(self, address, t)?.unwrap_or(p))
    }
    /// A string literal as the character array it stands for (one per literal); other values as they are.
    pub fn literal(&self, p: Value) -> R<Value> {
        let Value::Str(text) = &p else {
            return Ok(p);
        };
        if let Some(array) = self.literals.borrow().get(text) {
            return Ok(Value::Array(array.clone()));
        }
        let mut codes = char_codes(text);
        codes.push(0.0);
        let globals = self.global_scope();
        let array = self.array(codes.into_iter().map(Value::Num).collect(), Some(&globals))?;
        let char_type: Rc<str> = Rc::from("char");
        for c in array.cells.borrow().iter() {
            c.set_ty(&char_type);
            c.constant.set(true);
        }
        self.literals
            .borrow_mut()
            .insert(text.clone(), array.clone());
        Ok(Value::Array(array))
    }
    pub fn pointer_cell(&self, p: Value, offset: &Value) -> R<CellRef> {
        // A string literal kept as a pointer value (an element of const char *names[], a struct field): its characters.
        let p = self.pointer(self.literal(p)?);
        let Value::Pointer(p) = p else {
            return fail("배열 또는 유효한 포인터가 필요합니다.");
        };
        if let Some(array) = &p.array {
            let index = p.index + integer(offset)?;
            if index < 0.0 || index >= array.len() as f64 {
                // Memory the adapter stands in for says itself what is past it.
                if array.outside.get() != 0 {
                    if let Some(message) = abi::host_outside(self, array, index)? {
                        return fail(message);
                    }
                }
                return fail("배열 인덱스가 범위를 벗어났습니다.");
            }
            return Ok(array.cells.borrow()[index as usize].clone());
        }
        if !matches!(offset, Value::Num(n) if *n == 0.0) {
            return fail("단일 변수 포인터에 범위를 벗어난 연산을 할 수 없습니다.");
        }
        match p.cell {
            Some(cell) => Ok(cell),
            None => fail("배열 또는 유효한 포인터가 필요합니다."),
        }
    }
    pub fn type_layout(&self, t: &str, depth: u32) -> R<Layout> {
        if depth > 32 {
            return fail("구조체 중첩 한도를 넘었습니다.");
        }
        if let Some(layout) = self.layouts.borrow().get(t) {
            return Ok(*layout);
        }
        let layout = if let Some(fields) = self.program.structs.get(t) {
            let (mut size, mut alignment) = (0.0f64, 1.0f64);
            let union = self.program.unions.contains_key(t);
            for field in fields.iter() {
                let next = if field.pointer {
                    Layout {
                        size: 4.0,
                        alignment: 4.0,
                    }
                } else if let Some(n) = field.enum_size {
                    Layout {
                        size: n,
                        alignment: n,
                    }
                } else {
                    self.type_layout(&field.ty, depth + 1)?
                };
                alignment = alignment.max(next.alignment);
                let count = if field.array { field.count } else { 1.0 };
                size = if union {
                    size.max(next.size * count)
                } else {
                    (size / next.alignment).ceil() * next.alignment + next.size * count
                };
            }
            Layout {
                size: (size / alignment).ceil() * alignment,
                alignment,
            }
        } else {
            let size = match t {
                "char" | "byte" | "bool" | "uint8_t" | "int8_t" => 1.0,
                "short" | "uint16_t" | "int16_t" => 2.0,
                "double" => 8.0,
                _ => 4.0,
            };
            Layout {
                size,
                alignment: size,
            }
        };
        self.layouts.borrow_mut().insert(Rc::from(t), layout);
        Ok(layout)
    }
    pub fn type_size(&self, t: &str) -> R<f64> {
        self.type_layout(t, 0).map(|l| l.size)
    }
    pub fn default_value(&self, t: &str, owner: Option<&Rc<Scope>>, depth: u32) -> R<Value> {
        self.budget()?;
        if depth > 32 {
            return fail("구조체 메모리 한도를 넘었습니다.");
        }
        self.allocate("구조체 메모리 한도를 넘었습니다.")?;
        let Some(fields) = self.program.structs.get(t).cloned() else {
            return Ok(if t == "String" {
                Value::Str(Rc::from(""))
            } else {
                Value::Num(0.0)
            });
        };
        let union = self.program.unions.contains_key(t);
        let pointer_type: Rc<str> = Rc::from("pointer");
        let mut made = Vec::with_capacity(fields.len());
        for f in fields.iter() {
            let cell = if f.pointer {
                let cell = new_cell(Value::Num(0.0), false, owner);
                cell.set_ty(&pointer_type);
                *cell.pointee.borrow_mut() = Some(f.ty.clone());
                cell
            } else {
                let value = if f.array {
                    Value::Array(self.field_array(f, owner, depth)?)
                } else {
                    self.default_value(&f.ty, owner, depth + 1)?
                };
                let cell = new_cell(value, f.constant, owner);
                cell.set_ty(&f.ty);
                cell
            };
            made.push((f.name.clone(), cell));
        }
        let last = if union {
            fields.first().map(|f| f.name.clone())
        } else {
            None
        };
        Ok(Value::Struct(Rc::new(StructObj {
            ty: Rc::from(t),
            fields: made,
            union: union && last.is_some(),
            last: RefCell::new(last),
            bytes: RefCell::new(None),
            face: Cell::new(0),
        })))
    }
    fn field_array(&self, f: &Decl, owner: Option<&Rc<Scope>>, depth: u32) -> R<Rc<ArrayObj>> {
        let mut values = Vec::new();
        for _ in 0..(f.count.max(0.0) as usize) {
            values.push(self.default_value(&f.ty, owner, depth + 1)?);
        }
        let array = self.array(values, owner)?;
        for c in array.cells.borrow().iter() {
            c.set_ty(&f.ty);
        }
        Ok(array)
    }
    /// The values of an array initializer in order, with `[index] = value` placed at its index (gaps: undefined).
    pub fn array_values(&self, values: &[Value]) -> R<Vec<Value>> {
        if !values.iter().any(|v| matches!(v, Value::Designated(_))) {
            return Ok(values.to_vec());
        }
        let mut out: Vec<Value> = Vec::new();
        let mut at = 0usize;
        for v in values {
            let value = match v {
                Value::Designated(d) => {
                    let Some(index) = d.index else {
                        return fail("배열 초기값에는 [번호] = 값 형식을 쓰세요.");
                    };
                    if index < 0.0 || index >= self.max_array.get() {
                        return fail("배열 초기값의 번호가 범위를 벗어났습니다.");
                    }
                    at = index as usize;
                    d.value.clone()
                }
                other => other.clone(),
            };
            if out.len() <= at {
                out.resize(at + 1, Value::Undefined);
            }
            out[at] = value;
            at += 1;
        }
        Ok(out)
    }
    fn text_codes(text: &str, terminated: bool) -> Vec<Value> {
        let mut codes: Vec<Value> = char_codes(text).into_iter().map(Value::Num).collect();
        if terminated {
            codes.push(Value::Num(0.0));
        }
        codes
    }
    /// `type name[rows][cols]`: an array of rows, each row an array of its own.
    pub fn matrix(&self, d: &Decl, value: &Value, cols: f64, rows: f64) -> R<Value> {
        let list = match value {
            Value::Init(values) => self.array_values(values)?,
            _ => Vec::new(),
        };
        let row_like = |v: &Value| matches!(v, Value::Init(_) | Value::Str(_));
        let nested = list.iter().any(row_like);
        if nested
            && list
                .iter()
                .any(|v| !matches!(v, Value::Undefined) && !row_like(v))
        {
            return fail("2차원 배열 초기값은 행마다 { }로 묶거나 모두 한 줄로 쓰세요.");
        }
        let given = if nested {
            list.len() as f64
        } else {
            (list.len() as f64 / cols.max(1.0)).ceil()
        };
        let rows = if rows != 0.0 && !rows.is_nan() {
            rows
        } else {
            given
        };
        if cols.fract() != 0.0
            || !cols.is_finite()
            || cols < 1.0
            || rows < 1.0
            || rows * cols > self.max_array.get()
            || given > rows
            || rows.is_nan()
        {
            return fail("배열 크기 또는 초기값 개수를 확인하세요.");
        }
        let plain = self.hal() && !self.program.structs.contains_key(&d.ty);
        let zero = if plain {
            self.coerce(Some(&d.ty), Value::Num(0.0))
        } else {
            Value::Num(0.0)
        };
        let owner = self.scope();
        let width = cols as usize;
        let mut cells = Vec::new();
        for i in 0..(rows as usize) {
            let values: Vec<Value> = if nested {
                match list.get(i) {
                    None | Some(Value::Undefined) => Vec::new(),
                    Some(Value::Str(text)) => Self::text_codes(text, false),
                    Some(Value::Init(inner)) => self.array_values(inner)?,
                    Some(other) => vec![other.clone()],
                }
            } else {
                list.iter().skip(i * width).take(width).cloned().collect()
            };
            if values.len() > width {
                return fail("배열 크기 또는 초기값 개수를 확인하세요.");
            }
            let mut row_values = Vec::with_capacity(width);
            for j in 0..width {
                let given = values.get(j).cloned().unwrap_or(Value::Undefined);
                row_values.push(if plain && matches!(given, Value::Undefined) {
                    zero.clone()
                } else {
                    self.initialize(&d.ty, given, None)?
                });
            }
            let row = self.array(row_values, Some(&owner))?;
            for c in row.cells.borrow().iter() {
                c.set_ty(&d.ty);
                if d.constant {
                    c.constant.set(true);
                }
            }
            // A row cannot be assigned as a whole (name[i] = …), only its elements.
            cells.push(new_cell(Value::Array(row), true, Some(&owner)));
        }
        Ok(Value::Array(new_array(cells)))
    }
    /// The value a variable of a type starts with, from what its declaration gives (`owner` None: the current scope).
    pub fn initialize(&self, t: &str, value: Value, owner: Option<&Rc<Scope>>) -> R<Value> {
        let current = self.scope();
        let owner = owner.unwrap_or(&current);
        if self.program.structs.contains_key(t) {
            if let Value::Struct(_) = &value {
                return self.clone_value(&value, Some(owner), 0);
            }
            let result = self.default_value(t, Some(owner), 0)?;
            let (Value::Init(values), Value::Struct(made)) = (&value, &result) else {
                return Ok(result);
            };
            if values.len() == 1 && matches!(&values[0], Value::Num(n) if *n == 0.0) {
                return Ok(result);
            }
            let mut at = 0usize;
            for v in values.iter() {
                let v = match v {
                    Value::Designated(d) => {
                        let Some(key) = &d.key else {
                            return fail("구조체 초기값에는 .필드 = 값 형식을 쓰세요.");
                        };
                        match made.fields.iter().position(|(n, _)| n == key) {
                            Some(i) => at = i,
                            None => return fail(format!("구조체 필드가 없습니다: {key}")),
                        }
                        d.value.clone()
                    }
                    other => other.clone(),
                };
                if at >= made.fields.len() {
                    return fail("구조체 초기값이 너무 많습니다.");
                }
                let (key, field) = &made.fields[at];
                at += 1;
                if made.union {
                    *made.last.borrow_mut() = Some(key.clone());
                }
                let held = field.value.borrow().clone();
                if let Value::Array(array) = held {
                    let list = match &v {
                        Value::Init(inner) => self.array_values(inner)?,
                        Value::Str(text) => Self::text_codes(text, true),
                        other => vec![other.clone()],
                    };
                    if list.len() > array.len() {
                        return fail("구조체 배열 필드 초기값이 너무 많습니다.");
                    }
                    let t = field.ty();
                    for (j, x) in list.into_iter().enumerate() {
                        *array.cells.borrow()[j].value.borrow_mut() = self.coerce(t.as_deref(), x);
                    }
                    continue;
                }
                let next = if field.is_ty("pointer") {
                    self.pointer(v)
                } else {
                    let t = field.ty().unwrap_or_else(|| Rc::from(""));
                    self.initialize(&t, v, Some(owner))?
                };
                *field.value.borrow_mut() = next;
            }
            return Ok(result);
        }
        if matches!(value, Value::Init(_)) {
            return fail("배열 또는 구조체에만 초기값 목록을 사용하세요.");
        }
        let value = match value {
            Value::Undefined | Value::Null => self.default_value(t, Some(owner), 0)?,
            other => other,
        };
        Ok(self.coerce(Some(t), value))
    }
    /// A union keeps one set of bytes for all its members: the member used last is written into the bytes, the one
    /// asked for is read from them (little-endian, a float as its IEEE 754 bits).
    pub fn union_field(&self, u: &StructObj, key: &Rc<str>) -> R<()> {
        let last = u.last.borrow().clone();
        if last.as_ref() == Some(key) {
            return Ok(());
        }
        let cells_of = |name: &str| -> Vec<CellRef> {
            match u.field(name) {
                None => Vec::new(),
                Some(f) => match &*f.value.borrow() {
                    Value::Array(array) => array.cells.borrow().clone(),
                    _ => vec![f.clone()],
                },
            }
        };
        let size_of = |c: &CellRef| self.type_size(c.ty().as_deref().unwrap_or(""));
        let is_float = |c: &CellRef| c.is_ty("float") || c.is_ty("double");
        let mut bytes = match u.bytes.borrow_mut().take() {
            Some(bytes) => bytes,
            None => vec![0.0; self.type_size(&u.ty)? as usize],
        };
        let mut at = 0usize;
        for c in cells_of(last.as_deref().unwrap_or("")) {
            let size = size_of(&c)? as usize;
            let value = c.value.borrow().num().unwrap_or(f64::NAN);
            for (i, b) in number_bytes(value, size, is_float(&c))
                .into_iter()
                .enumerate()
            {
                if bytes.len() <= at + i {
                    bytes.resize(at + i + 1, 0.0);
                }
                bytes[at + i] = b;
            }
            at += size;
        }
        at = 0;
        for c in cells_of(key) {
            let size = size_of(&c)? as usize;
            let from = at.min(bytes.len());
            let number = bytes_number(&bytes[from..], size, is_float(&c));
            *c.value.borrow_mut() = self.coerce(c.ty().as_deref(), Value::Num(number));
            at += size;
        }
        *u.bytes.borrow_mut() = Some(bytes);
        *u.last.borrow_mut() = Some(key.clone());
        Ok(())
    }
    /// The operators of two values (`binary` of the JavaScript runtime).
    pub fn binary(
        &self,
        op: &str,
        a: Value,
        b: Value,
        ta: Option<&str>,
        tb: Option<&str>,
    ) -> R<Value> {
        let additive = op == "+" || op == "-";
        // "text" + 1 in C is a pointer into the literal, not a longer text.
        let a =
            if self.hal() && additive && matches!(a, Value::Str(_)) && matches!(b, Value::Num(_)) {
                self.literal(a)?
            } else {
                a
            };
        if let (Some(x), Some(y)) = (self.memory_address(&a), self.memory_address(&b)) {
            let flag = |on: bool| Ok(Value::Num(f64::from(u8::from(on))));
            match op {
                "-" => {
                    let size = match &a {
                        Value::Pointer(p) => p
                            .array
                            .as_ref()
                            .and_then(|x| x.memory.get())
                            .map_or(1.0, |m| m.1),
                        _ => 1.0,
                    };
                    return Ok(Value::Num((x - y) / size));
                }
                "==" => return flag(x == y),
                "!=" => return flag(x != y),
                "<" => return flag(x < y),
                ">" => return flag(x > y),
                "<=" => return flag(x <= y),
                ">=" => return flag(x >= y),
                _ => {}
            }
        }
        let pointerish = |v: &Value| v.is_pointer() || v.is_array();
        let as_pointer = |v: &Value| match self.pointer(v.clone()) {
            Value::Pointer(p) => p,
            _ => Pointer {
                array: None,
                index: 0.0,
                cell: None,
            },
        };
        let same_array = |p: &Pointer, q: &Pointer| match (&p.array, &q.array) {
            (Some(x), Some(y)) => Rc::ptr_eq(x, y),
            _ => false,
        };
        let same_cell = |p: &Pointer, q: &Pointer| match (&p.cell, &q.cell) {
            (Some(x), Some(y)) => Rc::ptr_eq(x, y),
            (None, None) => true,
            _ => false,
        };
        if op == "-" && pointerish(&a) && pointerish(&b) {
            let (p, q) = (as_pointer(&a), as_pointer(&b));
            if same_array(&p, &q) {
                return Ok(Value::Num(p.index - q.index));
            }
            if p.array.is_none() && q.array.is_none() && same_cell(&p, &q) {
                return Ok(Value::Num(0.0));
            }
            return fail("서로 다른 배열을 가리키는 포인터끼리는 뺄 수 없습니다.");
        }
        if pointerish(&a) && additive {
            let p = as_pointer(&a);
            let Some(array) = &p.array else {
                return fail("포인터 산술에는 배열이 필요합니다.");
            };
            let index = p.index + if op == "+" { 1.0 } else { -1.0 } * integer(&b)?;
            if array.memory.get().is_none() && (index < 0.0 || index > array.len() as f64) {
                return fail("포인터가 배열 범위를 벗어났습니다.");
            }
            return Ok(Value::Pointer(Pointer { index, ..p }));
        }
        if op == "+" && (matches!(a, Value::Str(_)) || matches!(b, Value::Str(_))) {
            return Ok(Value::Str(Rc::from(format!("{}{}", a.text(), b.text()))));
        }
        if self.hal() {
            if let (Some(ta), Value::Num(x), Value::Num(y)) = (ta.filter(|t| !t.is_empty()), &a, &b)
            {
                return crate::cparse::arithmetic(
                    op,
                    *x,
                    *y,
                    ta,
                    tb.filter(|t| !t.is_empty()).unwrap_or("int"),
                )
                .map(Value::Num)
                .map_err(Fault::Error);
            }
        }
        if op == "==" || op == "!=" {
            let (a, b) = (self.pointer(a), self.pointer(b));
            let eq = match (&a, &b) {
                (Value::Pointer(p), Value::Pointer(q)) => {
                    if p.array.is_some() {
                        same_array(p, q) && p.index == q.index
                    } else {
                        match (&p.cell, &q.cell) {
                            (Some(x), Some(y)) => Rc::ptr_eq(x, y),
                            (None, None) => true,
                            _ => false,
                        }
                    }
                }
                _ => a.same(&b),
            };
            return Ok(Value::Num(f64::from(u8::from(if op == "==" {
                eq
            } else {
                !eq
            }))));
        }
        // p < end, p >= buf: pointers into the same array compare by position.
        let (a, b) = if matches!(op, "<" | ">" | "<=" | ">=") && pointerish(&a) && pointerish(&b) {
            let (p, q) = (as_pointer(&a), as_pointer(&b));
            if p.array.is_none() || !same_array(&p, &q) {
                return fail("서로 다른 배열을 가리키는 포인터끼리는 크기를 비교할 수 없습니다.");
            }
            (Value::Num(p.index), Value::Num(q.index))
        } else {
            (a, b)
        };
        let (a, b) = (checked(&a)?, checked(&b)?);
        if (op == "/" || op == "%") && b == 0.0 {
            return fail("0으로 나눌 수 없습니다.");
        }
        let flag = |on: bool| f64::from(u8::from(on));
        let shift = to_int32(b) as u32 & 31;
        let value = match op {
            "+" => a + b,
            "-" => a - b,
            "*" => a * b,
            "/" => a / b,
            "%" => a % b,
            "<" => flag(a < b),
            ">" => flag(a > b),
            "<=" => flag(a <= b),
            ">=" => flag(a >= b),
            "&" => f64::from(to_int32(a) & to_int32(b)),
            "|" => f64::from(to_int32(a) | to_int32(b)),
            "^" => f64::from(to_int32(a) ^ to_int32(b)),
            "<<" => f64::from(to_int32(a).wrapping_shl(shift)),
            ">>" => f64::from(to_int32(a) >> shift),
            _ => f64::NAN,
        };
        if !value.is_finite() {
            return fail("숫자 연산 결과가 유효하지 않습니다.");
        }
        Ok(Value::Num(value))
    }
}
/// The little-endian bytes of a number in an element of `size` bytes (`numberBytes` of hal-stdio.js).
pub fn number_bytes(value: f64, size: usize, float: bool) -> Vec<f64> {
    let raw: [u8; 8] = if float {
        if size == 4 {
            let b = (value as f32).to_le_bytes();
            [b[0], b[1], b[2], b[3], 0, 0, 0, 0]
        } else {
            value.to_le_bytes()
        }
    } else {
        let b = (to_int32(value) as u32).to_le_bytes();
        [b[0], b[1], b[2], b[3], 0, 0, 0, 0]
    };
    (0..size)
        .map(|i| f64::from(raw.get(i).copied().unwrap_or(0)))
        .collect()
}
/// The number an element of `size` bytes holds for these little-endian bytes (`bytesNumber` of hal-stdio.js).
pub fn bytes_number(bytes: &[f64], size: usize, float: bool) -> f64 {
    let mut raw = [0u8; 8];
    for (i, b) in bytes.iter().take(size.min(8)).enumerate() {
        raw[i] = to_int32(*b) as u8;
    }
    if !float {
        return f64::from(u32::from_le_bytes([raw[0], raw[1], raw[2], raw[3]]));
    }
    if size == 4 {
        f64::from(f32::from_le_bytes([raw[0], raw[1], raw[2], raw[3]]))
    } else {
        f64::from_le_bytes(raw)
    }
}
