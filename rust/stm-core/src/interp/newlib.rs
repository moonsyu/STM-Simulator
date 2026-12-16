//! The project's own newlib hooks on the built-in interpreter (feature 44): with `_write` (or an `__io_putchar` of its
//! own) printf goes through it, as on the board, and scanf and getchar read with `_read` (or `__io_getchar`). Both the
//! STM32 HAL and the Renesas FSP adapters use it.

use super::exec::{invoke, Run};
use super::{fail, Machine, Value, R};
use crate::cparse::to_int32;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

/// How printf leaves the program: straight to the console, through `_write`, or through `__io_putchar`.
#[derive(Clone, Copy, Default, PartialEq)]
enum Out {
    #[default]
    Console,
    Write,
    Putchar,
}
#[derive(Default)]
pub struct Newlib {
    out: Out,
    in_stdio: Cell<bool>,
    unbuffered: Cell<bool>,
    stdout: RefCell<String>,
}
fn num(n: f64) -> Value {
    Value::Num(n)
}
fn text(s: &str) -> Value {
    Value::Str(Rc::from(s))
}
fn raw(v: &Value) -> f64 {
    v.num().unwrap_or(f64::NAN)
}
fn function(m: &Machine, name: &str) -> Option<Rc<str>> {
    let name: Rc<str> = Rc::from(name);
    m.program.functions.contains_key(&name).then_some(name)
}
impl Newlib {
    /// `out`: 1 when the program has `_write`, 2 when it has an `__io_putchar` of its own.
    pub fn new(out: u32) -> Rc<Newlib> {
        Rc::new(Newlib {
            out: match out {
                1 => Out::Write,
                2 => Out::Putchar,
                _ => Out::Console,
            },
            ..Newlib::default()
        })
    }
    /// The program has a hook for what it prints.
    pub fn hooked(&self) -> bool {
        self.out != Out::Console
    }
    /// The program's hook runs now: what it prints itself goes to the console.
    pub fn in_hook(&self) -> bool {
        self.in_stdio.get()
    }
    /// printf / puts / putchar / fflush with the project's own hook: newlib calls `_write` with the text. stdout is line
    /// buffered, as newlib's is: the text goes out at a line end, when 1024 characters have gathered, on
    /// fflush(stdout), with setvbuf(stdout, NULL, _IONBF, 0) at once, and before input is read.
    async fn print(&self, m: &Rc<Machine>, name: &str, args: &[Value]) -> R<f64> {
        let first = args.first().cloned().unwrap_or(Value::Undefined);
        let (line, result) = match name {
            "printf" => {
                let out = m.format_printf(args)?;
                (String::from_utf16_lossy(&out), out.len() as f64)
            }
            "puts" => {
                if args.len() != 1 {
                    return fail("puts는 문자열 하나가 필요합니다.");
                }
                let out = m.c_text(&first)?;
                (
                    String::from_utf16_lossy(&out) + "\n",
                    out.len() as f64 + 1.0,
                )
            }
            "putchar" => {
                let Value::Num(n) = first else {
                    return fail("putchar: 문자 값이 필요합니다.");
                };
                let code = to_int32(n) as u8;
                (char::from(code).to_string(), f64::from(code))
            }
            _ => (String::new(), 0.0),
        };
        self.stdout.borrow_mut().push_str(&line);
        let cut = {
            let all = self.stdout.borrow();
            if name == "fflush" || self.unbuffered.get() || all.encode_utf16().count() >= 1024 {
                all.len()
            } else {
                all.rfind('\n').map_or(0, |i| i + 1)
            }
        };
        self.flush(m, cut).await?;
        Ok(result)
    }
    async fn flush(&self, m: &Rc<Machine>, cut: usize) -> R<()> {
        let out: String = self.stdout.borrow_mut().drain(..cut).collect();
        if out.is_empty() || self.out == Out::Console {
            return Ok(());
        }
        self.in_stdio.set(true);
        let done = self.send(m, out.as_bytes()).await;
        self.in_stdio.set(false);
        done
    }
    async fn send(&self, m: &Rc<Machine>, bytes: &[u8]) -> R<()> {
        if self.out == Out::Putchar {
            for byte in bytes {
                invoke(m, Rc::from("__io_putchar"), vec![num(f64::from(*byte))]).await?;
            }
            return Ok(());
        }
        for part in bytes.chunks(128) {
            let cells = part.iter().map(|b| num(f64::from(*b))).collect();
            let buffer = m.pointer(Value::Array(m.array(cells, None)?));
            invoke(
                m,
                Rc::from("_write"),
                vec![num(1.0), buffer, num(part.len() as f64)],
            )
            .await?;
        }
        Ok(())
    }
    /// One character of input from the project's `_read` (newlib asks for a buffer; the lecture's `_read` fills one
    /// character with HAL_UART_Receive and echoes it) or `__io_getchar`. -1 when it gives nothing.
    async fn read(&self, m: &Rc<Machine>) -> R<f64> {
        if let Some(read) = function(m, "_read") {
            let buffer = m.pointer(Value::Array(m.array(vec![num(0.0)], None)?));
            let got = invoke(m, read, vec![num(0.0), buffer.clone(), num(1.0)]).await?;
            if !got.num().is_some_and(|n| n > 0.0) {
                return Ok(-1.0);
            }
            let value = m.get(&m.pointer_cell(buffer, &num(0.0))?)?;
            return Ok(f64::from(to_int32(raw(&value)) & 255));
        }
        let got = invoke(m, Rc::from("__io_getchar"), Vec::new()).await?;
        Ok(got
            .num()
            .filter(|n| *n >= 0.0)
            .map_or(-1.0, |n| f64::from(to_int32(n) & 255)))
    }
    /// scanf reads one line (up to Enter) and takes the values from it as sscanf does; getchar gives the next character.
    async fn input(&self, m: &Rc<Machine>, name: &str, args: &[Value]) -> R<Value> {
        if function(m, "_read")
            .or_else(|| function(m, "__io_getchar"))
            .is_none()
        {
            return fail(format!("{name}: 입력을 받는 _read(또는 __io_getchar)가 프로젝트에 없습니다. USER CODE 0에 _read를 넣어 HAL_UART_Receive로 한 글자를 받게 하세요."));
        }
        if m.atomic.get() != 0.0 {
            return fail(format!(
                "{name}: 인터럽트 콜백에서는 입력을 기다릴 수 없습니다."
            ));
        }
        let all = self.stdout.borrow().len();
        self.flush(m, all).await?;
        if name == "getchar" {
            return self.read(m).await.map(num);
        }
        let blank = ['\r', '\n', ' '];
        let mut line = String::new();
        while !line.trim_start_matches(blank).contains(['\r', '\n']) && line.chars().count() < 256 {
            let c = self.read(m).await?;
            if c < 0.0 {
                break;
            }
            line.push(char::from(c as u8));
        }
        let line = line.trim_start_matches(blank);
        if line.is_empty() {
            return Ok(num(-1.0));
        }
        let mut all = vec![text(line)];
        all.extend_from_slice(args);
        Ok(m.string_call("sscanf", &all)?.unwrap_or(Value::Undefined))
    }
    /// printf, puts, putchar, fflush, setvbuf, scanf and getchar.
    pub fn start(self: &Rc<Self>, m: &Rc<Machine>, name: &str, args: Vec<Value>) -> Run<Value> {
        let (me, m, name) = (self.clone(), m.clone(), name.to_string());
        Box::pin(async move {
            match &*name {
                "setvbuf" => {
                    me.unbuffered.set(args.get(2).map(raw) == Some(2.0));
                    Ok(num(0.0))
                }
                "scanf" | "getchar" => me.input(&m, &name, &args).await,
                _ => me.print(&m, &name, &args).await.map(num),
            }
        })
    }
}
