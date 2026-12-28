//! The program the interpreter runs, as Rust structures: read once from the tree the parser makes (`cparse`), so
//! running a statement does not look fields up by name.

use serde_json::Value;
use std::collections::HashMap;
use std::rc::Rc;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Literal,
    Name,
    SizeofType,
    SizeofExpr,
    List,
    Designated,
    Construct,
    Cast,
    Index,
    Member,
    Unary,
    Postfix,
    Assign,
    Binary,
    Sequence,
    Conditional,
    Call,
    Declare,
    Block,
    Expression,
    If,
    Switch,
    While,
    For,
    Do,
    Return,
    Break,
    Continue,
    Empty,
    Other,
}
fn kind_of(text: &str) -> Kind {
    match text {
        "literal" => Kind::Literal,
        "name" => Kind::Name,
        "sizeofType" => Kind::SizeofType,
        "sizeofExpr" => Kind::SizeofExpr,
        "list" => Kind::List,
        "designated" => Kind::Designated,
        "construct" => Kind::Construct,
        "cast" => Kind::Cast,
        "index" => Kind::Index,
        "member" => Kind::Member,
        "unary" => Kind::Unary,
        "postfix" => Kind::Postfix,
        "assign" => Kind::Assign,
        "binary" => Kind::Binary,
        "sequence" => Kind::Sequence,
        "conditional" => Kind::Conditional,
        "call" => Kind::Call,
        "declare" => Kind::Declare,
        "block" => Kind::Block,
        "expression" => Kind::Expression,
        "if" => Kind::If,
        "switch" => Kind::Switch,
        "while" => Kind::While,
        "for" => Kind::For,
        "do" => Kind::Do,
        "return" => Kind::Return,
        "break" => Kind::Break,
        "continue" => Kind::Continue,
        "empty" => Kind::Empty,
        _ => Kind::Other,
    }
}
/// The file and line a statement came from.
#[derive(Clone, PartialEq, Debug)]
pub struct Loc {
    pub file: Rc<str>,
    pub line: f64,
}
/// A literal's value: a number or a text.
#[derive(Clone, Debug)]
pub enum Lit {
    None,
    Num(f64),
    Str(Rc<str>),
}
/// One variable of a declaration (also a parameter and a structure field: the fields they share).
#[derive(Debug)]
pub struct Decl {
    pub name: Rc<str>,
    pub ty: Rc<str>,
    pub value: Option<Rc<Node>>,
    pub size: Option<Rc<Node>>,
    pub size2: Option<Rc<Node>>,
    /// The length of an array field of a structure.
    pub count: f64,
    pub array: bool,
    pub pointer: bool,
    pub constant: bool,
    pub volatile: bool,
    pub external: bool,
    pub storage: bool,
    pub enum_size: Option<f64>,
    pub enum_signed: bool,
}
#[derive(Debug)]
pub struct Case {
    /// None: `default:`.
    pub test: Option<Rc<Node>>,
    pub body: Vec<Rc<Node>>,
}
/// A node of the tree. A field is set when the node's kind has it.
#[derive(Debug)]
pub struct Node {
    pub kind: Kind,
    /// The kind as the parser wrote it (for the messages that name it).
    pub kind_text: Rc<str>,
    pub loc: Option<Loc>,
    pub op: Rc<str>,
    /// `name` of a name / construct, `key` of a member / designated, `to` of a cast / sizeofType.
    pub name: Rc<str>,
    pub lit: Lit,
    pub numeric_type: Option<Rc<str>>,
    pub pointer: bool,
    pub enum_size: Option<f64>,
    /// a / object / test / discriminant / expr / value / arg / callee: the first operand.
    pub a: Option<Rc<Node>>,
    /// b / index / yes / init.
    pub b: Option<Rc<Node>>,
    /// no / update.
    pub c: Option<Rc<Node>>,
    /// The body of a loop.
    pub body: Option<Rc<Node>>,
    /// args / exprs / values / the statements of a block.
    pub list: Vec<Rc<Node>>,
    pub declarations: Vec<Rc<Decl>>,
    pub cases: Vec<Case>,
    /// A loop whose body or update writes a variable its test reads.
    pub counting: bool,
    /// `while (1) { }` and the like: a body of empty statements only.
    pub empty_body: bool,
}
#[derive(Debug)]
pub struct Function {
    pub name: Rc<str>,
    pub ty: Rc<str>,
    pub pointer: bool,
    pub params: Vec<Rc<Decl>>,
    pub body: Option<Rc<Node>>,
    pub loc: Option<Loc>,
}
/// A call start-up makes (`program.entry`).
#[derive(Debug)]
pub struct Entry {
    pub name: Rc<str>,
    pub args: Vec<Value>,
    pub optional: bool,
}
#[derive(Debug, Default)]
pub struct Program {
    pub globals: Vec<Rc<Node>>,
    pub functions: HashMap<Rc<str>, Rc<Function>>,
    /// The fields of every structure and union, in order.
    pub structs: HashMap<Rc<str>, Rc<Vec<Rc<Decl>>>>,
    pub unions: HashMap<Rc<str>, ()>,
    pub hal: bool,
    pub fsp: bool,
    pub entry: Option<Vec<Entry>>,
    /// The globals of an FSP program's stand-in headers: not the project's variables.
    pub hidden: std::collections::HashSet<Rc<str>>,
}
/// A value as JavaScript takes it for true.
pub fn truthy(v: Option<&Value>) -> bool {
    match v {
        None | Some(Value::Null) => false,
        Some(Value::Bool(b)) => *b,
        Some(Value::Number(n)) => n.as_f64().is_some_and(|x| x != 0.0 && !x.is_nan()),
        Some(Value::String(s)) => !s.is_empty(),
        Some(_) => true,
    }
}
fn text(v: &Value, key: &str) -> Rc<str> {
    Rc::from(v.get(key).and_then(Value::as_str).unwrap_or(""))
}
fn number(v: &Value, key: &str) -> Option<f64> {
    v.get(key).and_then(Value::as_f64)
}
fn loc(v: &Value) -> Option<Loc> {
    let l = v.get("loc").filter(|l| l.is_object())?;
    Some(Loc {
        file: text(l, "file"),
        line: number(l, "line").unwrap_or(0.0),
    })
}
fn child(v: &Value, key: &str) -> Option<Rc<Node>> {
    v.get(key).filter(|c| c.is_object()).map(node)
}
fn nodes(v: &Value, key: &str) -> Vec<Rc<Node>> {
    v.get(key)
        .and_then(Value::as_array)
        .map(|items| items.iter().map(node).collect())
        .unwrap_or_default()
}
pub fn decl(d: &Value) -> Rc<Decl> {
    Rc::new(Decl {
        name: text(d, "name"),
        ty: text(d, "type"),
        value: child(d, "value"),
        // A structure field keeps its length as a number, a declaration as an expression.
        size: child(d, "size"),
        size2: child(d, "size2"),
        count: number(d, "size").unwrap_or(0.0),
        array: truthy(d.get("array")),
        pointer: truthy(d.get("pointer")),
        constant: truthy(d.get("constant")),
        volatile: truthy(d.get("volatile")),
        external: truthy(d.get("external")),
        storage: truthy(d.get("storage")),
        enum_size: number(d, "enumSize").filter(|n| *n != 0.0),
        enum_signed: truthy(d.get("enumSigned")),
    })
}
impl Node {
    /// A node the interpreter makes itself (the member a macro stands for).
    pub fn made(
        kind: Kind,
        name: &str,
        a: Option<Rc<Node>>,
        b: Option<Rc<Node>>,
        pointer: bool,
    ) -> Rc<Node> {
        Rc::new(Node {
            kind,
            kind_text: Rc::from(""),
            loc: None,
            op: Rc::from(""),
            name: Rc::from(name),
            lit: Lit::None,
            numeric_type: None,
            pointer,
            enum_size: None,
            a,
            b,
            c: None,
            body: None,
            list: Vec::new(),
            declarations: Vec::new(),
            cases: Vec::new(),
            counting: false,
            empty_body: false,
        })
    }
}
/// The variable an expression names at its root (i, buf[i], p->n, s.count).
fn root_name(mut n: Option<&Rc<Node>>) -> Option<Rc<str>> {
    while let Some(x) = n {
        match x.kind {
            Kind::Index | Kind::Member => n = x.a.as_ref(),
            Kind::Name => return Some(x.name.clone()),
            _ => return None,
        }
    }
    None
}
fn walk(n: Option<&Rc<Node>>, visit: &mut dyn FnMut(&Node)) {
    let Some(n) = n else {
        return;
    };
    visit(n);
    for kid in [&n.a, &n.b, &n.c, &n.body] {
        walk(kid.as_ref(), visit);
    }
    for kid in &n.list {
        walk(Some(kid), visit);
    }
    for d in &n.declarations {
        for kid in [&d.value, &d.size, &d.size2] {
            walk(kid.as_ref(), visit);
        }
    }
    for case in &n.cases {
        walk(case.test.as_ref(), visit);
        for kid in &case.body {
            walk(Some(kid), visit);
        }
    }
}
/// Whether the body or the update of a loop writes a variable its test reads.
fn counting(test: Option<&Rc<Node>>, body: Option<&Rc<Node>>, update: Option<&Rc<Node>>) -> bool {
    let mut read: Vec<Rc<str>> = Vec::new();
    walk(test, &mut |n| {
        if n.kind == Kind::Name {
            read.push(n.name.clone());
        }
    });
    let mut written: Vec<Rc<str>> = Vec::new();
    let mut write = |n: &Node| {
        let writes = matches!(n.kind, Kind::Assign | Kind::Postfix)
            || (n.kind == Kind::Unary && (&*n.op == "++" || &*n.op == "--"));
        if writes {
            if let Some(name) = root_name(n.a.as_ref()) {
                written.push(name);
            }
        }
    };
    walk(body, &mut write);
    walk(update, &mut write);
    walk(test, &mut write);
    read.iter().any(|name| written.contains(name))
}
pub fn node(v: &Value) -> Rc<Node> {
    let kind_text = text(v, "type");
    let kind = kind_of(&kind_text);
    let first = [
        "a",
        "object",
        "test",
        "discriminant",
        "expr",
        "value",
        "arg",
        "callee",
    ]
    .iter()
    .find_map(|key| child(v, key));
    let second = ["b", "index", "yes", "init"]
        .iter()
        .find_map(|key| child(v, key));
    let third = ["no", "update"].iter().find_map(|key| child(v, key));
    let block = kind == Kind::Block;
    let body = if block { None } else { child(v, "body") };
    let list = ["args", "exprs", "values"]
        .iter()
        .find(|key| v.get(**key).is_some_and(Value::is_array))
        .map(|key| nodes(v, key))
        .unwrap_or_else(|| if block { nodes(v, "body") } else { Vec::new() });
    let lit = match v.get("value") {
        Some(Value::Number(n)) if kind == Kind::Literal => Lit::Num(n.as_f64().unwrap_or(f64::NAN)),
        Some(Value::String(s)) if kind == Kind::Literal => Lit::Str(Rc::from(s.as_str())),
        _ => Lit::None,
    };
    let name = ["name", "key", "to"]
        .iter()
        .find_map(|key| v.get(*key).and_then(Value::as_str))
        .map_or_else(|| Rc::from(""), Rc::from);
    let cases = v
        .get("cases")
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .map(|c| Case {
                    test: child(c, "test"),
                    body: nodes(c, "body"),
                })
                .collect()
        })
        .unwrap_or_default();
    let is_loop = matches!(kind, Kind::While | Kind::For | Kind::Do);
    let empty_body = body.as_ref().is_some_and(|b: &Rc<Node>| {
        b.kind == Kind::Block && b.list.iter().all(|s| s.kind == Kind::Empty)
    });
    Rc::new(Node {
        kind,
        loc: loc(v),
        op: text(v, "op"),
        name,
        lit,
        numeric_type: v.get("numericType").and_then(Value::as_str).map(Rc::from),
        pointer: truthy(v.get("pointer")),
        enum_size: number(v, "enumSize").filter(|n| *n != 0.0),
        counting: is_loop && counting(first.as_ref(), body.as_ref(), third.as_ref()),
        empty_body,
        a: first,
        b: second,
        c: third,
        body,
        list,
        declarations: v
            .get("declarations")
            .and_then(Value::as_array)
            .map(|items| items.iter().map(decl).collect())
            .unwrap_or_default(),
        cases,
        kind_text,
    })
}
/// The program of the parser (`{globals, functions, structs, unions, hal, fsp, entry}`).
pub fn program(v: &Value) -> Program {
    let functions = v
        .get("functions")
        .and_then(Value::as_object)
        .map(|m| {
            m.iter()
                .map(|(name, f)| {
                    let name: Rc<str> = Rc::from(name.as_str());
                    let function = Function {
                        name: name.clone(),
                        ty: text(f, "type"),
                        pointer: truthy(f.get("pointer")),
                        params: f
                            .get("params")
                            .and_then(Value::as_array)
                            .map(|p| p.iter().map(decl).collect())
                            .unwrap_or_default(),
                        body: child(f, "body"),
                        loc: loc(f),
                    };
                    (name, Rc::new(function))
                })
                .collect()
        })
        .unwrap_or_default();
    let structs = v
        .get("structs")
        .and_then(Value::as_object)
        .map(|m| {
            m.iter()
                .map(|(name, fields)| {
                    let list = fields
                        .as_array()
                        .map(|f| f.iter().map(decl).collect())
                        .unwrap_or_default();
                    (Rc::from(name.as_str()), Rc::new(list))
                })
                .collect()
        })
        .unwrap_or_default();
    let unions = v
        .get("unions")
        .and_then(Value::as_object)
        .map(|m| m.keys().map(|name| (Rc::from(name.as_str()), ())).collect())
        .unwrap_or_default();
    let entry = v.get("entry").and_then(Value::as_array).map(|items| {
        items
            .iter()
            .map(|e| Entry {
                name: text(e, "name"),
                args: e
                    .get("args")
                    .and_then(Value::as_array)
                    .cloned()
                    .unwrap_or_default(),
                optional: truthy(e.get("optional")),
            })
            .collect()
    });
    Program {
        globals: nodes(v, "globals"),
        functions,
        structs,
        unions,
        hal: truthy(v.get("hal")),
        fsp: truthy(v.get("fsp")),
        entry,
        hidden: v
            .get("hidden")
            .and_then(Value::as_array)
            .map(|names| {
                names
                    .iter()
                    .filter_map(Value::as_str)
                    .map(Rc::from)
                    .collect()
            })
            .unwrap_or_default(),
    }
}
