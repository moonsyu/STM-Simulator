//! Running expressions and statements: `reference`, `evaluate`, `statement`, `invoke`, `checkpoint` and `run` of the
//! JavaScript runtime, in its order. Each was a generator function there; here each is an `async` function, boxed
//! where it calls itself.

use super::abi;
use super::tree::{Decl, Function, Kind, Lit, Loc, Node};
use super::{
    checked, fail, integer, Designated, Device, Fault, Frame, Machine, Pointer, Request, Scope,
    TypeInfo, Value, R,
};
use crate::cparse::{common_type, promote};
use std::cell::{Cell, RefCell};
use std::future::Future;
use std::pin::Pin;
use std::rc::Rc;
use std::task::{Context, Poll};

pub type Run<T> = Pin<Box<dyn Future<Output = R<T>>>>;
const LOOP_ITERATION_US: f64 = 0.1;
const SPIN_LOOPS: f64 = 32.0;
const BUSY_LOOPS: f64 = 4096.0;
const STEP_NS: f64 = 2.0;

/// What a statement leaves for the statements around it.
pub enum Signal {
    Return(Value),
    Break,
    Continue,
}
/// Stops once, for the outside to take the request, and goes on when polled again.
struct Once(bool);
impl Future for Once {
    type Output = ();
    fn poll(mut self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<()> {
        if self.0 {
            Poll::Ready(())
        } else {
            self.0 = true;
            Poll::Pending
        }
    }
}
pub async fn stop(m: &Machine, request: Request) {
    *m.request.borrow_mut() = Some(request);
    Once(false).await;
}
/// The scope of a block: ended when the block is left, however it is left.
struct ScopeGuard(Rc<Machine>);
impl Drop for ScopeGuard {
    fn drop(&mut self) {
        self.0.pop_scope();
    }
}
struct LoopGuard(Rc<Machine>);
impl Drop for LoopGuard {
    fn drop(&mut self) {
        self.0.pop_scope();
        self.0.loop_depth.set(self.0.loop_depth.get() - 1.0);
    }
}
/// A call of a function: its frame, its scopes and the depth are given back when it is left.
struct CallGuard {
    m: Rc<Machine>,
    previous: Rc<super::ScopeList>,
}
impl Drop for CallGuard {
    fn drop(&mut self) {
        self.m.frames.borrow_mut().pop();
        self.m.pop_scope();
        *self.m.scopes.borrow_mut() = self.previous.clone();
        self.m.depth.set(self.m.depth.get() - 1.0);
    }
}
fn num(n: f64) -> Value {
    Value::Num(n)
}
fn flag(on: bool) -> Value {
    Value::Num(f64::from(u8::from(on)))
}
fn scalar(t: &str) -> TypeInfo {
    TypeInfo {
        ty: Rc::from(t),
        ..TypeInfo::default()
    }
}
const MATH: [&str; 26] = [
    "sin", "cos", "tan", "asin", "acos", "atan", "atan2", "sinh", "cosh", "tanh", "sqrt", "cbrt",
    "floor", "ceil", "round", "trunc", "pow", "log", "log10", "log2", "exp", "hypot", "fabs",
    "fmin", "fmax", "fmod",
];
/// `^[A-Z][A-Z0-9_]*$`: the name of a peripheral (GPIOA, TIM2, R_SYSTEM).
fn peripheral_name(text: &str) -> bool {
    let mut chars = text.chars();
    chars.next().is_some_and(|c| c.is_ascii_uppercase())
        && chars.all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
}
/// `interval(value, min)`: a time in milliseconds within its range.
pub fn interval(value: &Value, min: f64) -> R<f64> {
    let v = checked(value)?;
    if v < min || v > 3_600_000.0 {
        return fail(format!(
            "시간 범위: {}~3600000 ms",
            crate::jsval::js_number(min)
        ));
    }
    Ok(v)
}

impl Machine {
    /// The declared type of an expression: declared types only (sizeof must not run calls, increment indices or
    /// dereference a pointer to find it).
    pub fn expression_type(&self, n: Option<&Rc<Node>>) -> R<TypeInfo> {
        let Some(n) = n else {
            return Ok(scalar("int"));
        };
        let of = |x: &Option<Rc<Node>>| self.expression_type(x.as_ref());
        match n.kind {
            Kind::SizeofType | Kind::SizeofExpr => Ok(scalar("size_t")),
            Kind::Literal => Ok(match &n.lit {
                Lit::Str(text) => TypeInfo {
                    ty: Rc::from("char"),
                    array: true,
                    length: text.encode_utf16().count() as f64 + 1.0,
                    ..TypeInfo::default()
                },
                _ => scalar(
                    n.numeric_type
                        .as_deref()
                        .filter(|t| !t.is_empty())
                        .unwrap_or("int"),
                ),
            }),
            Kind::Cast => Ok(TypeInfo {
                ty: n.name.clone(),
                pointer: n.pointer,
                ..TypeInfo::default()
            }),
            Kind::Name => {
                if let Some(f) = self.program.functions.get(&n.name) {
                    return Ok(TypeInfo {
                        ty: f.ty.clone(),
                        pointer: f.pointer,
                        ..TypeInfo::default()
                    });
                }
                let c = self.cell(&n.name)?;
                let value = c.value.borrow().clone();
                let pointee = || c.pointee.borrow().clone().filter(|t| !t.is_empty());
                if let (true, Value::Array(array)) = (c.is_ty("pointer"), &value) {
                    // An array of pointers (const char *names[]): its size is 4 per element, an element is a pointer.
                    return Ok(TypeInfo {
                        ty: pointee().unwrap_or_else(|| Rc::from("int")),
                        pointer: true,
                        pointer_elements: true,
                        length: array.len() as f64,
                        ..TypeInfo::default()
                    });
                }
                if let (true, Value::Array(array)) = (c.cols.get() != 0.0, &value) {
                    // type name[rows][cols]: the whole is rows × cols elements, name[i] is a row of cols.
                    return Ok(TypeInfo {
                        ty: c.ty().unwrap_or_else(|| Rc::from("")),
                        array: true,
                        length: array.len() as f64 * c.cols.get(),
                        row_length: c.cols.get(),
                        ..TypeInfo::default()
                    });
                }
                if c.is_ty("pointer") {
                    let pointed = match &value {
                        Value::Pointer(p) => p
                            .array
                            .as_ref()
                            .and_then(|a| a.at(0))
                            .and_then(|cell| cell.ty())
                            .filter(|t| !t.is_empty())
                            .or_else(|| {
                                p.cell
                                    .as_ref()
                                    .and_then(|cell| cell.ty())
                                    .filter(|t| !t.is_empty())
                            }),
                        _ => None,
                    };
                    return Ok(TypeInfo {
                        ty: pointee().or(pointed).unwrap_or_else(|| Rc::from("int")),
                        pointer: true,
                        ..TypeInfo::default()
                    });
                }
                let ty = c
                    .ty()
                    .filter(|t| !t.is_empty())
                    .unwrap_or_else(|| match &value {
                        Value::Struct(s) => s.ty.clone(),
                        Value::Num(v) if v.fract() != 0.0 || !v.is_finite() => Rc::from("double"),
                        Value::Num(v) if *v > 2_147_483_647.0 => Rc::from("uint32_t"),
                        _ => Rc::from("int"),
                    });
                Ok(match &value {
                    Value::Array(array) => TypeInfo {
                        ty,
                        array: true,
                        length: array.len() as f64,
                        ..TypeInfo::default()
                    },
                    _ => TypeInfo {
                        ty,
                        ..TypeInfo::default()
                    },
                })
            }
            Kind::Index => {
                let object = of(&n.a)?;
                Ok(if object.row_length != 0.0 {
                    TypeInfo {
                        ty: object.ty,
                        array: true,
                        length: object.row_length,
                        ..TypeInfo::default()
                    }
                } else if object.pointer_elements {
                    TypeInfo {
                        ty: object.ty,
                        pointer: true,
                        ..TypeInfo::default()
                    }
                } else {
                    scalar(&object.ty)
                })
            }
            Kind::Sequence => self.expression_type(n.list.last()),
            Kind::Member => {
                let object = of(&n.a)?;
                let field = self
                    .program
                    .structs
                    .get(&object.ty)
                    .and_then(|fields| fields.iter().find(|f| f.name == n.name).cloned());
                let Some(field) = field else {
                    return fail(format!("구조체 필드가 없습니다: {}", n.name));
                };
                Ok(TypeInfo {
                    ty: field.ty.clone(),
                    pointer: field.pointer,
                    array: field.array,
                    length: if field.array { field.count } else { 0.0 },
                    ..TypeInfo::default()
                })
            }
            Kind::Unary => {
                let a = of(&n.a)?;
                Ok(match &*n.op {
                    "&" => TypeInfo {
                        ty: a.ty,
                        pointer: true,
                        ..TypeInfo::default()
                    },
                    "*" => scalar(&a.ty),
                    "++" | "--" => a,
                    "!" => scalar("int"),
                    _ => scalar(promote(&a.ty)),
                })
            }
            Kind::Postfix | Kind::Assign => of(&n.a),
            Kind::Conditional => {
                let (a, b) = (of(&n.b)?, of(&n.c)?);
                Ok(if a.pointer || a.array {
                    TypeInfo {
                        ty: a.ty,
                        pointer: true,
                        ..TypeInfo::default()
                    }
                } else if b.pointer || b.array {
                    TypeInfo {
                        ty: b.ty,
                        pointer: true,
                        ..TypeInfo::default()
                    }
                } else {
                    scalar(common_type(&a.ty, &b.ty))
                })
            }
            Kind::Binary => {
                if matches!(&*n.op, "==" | "!=" | "<" | ">" | "<=" | ">=" | "&&" | "||") {
                    return Ok(scalar("int"));
                }
                let (a, b) = (of(&n.a)?, of(&n.b)?);
                if a.pointer || a.array {
                    return Ok(if b.pointer || b.array {
                        scalar("int")
                    } else {
                        TypeInfo {
                            ty: a.ty,
                            pointer: true,
                            ..TypeInfo::default()
                        }
                    });
                }
                Ok(scalar(if &*n.op == "<<" || &*n.op == ">>" {
                    promote(&a.ty)
                } else {
                    common_type(&a.ty, &b.ty)
                }))
            }
            Kind::Call if n.a.as_ref().is_some_and(|c| c.kind == Kind::Name) => {
                let name = n.a.as_ref().map_or("", |c| &*c.name);
                if let Some(f) = self.program.functions.get(name) {
                    return Ok(TypeInfo {
                        ty: f.ty.clone(),
                        pointer: f.pointer,
                        ..TypeInfo::default()
                    });
                }
                // <stdlib.h> / <string.h>: what the text functions return; <math.h>: double, float for the f forms.
                Ok(match name {
                    "atof" | "strtod" => scalar("double"),
                    "strtof" => scalar("float"),
                    "strtoul" => scalar("uint32_t"),
                    "strchr" | "strrchr" | "strstr" => TypeInfo {
                        ty: Rc::from("char"),
                        pointer: true,
                        ..TypeInfo::default()
                    },
                    _ if MATH.contains(&name) => scalar("double"),
                    _ if name
                        .strip_suffix('f')
                        .is_some_and(|base| MATH.contains(&base)) =>
                    {
                        scalar("float")
                    }
                    "HAL_GetTick"
                    | "HAL_ADC_GetValue"
                    | "HAL_RCC_GetHCLKFreq"
                    | "HAL_RCC_GetPCLK1Freq"
                    | "HAL_RCC_GetPCLK2Freq"
                    | "HAL_RCC_GetSysClockFreq"
                    | "__HAL_TIM_GET_COUNTER"
                    | "__HAL_TIM_GET_COMPARE" => scalar("uint32_t"),
                    _ => scalar("int"),
                })
            }
            _ => Ok(scalar("int")),
        }
    }
    fn expression_type_name(&self, n: &Option<Rc<Node>>) -> R<Option<Rc<str>>> {
        if !self.hal() {
            return Ok(None);
        }
        Ok(Some(self.expression_type(n.as_ref())?.ty))
    }
    fn text_array(&self, text: &str) -> R<Value> {
        let mut codes: Vec<Value> = super::char_codes(text)
            .into_iter()
            .map(Value::Num)
            .collect();
        codes.push(num(0.0));
        let globals = self.global_scope();
        Ok(Value::Array(self.array(codes, Some(&globals))?))
    }
}

fn node(n: &Option<Rc<Node>>) -> R<&Rc<Node>> {
    match n {
        Some(n) => Ok(n),
        None => fail("표현식을 실행할 수 없습니다."),
    }
}
pub fn invoke_value(m: &Rc<Machine>, value: Value, args: Vec<Value>) -> Run<Value> {
    let m = m.clone();
    Box::pin(async move {
        if matches!(&value, Value::Num(n) if *n == 0.0) {
            return fail("NULL 함수 포인터를 호출했습니다.");
        }
        match &value {
            Value::Func(name) if m.program.functions.contains_key(name) => {
                invoke(&m, name.clone(), args).await
            }
            _ => fail("함수가 아닌 값을 호출했습니다."),
        }
    })
}
pub fn reference(m: &Rc<Machine>, n: &Rc<Node>) -> Run<super::CellRef> {
    let (m, n) = (m.clone(), n.clone());
    Box::pin(async move {
        m.budget()?;
        match n.kind {
            Kind::Name => m.cell(&n.name),
            Kind::Unary if &*n.op == "*" => {
                let p = evaluate(&m, node(&n.a)?).await?;
                m.pointer_cell(p, &num(0.0))
            }
            Kind::Index => {
                let object = evaluate(&m, node(&n.a)?).await?;
                let index = evaluate(&m, node(&n.b)?).await?;
                m.pointer_cell(object, &index)
            }
            Kind::Member => {
                let mut object = evaluate(&m, node(&n.a)?).await?;
                // GPIOA->ODR, TIM2->CNT: a peripheral is a name here, with no registers behind it. The adapter may
                // stand in for one read-only register (an FSP program's R_SYSTEM->RSTSR1 reset cause).
                if let (true, true, Value::Str(name)) = (n.pointer, m.hal(), &object) {
                    if peripheral_name(name) {
                        if m.has_register.get() {
                            if let Some(cell) = abi::host_register(&m, name, &n.name)? {
                                return Ok(cell);
                            }
                        }
                        return fail(if m.program.fsp {
                            format!("레지스터 직접 접근은 ARM GCC 실행에서만 됩니다({name}->{}). FSP API(R_IOPORT_PinWrite 등)를 쓰거나 시뮬레이터 실행 방식을 ARM GCC 빌드로 바꾸세요.", n.name)
                        } else {
                            format!("레지스터 직접 접근({name}->{})은 내장 해석기에서 지원하지 않습니다. HAL 함수를 쓰거나 ARM GCC 빌드로 실행하세요.", n.name)
                        });
                    }
                }
                if n.pointer {
                    let cell = m.pointer_cell(object, &num(0.0))?;
                    object = m.get(&cell)?;
                }
                let Value::Struct(s) = &object else {
                    return fail(format!("구조체 필드가 없습니다: {}", n.name));
                };
                let Some(field) = s.field(&n.name) else {
                    return fail(format!("구조체 필드가 없습니다: {}", n.name));
                };
                if s.union {
                    m.union_field(s, &n.name)?;
                }
                Ok(field)
            }
            _ => fail("대입할 수 없는 값입니다."),
        }
    })
}
pub fn evaluate(m: &Rc<Machine>, n: &Rc<Node>) -> Run<Value> {
    let (m, n) = (m.clone(), n.clone());
    Box::pin(async move {
        m.budget()?;
        match n.kind {
            Kind::Literal => Ok(match &n.lit {
                Lit::Num(v) => num(*v),
                Lit::Str(text) => Value::Str(text.clone()),
                Lit::None => Value::Undefined,
            }),
            // An enum type has the size ARM GCC gives it; a struct member of one is laid out so.
            Kind::SizeofType => Ok(num(if n.pointer {
                4.0
            } else {
                match n.enum_size {
                    Some(size) => size,
                    None => m.type_size(&n.name)?,
                }
            })),
            Kind::SizeofExpr => {
                let t = m.expression_type(n.a.as_ref())?;
                Ok(num(if t.pointer_elements {
                    4.0 * t.length
                } else if t.pointer {
                    4.0
                } else {
                    m.type_size(&t.ty)? * if t.array { t.length } else { 1.0 }
                }))
            }
            Kind::Name => {
                if m.program.functions.contains_key(&n.name) {
                    return Ok(Value::Func(n.name.clone()));
                }
                let cell = m.cell(&n.name)?;
                // Reading a volatile variable, or one an interrupt has written, counts as polling.
                if cell.volatile.get() || cell.written_async.get() {
                    m.polls.set(m.polls.get() + 1.0);
                }
                m.get(&cell)
            }
            Kind::List => {
                let mut values = Vec::with_capacity(n.list.len());
                for v in &n.list {
                    if v.kind == Kind::Designated {
                        let index = match &v.b {
                            Some(index) => Some(integer(&evaluate(&m, index).await?)?),
                            None => None,
                        };
                        let value = evaluate(&m, node(&v.a)?).await?;
                        values.push(Value::Designated(Rc::new(Designated {
                            key: Some(v.name.clone()).filter(|k| !k.is_empty()),
                            index,
                            value,
                        })));
                    } else {
                        values.push(evaluate(&m, v).await?);
                    }
                }
                Ok(Value::Init(Rc::new(values)))
            }
            Kind::Construct => {
                let mut args = Vec::with_capacity(n.list.len());
                for v in &n.list {
                    args.push(evaluate(&m, v).await?);
                }
                if &*n.name != "LiquidCrystal" {
                    return fail("지원하지 않는 생성자입니다.");
                }
                Ok(Value::Device(Rc::new(Device {
                    name: n.name.clone(),
                    args,
                    face: Cell::new(0),
                })))
            }
            Kind::Cast => {
                let value = evaluate(&m, node(&n.a)?).await?;
                let to = &*n.name;
                if n.pointer {
                    // (type *) 0x08000000: an address has no memory behind it here, unless the adapter stands in for
                    // that memory (an FSP program reading the RA data flash through a pointer).
                    if let (Value::Num(address), true) = (&value, m.has_memory.get()) {
                        if *address != 0.0 {
                            if let Some(memory) = abi::host_memory(&m, *address, to)? {
                                return Ok(memory);
                            }
                        }
                    }
                    if m.memory_address(&value).is_some() {
                        return m.retype(value, Some(to));
                    }
                    if let Value::Str(text) = &value {
                        let array = m.text_array(text)?;
                        return Ok(m.pointer(array));
                    }
                    return Ok(m.pointer(value));
                }
                // (uint32_t) p of a pointer into such memory: its address.
                if let (Some(address), true) = (m.memory_address(&value), to != "String") {
                    return Ok(if to == "bool" {
                        num(1.0)
                    } else {
                        m.coerce(Some(to), num(address))
                    });
                }
                if m.hal() && matches!(value, Value::Array(_) | Value::Pointer(_) | Value::Func(_))
                {
                    return Ok(m.pointer(value));
                }
                Ok(match to {
                    "String" => Value::Str(Rc::from(value.text())),
                    "bool" => flag(value.truthy()),
                    _ if m.hal() => m.coerce(Some(to), num(checked(&value)?)),
                    "float" | "double" => num(checked(&value)?),
                    _ => num(integer(&value)?),
                })
            }
            Kind::Index | Kind::Member => {
                let cell = reference(&m, &n).await?;
                m.get(&cell)
            }
            Kind::Unary => {
                let a = node(&n.a)?;
                let op = &*n.op;
                if op == "&" && a.kind == Kind::Name && m.program.functions.contains_key(&a.name) {
                    return Ok(Value::Func(a.name.clone()));
                }
                // &p[i] is p + i: a pointer that does not start at element 0 (p = buf + 4) keeps its position.
                if op == "&" {
                    if a.kind == Kind::Index {
                        let base = m.pointer(evaluate(&m, node(&a.a)?).await?);
                        let i = integer(&evaluate(&m, node(&a.b)?).await?)?;
                        let (array, from) = match base {
                            Value::Pointer(p) if p.array.is_some() => (p.array, p.index),
                            _ => (None, 0.0),
                        };
                        return Ok(Value::Pointer(Pointer {
                            array,
                            index: from + i,
                            cell: None,
                        }));
                    }
                    let cell = reference(&m, a).await?;
                    return Ok(Value::Pointer(Pointer {
                        array: None,
                        index: 0.0,
                        cell: Some(cell),
                    }));
                }
                if op == "*" {
                    let p = evaluate(&m, a).await?;
                    let cell = m.pointer_cell(p, &num(0.0))?;
                    return m.get(&cell);
                }
                if op == "++" || op == "--" {
                    let cell = reference(&m, a).await?;
                    let next = m.binary(
                        if op == "++" { "+" } else { "-" },
                        m.get(&cell)?,
                        num(1.0),
                        None,
                        None,
                    )?;
                    return m.set(&cell, next);
                }
                let v = evaluate(&m, a).await?;
                let value = match op {
                    "!" => flag(!v.truthy()),
                    "~" => num(f64::from(!crate::cparse::to_int32(integer(&v)?))),
                    "-" => num(-checked(&v)?),
                    _ => num(checked(&v)?),
                };
                if m.hal() {
                    let t = m.expression_type(Some(&n))?.ty;
                    return Ok(m.coerce(Some(&t), value));
                }
                Ok(value)
            }
            Kind::Postfix => {
                let cell = reference(&m, node(&n.a)?).await?;
                let old = m.get(&cell)?;
                let next = m.binary(
                    if &*n.op == "++" { "+" } else { "-" },
                    old.clone(),
                    num(1.0),
                    None,
                    None,
                )?;
                m.set(&cell, next)?;
                Ok(old)
            }
            Kind::Assign => {
                let cell = reference(&m, node(&n.a)?).await?;
                let mut value = evaluate(&m, node(&n.b)?).await?;
                if &*n.op == "=" {
                    if cell.is_ty("pointer") {
                        let pointee = cell.pointee.borrow().clone();
                        value = m.retype(value, pointee.as_deref())?;
                    }
                    return m.set(&cell, value);
                }
                let tb = m.expression_type_name(&n.b)?;
                let ta = cell.ty();
                let op = &n.op[..n.op.len() - 1];
                let result = m.binary(op, m.get(&cell)?, value, ta.as_deref(), tb.as_deref())?;
                m.set(&cell, result)
            }
            Kind::Sequence => {
                let mut value = Value::Undefined;
                for e in &n.list {
                    value = evaluate(&m, e).await?;
                }
                Ok(value)
            }
            Kind::Conditional => {
                let test = evaluate(&m, node(&n.a)?).await?;
                let value = evaluate(&m, node(if test.truthy() { &n.b } else { &n.c })?).await?;
                if m.hal() {
                    let t = m.expression_type(Some(&n))?.ty;
                    return Ok(m.coerce(Some(&t), value));
                }
                Ok(value)
            }
            Kind::Binary => {
                let a = evaluate(&m, node(&n.a)?).await?;
                let op = &*n.op;
                if op == "&&" {
                    return Ok(if a.truthy() {
                        flag(evaluate(&m, node(&n.b)?).await?.truthy())
                    } else {
                        num(0.0)
                    });
                }
                if op == "||" {
                    return Ok(if a.truthy() {
                        num(1.0)
                    } else {
                        flag(evaluate(&m, node(&n.b)?).await?.truthy())
                    });
                }
                let b = evaluate(&m, node(&n.b)?).await?;
                let (ta, tb) = (m.expression_type_name(&n.a)?, m.expression_type_name(&n.b)?);
                m.binary(op, a, b, ta.as_deref(), tb.as_deref())
            }
            Kind::Call => call(&m, &n).await,
            _ => fail("표현식을 실행할 수 없습니다."),
        }
    })
}
async fn call(m: &Rc<Machine>, n: &Rc<Node>) -> R<Value> {
    let callee = node(&n.a)?;
    if m.hal() && callee.kind == Kind::Name && &*callee.name == "__HAL_LINKDMA" {
        return link_dma(m, &n.list).await;
    }
    let mut args = Vec::with_capacity(n.list.len());
    for a in &n.list {
        args.push(evaluate(m, a).await?);
    }
    if callee.kind == Kind::Name {
        let name = &callee.name;
        let fsp = m.fsp.borrow().clone();
        if let Some(fsp) = fsp {
            // An FSP project: its drivers are on this side.
            if let Some(run) = fsp.start(m, name, &args)? {
                return run.await;
            }
        } else if m.has_invoke.get() {
            match abi::host_invoke(m, name, &args)? {
                abi::Invoked::No => {}
                abi::Invoked::Done(value) => return Ok(value),
                abi::Invoked::Waiting => {
                    stop(m, Request::HostPending).await;
                    return abi::host_result(m);
                }
            }
        }
        if m.program.functions.contains_key(name) {
            return invoke(m, name.clone(), args).await;
        }
        // A variable that holds a function (a function pointer). Any other variable of that name leaves the call
        // to the built-in functions below (a sketch may name a variable like one of them).
        let mut empty = false;
        let held = {
            let scopes = m.scopes.borrow().clone();
            let found = scopes
                .borrow()
                .iter()
                .rev()
                .find_map(|scope| scope.find(name));
            match found {
                Some(cell) => Some(m.get(&cell)?),
                None => None,
            }
        };
        if let Some(held) = held {
            if matches!(held, Value::Func(_)) {
                return invoke_value(m, held, args).await;
            }
            empty = matches!(held, Value::Num(v) if v == 0.0);
        }
        if empty {
            return abi::host_call(m, name, &args, true);
        }
        if &**name == "delay" {
            if m.in_callback() {
                return fail("콜백에서는 delay()를 사용할 수 없습니다.");
            }
            let ms = interval(args.first().unwrap_or(&Value::Undefined), 0.0)?;
            if args.len() != 1 {
                return fail("delay(ms) 인수 하나가 필요합니다.");
            }
            stop(m, Request::Wait(ms.max(0.001))).await;
            return Ok(num(0.0));
        }
        return abi::host_call(m, name, &args, false);
    }
    if callee.kind == Kind::Member && !callee.pointer {
        let object = evaluate(m, node(&callee.a)?).await?;
        match &object {
            Value::Library(library) => {
                return abi::host_call(m, &format!("{library}.{}", callee.name), &args, false);
            }
            Value::Device(_) => return abi::host_device_call(m, &object, &callee.name, &args),
            _ => {}
        }
    }
    // table[i](…), item.handler(…), p->handler(…), (*fn)(…): the value is a function.
    if m.hal() {
        let target = if callee.kind == Kind::Unary && &*callee.op == "*" {
            node(&callee.a)?
        } else {
            callee
        };
        let value = evaluate(m, target).await?;
        return invoke_value(m, value, args).await;
    }
    fail("지원하지 않는 함수 호출입니다.")
}
/// `__HAL_LINKDMA(handle, field, dma)`: `(handle)->field = &dma; dma.Parent = handle`.
async fn link_dma(m: &Rc<Machine>, args: &[Rc<Node>]) -> R<Value> {
    let [h, field, dma] = args else {
        return fail("__HAL_LINKDMA(핸들, 필드, DMA 핸들) 형식을 확인하세요.");
    };
    let member = |key: &str| Node::made(Kind::Member, key, Some(h.clone()), None, true);
    let target = match field.kind {
        Kind::Name => Some(member(&field.name)),
        Kind::Index if field.a.as_ref().is_some_and(|o| o.kind == Kind::Name) => {
            let key = field.a.as_ref().map_or("", |o| &*o.name);
            Some(Node::made(
                Kind::Index,
                "",
                Some(member(key)),
                field.b.clone(),
                false,
            ))
        }
        _ => None,
    };
    let Some(target) = target else {
        return fail("__HAL_LINKDMA의 두 번째 인수는 핸들 필드 이름입니다.");
    };
    let cell = reference(m, &target).await?;
    let dma_cell = reference(m, dma).await?;
    let value = m.get(&dma_cell)?;
    let Some(handle) = (match &value {
        Value::Struct(s) if &*s.ty == "DMA_HandleTypeDef" => Some(s.clone()),
        _ => None,
    }) else {
        return fail("__HAL_LINKDMA: DMA_HandleTypeDef 변수가 필요합니다.");
    };
    m.set(
        &cell,
        Value::Pointer(Pointer {
            array: None,
            index: 0.0,
            cell: Some(dma_cell),
        }),
    )?;
    if let Some(parent) = handle.field("Parent") {
        let owner = evaluate(m, h).await?;
        *parent.value.borrow_mut() = owner;
    }
    Ok(num(0.0))
}
async fn declare(m: &Rc<Machine>, d: &Rc<Decl>) -> R<()> {
    if d.external {
        return Ok(());
    }
    let key = Rc::as_ptr(d);
    if d.storage {
        let kept = m.static_cells.borrow().get(&key).cloned();
        if let Some(cell) = kept {
            m.scope().put(&d.name, cell);
            return Ok(());
        }
    }
    let mut value = match &d.value {
        Some(v) => evaluate(m, v).await?,
        None => Value::Undefined,
    };
    let is_struct = m.program.structs.contains_key(&d.ty);
    if d.array && d.size2.is_some() {
        let cols = integer(&evaluate(m, node(&d.size2)?).await?)?;
        let rows = match &d.size {
            Some(size) => integer(&evaluate(m, size).await?)?,
            None => 0.0,
        };
        value = m.matrix(d, &value, cols, rows)?;
    } else if d.array {
        let values = match &value {
            Value::Init(list) => m.array_values(list)?,
            Value::Str(text) => {
                let mut codes: Vec<Value> = super::char_codes(text)
                    .into_iter()
                    .map(Value::Num)
                    .collect();
                codes.push(num(0.0));
                codes
            }
            _ => Vec::new(),
        };
        let length = match &d.size {
            Some(size) => integer(&evaluate(m, size).await?)?,
            None => values.len() as f64,
        };
        if length < 1.0 || length > m.max_array.get() || values.len() as f64 > length {
            return fail("배열 크기 또는 초기값 개수를 확인하세요.");
        }
        let plain = m.hal() && !is_struct;
        let zero = if plain {
            m.coerce(Some(&d.ty), num(0.0))
        } else {
            num(0.0)
        };
        let mut made = Vec::with_capacity(length as usize);
        for i in 0..(length as usize) {
            let given = values.get(i).cloned().unwrap_or(Value::Undefined);
            made.push(if plain && matches!(given, Value::Undefined) {
                zero.clone()
            } else {
                m.initialize(&d.ty, given, None)?
            });
        }
        let scope = m.scope();
        let array = m.array(made, Some(&scope))?;
        if d.constant {
            for c in array.cells.borrow().iter() {
                c.constant.set(true);
            }
        }
        value = Value::Array(array);
    } else if d.pointer {
        if let Value::Str(text) = &value {
            value = m.text_array(text)?;
        }
        let start = match value {
            Value::Undefined | Value::Null => num(0.0),
            other => other,
        };
        value = m.retype(m.pointer(start), Some(&d.ty))?;
        if !matches!(&value, Value::Num(v) if *v == 0.0) && !value.is_pointer() {
            return fail("포인터 초기값을 확인하세요.");
        }
    } else if &*d.ty != "LiquidCrystal" {
        value = m.initialize(&d.ty, value, None)?;
    }
    let mut cols = 0.0;
    if let (true, Value::Array(array)) = (d.array, &value) {
        for c in array.cells.borrow().iter() {
            c.set_ty(&d.ty);
        }
        if d.size2.is_some() {
            cols = match array.at(0).map(|row| row.value.borrow().clone()) {
                Some(Value::Array(row)) => row.len() as f64,
                _ => 0.0,
            };
            array.cols.set(cols);
        }
    }
    // const char *p: what it points at is const; the pointer itself can move (p++).
    let cell = m.declare_cell(&d.name, &value, d.constant && !(d.pointer && !d.array))?;
    let pointer_type: Rc<str> = Rc::from("pointer");
    cell.set_ty(if d.pointer { &pointer_type } else { &d.ty });
    if d.volatile {
        cell.volatile.set(true);
    }
    if d.size2.is_some() {
        cell.cols.set(cols);
    }
    if d.pointer {
        *cell.pointee.borrow_mut() = Some(d.ty.clone());
    }
    if d.storage {
        let globals = m.global_scope();
        *cell.owner.borrow_mut() = Some(Rc::downgrade(&globals));
        m.static_cells.borrow_mut().insert(key, cell.clone());
        if d.array {
            if let Value::Array(array) = &*cell.value.borrow() {
                for c in array.cells.borrow().iter() {
                    *c.owner.borrow_mut() = Some(Rc::downgrade(&globals));
                }
            }
        }
    }
    Ok(())
}
pub fn statement(m: &Rc<Machine>, s: &Rc<Node>) -> Run<Option<Signal>> {
    let (m, s) = (m.clone(), s.clone());
    Box::pin(async move {
        m.budget()?;
        if s.kind != Kind::Block && s.kind != Kind::Empty {
            checkpoint(&m, s.loc.as_ref()).await?;
        }
        match s.kind {
            Kind::Declare => {
                for d in &s.declarations {
                    declare(&m, d).await?;
                }
                Ok(None)
            }
            Kind::Block => {
                m.push_scope();
                let _scope = ScopeGuard(m.clone());
                statements(&m, &s.list).await
            }
            Kind::Expression => {
                evaluate(&m, node(&s.a)?).await?;
                Ok(None)
            }
            Kind::If => {
                let branch = if evaluate(&m, node(&s.a)?).await?.truthy() {
                    &s.b
                } else {
                    &s.c
                };
                match branch {
                    Some(branch) => statement(&m, branch).await,
                    None => Ok(None),
                }
            }
            Kind::Switch => {
                let target = evaluate(&m, node(&s.a)?).await?;
                let (mut matched, mut default_index) = (false, None);
                m.push_scope();
                let _scope = ScopeGuard(m.clone());
                for (i, c) in s.cases.iter().enumerate() {
                    if !matched {
                        let Some(test) = &c.test else {
                            default_index = Some(i);
                            continue;
                        };
                        let value = evaluate(&m, test).await?;
                        if m.binary("==", target.clone(), value, None, None)?.truthy() {
                            matched = true;
                        }
                    }
                    if matched {
                        match statements(&m, &c.body).await? {
                            Some(Signal::Break) => return Ok(None),
                            Some(signal) => return Ok(Some(signal)),
                            None => {}
                        }
                    }
                }
                if let (false, Some(from)) = (matched, default_index) {
                    for c in &s.cases[from..] {
                        match statements(&m, &c.body).await? {
                            Some(Signal::Break) => return Ok(None),
                            Some(signal) => return Ok(Some(signal)),
                            None => {}
                        }
                    }
                }
                Ok(None)
            }
            Kind::While | Kind::For | Kind::Do => run_loop(&m, &s).await,
            Kind::Return => Ok(Some(Signal::Return(match &s.a {
                Some(value) => evaluate(&m, value).await?,
                None => num(0.0),
            }))),
            Kind::Break => Ok(Some(Signal::Break)),
            Kind::Continue => Ok(Some(Signal::Continue)),
            _ => Ok(None),
        }
    })
}
async fn run_loop(m: &Rc<Machine>, s: &Rc<Node>) -> R<Option<Signal>> {
    m.loop_depth.set(m.loop_depth.get() + 1.0);
    m.push_scope();
    let _guard = LoopGuard(m.clone());
    // A for loop keeps its init in `b`, a while / do loop has none.
    if let (Kind::For, Some(init)) = (s.kind, &s.b) {
        statement(m, init).await?;
    }
    let update = if s.kind == Kind::For {
        s.c.as_ref()
    } else {
        None
    };
    let body = node(&s.body)?;
    let always = s.a.as_ref().is_some_and(|t| match (&t.kind, &t.lit) {
        (Kind::Literal, Lit::Num(v)) => *v != 0.0 && !v.is_nan(),
        (Kind::Literal, Lit::Str(text)) => !text.is_empty(),
        _ => false,
    });
    let (mut first, mut spin) = (true, 0.0);
    let (mut mark, mut polls) = (m.micro_time.get(), m.polls.get());
    loop {
        if !(s.kind == Kind::Do && first) && !evaluate(m, node(&s.a)?).await?.truthy() {
            break;
        }
        if !first {
            checkpoint(m, s.loc.as_ref()).await?;
        }
        first = false;
        match statement(m, body).await? {
            Some(Signal::Return(value)) => return Ok(Some(Signal::Return(value))),
            Some(Signal::Break) => break,
            _ => {}
        }
        if let Some(update) = update {
            evaluate(m, update).await?;
        }
        // FSP programs (hal_entry and the functions it calls, at any depth), with the time an iteration takes on the
        // board in mind: a loop whose iteration waited costs nothing more and starts a new step budget; a computing
        // loop costs its steps at STEP_NS each; a loop that polls what can change by itself (a volatile variable, one
        // an interrupt wrote, a pin or a status read) lets 0.1 ms pass an iteration after SPIN_LOOPS rounds, so
        // callbacks and inputs come; a loop that does neither for BUSY_LOOPS rounds is a busy wait and is treated like
        // a polling one.
        if m.program.fsp && !m.in_callback() {
            let waited = m.micro_time.get() > mark;
            let polled = m.polls.get() > polls;
            if always && update.is_none() && s.empty_body {
                m.steps.set(0.0);
                m.idle_main.set(true);
                stop(m, Request::Wait(f64::INFINITY)).await;
            } else if waited {
                spin = 0.0;
                m.steps.set(0.0);
            } else {
                spin += 1.0;
                // A counting loop ends by itself, so it only costs its steps however many rounds it has.
                if spin >= if polled { SPIN_LOOPS } else { BUSY_LOOPS } && (polled || !s.counting) {
                    m.steps.set(0.0);
                    stop(m, Request::Wait(0.1)).await;
                } else if m.steps.get() > 15000.0 {
                    let ms = m.steps.get() * STEP_NS / 1e6;
                    m.steps.set(0.0);
                    stop(m, Request::Wait(ms)).await;
                }
            }
            mark = m.micro_time.get();
            polls = m.polls.get();
        } else if m.hal()
            && !m.in_callback()
            && m.depth.get() == 1.0
            && (!m.precise_timing.get() || m.loop_depth.get() == 1.0)
        {
            m.steps.set(0.0);
            let idle = m.loop_depth.get() == 1.0 && s.kind == Kind::While && always && s.empty_body;
            m.idle_main.set(idle);
            stop(m, Request::Wait(if idle { f64::INFINITY } else { 0.1 })).await;
        } else if m.hal() && m.in_isr() && m.atomic.get() == 0.0 {
            // Inside an ISR a loop iteration costs CPU time, so a long loop can be preempted.
            m.busy_us.set(m.busy_us.get() + LOOP_ITERATION_US);
            if m.steps.get() > 15000.0 {
                let ms = (m.busy_us.get() / 1000.0).max(0.001);
                m.busy_us.set(0.0);
                m.steps.set(0.0);
                stop(m, Request::Wait(ms)).await;
            }
        }
        m.budget()?;
    }
    Ok(None)
}
pub fn statements(m: &Rc<Machine>, body: &[Rc<Node>]) -> Run<Option<Signal>> {
    let (m, body) = (m.clone(), body.to_vec());
    Box::pin(async move {
        for s in &body {
            if let Some(signal) = statement(&m, s).await? {
                return Ok(Some(signal));
            }
        }
        Ok(None)
    })
}
pub fn invoke(m: &Rc<Machine>, name: Rc<str>, args: Vec<Value>) -> Run<Value> {
    let m = m.clone();
    Box::pin(async move {
        let Some(f) = m.program.functions.get(&name).cloned() else {
            return fail(format!("정의되지 않은 함수: {name}"));
        };
        if args.len() != f.params.len() {
            return fail(format!("{name}(): 인수 개수를 확인하세요."));
        }
        m.depth.set(m.depth.get() + 1.0);
        if m.depth.get() > 32.0 {
            return fail("함수 호출 깊이 한도를 넘었습니다.");
        }
        let previous = m.scopes.borrow().clone();
        let own: Rc<super::ScopeList> = Rc::new(RefCell::new(vec![m.global_scope()]));
        *m.scopes.borrow_mut() = own.clone();
        m.push_scope();
        m.frames.borrow_mut().push(Rc::new(Frame {
            name: name.clone(),
            scopes: own,
            loc: RefCell::new(f.loc.clone()),
        }));
        let _guard = CallGuard {
            m: m.clone(),
            previous,
        };
        bind(&m, &f, args)?;
        let signal = match &f.body {
            Some(body) => statement(&m, body).await?,
            None => None,
        };
        let value = match signal {
            None => num(0.0),
            Some(Signal::Return(Value::Undefined | Value::Null)) => num(0.0),
            Some(Signal::Return(value)) => value,
            Some(_) => return fail("break/continue는 반복문 안에서 사용하세요."),
        };
        Ok(m.coerce(Some(&f.ty), value))
    })
}
/// The parameters of a call as the variables of its scope.
fn bind(m: &Rc<Machine>, f: &Function, args: Vec<Value>) -> R<()> {
    let pointer_type: Rc<str> = Rc::from("pointer");
    for (p, arg) in f.params.iter().zip(args) {
        let value = if p.pointer {
            let arg = if m.hal() { m.literal(arg)? } else { arg };
            m.retype(m.pointer(arg), Some(&p.ty))?
        } else {
            m.initialize(&p.ty, arg, None)?
        };
        let cell = m.declare_cell(&p.name, &value, p.constant && !p.pointer)?;
        cell.set_ty(if p.pointer { &pointer_type } else { &p.ty });
        if p.pointer {
            *cell.pointee.borrow_mut() = Some(p.ty.clone());
        }
    }
    Ok(())
}
async fn checkpoint(m: &Rc<Machine>, loc: Option<&Loc>) -> R<()> {
    let Some(loc) = loc else {
        return Ok(());
    };
    *m.location.borrow_mut() = Some(loc.clone());
    let frame = m.frames.borrow().last().cloned();
    if let Some(frame) = frame {
        *frame.loc.borrow_mut() = Some(loc.clone());
    }
    // Host-initiated callbacks (MspInit, sketch timers) stay atomic; HAL ISRs run in their own context.
    if m.atomic.get() != 0.0 {
        return Ok(());
    }
    if m.hal() {
        let pending = m.pin_pending.get() && m.interrupts_enabled.get();
        if pending || (m.has_preempt.get() && m.preempts()?) {
            stop(m, Request::Preempt).await;
        }
    }
    if m.debug_enabled.get() && m.depth.get() > 0.0 {
        stop(m, Request::DebugLocation(loc.clone(), m.depth.get())).await;
    }
    Ok(())
}
/// A program from its start: the globals, then main (or the calls start-up makes), or setup and loop of a sketch.
pub fn run(m: &Rc<Machine>) -> Run<Value> {
    let m = m.clone();
    Box::pin(async move {
        if m.has_declare_globals.get() {
            abi::host_declare_globals(&m)?;
        }
        statements(&m, &m.program.globals).await?;
        if m.hal() {
            match &m.program.entry {
                Some(entries) => {
                    for e in entries {
                        if !e.optional || m.program.functions.contains_key(&e.name) {
                            let args = e.args.iter().map(abi::json_value).collect();
                            invoke(&m, e.name.clone(), args).await?;
                        }
                    }
                }
                None => {
                    invoke(&m, Rc::from("main"), Vec::new()).await?;
                }
            }
            return Ok(Value::Undefined);
        }
        if m.program.functions.contains_key("setup") {
            invoke(&m, Rc::from("setup"), Vec::new()).await?;
        }
        loop {
            invoke(&m, Rc::from("loop"), Vec::new()).await?;
            stop(&m, Request::Wait(1.0)).await;
        }
    })
}
/// A scope the outside opens for an expression it reads (the debugger's watch): no guard, the caller closes it.
pub fn scope_list(scopes: Vec<Rc<Scope>>) -> Rc<super::ScopeList> {
    Rc::new(RefCell::new(scopes))
}
impl From<String> for Fault {
    fn from(message: String) -> Fault {
        Fault::Error(message)
    }
}
