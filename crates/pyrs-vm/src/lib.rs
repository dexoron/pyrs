// SPDX-License-Identifier: GPL-3.0-or-later
use num_bigint::BigInt;
use pyrs_bytecode::{Code, Instruction as I, Op};
use std::{collections::HashMap, io::Write};
type Result<T> = std::result::Result<T, String>;
#[derive(Clone)]
enum Value<'a> {
    Int(BigInt),
    Str(String),
    Bool(bool),
    None,
    Function(&'a [String], &'a Code),
    Builtin(&'static str),
    Range(i64, i64, i64),
}
use Value as V;
impl Value<'_> {
    fn truth(&self) -> bool {
        match self {
            V::Int(n) => n != &BigInt::ZERO,
            V::Bool(b) => *b,
            V::None => false,
            V::Str(s) => !s.is_empty(),
            V::Range(a, b, s) => {
                if *s > 0 {
                    a < b
                } else {
                    a > b
                }
            }
            _ => true,
        }
    }
    fn display(&self) -> Result<String> {
        Ok(match self {
            V::Int(n) => n.to_string(),
            V::Bool(true) => "True".into(),
            V::Bool(false) => "False".into(),
            V::None => "None".into(),
            V::Str(s) => s.clone(),
            _ => return Err("NotImplementedError: object display".into()),
        })
    }
}
fn binary<'a>(a: V<'a>, op: Op, b: V<'a>) -> Result<V<'a>> {
    match (a, b) {
        (V::Int(a), V::Int(b)) => Ok(match op {
            Op::Add => V::Int(a + b),
            Op::Sub => V::Int(a - b),
            Op::Mul => V::Int(a * b),
            Op::Pow => {
                let n = u32::try_from(b).map_err(|_| "NotImplementedError: exponent")?;
                if a.bits().saturating_mul(n.into()) > 16_000_000 {
                    return Err("MemoryError: power too large".into());
                }
                V::Int(a.pow(n))
            }
            Op::Div if b == BigInt::ZERO => {
                return Err("ZeroDivisionError: division by zero".into());
            }
            Op::Div => return Err("NotImplementedError: floating point division".into()),
            Op::Lt => V::Bool(a < b),
            Op::Le => V::Bool(a <= b),
            Op::Gt => V::Bool(a > b),
            Op::Ge => V::Bool(a >= b),
            Op::Eq => V::Bool(a == b),
            Op::Ne => V::Bool(a != b),
        }),
        (V::Str(a), V::Str(b)) if matches!(op, Op::Add) => Ok(V::Str(a + &b)),
        (V::Str(s), V::Int(n)) | (V::Int(n), V::Str(s)) if matches!(op, Op::Mul) => {
            if s.is_empty() || n <= BigInt::ZERO {
                return Ok(V::Str(String::new()));
            }
            let count = usize::try_from(n).map_err(|_| "OverflowError: repeat count")?;
            if s.len().saturating_mul(count) > 64 * 1024 * 1024 {
                return Err("MemoryError: string too large".into());
            }
            Ok(V::Str(s.repeat(count)))
        }
        _ => Err("NotImplementedError: operand types".into()),
    }
}
fn builtin<'a>(name: &str, args: &[V<'a>], output: &mut impl Write) -> Result<V<'a>> {
    match (name, args) {
        ("print", _) => {
            let parts = args.iter().map(V::display).collect::<Result<Vec<_>>>()?;
            writeln!(output, "{}", parts.join(" ")).map_err(|e| format!("OSError: {e}"))?;
            Ok(V::None)
        }
        ("len", [V::Str(s)]) => Ok(V::Int(s.chars().count().into())),
        ("range", _) => {
            let nums = args
                .iter()
                .map(|a| match a {
                    V::Int(n) => i64::try_from(n).map_err(|_| "OverflowError: range argument"),
                    _ => Err("TypeError: expected integer"),
                })
                .collect::<std::result::Result<Vec<_>, _>>()?;
            match nums[..] {
                [end] => Ok(V::Range(0, end, 1)),
                [a, b] => Ok(V::Range(a, b, 1)),
                [_, _, 0] => Err("ValueError: range() arg 3 must not be zero".into()),
                [a, b, s] => Ok(V::Range(a, b, s)),
                _ => Err("TypeError: range arguments".into()),
            }
        }
        _ => Err(format!("TypeError: invalid arguments to {name}")),
    }
}
struct Frame<'a> {
    code: &'a Code,
    pc: usize,
    stack: Vec<V<'a>>,
    locals: HashMap<&'a str, V<'a>>,
}
impl<'a> Frame<'a> {
    fn new(code: &'a Code) -> Self {
        Self {
            code,
            pc: 0,
            stack: vec![],
            locals: HashMap::new(),
        }
    }
    fn pop(&mut self) -> Result<V<'a>> {
        self.stack
            .pop()
            .ok_or_else(|| "SystemError: stack underflow".into())
    }
}
pub fn execute(code: &Code, output: &mut impl Write) -> Result<()> {
    let mut globals = HashMap::new();
    let mut callers = Vec::new();
    let mut frame = Frame::new(code);
    loop {
        let ins = frame
            .code
            .get(frame.pc)
            .ok_or("SystemError: invalid instruction pointer")?;
        frame.pc += 1;
        let value = match ins {
            I::Int(s) => V::Int(s.parse().map_err(|_| "ValueError: integer")?),
            I::Str(s) => V::Str(s.clone()),
            I::Bool(b) => V::Bool(*b),
            I::None => V::None,
            I::Function(args, body) => V::Function(args, body),
            I::Store(n) => {
                let v = frame.pop()?;
                if callers.is_empty() {
                    globals.insert(n.as_str(), v);
                } else {
                    frame.locals.insert(n, v);
                }
                continue;
            }
            I::Load(n) => {
                if let Some(v) = frame.locals.get(n.as_str()) {
                    v.clone()
                } else if !callers.is_empty()
                    && frame
                        .code
                        .iter()
                        .any(|i| matches!(i,I::Store(local) if local==n))
                {
                    return Err(format!("UnboundLocalError: {n}"));
                } else if let Some(v) = globals.get(n.as_str()) {
                    v.clone()
                } else {
                    match n.as_str() {
                        "print" => V::Builtin("print"),
                        "range" => V::Builtin("range"),
                        "len" => V::Builtin("len"),
                        _ => return Err(format!("NameError: name '{n}' is not defined")),
                    }
                }
            }
            I::Pop => {
                frame.pop()?;
                continue;
            }
            I::Binary(op) => {
                let b = frame.pop()?;
                binary(frame.pop()?, *op, b)?
            }
            I::Jump(pc) => {
                frame.pc = *pc;
                continue;
            }
            I::JumpFalse(pc) => {
                if !frame.pop()?.truth() {
                    frame.pc = *pc
                }
                continue;
            }
            I::Iter => {
                if !matches!(frame.stack.last(), Some(V::Range(..))) {
                    return Err("NotImplementedError: iterable".into());
                }
                continue;
            }
            I::Next(end) => {
                let range = frame.pop()?;
                if !range.truth() {
                    frame.pc = *end;
                    continue;
                }
                let V::Range(a, b, s) = range else {
                    return Err("SystemError: invalid iterator".into());
                };
                frame
                    .stack
                    .push(V::Range(a.checked_add(s).unwrap_or(b), b, s));
                V::Int(a.into())
            }
            I::Call(argc) => {
                let start = frame
                    .stack
                    .len()
                    .checked_sub(*argc)
                    .ok_or("SystemError: missing arguments")?;
                let args = frame.stack.split_off(start);
                match frame.pop()? {
                    V::Builtin(name) => builtin(name, &args, output)?,
                    V::Function(params, body) => {
                        if callers.len() >= 990 {
                            return Err("RecursionError: maximum recursion depth exceeded".into());
                        }
                        if args.len() != params.len() {
                            return Err("TypeError: wrong argument count".into());
                        }
                        let mut next = Frame::new(body);
                        next.locals
                            .extend(params.iter().map(String::as_str).zip(args));
                        callers.push(frame);
                        frame = next;
                        continue;
                    }
                    _ => return Err("TypeError: object is not callable".into()),
                }
            }
            I::Return => {
                let result = frame.pop()?;
                let Some(parent) = callers.pop() else {
                    return Ok(());
                };
                frame = parent;
                result
            }
        };
        frame.stack.push(value);
    }
}
