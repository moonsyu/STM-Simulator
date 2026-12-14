//! Demonstration helpers expanded into ordinary C blocks (`inlineStatements` of `src/c-inline.js` before the move;
//! feature 62 stage 6).
//!
//! The statements of an example call helper functions; a part's page shows them as code that can be pasted into
//! main, so every call of a helper becomes a block. Argument temporaries are evaluated once; return flags leave
//! nested loops without returning from main.

use crate::chal::{compile_hal, Refused, HAL_STRUCTS};
use serde_json::{json, Map, Value};
use std::collections::{HashMap, HashSet};

type R<T> = Result<T, String>;
/// A piece of an expression: its text, and the statements that have to run before it.
struct Part {
    code: String,
    before: String,
}
fn part(code: impl Into<String>, before: impl Into<String>) -> Part {
    Part {
        code: code.into(),
        before: before.into(),
    }
}
#[derive(Clone, Default)]
struct Flow {
    done: Option<String>,
    ret: String,
}
type Env = HashMap<String, String>;
struct Inliner<'a> {
    functions: &'a Map<String, Value>,
    structs: HashSet<&'a str>,
    names: HashSet<String>,
    serial: u64,
    prefix: &'a str,
}
fn text<'a>(n: &'a Value, key: &str) -> &'a str {
    n.get(key).and_then(Value::as_str).unwrap_or("")
}
/// A value as JavaScript takes it for true.
fn truthy(v: Option<&Value>) -> bool {
    match v {
        None | Some(Value::Null) => false,
        Some(Value::Bool(b)) => *b,
        Some(Value::Number(n)) => n.as_f64().is_some_and(|x| x != 0.0 && !x.is_nan()),
        Some(Value::String(s)) => !s.is_empty(),
        Some(_) => true,
    }
}
fn list<'a>(n: &'a Value, key: &str) -> &'a [Value] {
    n.get(key)
        .and_then(Value::as_array)
        .map_or(&[], Vec::as_slice)
}
fn present(n: Option<&Value>) -> Option<&Value> {
    n.filter(|v| truthy(Some(v)))
}
/// Whether a return is anywhere inside.
fn has_return(n: &Value) -> bool {
    match n {
        Value::Object(map) => {
            map.get("type").and_then(Value::as_str) == Some("return")
                || map.values().any(|v| match v {
                    Value::Array(items) => items.iter().any(has_return),
                    other => has_return(other),
                })
        }
        _ => false,
    }
}
fn is_word(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}
/// `text.match(/\b[A-Za-z_]\w*\b/g)`.
fn identifiers(text: &str, into: &mut HashSet<String>) {
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if !is_word(chars[i]) {
            i += 1;
            continue;
        }
        let start = i;
        while i < chars.len() && is_word(chars[i]) {
            i += 1;
        }
        if !chars[start].is_ascii_digit() {
            into.insert(chars[start..i].iter().collect());
        }
    }
}
impl Inliner<'_> {
    fn unique(&mut self, base: &str) -> String {
        let mut name = base.to_string();
        while self.names.contains(&name) {
            self.serial += 1;
            name = format!("{base}_{}", self.serial);
        }
        self.names.insert(name.clone());
        name
    }
    fn fresh(&mut self) -> String {
        self.serial += 1;
        let base = format!("{}{}", self.prefix, self.serial);
        self.unique(&base)
    }
    fn type_name(&self, t: &str) -> String {
        if self.structs.contains(t) && !HAL_STRUCTS.iter().any(|(name, _)| *name == t) {
            format!("struct {t}")
        } else {
            t.to_string()
        }
    }
    /// `const volatile type ` or `… type *` of a declaration, a parameter or a function.
    fn type_of(&self, d: &Value) -> String {
        format!(
            "{}{}{}{}",
            if truthy(d.get("constant")) {
                "const "
            } else {
                ""
            },
            if truthy(d.get("volatile")) {
                "volatile "
            } else {
                ""
            },
            self.type_name(text(d, "type")),
            if truthy(d.get("pointer")) { " *" } else { " " }
        )
    }
    fn function(&self, name: Option<&str>) -> Option<&Value> {
        let functions = self.functions;
        name.and_then(|n| functions.get(n))
    }
    fn expr(&mut self, n: Option<&Value>, env: &Env, stack: &[String]) -> R<Part> {
        let Some(n) = present(n) else {
            return Ok(part("", ""));
        };
        let kind = text(n, "type");
        match kind {
            "name" => {
                let name = text(n, "name");
                Ok(part(env.get(name).map_or(name, String::as_str), ""))
            }
            "literal" => {
                if let Some(raw) = n.get("raw").filter(|r| !r.is_null()) {
                    return Ok(part(crate::mcu::js_display(Some(raw)), ""));
                }
                let code = match n.get("value") {
                    Some(Value::String(s)) => serde_json::to_string(s).unwrap_or_default(),
                    value => {
                        let v = value.and_then(Value::as_f64).unwrap_or(f64::NAN);
                        let tail = if text(n, "numericType") == "double"
                            && v.fract() == 0.0
                            && v.is_finite()
                        {
                            ".0"
                        } else if v > 2_147_483_647.0 {
                            "U"
                        } else {
                            ""
                        };
                        format!("{}{tail}", crate::mcu::js_display(value))
                    }
                };
                Ok(part(code, ""))
            }
            "call" => self.call(n, env, stack),
            "conditional" => {
                let t = self.expr(n.get("test"), env, stack)?;
                let y = self.expr(n.get("yes"), env, stack)?;
                let z = self.expr(n.get("no"), env, stack)?;
                if y.before.is_empty() && z.before.is_empty() {
                    return Ok(part(
                        format!("({} ? {} : {})", t.code, y.code, z.code),
                        t.before,
                    ));
                }
                let id = self.fresh();
                let before = format!(
                    "{}int {id};\nif ({}) {{\n{}{id} = {};\n}} else {{\n{}{id} = {};\n}}\n",
                    t.before, t.code, y.before, y.code, z.before, z.code
                );
                Ok(part(id, before))
            }
            "binary" | "assign" => {
                let a = self.expr(n.get("a"), env, stack)?;
                let b = self.expr(n.get("b"), env, stack)?;
                let op = text(n, "op");
                if (op == "&&" || op == "||") && !b.before.is_empty() {
                    let id = self.fresh();
                    let before = format!(
                        "{}int {id} = !!({});\nif ({}{id}) {{\n{}{id} = !!({});\n}}\n",
                        a.before,
                        a.code,
                        if op == "||" { "!" } else { "" },
                        b.before,
                        b.code
                    );
                    return Ok(part(id, before));
                }
                Ok(part(
                    format!("({} {op} {})", a.code, b.code),
                    a.before + &b.before,
                ))
            }
            "unary" | "postfix" | "cast" => {
                let a = self.expr(n.get("a"), env, stack)?;
                let op = text(n, "op");
                let code = match kind {
                    "cast" => format!(
                        "({}{}{}{})({})",
                        if truthy(n.get("constant")) {
                            "const "
                        } else {
                            ""
                        },
                        if truthy(n.get("volatile")) {
                            "volatile "
                        } else {
                            ""
                        },
                        text(n, "to"),
                        if truthy(n.get("pointer")) { " *" } else { "" },
                        a.code
                    ),
                    "postfix" => format!("({}{op})", a.code),
                    _ => format!("({op}{})", a.code),
                };
                Ok(part(code, a.before))
            }
            "sizeofType" => Ok(part(
                format!(
                    "sizeof({}{})",
                    self.type_name(text(n, "to")),
                    if truthy(n.get("pointer")) { " *" } else { "" }
                ),
                "",
            )),
            "sizeofExpr" => {
                let mut inside = stack.to_vec();
                inside.push("$sizeof".into());
                let arg = self.expr(n.get("arg"), env, &inside)?;
                Ok(part(format!("sizeof({})", arg.code), ""))
            }
            "member" => {
                let a = self.expr(n.get("object"), env, stack)?;
                let dot = if truthy(n.get("pointer")) { "->" } else { "." };
                Ok(part(format!("{}{dot}{}", a.code, text(n, "key")), a.before))
            }
            "index" => {
                let a = self.expr(n.get("object"), env, stack)?;
                let b = self.expr(n.get("index"), env, stack)?;
                Ok(part(
                    format!("{}[{}]", a.code, b.code),
                    a.before + &b.before,
                ))
            }
            "list" => {
                let mut values = Vec::new();
                for v in list(n, "values") {
                    values.push(self.expr(Some(v), env, stack)?);
                }
                let codes: Vec<&str> = values.iter().map(|v| v.code.as_str()).collect();
                let before: String = values.iter().map(|v| v.before.as_str()).collect();
                Ok(part(format!("{{{}}}", codes.join(", ")), before))
            }
            other => Err(format!("main 예제 변환을 지원하지 않는 표현식: {other}")),
        }
    }
    fn call(&mut self, n: &Value, env: &Env, stack: &[String]) -> R<Part> {
        let callee = n.get("callee");
        let name = callee.and_then(|c| c.get("name")).and_then(Value::as_str);
        if stack.iter().any(|s| s == "$sizeof") {
            if let Some(f) = self.function(name) {
                let t = self.type_name(text(f, "type"));
                return Ok(part(
                    if truthy(f.get("pointer")) {
                        format!("(({t} *)0)")
                    } else {
                        format!("(*(({t} *)0))")
                    },
                    "",
                ));
            }
        }
        let mut args = Vec::new();
        for a in list(n, "args") {
            args.push(self.expr(Some(a), env, stack)?);
        }
        let codes: Vec<&str> = args.iter().map(|a| a.code.as_str()).collect();
        let befores: String = args.iter().map(|a| a.before.as_str()).collect();
        let Some((name, f)) = name
            .filter(|n| *n != "main")
            .and_then(|n| self.function(Some(n)).map(|f| (n, f.clone())))
        else {
            let target = self.expr(callee, env, stack)?;
            return Ok(part(
                format!("{}({})", target.code, codes.join(", ")),
                befores,
            ));
        };
        if stack.iter().any(|s| s == name) {
            return Err(format!(
                "재귀 함수는 main 내부 예제로 펼칠 수 없습니다: {name}"
            ));
        }
        let id = self.fresh();
        let ret = if text(&f, "type") == "void" {
            String::new()
        } else {
            self.unique(&format!("{id}_return"))
        };
        let body = f.get("body").cloned().unwrap_or(Value::Null);
        let done = if has_return(&body) {
            Some(self.unique(&format!("{id}_done")))
        } else {
            None
        };
        // Only helper-local names are renamed; shared example state keeps its name.
        let mut local = Env::new();
        self.collect(&body, &id, &mut local);
        let params = list(&f, "params");
        for p in params {
            let key = text(p, "name");
            if !local.contains_key(key) {
                let renamed = self.unique(&format!("{id}_local_{key}"));
                local.insert(key.to_string(), renamed);
            }
        }
        if args.len() < params.len() {
            return Err(format!("{name}의 인자가 부족합니다."));
        }
        let mut before = befores;
        if !ret.is_empty() {
            before += &format!("{}{ret} = 0;\n", self.type_of(&f));
        }
        before += "{\n";
        for (p, a) in params.iter().zip(&args) {
            before += &format!(
                "{}{} = {};\n",
                self.type_of(p),
                local[text(p, "name")],
                a.code
            );
        }
        if let Some(done) = &done {
            before += &format!("int {done} = 0;\n");
        }
        let mut inside = stack.to_vec();
        inside.push(name.to_string());
        let flow = Flow {
            done,
            ret: ret.clone(),
        };
        before += &self.stmt(Some(&body), &local, &inside, &flow)?;
        before += "\n}\n";
        Ok(part(
            if ret.is_empty() { "0".to_string() } else { ret },
            before,
        ))
    }
    /// The names a helper declares, each with the name it gets in main.
    fn collect(&mut self, node: &Value, id: &str, local: &mut Env) {
        let Value::Object(map) = node else {
            return;
        };
        if map.get("type").and_then(Value::as_str) == Some("declare") {
            for d in list(node, "declarations") {
                let key = text(d, "name");
                if !local.contains_key(key) {
                    let renamed = self.unique(&format!("{id}_local_{key}"));
                    local.insert(key.to_string(), renamed);
                }
            }
        }
        for v in map.values() {
            match v {
                Value::Array(items) => items.iter().for_each(|item| self.collect(item, id, local)),
                Value::Object(_) => self.collect(v, id, local),
                _ => {}
            }
        }
    }
    fn stmt(&mut self, n: Option<&Value>, env: &Env, stack: &[String], flow: &Flow) -> R<String> {
        let Some(n) = present(n) else {
            return Ok(String::new());
        };
        let guard = flow
            .done
            .as_ref()
            .map_or(String::new(), |d| format!("!{d} && "));
        // What a loop runs on when its condition has moved into its body.
        let running = flow
            .done
            .as_ref()
            .map_or("1".to_string(), |d| format!("!{d}"));
        match text(n, "type") {
            "block" => {
                let body = list(n, "body");
                let mut rest = Vec::new();
                for s in body {
                    rest.push(self.stmt(Some(s), env, stack, flow)?);
                }
                let at = body.iter().position(has_return);
                if let (Some(done), Some(at)) = (&flow.done, at) {
                    if at + 1 < body.len() {
                        let tail = json!({"type": "block", "body": body[at + 1..]});
                        rest.truncate(at + 1);
                        rest.push(format!(
                            "if (!{done}) {}",
                            self.stmt(Some(&tail), env, stack, flow)?
                        ));
                    }
                }
                Ok(format!("{{\n{}\n}}", rest.join("\n")))
            }
            "declare" => {
                let mut lines = Vec::new();
                for d in list(n, "declarations") {
                    let v = self.expr(d.get("value"), env, stack)?;
                    let size = self.expr(d.get("size"), env, stack)?;
                    let name = text(d, "name");
                    lines.push(format!(
                        "{}{}{}{}{}{}{};",
                        size.before,
                        v.before,
                        if truthy(d.get("storage")) {
                            "static "
                        } else {
                            ""
                        },
                        self.type_of(d),
                        env.get(name).map_or(name, String::as_str),
                        if truthy(d.get("array")) {
                            format!("[{}]", size.code)
                        } else {
                            String::new()
                        },
                        if truthy(d.get("value")) {
                            format!(" = {}", v.code)
                        } else {
                            String::new()
                        }
                    ));
                }
                Ok(lines.join("\n"))
            }
            "expression" => {
                let v = self.expr(n.get("expr"), env, stack)?;
                if v.code == "0" && !v.before.is_empty() {
                    Ok(v.before)
                } else {
                    Ok(format!("{}{};", v.before, v.code))
                }
            }
            "return" => {
                let v = self.expr(n.get("value"), env, stack)?;
                let Some(done) = &flow.done else {
                    let value = if truthy(n.get("value")) {
                        format!(" {}", v.code)
                    } else {
                        String::new()
                    };
                    return Ok(format!("{}return{value};", v.before));
                };
                let set = if flow.ret.is_empty() {
                    String::new()
                } else {
                    format!("{} = {};\n", flow.ret, v.code)
                };
                Ok(format!("{{\n{}{set}{done} = 1;\n}}", v.before))
            }
            "if" => {
                let v = self.expr(n.get("test"), env, stack)?;
                let yes = self.stmt(n.get("yes"), env, stack, flow)?;
                let no = if truthy(n.get("no")) {
                    format!(" else {}", self.stmt(n.get("no"), env, stack, flow)?)
                } else {
                    String::new()
                };
                Ok(format!("{}if ({}) {yes}{no}", v.before, v.code))
            }
            "switch" => {
                let v = self.expr(n.get("discriminant"), env, stack)?;
                let mut cases = Vec::new();
                for c in list(n, "cases") {
                    let label = if truthy(c.get("test")) {
                        format!("case {}:;\n", self.expr(c.get("test"), env, stack)?.code)
                    } else {
                        "default:;\n".to_string()
                    };
                    let block = json!({"type": "block", "body": c.get("body").cloned().unwrap_or(json!([]))});
                    let inner = self.stmt(Some(&block), env, stack, flow)?;
                    let leave = flow
                        .done
                        .as_ref()
                        .map_or(String::new(), |d| format!("\nif ({d}) break;"));
                    cases.push(format!("{label}{}{leave}", &inner[2..inner.len() - 2]));
                }
                Ok(format!(
                    "{}switch ({}) {{\n{}\n}}",
                    v.before,
                    v.code,
                    cases.join("\n")
                ))
            }
            "while" => {
                let v = self.expr(n.get("test"), env, stack)?;
                let body = self.stmt(n.get("body"), env, stack, flow)?;
                if v.before.is_empty() {
                    Ok(format!("while ({guard}({})) {body}", v.code))
                } else {
                    Ok(format!(
                        "while ({running}) {{\n{}if (!({})) break;\n{body}\n}}",
                        v.before, v.code
                    ))
                }
            }
            "for" => {
                let t = self.expr(n.get("test"), env, stack)?;
                let u = self.expr(n.get("update"), env, stack)?;
                if !u.before.is_empty() {
                    return Err("for 증감식의 보조 함수는 본문으로 옮겨 주세요.".into());
                }
                let init = self.stmt(n.get("init"), env, stack, flow)?;
                let body = self.stmt(n.get("body"), env, stack, flow)?;
                let (test, check) = if t.before.is_empty() {
                    (format!("{guard}({})", t.code), String::new())
                } else {
                    (running, format!("{}if (!({})) break;\n", t.before, t.code))
                };
                Ok(format!(
                    "{{\n{init}\nfor (; {test}; {}) {{\n{check}{body}\n}}\n}}",
                    u.code
                ))
            }
            "do" => {
                let t = self.expr(n.get("test"), env, stack)?;
                if !t.before.is_empty() {
                    return Err("do 조건의 보조 함수는 본문으로 옮겨 주세요.".into());
                }
                let body = self.stmt(n.get("body"), env, stack, flow)?;
                Ok(format!("do {body} while ({guard}({}));", t.code))
            }
            kind @ ("break" | "continue") => Ok(format!("{kind};")),
            "empty" => Ok(";".into()),
            other => Err(format!("main 예제 변환을 지원하지 않는 문장: {other}")),
        }
    }
}
/// `inlineStatements(source, helpers, prefix)`: the statements of `source` with every call of a function of
/// `helpers` written out as a block.
pub fn inline_statements(source: &str, helpers: &str, prefix: &str) -> Result<String, Refused> {
    let whole = format!("{helpers}\nint main(void) {{\n{source}\n}}");
    let parsed = compile_hal(&whole, &[], crate::mcu::DEFAULT_FAMILY)?;
    let empty = Map::new();
    let functions = parsed["functions"].as_object().unwrap_or(&empty);
    let mut structs: HashSet<&str> = parsed["structs"]
        .as_object()
        .map(|m| m.keys().map(String::as_str).collect())
        .unwrap_or_default();
    // A structure under a second name (its tag and its typedef name) is known by both.
    for pair in parsed["same"].as_array().map_or(&[][..], Vec::as_slice) {
        if let Some(name) = pair.get(0).and_then(Value::as_str) {
            structs.insert(name);
        }
    }
    let mut names = HashSet::new();
    identifiers(&format!("{source}\n{helpers}"), &mut names);
    let mut inliner = Inliner {
        functions,
        structs,
        names,
        serial: 0,
        prefix,
    };
    let plain = |message: String| Refused {
        message,
        location: None,
    };
    let (env, flow) = (Env::new(), Flow::default());
    let mut lines = Vec::new();
    for n in list(&parsed["functions"]["main"]["body"], "body") {
        lines.push(inliner.stmt(Some(n), &env, &[], &flow).map_err(plain)?);
    }
    Ok(lines.join("\n"))
}
/// `[source, helpers, prefix]`: `{text}` or `{failed: {message, location}}`.
pub fn call(args: &Value) -> Value {
    let arg = |i: usize| args.get(i).and_then(Value::as_str).unwrap_or("");
    match inline_statements(arg(0), arg(1), arg(2)) {
        Ok(text) => json!({"text": text}),
        Err(refused) => crate::chal::failed(refused),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HELPERS: &str = "static int twice(int v) { return v * 2; }\nstatic void wait(int ms) { for (int i = 0; i < ms; i++) { if (i > 5) return; } }\nstatic int self(int v) { return self(v); }";
    #[test]
    fn a_call_of_a_helper_becomes_a_block() {
        let Ok(text) = inline_statements("int x = twice(3);\nwait(x);", HELPERS, "example_") else {
            panic!("refused");
        };
        assert!(text.contains("int example_1_return = 0;"), "{text}");
        assert!(text.contains("int example_1_local_v = 3;"), "{text}");
        assert!(
            text.contains("example_1_return = (example_1_local_v * 2);"),
            "{text}"
        );
        assert!(text.contains("int x = example_1_return;"), "{text}");
        assert!(text.contains("int example_2_done = 0;"), "{text}");
        assert!(text.contains("for (; !example_2_done && ("), "{text}");
        assert!(
            !text.contains("twice(") && !text.contains("wait("),
            "{text}"
        );
    }
    #[test]
    fn a_helper_that_calls_itself_is_refused() {
        let Err(refused) = inline_statements("self(1);", HELPERS, "example_") else {
            panic!("accepted");
        };
        assert_eq!(
            refused.message,
            "재귀 함수는 main 내부 예제로 펼칠 수 없습니다: self"
        );
    }
}
