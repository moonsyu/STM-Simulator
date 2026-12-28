//! The parser: declarations, expressions and statements to the tree the interpreter runs.

use super::*;

/// What `compile` is given besides the source.
#[derive(Default)]
pub struct Options {
    pub hal: bool,
    pub structs: Map<String, Value>,
    pub aliases: Vec<(String, String)>,
    pub source_map: Option<Vec<Value>>,
    pub filename: Option<String>,
    pub entry: Option<String>,
}
pub(super) struct Parser<'a> {
    pub(super) tokens: Vec<Token>,
    pub(super) at: usize,
    depth: u32,
    pub(super) line: f64,
    options: &'a Options,
    pub(super) globals: Vec<Value>,
    pub(super) functions: Map<String, Value>,
    pub(super) structs: Map<String, Value>,
    unions: Map<String, Value>,
    /// The structures that are another's under a second name (tag and typedef name): [name, the first name].
    pub(super) same: Vec<Value>,
    aliases: HashMap<String, String>,
    enum_constants: HashMap<String, (f64, String)>,
    enum_sizes: HashMap<String, (u32, bool)>,
}
fn object(pairs: Vec<(&str, Value)>) -> Value {
    Value::Object(pairs.into_iter().map(|(k, v)| (k.to_string(), v)).collect())
}
pub(super) fn set(node: &mut Value, key: &str, value: Value) {
    if let Value::Object(map) = node {
        map.insert(key.to_string(), value);
    }
}
/// Whether the property is there and JavaScript takes it as true.
fn truthy(v: Option<&Value>) -> bool {
    v.is_some_and(js_truthy)
}
fn str_of<'v>(node: &'v Value, key: &str) -> &'v str {
    node.get(key).and_then(Value::as_str).unwrap_or("")
}
impl Parser<'_> {
    fn peek(&self, n: usize) -> &str {
        self.tokens
            .get(self.at + n)
            .map_or("<end>", |t| t.v.as_str())
    }
    fn take(&mut self) -> R<String> {
        let Some(token) = self.tokens.get(self.at) else {
            return Err(Stop::Plain(
                "Cannot read properties of undefined (reading 'v')".into(),
            ));
        };
        self.at += 1;
        Ok(token.v.clone())
    }
    pub(super) fn location(&self, index: usize) -> Value {
        let line = self.tokens.get(index).map_or(self.line, |t| t.line);
        let mapped = self
            .options
            .source_map
            .as_ref()
            .and_then(|map| map.get((line - 1.0) as usize))
            .filter(|entry| !entry.is_null());
        match mapped {
            Some(entry) => entry.clone(),
            None => object(vec![
                (
                    "file",
                    json!(self.options.filename.as_deref().unwrap_or("main.c")),
                ),
                ("line", number(line)),
            ]),
        }
    }
    fn fail_at<T>(&self, message: &str, index: usize) -> R<T> {
        Err(Stop::At(message.to_string(), self.location(index)))
    }
    pub(super) fn fail<T>(&self, message: &str) -> R<T> {
        self.fail_at(message, self.at)
    }
    fn expect(&mut self, value: &str) -> R<()> {
        if self.peek(0) != value {
            return self.fail(&format!("'{value}'가 필요합니다. 현재 '{}'", self.peek(0)));
        }
        self.take().map(|_| ())
    }
    fn identifier(&mut self) -> R<String> {
        if !is_identifier(self.peek(0)) {
            return self.fail("이름이 필요합니다.");
        }
        let name = self.take()?;
        if matches!(name.as_str(), "__proto__" | "prototype" | "constructor") {
            return self.fail("사용할 수 없는 이름입니다.");
        }
        Ok(name)
    }
    fn known_type(&self, t: &str) -> bool {
        TYPES.contains(&t) || self.aliases.contains_key(t) || self.structs.contains_key(t)
    }
    fn is_type(&self) -> bool {
        let t = self.peek(0);
        TYPES.contains(&t)
            || (t == "GPIO_TypeDef" && self.options.hal)
            || self.aliases.contains_key(t)
            || QUALIFIERS.contains(&t)
            || matches!(t, "struct" | "union" | "enum" | "extern")
            || self.structs.contains_key(t)
    }
    /// The value and type of an integer constant expression.
    fn constant_value(&self, n: &Value) -> R<(f64, String)> {
        let kind = str_of(n, "type");
        if kind == "literal" {
            if let Some(v) = n.get("value").and_then(Value::as_f64) {
                if v.fract() == 0.0 {
                    let t = n
                        .get("numericType")
                        .and_then(Value::as_str)
                        .filter(|t| !t.is_empty());
                    return Ok((v, t.unwrap_or("int").to_string()));
                }
            }
        }
        if kind == "name" {
            if let Some(c) = self.enum_constants.get(str_of(n, "name")) {
                return Ok(c.clone());
            }
        }
        if kind == "cast" && !truthy(n.get("pointer")) {
            let a = self.constant_value(&n["a"])?;
            let to = str_of(n, "to");
            return Ok((convert(to, a.0), to.to_string()));
        }
        let op = str_of(n, "op");
        if kind == "unary" && matches!(op, "+" | "-" | "~" | "!") {
            let a = self.constant_value(&n["a"])?;
            if op == "!" {
                return Ok((f64::from(u8::from(a.0 == 0.0)), "int".into()));
            }
            let t = promote(&a.1).to_string();
            let v = match op {
                "-" => -a.0,
                "~" => f64::from(!to_int32(a.0)),
                _ => a.0,
            };
            return Ok((convert(&t, v), t));
        }
        if kind == "conditional" {
            let test = self.constant_value(&n["test"])?;
            return self.constant_value(if test.0 != 0.0 { &n["yes"] } else { &n["no"] });
        }
        if kind == "binary" {
            let a = self.constant_value(&n["a"])?;
            if op == "&&" && a.0 == 0.0 {
                return Ok((0.0, "int".into()));
            }
            if op == "||" && a.0 != 0.0 {
                return Ok((1.0, "int".into()));
            }
            let b = self.constant_value(&n["b"])?;
            let logical = matches!(op, "&&" | "||");
            let value = if logical {
                f64::from(u8::from(b.0 != 0.0))
            } else {
                arithmetic(op, a.0, b.0, &a.1, &b.1).map_err(Stop::Plain)?
            };
            let t = if logical || matches!(op, "==" | "!=" | "<" | ">" | "<=" | ">=") {
                "int"
            } else if matches!(op, "<<" | ">>") {
                promote(&a.1)
            } else {
                common_type(&a.1, &b.1)
            };
            return Ok((value, t.to_string()));
        }
        self.fail("정수 상수식이 필요합니다.")
    }
    fn enum_body(&mut self) -> R<Vec<Value>> {
        self.expect("{")?;
        let (mut items, mut next) = (Vec::new(), 0.0f64);
        while self.peek(0) != "}" {
            if self.peek(0) == "<end>" {
                return self.fail("닫는 '}'가 없습니다.");
            }
            let name = self.identifier()?;
            if self.peek(0) == "=" {
                self.take()?;
                let node = self.expression(2)?;
                next = self.constant_value(&node)?.0;
            }
            let value = next;
            next += 1.0;
            if !(-2_147_483_648.0..=2_147_483_647.0).contains(&value) {
                return self.fail("열거형은 지원하는 int 범위 안에서 지정하세요.");
            }
            self.enum_constants
                .insert(name.clone(), (value, "int".into()));
            items.push(object(vec![
                ("type", json!("int")),
                ("constant", json!(true)),
                ("external", json!(false)),
                ("storage", json!(false)),
                ("volatile", json!(false)),
                ("name", json!(name)),
                ("pointer", json!(false)),
                (
                    "value",
                    object(vec![
                        ("type", json!("literal")),
                        ("value", number(value)),
                        ("numericType", json!("int")),
                    ]),
                ),
            ]));
            if self.peek(0) != "," {
                break;
            }
            self.take()?;
            if self.peek(0) == "}" {
                break;
            }
        }
        self.expect("}")?;
        Ok(items)
    }
    /// ARM GCC gives an enum the smallest of 1, 2, 4 bytes that holds its values, unsigned unless one is negative.
    fn enum_layout(&mut self, items: &[Value], names: &[Option<&str>]) {
        let values: Vec<f64> = items
            .iter()
            .filter_map(|i| i["value"]["value"].as_f64())
            .collect();
        let min = values.iter().copied().fold(0.0, f64::min);
        let max = values.iter().copied().fold(0.0, f64::max);
        let signed = min < 0.0;
        let size = if signed {
            if min >= -128.0 && max <= 127.0 {
                1
            } else if min >= -32768.0 && max <= 32767.0 {
                2
            } else {
                4
            }
        } else if max <= 255.0 {
            1
        } else if max <= 65535.0 {
            2
        } else {
            4
        };
        for name in names.iter().flatten().filter(|n| !n.is_empty()) {
            self.enum_sizes.insert((*name).to_string(), (size, signed));
        }
    }
    fn with_enum_bytes(&self, mut base: Value, name: &str) -> Value {
        if let Some((size, signed)) = self.enum_sizes.get(name) {
            set(&mut base, "enumSize", json!(size));
            set(&mut base, "enumSigned", json!(signed));
        }
        base
    }
    fn spec(&mut self) -> R<Value> {
        let (mut constant, mut external, mut storage, mut volatile) = (false, false, false, false);
        while QUALIFIERS.contains(&self.peek(0)) || self.peek(0) == "extern" {
            match self.take()?.as_str() {
                "const" => constant = true,
                "extern" => external = true,
                "static" => storage = true,
                "volatile" => volatile = true,
                _ => {}
            }
        }
        let base = |t: &str| {
            object(vec![
                ("type", json!(t)),
                ("constant", json!(constant)),
                ("external", json!(external)),
                ("storage", json!(storage)),
                ("volatile", json!(volatile)),
            ])
        };
        // GPIO_TypeDef * — a port kept in a variable: an ordinary 4-byte value that HAL_GPIO_… takes.
        if self.peek(0) == "GPIO_TypeDef" && self.options.hal {
            self.take()?;
            let mut b = base("uint32_t");
            set(&mut b, "port", json!(true));
            return Ok(b);
        }
        let name;
        if matches!(self.peek(0), "struct" | "union") {
            self.take()?;
            name = self.identifier()?;
            if !self.structs.contains_key(&name) {
                return self.fail("정의되지 않은 구조체입니다.");
            }
        } else if self.peek(0) == "enum" {
            self.take()?;
            let tag = self.identifier()?;
            let t = self
                .aliases
                .get(&tag)
                .filter(|t| !t.is_empty())
                .map_or("int", String::as_str);
            return Ok(self.with_enum_bytes(base(t), &tag));
        } else {
            if !self.is_type() {
                return self.fail("자료형이 필요합니다.");
            }
            let mut specs = vec![self.take()?];
            if matches!(specs[0].as_str(), "int64_t" | "uint64_t") {
                return self.fail(
                    "64비트 정수형(uint64_t, int64_t)은 지원하지 않습니다. 32비트 값 둘로 나누어 쓰세요.",
                );
            }
            while MORE_SPECS.contains(&self.peek(0)) {
                specs.push(self.take()?);
            }
            let has = |what: &str| specs.iter().any(|s| s == what);
            name = if has("unsigned") {
                if has("char") {
                    "uint8_t"
                } else if has("short") {
                    "uint16_t"
                } else {
                    "uint32_t"
                }
                .to_string()
            } else if has("short") {
                "int16_t".to_string()
            } else if has("signed") && has("char") {
                "int8_t".to_string()
            } else {
                specs.last().cloned().unwrap_or_default()
            };
        }
        let resolved = self
            .aliases
            .get(&name)
            .filter(|t| !t.is_empty())
            .cloned()
            .unwrap_or_else(|| name.clone());
        Ok(self.with_enum_bytes(base(&resolved), &name))
    }
    fn declarator(&mut self, base: &Value) -> R<Value> {
        let without_port = || {
            let mut rest = base.clone();
            if let Value::Object(map) = &mut rest {
                map.shift_remove("port");
            }
            rest
        };
        // A function pointer: type (*name)(parameters), or a table of them: type (*name[n])(parameters).
        if self.peek(0) == "(" && self.peek(1) == "*" {
            self.take()?;
            self.take()?;
            while self.peek(0) == "const" {
                self.take()?;
            }
            let mut d = without_port();
            set(&mut d, "type", json!("uint32_t"));
            let name = self.identifier()?;
            set(&mut d, "name", json!(name));
            set(&mut d, "pointer", json!(false));
            set(&mut d, "fnptr", json!(true));
            if self.peek(0) == "[" {
                self.take()?;
                set(&mut d, "array", json!(true));
                if self.peek(0) != "]" {
                    let size = self.expression(0)?;
                    set(&mut d, "size", size);
                }
                self.expect("]")?;
            }
            self.expect(")")?;
            self.expect("(")?;
            let mut open = 1;
            while open > 0 {
                let t = self.take()?;
                if t == "<end>" {
                    return self.fail("닫는 ')'가 없습니다.");
                }
                if t == "(" {
                    open += 1;
                } else if t == ")" {
                    open -= 1;
                }
            }
            return Ok(d);
        }
        let mut pointer = false;
        while self.peek(0) == "*" {
            self.take()?;
            if pointer {
                return self.fail("이중 포인터는 지원하지 않습니다.");
            }
            pointer = true;
            while self.peek(0) == "const" {
                self.take()?;
            }
        }
        if truthy(base.get("port")) {
            if !pointer {
                return self.fail("GPIO_TypeDef는 포인터(GPIO_TypeDef *)로 선언하세요.");
            }
            let mut d = without_port();
            let name = self.identifier()?;
            set(&mut d, "name", json!(name));
            set(&mut d, "pointer", json!(false));
            return Ok(d);
        }
        let mut d = base.clone();
        let name = self.identifier()?;
        set(&mut d, "name", json!(name));
        set(&mut d, "pointer", json!(pointer));
        Ok(d)
    }
    fn initializer(&mut self) -> R<Value> {
        if self.peek(0) != "{" {
            return self.expression(0);
        }
        self.take()?;
        let mut values = Vec::new();
        // Designated initializers: .field = value in a struct, [index] = value in an array.
        while self.peek(0) != "}" {
            if self.peek(0) == "." {
                self.take()?;
                let key = self.identifier()?;
                self.expect("=")?;
                let value = self.initializer()?;
                values.push(object(vec![
                    ("type", json!("designated")),
                    ("key", json!(key)),
                    ("value", value),
                ]));
            } else if self.peek(0) == "[" {
                self.take()?;
                let index = self.expression(0)?;
                self.expect("]")?;
                self.expect("=")?;
                let value = self.initializer()?;
                values.push(object(vec![
                    ("type", json!("designated")),
                    ("index", index),
                    ("value", value),
                ]));
            } else {
                values.push(self.initializer()?);
            }
            if self.peek(0) != "," {
                break;
            }
            self.take()?;
            if self.peek(0) == "}" {
                break;
            }
        }
        self.expect("}")?;
        Ok(object(vec![
            ("type", json!("list")),
            ("values", json!(values)),
        ]))
    }
    fn finish_declaration(&mut self, first: Value, base: &Value, semicolon: bool) -> R<Value> {
        let (mut declarations, mut d) = (Vec::new(), first);
        loop {
            if self.peek(0) == "[" {
                self.take()?;
                set(&mut d, "array", json!(true));
                if self.peek(0) != "]" {
                    let size = self.expression(0)?;
                    set(&mut d, "size", size);
                }
                self.expect("]")?;
                // type name[rows][cols]: the row count may be left to the initializer, the column count not.
                if self.peek(0) == "[" {
                    self.take()?;
                    if self.peek(0) == "]" {
                        return self.fail("2차원 배열의 열 수를 지정하세요.");
                    }
                    let size2 = self.expression(0)?;
                    set(&mut d, "size2", size2);
                    self.expect("]")?;
                    if self.peek(0) == "[" {
                        return self.fail("3차원 이상의 배열은 지원하지 않습니다.");
                    }
                }
            }
            if self.peek(0) == "=" {
                self.take()?;
                let value = self.initializer()?;
                set(&mut d, "value", value);
            } else if str_of(&d, "type") == "LiquidCrystal" && self.peek(0) == "(" {
                let args = self.arguments()?;
                set(
                    &mut d,
                    "value",
                    object(vec![
                        ("type", json!("construct")),
                        ("name", json!("LiquidCrystal")),
                        ("args", json!(args)),
                    ]),
                );
            }
            let constant = truthy(d.get("constant")) && truthy(d.get("value"));
            if constant && !truthy(d.get("pointer")) && !truthy(d.get("array")) {
                if let Ok(value) = self.constant_value(&d["value"]) {
                    self.enum_constants
                        .insert(str_of(&d, "name").to_string(), value);
                }
            }
            declarations.push(d);
            if self.peek(0) != "," {
                break;
            }
            self.take()?;
            d = self.declarator(base)?;
        }
        if semicolon {
            self.expect(";")?;
        }
        Ok(object(vec![
            ("type", json!("declare")),
            ("declarations", json!(declarations)),
        ]))
    }
    fn arguments(&mut self) -> R<Vec<Value>> {
        self.expect("(")?;
        let mut args = Vec::new();
        if self.peek(0) != ")" {
            loop {
                args.push(self.expression(0)?);
                if self.peek(0) != "," {
                    break;
                }
                self.take()?;
            }
        }
        self.expect(")")?;
        Ok(args)
    }
    fn cast_ahead(&self) -> bool {
        let mut i = 0;
        while matches!(self.peek(i), "const" | "volatile") {
            i += 1;
        }
        if matches!(self.peek(i), "struct" | "union" | "enum") {
            i += 1;
            if !is_identifier(self.peek(i)) {
                return false;
            }
            i += 1;
        } else if self.known_type(self.peek(i)) {
            i += 1;
            while MORE_SPECS.contains(&self.peek(i)) {
                i += 1;
            }
        } else {
            return false;
        }
        if self.peek(i) == "*" {
            i += 1;
        }
        self.peek(i) == ")"
    }
    /// a = 1, b = 2 — the comma operator, where C code uses it in practice.
    fn sequence(&mut self) -> R<Value> {
        let first = self.expression(0)?;
        if self.peek(0) != "," {
            return Ok(first);
        }
        let mut exprs = vec![first];
        while self.peek(0) == "," {
            self.take()?;
            exprs.push(self.expression(0)?);
        }
        Ok(object(vec![
            ("type", json!("sequence")),
            ("exprs", json!(exprs)),
        ]))
    }
    pub(super) fn expression(&mut self, min: u32) -> R<Value> {
        self.depth += 1;
        if self.depth > 80 {
            return self.fail("표현식 중첩이 너무 깊습니다.");
        }
        let t = self.take()?;
        let first = t.chars().next().unwrap_or(' ');
        let second_digit = t.chars().nth(1).is_some_and(|c| c.is_ascii_digit());
        let mut node;
        if matches!(t.as_str(), "!" | "~" | "-" | "+" | "*" | "&" | "++" | "--") {
            let a = self.expression(13)?;
            node = object(vec![("type", json!("unary")), ("op", json!(t)), ("a", a)]);
        } else if t == "sizeof" {
            if self.peek(0) == "(" {
                self.take()?;
                if self.cast_ahead() {
                    let base = self.spec()?;
                    let pointer = self.peek(0) == "*";
                    if pointer {
                        self.take()?;
                    }
                    self.expect(")")?;
                    node = object(vec![
                        ("type", json!("sizeofType")),
                        ("to", base["type"].clone()),
                        ("pointer", json!(pointer)),
                    ]);
                    if truthy(base.get("enumSize")) {
                        set(&mut node, "enumSize", base["enumSize"].clone());
                    }
                } else {
                    let arg = self.expression(0)?;
                    self.expect(")")?;
                    node = object(vec![("type", json!("sizeofExpr")), ("arg", arg)]);
                }
            } else {
                let arg = self.expression(13)?;
                node = object(vec![("type", json!("sizeofExpr")), ("arg", arg)]);
            }
        } else if t == "(" {
            if self.cast_ahead() {
                let base = self.spec()?;
                let pointer = self.peek(0) == "*";
                if pointer {
                    self.take()?;
                }
                self.take()?;
                if truthy(base.get("port")) {
                    node = self.expression(13)?;
                } else {
                    let a = self.expression(13)?;
                    node = object(vec![
                        ("type", json!("cast")),
                        ("to", base["type"].clone()),
                        ("constant", base["constant"].clone()),
                        ("volatile", base["volatile"].clone()),
                        ("pointer", json!(pointer)),
                        ("a", a),
                    ]);
                }
            } else {
                node = self.expression(0)?;
                self.expect(")")?;
            }
        } else if first.is_ascii_digit() || (first == '.' && second_digit) {
            match number_literal(&t) {
                Ok((value, numeric)) => {
                    node = object(vec![
                        ("type", json!("literal")),
                        ("value", number(value)),
                        ("numericType", json!(numeric)),
                        ("raw", json!(t)),
                    ]);
                }
                Err(message) => return self.fail(&message),
            }
        } else if first == '"' {
            match json_string(&t) {
                Some(value) => {
                    node = object(vec![("type", json!("literal")), ("value", json!(value))])
                }
                None => return self.fail("문자열 형식이 잘못되었습니다."),
            }
        } else if first == '\'' {
            let raw: Vec<char> = t.chars().collect();
            let raw = &raw[1..raw.len() - 1];
            let c = if raw.first() == Some(&'\\') {
                match raw
                    .get(1..)
                    .map(|r| r.iter().collect::<String>())
                    .as_deref()
                {
                    Some("n") => Some('\n'),
                    Some("r") => Some('\r'),
                    Some("t") => Some('\t'),
                    Some("0") => Some('\0'),
                    Some("'") => Some('\''),
                    Some("\\") => Some('\\'),
                    _ => None,
                }
            } else {
                raw.first().copied()
            };
            let Some(c) = c else {
                return self.fail("문자 이스케이프가 잘못되었습니다.");
            };
            let mut units = [0u16; 2];
            let code = c.encode_utf16(&mut units)[0];
            node = object(vec![("type", json!("literal")), ("value", json!(code))]);
        } else if is_identifier(&t) {
            node = object(vec![("type", json!("name")), ("name", json!(t))]);
        } else {
            return self.fail_at(&format!("표현식 오류: {t}"), self.at - 1);
        }
        loop {
            if self.peek(0) == "(" {
                let args = self.arguments()?;
                node = object(vec![
                    ("type", json!("call")),
                    ("callee", node),
                    ("args", json!(args)),
                ]);
                continue;
            }
            if self.peek(0) == "[" {
                self.take()?;
                let index = self.expression(0)?;
                self.expect("]")?;
                node = object(vec![
                    ("type", json!("index")),
                    ("object", node),
                    ("index", index),
                ]);
                continue;
            }
            if matches!(self.peek(0), "." | "->") {
                let op = self.take()?;
                let key = self.identifier()?;
                node = object(vec![
                    ("type", json!("member")),
                    ("object", node),
                    ("key", json!(key)),
                    ("pointer", json!(op == "->")),
                ]);
                continue;
            }
            if matches!(self.peek(0), "++" | "--") {
                let op = self.take()?;
                node = object(vec![
                    ("type", json!("postfix")),
                    ("op", json!(op)),
                    ("a", node),
                ]);
                continue;
            }
            if self.peek(0) == "?" && min <= 2 {
                self.take()?;
                let yes = self.expression(0)?;
                self.expect(":")?;
                let no = self.expression(2)?;
                node = object(vec![
                    ("type", json!("conditional")),
                    ("test", node),
                    ("yes", yes),
                    ("no", no),
                ]);
                continue;
            }
            let op = self.peek(0).to_string();
            let Some(level) = precedence(&op).filter(|p| *p >= min) else {
                break;
            };
            self.take()?;
            let assign = level == 1;
            let b = self.expression(level + u32::from(!assign))?;
            node = object(vec![
                ("type", json!(if assign { "assign" } else { "binary" })),
                ("op", json!(op)),
                ("a", node),
                ("b", b),
            ]);
        }
        self.depth -= 1;
        Ok(node)
    }
    fn block(&mut self) -> R<Value> {
        self.expect("{")?;
        let constants = self.enum_constants.clone();
        let mut body = Vec::new();
        while self.peek(0) != "}" {
            if self.peek(0) == "<end>" {
                return self.fail("닫는 '}'가 없습니다.");
            }
            body.push(self.statement()?);
        }
        self.take()?;
        self.enum_constants = constants;
        Ok(object(vec![
            ("type", json!("block")),
            ("body", json!(body)),
        ]))
    }
    fn enum_statement(&mut self) -> R<Vec<Value>> {
        self.take()?;
        let mut tag = None;
        if self.peek(0) != "{" {
            let name = self.identifier()?;
            self.aliases.insert(name.clone(), "int".into());
            tag = Some(name);
        }
        let items = self.enum_body()?;
        self.enum_layout(&items, &[tag.as_deref()]);
        self.expect(";")?;
        Ok(items)
    }
    fn statement(&mut self) -> R<Value> {
        self.depth += 1;
        if self.depth > 80 {
            return self.fail("문장 중첩이 너무 깊습니다.");
        }
        let loc = self.location(self.at);
        let t = self.peek(0).to_string();
        let mut result;
        if t == ";" {
            self.take()?;
            result = object(vec![("type", json!("empty"))]);
        } else if t == "{" {
            result = self.block()?;
        } else if t == "if" {
            self.take()?;
            self.expect("(")?;
            let test = self.expression(0)?;
            self.expect(")")?;
            let yes = self.statement()?;
            let mut no = Value::Null;
            if self.peek(0) == "else" {
                self.take()?;
                no = self.statement()?;
            }
            result = object(vec![
                ("type", json!("if")),
                ("test", test),
                ("yes", yes),
                ("no", no),
            ]);
        } else if t == "switch" {
            self.take()?;
            self.expect("(")?;
            let discriminant = self.expression(0)?;
            self.expect(")")?;
            self.expect("{")?;
            let mut cases: Vec<(Value, Vec<Value>)> = Vec::new();
            while self.peek(0) != "}" {
                if self.peek(0) == "<end>" {
                    return self.fail("닫는 '}'가 없습니다.");
                }
                if self.peek(0) == "case" {
                    self.take()?;
                    let test = self.expression(0)?;
                    self.expect(":")?;
                    cases.push((test, Vec::new()));
                } else if self.peek(0) == "default" {
                    self.take()?;
                    self.expect(":")?;
                    cases.push((Value::Null, Vec::new()));
                } else {
                    if cases.is_empty() {
                        return self.fail("switch 내부 문장은 case 또는 default 뒤에 작성하세요.");
                    }
                    let statement = self.statement()?;
                    if let Some(last) = cases.last_mut() {
                        last.1.push(statement);
                    }
                }
            }
            self.take()?;
            let cases: Vec<Value> = cases
                .into_iter()
                .map(|(test, body)| object(vec![("test", test), ("body", json!(body))]))
                .collect();
            result = object(vec![
                ("type", json!("switch")),
                ("discriminant", discriminant),
                ("cases", json!(cases)),
            ]);
        } else if t == "while" {
            self.take()?;
            self.expect("(")?;
            let test = self.expression(0)?;
            self.expect(")")?;
            let body = self.statement()?;
            result = object(vec![
                ("type", json!("while")),
                ("test", test),
                ("body", body),
            ]);
        } else if t == "do" {
            self.take()?;
            let body = self.statement()?;
            self.expect("while")?;
            self.expect("(")?;
            let test = self.expression(0)?;
            self.expect(")")?;
            self.expect(";")?;
            result = object(vec![("type", json!("do")), ("test", test), ("body", body)]);
        } else if t == "for" {
            self.take()?;
            self.expect("(")?;
            let mut init = Value::Null;
            if self.peek(0) != ";" {
                if self.is_type() {
                    let base = self.spec()?;
                    let first = self.declarator(&base)?;
                    init = self.finish_declaration(first, &base, false)?;
                } else {
                    let expr = self.sequence()?;
                    init = object(vec![("type", json!("expression")), ("expr", expr)]);
                }
            }
            self.expect(";")?;
            let test = if self.peek(0) == ";" {
                object(vec![("type", json!("literal")), ("value", json!(1))])
            } else {
                self.expression(0)?
            };
            self.expect(";")?;
            let update = if self.peek(0) == ")" {
                Value::Null
            } else {
                self.sequence()?
            };
            self.expect(")")?;
            let body = self.statement()?;
            result = object(vec![
                ("type", json!("for")),
                ("init", init),
                ("test", test),
                ("update", update),
                ("body", body),
            ]);
        } else if t == "return" {
            self.take()?;
            let value = if self.peek(0) == ";" {
                Value::Null
            } else {
                self.expression(0)?
            };
            self.expect(";")?;
            result = object(vec![("type", json!("return")), ("value", value)]);
        } else if t == "break" || t == "continue" {
            self.take()?;
            self.expect(";")?;
            result = object(vec![("type", json!(t))]);
        } else if t == "enum" && (self.peek(1) == "{" || self.peek(2) == "{") {
            let declarations = self.enum_statement()?;
            result = object(vec![
                ("type", json!("declare")),
                ("declarations", json!(declarations)),
            ]);
        } else if self.is_type() {
            let base = self.spec()?;
            let first = self.declarator(&base)?;
            result = self.finish_declaration(first, &base, true)?;
        } else {
            let expr = self.sequence()?;
            result = object(vec![("type", json!("expression")), ("expr", expr)]);
            self.expect(";")?;
        }
        self.depth -= 1;
        set(&mut result, "loc", loc);
        Ok(result)
    }
    /// The fields between { and } of a struct definition.
    fn struct_body(&mut self) -> R<Vec<Value>> {
        self.expect("{")?;
        let mut fields = Vec::new();
        while self.peek(0) != "}" {
            if self.peek(0) == "union" && (self.peek(1) == "{" || self.peek(2) == "{") {
                return self.fail(
                    "구조체 안에 직접 쓴 union은 지원하지 않습니다. union을 먼저 typedef로 정의한 뒤 필드로 쓰세요.",
                );
            }
            let base = self.spec()?;
            loop {
                let mut d = self.declarator(&base)?;
                if truthy(d.get("pointer")) && self.peek(0) == "[" {
                    return self.fail("구조체의 포인터 배열 필드는 지원하지 않습니다.");
                }
                if self.peek(0) == "[" {
                    self.take()?;
                    let node = self.expression(0)?;
                    let size = self.constant_value(&node)?.0;
                    self.expect("]")?;
                    if size.fract() != 0.0 || !(1.0..=4096.0).contains(&size) {
                        return self.fail("구조체 배열 필드 크기는 1~4096입니다.");
                    }
                    set(&mut d, "array", json!(true));
                    set(&mut d, "size", number(size));
                }
                fields.push(d);
                if self.peek(0) != "," {
                    break;
                }
                self.take()?;
            }
            self.expect(";")?;
        }
        self.take()?;
        Ok(fields)
    }
    fn define_struct(
        &mut self,
        name: &str,
        fields: &Value,
        union_here: bool,
        same_as: Option<&str>,
    ) -> R<()> {
        if self.structs.contains_key(name) {
            return self.fail("구조체가 중복되었습니다.");
        }
        self.structs.insert(name.to_string(), fields.clone());
        if let Some(first) = same_as {
            self.same.push(json!([name, first]));
        }
        if union_here {
            let bad = fields.as_array().is_some_and(|list| {
                list.iter().any(|f| {
                    truthy(f.get("pointer")) || self.structs.contains_key(str_of(f, "type"))
                })
            });
            if bad {
                return self.fail("union의 멤버는 숫자형과 그 배열만 지원합니다.");
            }
            self.unions.insert(name.to_string(), json!(true));
        }
        Ok(())
    }
    pub(super) fn program(&mut self) -> R<()> {
        while self.peek(0) != "<end>" {
            if self.peek(0) == "typedef" && self.peek(1) == "enum" {
                let loc = self.location(self.at);
                self.take()?;
                self.take()?;
                let mut tag = None;
                if self.peek(0) != "{" {
                    let name = self.identifier()?;
                    self.aliases.insert(name.clone(), "int".into());
                    tag = Some(name);
                }
                let items = self.enum_body()?;
                let alias = self.identifier()?;
                self.enum_layout(&items, &[tag.as_deref(), Some(alias.as_str())]);
                self.expect(";")?;
                self.aliases.insert(alias, "int".into());
                self.globals.push(object(vec![
                    ("type", json!("declare")),
                    ("declarations", json!(items)),
                    ("loc", loc),
                ]));
                continue;
            }
            // typedef union { … } Name; / union Tag { … }; — read like a struct definition and marked as a union.
            let mut union_here = false;
            let typedef_union = self.peek(0) == "typedef" && self.peek(1) == "union";
            if typedef_union || (self.peek(0) == "union" && self.peek(2) == "{") {
                let i = if self.peek(0) == "typedef" {
                    self.at + 1
                } else {
                    self.at
                };
                if let Some(token) = self.tokens.get_mut(i) {
                    token.v = "struct".into();
                }
                union_here = true;
            }
            if self.peek(0) == "typedef" && self.peek(1) != "struct" {
                self.take()?;
                let base = self.spec()?;
                let d = self.declarator(&base)?;
                if truthy(d.get("pointer")) {
                    return self.fail("포인터 typedef는 지원하지 않습니다.");
                }
                self.expect(";")?;
                let fnptr = truthy(d.get("fnptr"));
                let to = if fnptr { &d } else { &base };
                self.aliases.insert(
                    str_of(&d, "name").to_string(),
                    str_of(to, "type").to_string(),
                );
                if truthy(base.get("enumSize")) && !fnptr {
                    let size = base["enumSize"].as_u64().unwrap_or(4) as u32;
                    self.enum_sizes.insert(
                        str_of(&d, "name").to_string(),
                        (size, truthy(base.get("enumSigned"))),
                    );
                }
                continue;
            }
            if self.peek(0) == "enum" && (self.peek(1) == "{" || self.peek(2) == "{") {
                let loc = self.location(self.at);
                let declarations = self.enum_statement()?;
                self.globals.push(object(vec![
                    ("type", json!("declare")),
                    ("declarations", json!(declarations)),
                    ("loc", loc),
                ]));
                continue;
            }
            // typedef struct { … } Name;  typedef struct Tag { … } Name;  typedef struct Tag Name;
            let named = self.peek(0) == "typedef"
                && self.peek(1) == "struct"
                && (self.peek(2) == "{"
                    || self.peek(3) == "{"
                    || (is_identifier(self.peek(3)) && self.peek(4) == ";"));
            if named {
                self.take()?;
                self.take()?;
                let tag = if self.peek(0) == "{" {
                    None
                } else {
                    Some(self.identifier()?)
                };
                if self.peek(0) == "{" {
                    let fields = json!(self.struct_body()?);
                    let name = self.identifier()?;
                    self.expect(";")?;
                    let mut first = None;
                    if let Some(tag) = tag.as_deref().filter(|tag| *tag != name) {
                        self.define_struct(tag, &fields, union_here, None)?;
                        first = Some(tag.to_string());
                    }
                    self.define_struct(&name, &fields, union_here, first.as_deref())?;
                } else {
                    let tag = tag.unwrap_or_default();
                    if !self.structs.contains_key(&tag) {
                        return self.fail("정의되지 않은 구조체입니다.");
                    }
                    let name = self.identifier()?;
                    self.expect(";")?;
                    if name != tag {
                        let fields = self.structs[&tag].clone();
                        self.define_struct(&name, &fields, union_here, Some(&tag))?;
                    }
                }
                continue;
            }
            if self.peek(0) == "struct" && self.peek(2) == "{" {
                self.take()?;
                let name = self.identifier()?;
                let fields = json!(self.struct_body()?);
                self.expect(";")?;
                self.define_struct(&name, &fields, union_here, None)?;
                continue;
            }
            if !self.is_type() {
                return self.fail("전역 변수 또는 함수 정의가 필요합니다.");
            }
            let loc = self.location(self.at);
            let base = self.spec()?;
            let d = self.declarator(&base)?;
            if self.peek(0) == "(" && str_of(&base, "type") != "LiquidCrystal" {
                self.take()?;
                let mut params = Vec::new();
                if self.peek(0) == "void" && self.peek(1) == ")" {
                    self.take()?;
                } else if self.peek(0) != ")" {
                    loop {
                        let spec = self.spec()?;
                        let mut p = self.declarator(&spec)?;
                        while self.peek(0) == "[" {
                            self.take()?;
                            if self.peek(0) != "]" {
                                self.expression(0)?;
                            }
                            self.expect("]")?;
                            set(&mut p, "pointer", json!(true));
                        }
                        params.push(p);
                        if self.peek(0) != "," {
                            break;
                        }
                        self.take()?;
                    }
                }
                self.expect(")")?;
                if self.peek(0) == ";" {
                    self.take()?;
                    continue;
                }
                let name = str_of(&d, "name").to_string();
                if self.functions.contains_key(&name) {
                    return self.fail(&format!("{name}() 함수가 중복되었습니다."));
                }
                let mut function = d;
                set(&mut function, "params", json!(params));
                set(&mut function, "loc", loc);
                let body = self.block()?;
                set(&mut function, "body", body);
                self.functions.insert(name, function);
            } else {
                let mut declaration = self.finish_declaration(d, &base, true)?;
                set(&mut declaration, "loc", loc);
                self.globals.push(declaration);
            }
        }
        // An FSP program starts at hal_entry(), an STM32 HAL program at main().
        let params = |f: Option<&Value>| {
            f.and_then(|f| f["params"].as_array())
                .is_some_and(|p| !p.is_empty())
        };
        let entry = self.options.entry.as_deref().unwrap_or("main");
        if self.options.hal {
            if !self.functions.contains_key(entry) {
                return self.fail(&if entry == "main" {
                    "int main(void) 함수를 작성하세요.".to_string()
                } else {
                    format!("void {entry}(void) 함수를 작성하세요.")
                });
            }
            if params(self.functions.get(entry)) {
                return self.fail(&format!("{entry}(void) 형식을 사용하세요."));
            }
        } else if !self.functions.contains_key("loop") {
            return self.fail("void loop() 함수를 작성하세요.");
        }
        for name in ["setup", "loop"] {
            if params(self.functions.get(name)) {
                return self.fail(&format!("{name}()에는 매개변수를 지정할 수 없습니다."));
            }
        }
        Ok(())
    }
}
/// `JSON.parse` of a string token: the text, or None where it is not JSON (an escape JSON does not have, a control
/// character, half of a surrogate pair).
fn json_string(token: &str) -> Option<String> {
    serde_json::from_str::<String>(token).ok()
}

/// `compile(source, options)`: the program, or what stopped the parser.
pub fn compile(source: &str, options: &Options) -> Result<Value, Stop> {
    let (tokens, line) = tokens(source, options.hal).map_err(Stop::Plain)?;
    let mut aliases: HashMap<String, String> =
        [("HAL_StatusTypeDef", "int"), ("GPIO_PinState", "int")]
            .into_iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
    aliases.extend(options.aliases.iter().cloned());
    let mut parser = Parser {
        tokens,
        at: 0,
        depth: 0,
        line,
        options,
        globals: Vec::new(),
        functions: Map::new(),
        structs: options.structs.clone(),
        unions: Map::new(),
        same: Vec::new(),
        aliases,
        enum_constants: HashMap::new(),
        enum_sizes: HashMap::new(),
    };
    parser.program()?;
    Ok(object(vec![
        ("globals", json!(parser.globals)),
        ("functions", Value::Object(parser.functions)),
        ("structs", Value::Object(parser.structs)),
        ("unions", Value::Object(parser.unions)),
        ("hal", json!(options.hal)),
        ("same", json!(parser.same)),
    ]))
}
/// The request of the JavaScript side: `[source, options]`. The answer is `{program}` or `{failed: {message,
/// location}}` (location null: the message is all of it).
/// The scalar conversions by name, for the tests: `[op, a, b, ta, tb]` of an operation, `[type, value]` of a conversion,
/// the text of a literal, the types of an expression.
pub fn call_types(name: &str, args: &[Value]) -> Option<Result<Value, String>> {
    let text = |i: usize| args.get(i).and_then(Value::as_str).unwrap_or("int");
    let number = |i: usize| args.get(i).and_then(Value::as_f64).unwrap_or(f64::NAN);
    Some(match name {
        "c_convert" => Ok(json!(convert(text(0), number(1)))),
        "c_promote" => Ok(json!(promote(text(0)))),
        "c_common_type" => Ok(json!(common_type(text(0), text(1)))),
        "c_arithmetic" => {
            arithmetic(text(0), number(1), number(2), text(3), text(4)).map(|v| json!(v))
        }
        "c_number_literal" => {
            number_literal(text(0)).map(|(v, t)| json!({"value": v, "numericType": t}))
        }
        _ => return None,
    })
}
pub fn call(args: &Value) -> Value {
    let source = args.get(0).and_then(Value::as_str);
    let Some(source) = source else {
        return json!({"failed": {"message": "코드 크기 한도를 넘었습니다.", "location": null}});
    };
    let o = args.get(1).cloned().unwrap_or(Value::Null);
    let text_of = |key: &str| o.get(key).and_then(Value::as_str).map(String::from);
    let options = Options {
        hal: truthy(o.get("hal")),
        structs: o
            .get("structs")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default(),
        aliases: o
            .get("aliases")
            .and_then(Value::as_object)
            .map(|m| {
                m.iter()
                    .map(|(k, v)| (k.clone(), v.as_str().unwrap_or("").to_string()))
                    .collect()
            })
            .unwrap_or_default(),
        source_map: o.get("sourceMap").and_then(Value::as_array).cloned(),
        filename: text_of("filename"),
        entry: text_of("entry"),
    };
    match compile(source, &options) {
        Ok(program) => json!({"program": program}),
        Err(Stop::At(message, location)) => {
            let file = location.get("file").map_or("undefined".into(), plain);
            let line = location.get("line").map_or("undefined".into(), plain);
            json!({"failed": {"message": format!("{file}:{line}: {message}"), "location": location}})
        }
        Err(Stop::Plain(message)) => json!({"failed": {"message": message, "location": null}}),
    }
}
/// A value as a template literal prints it.
pub fn plain(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Null => "null".into(),
        other => other.to_string(),
    }
}
