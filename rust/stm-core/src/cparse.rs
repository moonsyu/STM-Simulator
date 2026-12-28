//! The C parser of the built-in interpreter: `compile` of `src/parser.js` with the scalar conversions of
//! `src/c-types.js`, before the move (feature 62 stage 6). A bounded C-like parser: the source becomes tokens, the
//! tokens a program — global declarations, functions, structure definitions — as the tree the interpreter walks.
//!
//! The tree is the one the JavaScript parser built, key for key (the interpreter and the tools read its nodes by
//! name; the order of the keys is kept so a tree compares equal as text). Messages are the same texts. A source is
//! read as UTF-16 code units, as JavaScript strings are: the size limit and a character constant count in them.

use crate::jsval::{js_truthy, number};
use serde_json::{json, Map, Value};
use std::collections::HashMap;

mod numbers;
mod parser;
mod tokens;
pub use numbers::*;
pub use parser::*;
pub use tokens::*;

#[cfg(test)]
mod tests {
    use super::*;

    fn parsed(source: &str) -> Value {
        match compile(source, &Options::default()) {
            Ok(p) => p,
            Err(Stop::At(m, _)) | Err(Stop::Plain(m)) => panic!("{m}"),
        }
    }
    #[test]
    fn a_define_becomes_a_constant_of_the_type_its_value_looks_like() {
        let p = parsed("#define N 3\n#define F 1.5 // half\n#define S \"a//b\"\nvoid loop(){}");
        let declared = |i: usize| p["globals"][i]["declarations"][0].clone();
        assert_eq!(declared(0)["type"], "int");
        assert_eq!(declared(1)["type"], "double");
        assert_eq!(declared(1)["value"]["value"], 1.5);
        assert_eq!(declared(2)["type"], "char");
        assert_eq!(declared(2)["pointer"], true);
        assert_eq!(declared(2)["value"]["value"], "a//b");
    }
    #[test]
    fn numbers_keep_the_type_of_their_form() {
        assert_eq!(number_literal("0x10").unwrap(), (16.0, "int"));
        assert_eq!(number_literal("0b101u").unwrap(), (5.0, "uint32_t"));
        assert_eq!(number_literal("017").unwrap(), (15.0, "int"));
        assert_eq!(number_literal("4000000000").unwrap(), (4e9, "uint32_t"));
        assert_eq!(
            number_literal("0.1f").unwrap(),
            (f64::from(0.1f32), "float")
        );
        assert!(number_literal("09").is_err() && number_literal("0x100000000").is_err());
        assert!(number_literal("1.5u").is_err());
    }
    #[test]
    fn constant_arithmetic_is_that_of_32_bit_c() {
        assert_eq!(
            arithmetic("*", 65536.0, 65536.0, "int", "int").unwrap(),
            0.0
        );
        assert_eq!(
            arithmetic("-", 0.0, 1.0, "uint32_t", "int").unwrap(),
            4_294_967_295.0
        );
        assert_eq!(arithmetic(">>", -8.0, 1.0, "int", "int").unwrap(), -4.0);
        assert_eq!(arithmetic("/", -7.0, 2.0, "int", "int").unwrap(), -3.0);
        assert!(arithmetic("%", 1.0, 0.0, "int", "int").is_err());
        assert_eq!(convert("int8_t", 200.0), -56.0);
        assert_eq!(convert("uint16_t", -1.0), 65535.0);
    }
    #[test]
    fn an_enum_counts_on_and_a_struct_takes_its_fields() {
        let p = parsed("enum { A, B = 5, C };\ntypedef struct { int x, y; char name[4]; } P;\nvoid loop(){ P p; p.x = C; }");
        let items = &p["globals"][0]["declarations"];
        assert_eq!(items[2]["value"]["value"], 6);
        assert_eq!(p["structs"]["P"][2]["size"], 4);
        assert_eq!(
            p["functions"]["loop"]["body"]["body"][1]["expr"]["type"],
            "assign"
        );
    }
    #[test]
    fn a_message_names_the_file_and_line() {
        let Err(Stop::At(message, location)) =
            compile("void loop(){\n  int x = ;\n}", &Options::default())
        else {
            panic!("no error");
        };
        assert_eq!(message, "표현식 오류: ;");
        assert_eq!(location, json!({"file": "main.c", "line": 2}));
    }
}
