// SPDX-License-Identifier: GPL-3.0-or-later
mod adaptive;
mod modules;
mod numeric;
mod sequence;
use pyrs_bytecode::Unary;
use pyrs_object::{Array, List};
#[cfg(feature = "cranelift")]
mod jit;
use num_bigint::BigInt;
use pyrs_bytecode::{Code, Instruction as I, Op};
use pyrs_object::{Dict, Scalar as Item};
use std::{collections::HashMap, io::Write};
type Result<T> = std::result::Result<T, String>;
#[derive(Clone)]
enum Value<'a> {
    Int(BigInt),
    Small(i64),
    Float(f64),
    Module(&'a str),
    Matches(std::rc::Rc<std::cell::RefCell<modules::Matches>>),
    Match(String),
    Slice,
    List(List),
    Integers(Array<i64>),
    Floats(Array<f64>),
    ListIter(List, usize),
    Char(char),
    Tuple(std::rc::Rc<[Value<'a>]>),
    Str(String),
    Chars(String, usize),
    Dict(Dict),
    Bool(bool),
    None,
    Function(usize, usize, &'a Code),
    Builtin(&'static str),
    Range(i64, i64, i64),
}
use Value as V;
impl Value<'_> {
    fn scalar(&self) -> Result<Item> {
        Ok(match self {
            V::Int(n) => Item::Int(n.clone()),
            V::Small(n) => Item::Small(*n),
            V::Float(x) => Item::Float(*x),
            V::Char(c) => Item::Str(c.to_string()),
            V::Str(s) => Item::Str(s.clone()),
            V::Bool(b) => Item::Bool(*b),
            V::None => Item::None,
            _ => return Err("NotImplementedError: non-scalar container item".into()),
        })
    }
    fn from_item(item: Item) -> Self {
        match item {
            Item::Int(n) => i64::try_from(&n).map(V::Small).unwrap_or(V::Int(n)),
            Item::Small(n) => V::Small(n),
            Item::Float(x) => V::Float(x),
            Item::Bool(b) => V::Bool(b),
            Item::Str(s) => V::Str(s),
            Item::None => V::None,
        }
    }

    fn truth(&self) -> bool {
        match self {
            V::Small(n) => *n != 0,
            V::List(l) => !l.is_empty(),
            V::Integers(a) => !a.is_empty(),
            V::Floats(a) => !a.is_empty(),
            V::Float(x) => *x != 0.0,
            V::Tuple(v) => !v.is_empty(),
            V::Dict(d) => !d.is_empty(),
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
    fn repr(&self) -> Result<String> {
        match self {
            V::Char(c) => V::Str(c.to_string()).repr(),
            V::Str(s) => {
                let quote = if s.contains('\'') && !s.contains('"') {
                    '"'
                } else {
                    '\''
                };
                let mut out = String::new();
                out.push(quote);
                for ch in s.chars() {
                    match ch {
                        '\n' => out.push_str("\\n"),
                        '\r' => out.push_str("\\r"),
                        '\t' => out.push_str("\\t"),
                        '\\' => out.push_str("\\\\"),
                        c if c == quote => {
                            out.push('\\');
                            out.push(c)
                        }
                        c if c.is_control() && c as u32 <= 255 => {
                            out.push_str(&format!("\\x{:02x}", c as u32))
                        }
                        c => out.push(c),
                    }
                }
                out.push(quote);
                Ok(out)
            }
            _ => self.display(),
        }
    }
    fn display(&self) -> Result<String> {
        Ok(match self {
            V::Small(n) => n.to_string(),
            V::Char(c) => c.to_string(),
            V::Float(x) => {
                let mut text = format!("{x:?}");
                if let Some((mantissa, exponent)) = text.split_once('e') {
                    text = format!(
                        "{mantissa}e{:+03}",
                        exponent
                            .parse::<i32>()
                            .map_err(|_| "ValueError: exponent")?
                    );
                }
                text.to_lowercase()
            }
            V::List(l) => format!(
                "[{}]",
                l.snapshot()
                    .into_iter()
                    .map(|item| V::from_item(item).repr())
                    .collect::<Result<Vec<_>>>()?
                    .join(", ")
            ),
            V::Tuple(v) => {
                let mut parts = vec![];
                for item in v.iter() {
                    parts.push(item.repr()?);
                }
                format!(
                    "({}{})",
                    parts.join(", "),
                    if parts.len() == 1 { "," } else { "" }
                )
            }
            V::Int(n) => n.to_string(),
            V::Bool(true) => "True".into(),
            V::Bool(false) => "False".into(),
            V::None => "None".into(),
            V::Str(s) => s.clone(),
            _ => return Err("NotImplementedError: object display".into()),
        })
    }
}
#[derive(Clone, Copy)]
enum Scalar {
    Int(i64),
    Bool(bool),
}
impl Scalar {
    fn value(self) -> V<'static> {
        match self {
            Self::Int(n) => V::Small(n),
            Self::Bool(b) => V::Bool(b),
        }
    }
}
#[inline]
fn small_binary(a: i64, op: Op, b: i64) -> Option<V<'static>> {
    scalar_binary(a, op, b).map(Scalar::value)
}
// None requests the general integer path, including overflow and arithmetic errors.
#[inline]
fn scalar_binary(a: i64, op: Op, b: i64) -> Option<Scalar> {
    let n = match op {
        Op::Add => a.checked_add(b),
        Op::Sub => a.checked_sub(b),
        Op::Mul => a.checked_mul(b),
        Op::BitAnd => Some(a & b),
        Op::BitOr => Some(a | b),
        Op::BitXor => Some(a ^ b),
        Op::RShift if b >= 0 => Some(a >> b.min(63)),
        Op::FloorDiv if b > 0 && b.count_ones() == 1 => Some(a >> b.trailing_zeros()),
        Op::Mod if b > 0 && b.count_ones() == 1 => Some(a & (b - 1)),
        Op::FloorDiv | Op::Mod if b != 0 && !(a == i64::MIN && b == -1) => {
            let rem = a % b;
            let adjust = rem != 0 && (rem < 0) != (b < 0);
            Some(if matches!(op, Op::Mod) {
                if adjust { rem + b } else { rem }
            } else {
                a / b - i64::from(adjust)
            })
        }
        Op::Lt => return Some(Scalar::Bool(a < b)),
        Op::Le => return Some(Scalar::Bool(a <= b)),
        Op::Gt => return Some(Scalar::Bool(a > b)),
        Op::Ge => return Some(Scalar::Bool(a >= b)),
        Op::Eq => return Some(Scalar::Bool(a == b)),
        Op::Ne => return Some(Scalar::Bool(a != b)),
        _ => None,
    };
    n.map(Scalar::Int)
}
fn binary<'a>(a: V<'a>, op: Op, b: V<'a>) -> Result<V<'a>> {
    if matches!(op, Op::Is | Op::IsNot) {
        let equal = match (&a, &b) {
            (V::List(l), V::List(r)) => l.identical(r),
            (V::Integers(l), V::Integers(r)) => l.identical(r),
            (V::Floats(l), V::Floats(r)) => l.identical(r),
            (V::None, V::None) => true,
            (V::None, _) | (_, V::None) => false,
            (V::Bool(l), V::Bool(r)) => l == r,
            (V::Tuple(l), V::Tuple(r)) => std::rc::Rc::ptr_eq(l, r),
            _ => return Err("NotImplementedError: identity comparison".into()),
        };
        return Ok(V::Bool(equal != matches!(op, Op::IsNot)));
    }
    if matches!(op, Op::In | Op::NotIn) {
        let found = match b {
            V::Str(s) => match a {
                V::Str(x) => s.contains(&x),
                V::Char(c) => s.contains(c),
                _ => return Err("TypeError: expected a string".into()),
            },
            V::Dict(d) => d
                .get(a.scalar()?)
                .map_err(|_| "NotImplementedError: float key")?
                .is_some(),
            V::List(l) => {
                let mut found = false;
                for item in l.snapshot() {
                    if matches!(
                        binary(a.clone(), Op::Eq, V::from_item(item))?,
                        V::Bool(true)
                    ) {
                        found = true;
                        break;
                    }
                }
                found
            }
            _ => return Err("NotImplementedError: membership".into()),
        };
        return Ok(V::Bool(found != matches!(op, Op::NotIn)));
    }
    if matches!(op, Op::Eq | Op::Ne) && (matches!(a, V::None) || matches!(b, V::None)) {
        return Ok(V::Bool(
            (matches!(a, V::None) && matches!(b, V::None)) == matches!(op, Op::Eq),
        ));
    }
    if matches!(a, V::Float(_)) || matches!(b, V::Float(_)) {
        return numeric::float_op(numeric::number(&a)?, op, numeric::number(&b)?);
    }
    match (a, b) {
        (V::Char(c), b) => binary(V::Str(c.to_string()), op, b),
        (a, V::Char(c)) => binary(a, op, V::Str(c.to_string())),
        (V::Bool(b), r) => binary(V::Small(i64::from(b)), op, r),
        (l, V::Bool(b)) => binary(l, op, V::Small(i64::from(b))),

        (V::Small(a), V::Small(b)) if matches!(op, Op::Div) => {
            numeric::float_op(a as f64, op, b as f64)
        }
        (V::List(l), V::Small(n)) | (V::Small(n), V::List(l)) if matches!(op, Op::Mul) => {
            let mut items = vec![];
            if n > 0 && !l.is_empty() {
                let n = usize::try_from(n).map_err(|_| "OverflowError: repeat count")?;
                if l.len().saturating_mul(n) > 2_000_000 {
                    return Err("MemoryError: list too large".into());
                }
                let values = l.snapshot();
                for _ in 0..n {
                    items.extend_from_slice(&values)
                }
            }
            Ok(V::List(List::new(items)))
        }
        (V::Str(a), V::Str(b)) if matches!(op, Op::Eq | Op::Ne) => {
            Ok(V::Bool((a == b) == matches!(op, Op::Eq)))
        }

        (V::Small(a), V::Small(b)) => {
            if let Some(value) = small_binary(a, op, b) {
                return Ok(value);
            }
            binary(V::Int(a.into()), op, V::Int(b.into()))
        }
        (V::Small(a), b) => binary(V::Int(a.into()), op, b),
        (a, V::Small(b)) => binary(a, op, V::Int(b.into())),
        (V::Int(a), V::Int(b)) => Ok(match op {
            Op::Add => V::Int(a + b),
            Op::Sub => V::Int(a - b),
            Op::Mul => V::Int(a * b),
            Op::BitAnd => V::Int(a & b),
            Op::BitOr => V::Int(a | b),
            Op::BitXor => V::Int(a ^ b),
            Op::LShift => {
                if b < BigInt::ZERO {
                    return Err("ValueError: negative shift count".into());
                }
                let shift = u64::try_from(b).map_err(|_| "OverflowError: shift count")?;
                if shift > 16_000_000 {
                    return Err("MemoryError: shift too large".into());
                }
                V::Int(a << shift)
            }
            Op::RShift => {
                if b < BigInt::ZERO {
                    return Err("ValueError: negative shift count".into());
                }
                let shift = u64::try_from(b).unwrap_or(u64::MAX).min(a.bits());
                V::Int(a >> shift)
            }
            Op::FloorDiv | Op::Mod => {
                if b == BigInt::ZERO {
                    return Err("ZeroDivisionError: integer division or modulo by zero".into());
                }
                let rem = &a % &b;
                let adjust = rem != BigInt::ZERO && rem.sign() != b.sign();
                V::Int(if matches!(op, Op::Mod) {
                    if adjust { rem + b } else { rem }
                } else {
                    a / b - u8::from(adjust)
                })
            }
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
            Op::Div => {
                return numeric::float_op(
                    numeric::number(&V::Int(a))?,
                    op,
                    numeric::number(&V::Int(b))?,
                );
            }
            Op::Lt => V::Bool(a < b),
            Op::Le => V::Bool(a <= b),
            Op::Gt => V::Bool(a > b),
            Op::Ge => V::Bool(a >= b),
            Op::Eq => V::Bool(a == b),
            Op::Ne => V::Bool(a != b),
            _ => return Err("NotImplementedError: integer operation".into()),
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
        ("list", []) => Ok(V::List(List::default())),
        ("list", [arg]) => Ok(V::List(sequence::list(arg.clone())?)),
        ("int", [V::Small(n)]) => Ok(V::Small(*n)),
        ("int", [V::Float(x)]) if *x >= i64::MIN as f64 && *x < 9223372036854775808.0 => {
            Ok(V::Small(*x as i64))
        }
        ("int", [arg]) => Ok(V::from_item(Item::Int(numeric::integer(arg)?))),
        ("float", [V::Str(s)]) => s
            .trim()
            .parse::<f64>()
            .map(V::Float)
            .map_err(|_| "ValueError: invalid float".into()),
        ("float", [arg]) => Ok(V::Float(numeric::number(arg)?)),
        ("len", [V::Integers(a)]) => Ok(V::Small(a.len() as i64)),
        ("len", [V::Floats(a)]) => Ok(V::Small(a.len() as i64)),
        ("len", [V::List(l)]) => Ok(V::Small(l.len() as i64)),
        ("len", [V::Char(_)]) => Ok(V::Small(1)),
        ("ord", [V::Char(c)]) => Ok(V::Small(*c as i64)),
        ("len", [V::Dict(d)]) => Ok(V::Int(d.len().into())),
        ("ord", [V::Str(s)]) => match (s.chars().next(), s.chars().nth(1)) {
            (Some(c), None) => Ok(V::Small(c as i64)),
            _ => Err("TypeError: ord() expected a character".into()),
        },
        ("len", [V::Tuple(items)]) => Ok(V::Int(items.len().into())),
        ("len", [V::Str(s)]) => Ok(V::Int(s.chars().count().into())),
        ("range", _) => {
            let nums = args
                .iter()
                .map(|a| match a {
                    V::Small(n) => Ok(*n),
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
    adaptive: adaptive::Adaptive,
    pc: usize,
    stack: Vec<V<'a>>,
    locals: Vec<Option<V<'a>>>,
}
impl<'a> Frame<'a> {
    fn new(code: &'a Code) -> Self {
        Self {
            code,
            adaptive: Default::default(),
            pc: 0,
            stack: vec![],
            locals: vec![],
        }
    }
    fn pop(&mut self) -> Result<V<'a>> {
        self.stack
            .pop()
            .ok_or_else(|| "SystemError: stack underflow".into())
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Engine {
    Vm,
    #[default]
    Adaptive,
    #[cfg(feature = "cranelift")]
    Cranelift,
}
impl std::str::FromStr for Engine {
    type Err = String;
    fn from_str(name: &str) -> Result<Self> {
        match name {
            "vm" => Ok(Self::Vm),
            "adaptive" => Ok(Self::Adaptive),
            #[cfg(feature = "cranelift")]
            "cranelift" | "jit" => Ok(Self::Cranelift),
            #[cfg(not(feature = "cranelift"))]
            "cranelift" | "jit" => {
                Err("Cranelift requires a build with --features cranelift".into())
            }
            _ => Err(format!("unsupported engine {name}")),
        }
    }
}
#[derive(Default, Debug)]
pub struct Stats {
    pub blocks_executed: u64,
    pub guard_failures: u64,
    pub frames_reused: u64,
    pub jit_compiled: u64,
    pub jit_rejected: u64,
    pub jit_entries: u64,
    pub jit_bailouts: u64,
    pub jit_ns: u128,
}
pub fn execute(code: &Code, output: &mut impl Write) -> Result<()> {
    execute_with_engine(code, output, Engine::default()).map(|_| ())
}
pub fn execute_with_engine(code: &Code, output: &mut impl Write, engine: Engine) -> Result<Stats> {
    Program::new(code, engine).run(output)
}

/// Retain machine code between independent runs, never Python objects.
pub struct Program<'a> {
    code: &'a Code,
    engine: Engine,
    #[cfg(feature = "cranelift")]
    jit: jit::Cache,
}
impl<'a> Program<'a> {
    pub fn new(code: &'a Code, engine: Engine) -> Self {
        Self {
            code,
            engine,
            #[cfg(feature = "cranelift")]
            jit: Default::default(),
        }
    }
    pub fn run(&mut self, output: &mut impl Write) -> Result<Stats> {
        dispatch(self, output)
    }
}

fn dispatch(program: &mut Program<'_>, output: &mut impl Write) -> Result<Stats> {
    let code = program.code;
    let engine = program.engine;
    let mut stats = Stats::default();
    let mut globals: HashMap<&str, V> = HashMap::new();
    let mut callers = Vec::new();
    let mut spare: Vec<Frame> = Vec::new();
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
            I::Small(n) => V::Small(*n),
            I::Float(x) => V::Float(*x),
            I::ImportModule(name) => V::Module(name),
            I::Slice => V::Slice,
            I::Copy => frame
                .stack
                .last()
                .ok_or("SystemError: missing operand")?
                .clone(),
            I::CopyIndex => {
                let [.., object, index] = frame.stack.as_slice() else {
                    return Err("SystemError: missing operands".into());
                };
                sequence::get(object.clone(), index.clone())?
            }
            I::StoreAugmented | I::SetIndex => {
                let (obj, idx, val) = if matches!(ins, I::StoreAugmented) {
                    let value = frame.pop()?;
                    let index = frame.pop()?;
                    (frame.pop()?, index, value)
                } else {
                    let index = frame.pop()?;
                    (frame.pop()?, index, frame.pop()?)
                };
                sequence::set(obj, idx, val)?;
                continue;
            }
            I::Unary(op) => {
                let x = frame.pop()?;
                match (op, x) {
                    (Unary::Not, x) => V::Bool(!x.truth()),
                    (Unary::Neg, V::Float(x)) => V::Float(-x),
                    (Unary::Neg, x) => binary(V::Small(0), Op::Sub, x)?,
                    (Unary::Pos, x @ (V::Float(_) | V::Int(_) | V::Small(_))) => x,
                    (Unary::Pos, V::Bool(x)) => V::Small(i64::from(x)),
                    (Unary::Invert, x @ (V::Small(_) | V::Int(_) | V::Bool(_))) => {
                        V::Int(!numeric::integer(&x)?)
                    }
                    _ => return Err("TypeError: invalid unary operand".into()),
                }
            }
            I::CompareNext(op, target) => {
                let right = frame.pop()?;
                let result = binary(frame.pop()?, *op, right.clone())?;
                if result.truth() {
                    right
                } else {
                    frame.pc = *target;
                    result
                }
            }
            I::List(count) => {
                let start = frame
                    .stack
                    .len()
                    .checked_sub(*count)
                    .ok_or("SystemError: missing items")?;
                V::List(List::new(
                    frame
                        .stack
                        .drain(start..)
                        .map(|v| v.scalar())
                        .collect::<Result<_>>()?,
                ))
            }
            I::Unpack(count) => {
                let values = match frame.pop()? {
                    V::Tuple(t) => t.to_vec(),
                    x => sequence::list(x)?
                        .snapshot()
                        .into_iter()
                        .map(V::from_item)
                        .collect(),
                };
                if values.len() != *count {
                    return Err("ValueError: incorrect number of values to unpack".into());
                }
                frame.stack.extend(values.into_iter().rev());
                continue;
            }
            I::Dict(count) => {
                let d = Dict::default();
                let start = frame
                    .stack
                    .len()
                    .checked_sub(count.checked_mul(2).ok_or("SystemError: invalid count")?)
                    .ok_or("SystemError: missing items")?;
                for pair in frame.stack[start..].as_chunks::<2>().0 {
                    d.set(pair[0].scalar()?, pair[1].scalar()?)
                        .map_err(|_| "NotImplementedError: float key")?;
                }
                frame.stack.truncate(start);
                V::Dict(d)
            }
            I::Method(name, argc) => {
                let start = frame
                    .stack
                    .len()
                    .checked_sub(*argc)
                    .ok_or("SystemError: missing arguments")?;
                let obj = start
                    .checked_sub(1)
                    .ok_or("SystemError: missing receiver")?;
                let value = match (&frame.stack[obj], name.as_str(), &frame.stack[start..]) {
                    (V::Module("pyrs"), kind @ ("i64array" | "f64array"), [size]) => {
                        sequence::array(kind, size)?
                    }
                    (V::Module("json"), "loads", [V::Str(text)]) => modules::loads(text)?,
                    (V::Module("re"), "finditer", [V::Str(pattern), V::Str(text)]) => {
                        V::Matches(std::rc::Rc::new(std::cell::RefCell::new(
                            modules::Matches::new(pattern, text)?,
                        )))
                    }
                    (V::Match(text), "group", [] | [V::Small(0)]) => V::Str(text.clone()),
                    (V::Module("math"), "sqrt", [x]) => {
                        let x = numeric::number(x)?;
                        if x < 0.0 {
                            return Err("ValueError: math domain error".into());
                        }
                        V::Float(x.sqrt())
                    }
                    (V::List(l), "append", [x]) => {
                        l.append(x.scalar()?);
                        V::None
                    }
                    (V::Dict(d), "get", [key] | [key, _]) => d
                        .get(key.scalar()?)
                        .map_err(|_| "NotImplementedError: float key")?
                        .map(V::from_item)
                        .unwrap_or_else(|| frame.stack.get(start + 1).cloned().unwrap_or(V::None)),
                    (V::Str(s), "replace", [V::Str(old), V::Str(new)]) => {
                        if new.len() > old.len()
                            && s.match_indices(old)
                                .count()
                                .saturating_mul(new.len() - old.len())
                                .saturating_add(s.len())
                                > 64 * 1024 * 1024
                        {
                            return Err("MemoryError: string too large".into());
                        }
                        V::Str(s.replace(old, new))
                    }
                    _ => return Err(format!("NotImplementedError: method {name}")),
                };
                frame.stack.truncate(obj);
                value
            }
            I::Index => {
                let index = frame.pop()?;
                sequence::get(frame.pop()?, index)?
            }
            I::Tuple(count) => {
                let start = frame
                    .stack
                    .len()
                    .checked_sub(*count)
                    .ok_or("SystemError: missing tuple items")?;
                V::Tuple(frame.stack.split_off(start).into())
            }
            I::Function(argc, slots, body) => V::Function(*argc, *slots, body),
            I::Local(slot) => {
                let local = frame
                    .locals
                    .get(*slot)
                    .and_then(Option::as_ref)
                    .ok_or("UnboundLocalError: local variable referenced before assignment")?;
                if let V::Small(n) = local {
                    // Consume only consecutive, successful integer operations.
                    // On overflow leave PC at the literal for normal BigInt dispatch.
                    let mut value = V::Small(*n);
                    while let (V::Small(left), [I::Small(right), I::Binary(op), ..]) =
                        (&value, &frame.code[frame.pc..])
                    {
                        let Some(result) = small_binary(*left, *op, *right) else {
                            break;
                        };
                        frame.pc += 2;
                        value = result;
                    }
                    match frame.code.get(frame.pc) {
                        Some(I::JumpFalse(target)) => {
                            frame.pc = if value.truth() { frame.pc + 1 } else { *target };
                            continue;
                        }
                        Some(I::SetLocal(dest)) => {
                            *frame
                                .locals
                                .get_mut(*dest)
                                .ok_or("SystemError: invalid local")? = Some(value);
                            frame.pc += 1;
                            continue;
                        }
                        _ => value,
                    }
                } else {
                    local.clone()
                }
            }
            I::SetLocal(slot) => {
                let v = frame.pop()?;
                *frame
                    .locals
                    .get_mut(*slot)
                    .ok_or("SystemError: invalid local")? = Some(v);
                continue;
            }
            I::Store(n) => {
                globals.insert(n.as_str(), frame.pop()?);
                continue;
            }
            I::Load(n) => {
                if let Some(v) = globals.get(n.as_str()) {
                    v.clone()
                } else {
                    match n.as_str() {
                        "print" => V::Builtin("print"),
                        "range" => V::Builtin("range"),
                        "len" => V::Builtin("len"),
                        "ord" => V::Builtin("ord"),
                        "list" => V::Builtin("list"),
                        "int" => V::Builtin("int"),
                        "float" => V::Builtin("float"),
                        _ => return Err(format!("NameError: name '{n}' is not defined")),
                    }
                }
            }
            I::Pop => {
                frame.pop()?;
                continue;
            }
            I::Binary(op) => {
                if let [.., V::Float(a), V::Float(b)] = frame.stack.as_slice()
                    && matches!(op, Op::Add | Op::Sub | Op::Mul | Op::Div)
                {
                    let result = numeric::float_op(*a, *op, *b)?;
                    frame.stack.pop();
                    *frame
                        .stack
                        .last_mut()
                        .ok_or("SystemError: missing operand")? = result;
                    continue;
                }
                // Keep the result in the left operand slot without moving two owned values.
                if let [.., V::Small(a), V::Small(b)] = frame.stack.as_slice()
                    && let Some(result) = small_binary(*a, *op, *b)
                {
                    frame.stack.pop();
                    *frame
                        .stack
                        .last_mut()
                        .ok_or("SystemError: missing operand")? = result;
                    continue;
                }
                let b = frame.pop()?;
                binary(frame.pop()?, *op, b)?
            }
            I::Jump(pc) => {
                #[cfg(feature = "cranelift")]
                if engine == Engine::Cranelift
                    && *pc < frame.pc
                    && !frame.locals.is_empty()
                    && program.jit.try_loop(
                        frame.code,
                        *pc,
                        frame.pc - 1,
                        &mut frame.locals,
                        &mut frame.stack,
                        &mut stats,
                    )
                {
                    // The single native exit is the instruction after the backedge.
                    continue;
                }
                frame.pc =
                    if engine == Engine::Adaptive && *pc < frame.pc && !frame.locals.is_empty() {
                        frame
                            .adaptive
                            .backedge(frame.code, *pc, &mut frame.locals, &mut stats)
                    } else {
                        *pc
                    };
                continue;
            }
            I::JumpTrue(pc) => {
                if frame.pop()?.truth() {
                    frame.pc = *pc
                }
                continue;
            }
            I::JumpFalse(pc) => {
                if !frame.pop()?.truth() {
                    frame.pc = *pc
                }
                continue;
            }
            I::Iter => {
                if matches!(frame.stack.last(), Some(V::Matches(_))) {
                    continue;
                }
                if let Some(V::List(l)) = frame.stack.last_mut() {
                    let iter = V::ListIter(l.clone(), 0);
                    frame.pop()?;
                    frame.stack.push(iter);
                    continue;
                }
                if matches!(frame.stack.last(), Some(V::Str(_)))
                    && let V::Str(s) = frame.pop()?
                {
                    frame.stack.push(V::Chars(s, 0));
                    continue;
                }
                if !matches!(frame.stack.last(), Some(V::Range(..))) {
                    return Err("NotImplementedError: iterable".into());
                }
                continue;
            }
            I::Next(end) => {
                if let Some(V::Matches(matches)) = frame.stack.last_mut() {
                    let item = matches.borrow_mut().next()?;
                    if let Some(item) = item {
                        frame.stack.push(item)
                    } else {
                        frame.stack.pop();
                        frame.pc = *end
                    }
                    continue;
                }
                if let Some(V::ListIter(l, pos)) = frame.stack.last_mut() {
                    if let Some(item) = l.get(*pos) {
                        *pos += 1;
                        frame.stack.push(V::from_item(item))
                    } else {
                        frame.stack.pop();
                        frame.pc = *end
                    }
                    continue;
                }
                if let Some(V::Chars(s, pos)) = frame.stack.last_mut() {
                    if let Some(ch) = s[*pos..].chars().next() {
                        *pos += ch.len_utf8();
                        frame.stack.push(V::Char(ch));
                    } else {
                        frame.stack.pop();
                        frame.pc = *end
                    }
                    continue;
                }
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
                V::Small(a)
            }
            I::Call(argc) => {
                let start = frame
                    .stack
                    .len()
                    .checked_sub(*argc)
                    .ok_or("SystemError: missing arguments")?;
                let callee = start
                    .checked_sub(1)
                    .ok_or("SystemError: missing callable")?;
                match frame.stack[callee] {
                    V::Builtin(name) => {
                        let result = builtin(name, &frame.stack[start..], output)?;
                        frame.stack.truncate(callee);
                        result
                    }
                    V::Function(arity, slots, body) => {
                        if callers.len() >= 990 {
                            return Err("RecursionError: maximum recursion depth exceeded".into());
                        }
                        if *argc != arity {
                            return Err("TypeError: wrong argument count".into());
                        }
                        let mut next = if let Some(reused) = spare.pop() {
                            stats.frames_reused += 1;
                            reused
                        } else {
                            Frame::new(body)
                        };
                        next.code = body;
                        next.pc = 0;
                        next.locals.reserve(slots);
                        next.locals.extend(frame.stack.drain(start..).map(Some));
                        frame.stack.pop();
                        next.locals.resize(slots, None);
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
                    return Ok(stats);
                };
                // Keep only empty buffers. A return inside a for loop can
                // leave live iterators on the stack.
                if spare.len() < 64 && frame.stack.capacity() + frame.locals.capacity() <= 1024 {
                    frame.stack.clear();
                    frame.locals.clear();
                    frame.adaptive = Default::default();
                    spare.push(frame);
                }
                frame = parent;
                result
            }
        };
        frame.stack.push(value);
    }
}
