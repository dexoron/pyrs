// SPDX-License-Identifier: GPL-3.0-or-later
mod adaptive;
mod compare;
mod fault;
mod function;
mod heap;
use fault::{Exception, Fault, Kind};
mod modules;
mod numeric;
mod sequence;
mod unwind;
use pyrs_bytecode::Unary;
use pyrs_object::{Array, List};
use unwind::{Reason, Scope};
#[cfg(feature = "cranelift")]
mod jit;
use num_bigint::BigInt;
use pyrs_bytecode::{Code, Instruction as I, Op};
use pyrs_object::{Dict, Scalar as Item, Set};
use std::{
    collections::{HashMap, HashSet},
    io::Write,
};
type Heap<'a> = pyrs_object::Heap<V<'a>>;
type Result<T> = std::result::Result<T, Fault>;
#[derive(Clone)]
enum Value<'a> {
    Int(BigInt),
    Small(i64),
    Float(f64),
    Module(&'a str),
    Export(modules::Export),
    Matches(std::rc::Rc<std::cell::RefCell<modules::Matches>>),
    Match(String),
    Slice(Box<[Value<'a>; 3]>),
    List(List<Value<'a>>),
    Integers(Array<i64>),
    Floats(Array<f64>),
    Iter(std::rc::Rc<std::cell::RefCell<sequence::Iter<'a>>>),
    DictView(Dict<Value<'a>>, sequence::View),
    Set(Set),
    Char(char),
    Tuple(std::rc::Rc<[Value<'a>]>),
    Str(String),
    Dict(Dict<Value<'a>>),
    Bool(bool),
    None,
    Function(std::rc::Rc<function::Callable<'a>>),
    Builtin(&'static str),
    ExceptionType(Kind),
    Exception(Exception),
    Range(i64, i64, i64),
}
use Value as V;
impl Value<'_> {
    fn matches_exception(&self, raised: Kind) -> Result<bool> {
        match self {
            V::ExceptionType(kind) => Ok(raised.matches(*kind)),
            V::Tuple(types) => {
                let mut matched = false;
                for item in types.iter() {
                    let V::ExceptionType(kind) = item else {
                        return Err(Kind::TypeError.error("expected an exception class"));
                    };
                    matched |= raised.matches(*kind);
                }
                Ok(matched)
            }
            _ => Err(Kind::TypeError.error("expected an exception class")),
        }
    }

    fn key(&self) -> Result<Item> {
        match self {
            V::List(_) | V::Dict(_) | V::Set(_) | V::Slice(_) => {
                Err(Kind::TypeError.error("unhashable type"))
            }
            _ => self.scalar(),
        }
    }

    fn scalar(&self) -> Result<Item> {
        Ok(match self {
            V::Int(n) => Item::Int(n.clone()),
            V::Small(n) => Item::Small(*n),
            V::Float(x) => Item::Float(*x),
            V::Char(c) => Item::Str(c.to_string()),
            V::Str(s) => Item::Str(s.clone()),
            V::Bool(b) => Item::Bool(*b),
            V::None => Item::None,
            _ => return Err(Fault::Unsupported("non-scalar container item".into())),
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
            V::DictView(d, _) => !d.is_empty(),
            V::Set(s) => !s.is_empty(),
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
    fn repr(&self, active: &mut HashSet<usize>, depth: usize) -> Result<String> {
        if depth > 256 {
            return Err(
                Kind::RecursionError.error("maximum recursion depth exceeded while getting repr")
            );
        }
        match self {
            V::Char(c) => V::Str(c.to_string()).repr(active, depth),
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
            V::Exception(e) => {
                let argument = if e.message.is_empty() {
                    String::new()
                } else {
                    V::Str(e.message.clone()).repr(active, depth + 1)?
                };
                Ok(format!("{:?}({argument})", e.kind))
            }
            _ => self.format_value(active, depth),
        }
    }
    fn display(&self) -> Result<String> {
        self.format_value(&mut HashSet::new(), 0)
    }
    fn format_value(&self, active: &mut HashSet<usize>, depth: usize) -> Result<String> {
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
                            .map_err(|_| Kind::ValueError.error("exponent"))?
                    );
                }
                text.to_lowercase()
            }
            V::List(l) => {
                if !active.insert(l.identity()) {
                    return Ok("[...]".into());
                }
                let mut parts = Vec::with_capacity(l.len());
                for item in l.snapshot() {
                    parts.push(item.repr(active, depth + 1)?);
                }
                active.remove(&l.identity());
                format!("[{}]", parts.join(", "))
            }
            V::Dict(d) => {
                if !active.insert(d.identity()) {
                    return Ok("{...}".into());
                }
                let mut parts = Vec::with_capacity(d.len());
                for i in 0..d.len() {
                    let (key, value) = d
                        .entry(i)
                        .ok_or(Fault::System("missing dictionary entry"))?;
                    parts.push(format!(
                        "{}: {}",
                        V::from_item(key).repr(active, depth + 1)?,
                        value.repr(active, depth + 1)?
                    ));
                }
                active.remove(&d.identity());
                format!("{{{}}}", parts.join(", "))
            }
            V::Set(s) if s.is_empty() => "set()".into(),
            V::Set(s) => {
                let mut parts = Vec::with_capacity(s.len());
                for i in 0..s.len() {
                    let item = s.get(i).ok_or(Fault::System("missing set entry"))?;
                    parts.push(V::from_item(item).repr(active, depth + 1)?);
                }
                format!("{{{}}}", parts.join(", "))
            }
            V::Tuple(v) => {
                let id = v.as_ptr() as usize;
                if !active.insert(id) {
                    return Ok("(...)".into());
                }
                let mut parts = vec![];
                for item in v.iter() {
                    parts.push(item.repr(active, depth + 1)?);
                }
                active.remove(&id);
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
            V::Exception(e) => e.message.clone(),
            V::ExceptionType(kind) => format!("<class '{kind:?}'>"),
            V::Str(s) => s.clone(),
            _ => return Err(Fault::Unsupported("object display".into())),
        })
    }
}
#[derive(Clone, Copy)]
enum Scalar {
    Int(i64),
    Bool(bool),
}
impl Scalar {
    fn value<'a>(self) -> V<'a> {
        match self {
            Self::Int(n) => V::Small(n),
            Self::Bool(b) => V::Bool(b),
        }
    }
}
#[inline]
fn small_binary<'a>(a: i64, op: Op, b: i64) -> Option<V<'a>> {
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
fn binary<'a>(heap: &mut Heap<'a>, a: V<'a>, op: Op, b: V<'a>) -> Result<V<'a>> {
    if matches!(op, Op::Is | Op::IsNot) {
        let equal = match (&a, &b) {
            (V::List(l), V::List(r)) => l.identical(r),
            (V::Dict(l), V::Dict(r)) => l.identical(r),
            (V::Set(l), V::Set(r)) => l.identical(r),
            (V::Iter(l), V::Iter(r)) => std::rc::Rc::ptr_eq(l, r),
            (V::Matches(l), V::Matches(r)) => std::rc::Rc::ptr_eq(l, r),
            (V::Integers(l), V::Integers(r)) => l.identical(r),
            (V::Floats(l), V::Floats(r)) => l.identical(r),
            (V::None, V::None) => true,
            (V::None, _) | (_, V::None) => false,
            (V::Bool(l), V::Bool(r)) => l == r,
            (V::Tuple(l), V::Tuple(r)) => std::rc::Rc::ptr_eq(l, r),
            (V::Function(l), V::Function(r)) => std::rc::Rc::ptr_eq(l, r),
            (V::Exception(l), V::Exception(r)) => std::rc::Rc::ptr_eq(&l.data, &r.data),
            (V::ExceptionType(l), V::ExceptionType(r)) => l == r,
            _ => return Err(Fault::Unsupported("identity comparison".into())),
        };
        return Ok(V::Bool(equal != matches!(op, Op::IsNot)));
    }
    if matches!(op, Op::In | Op::NotIn) {
        let found = match b {
            V::Str(s) => match a {
                V::Str(x) => s.contains(&x),
                V::Char(c) => s.contains(c),
                _ => return Err(Kind::TypeError.error("expected a string")),
            },
            V::Dict(d) => d
                .get(a.key()?)
                .map_err(|_| Fault::Unsupported("NaN key".into()))?
                .is_some(),
            V::Set(s) => s
                .contains(&a.key()?)
                .map_err(|_| Fault::Unsupported("NaN key".into()))?,
            V::Tuple(t) => {
                let mut found = false;
                for item in t.iter() {
                    if compare::equal(heap, &a, item)? {
                        found = true;
                        break;
                    }
                }
                found
            }
            V::List(l) => {
                let mut found = false;
                for item in l.snapshot() {
                    if compare::equal(heap, &a, &item)? {
                        found = true;
                        break;
                    }
                }
                found
            }
            _ => return Err(Fault::Unsupported("membership".into())),
        };
        return Ok(V::Bool(found != matches!(op, Op::NotIn)));
    }
    if matches!(op, Op::Eq | Op::Ne)
        && (matches!(a, V::List(_) | V::Tuple(_) | V::Dict(_) | V::Set(_))
            || matches!(b, V::List(_) | V::Tuple(_) | V::Dict(_) | V::Set(_)))
    {
        return Ok(V::Bool(compare::equal(heap, &a, &b)? == (op == Op::Eq)));
    }
    if matches!(op, Op::Eq | Op::Ne) && (matches!(a, V::None) || matches!(b, V::None)) {
        return Ok(V::Bool(
            (matches!(a, V::None) && matches!(b, V::None)) == matches!(op, Op::Eq),
        ));
    }
    if op.is_comparison() {
        match (&a, &b) {
            (V::Float(x), int @ (V::Small(_) | V::Bool(_) | V::Int(_))) => {
                return Ok(V::Bool(numeric::compare_mixed(int, *x, op, true)?));
            }
            (int @ (V::Small(_) | V::Bool(_) | V::Int(_)), V::Float(x)) => {
                return Ok(V::Bool(numeric::compare_mixed(int, *x, op, false)?));
            }
            _ => {}
        }
    }
    if matches!(a, V::Float(_)) || matches!(b, V::Float(_)) {
        return numeric::float_op(numeric::number(&a)?, op, numeric::number(&b)?);
    }
    match (a, b) {
        (V::Char(c), b) => binary(heap, V::Str(c.to_string()), op, b),
        (a, V::Char(c)) => binary(heap, a, op, V::Str(c.to_string())),
        (V::Bool(b), r) => binary(heap, V::Small(i64::from(b)), op, r),
        (l, V::Bool(b)) => binary(heap, l, op, V::Small(i64::from(b))),

        (V::Small(a), V::Small(b)) if matches!(op, Op::Div) => {
            numeric::float_op(a as f64, op, b as f64)
        }
        (V::List(l), V::Small(n)) | (V::Small(n), V::List(l)) if matches!(op, Op::Mul) => {
            let mut items = vec![];
            if n > 0 && !l.is_empty() {
                let n =
                    usize::try_from(n).map_err(|_| Kind::OverflowError.error("repeat count"))?;
                if l.len().saturating_mul(n) > 2_000_000 {
                    return Err(Kind::MemoryError.error("list too large"));
                }
                let values = l.snapshot();
                for _ in 0..n {
                    items.extend_from_slice(&values)
                }
            }
            Ok(V::List(heap.list(items)))
        }
        (V::Str(a), V::Str(b)) if matches!(op, Op::Eq | Op::Ne) => {
            Ok(V::Bool((a == b) == matches!(op, Op::Eq)))
        }

        (V::Small(a), V::Small(b)) => {
            if let Some(value) = small_binary(a, op, b) {
                return Ok(value);
            }
            binary(heap, V::Int(a.into()), op, V::Int(b.into()))
        }
        (V::Small(a), b) => binary(heap, V::Int(a.into()), op, b),
        (a, V::Small(b)) => binary(heap, a, op, V::Int(b.into())),
        (V::Int(a), V::Int(b)) => Ok(match op {
            Op::Add => V::Int(a + b),
            Op::Sub => V::Int(a - b),
            Op::Mul => V::Int(a * b),
            Op::BitAnd => V::Int(a & b),
            Op::BitOr => V::Int(a | b),
            Op::BitXor => V::Int(a ^ b),
            Op::LShift => {
                if b < BigInt::ZERO {
                    return Err(Kind::ValueError.error("negative shift count"));
                }
                let shift =
                    u64::try_from(b).map_err(|_| Kind::OverflowError.error("shift count"))?;
                if shift > 16_000_000 {
                    return Err(Kind::MemoryError.error("shift too large"));
                }
                V::Int(a << shift)
            }
            Op::RShift => {
                if b < BigInt::ZERO {
                    return Err(Kind::ValueError.error("negative shift count"));
                }
                let shift = u64::try_from(b).unwrap_or(u64::MAX).min(a.bits());
                V::Int(a >> shift)
            }
            Op::FloorDiv | Op::Mod => {
                if b == BigInt::ZERO {
                    return Err(Kind::ZeroDivisionError.error("division by zero"));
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
                let n = u32::try_from(b).map_err(|_| Fault::Unsupported("exponent".into()))?;
                if a.bits().saturating_mul(n.into()) > 16_000_000 {
                    return Err(Kind::MemoryError.error("power too large"));
                }
                V::Int(a.pow(n))
            }
            Op::Div if b == BigInt::ZERO => {
                return Err(Kind::ZeroDivisionError.error("division by zero"));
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
            _ => return Err(Fault::Unsupported("integer operation".into())),
        }),
        (V::Str(a), V::Str(b)) if matches!(op, Op::Add) => Ok(V::Str(a + &b)),
        (V::Str(s), V::Int(n)) | (V::Int(n), V::Str(s)) if matches!(op, Op::Mul) => {
            if s.is_empty() || n <= BigInt::ZERO {
                return Ok(V::Str(String::new()));
            }
            let count =
                usize::try_from(n).map_err(|_| Kind::OverflowError.error("repeat count"))?;
            if s.len().saturating_mul(count) > 64 * 1024 * 1024 {
                return Err(Kind::MemoryError.error("string too large"));
            }
            Ok(V::Str(s.repeat(count)))
        }
        _ => Err(Fault::Unsupported("operand types".into())),
    }
}
fn builtin<'a>(
    heap: &mut Heap<'a>,
    name: &str,
    args: &[V<'a>],
    output: &mut impl Write,
) -> Result<V<'a>> {
    match (name, args) {
        ("print", _) => {
            let parts = args.iter().map(V::display).collect::<Result<Vec<_>>>()?;
            writeln!(output, "{}", parts.join(" "))
                .map_err(|e| Kind::OSError.error(format!("{e}")))?;
            Ok(V::None)
        }
        ("list", []) => Ok(V::List(heap.list(Vec::new()))),
        ("list", [arg]) => Ok(V::List(heap.list(sequence::items(arg.clone())?))),
        ("iter", [arg]) => sequence::iterator(arg.clone()),
        ("next", [arg] | [arg, _]) => sequence::next(arg)?
            .or_else(|| args.get(1).cloned())
            .ok_or_else(|| Kind::StopIteration.error("")),
        ("set", []) => Ok(V::Set(Set::default())),
        ("set", [arg]) => {
            let set = Set::default();
            for item in sequence::items(arg.clone())? {
                set.add(item.key()?)
                    .map_err(|_| Fault::Unsupported("NaN key".into()))?;
            }
            Ok(V::Set(set))
        }
        ("dict", []) => Ok(V::Dict(heap.dict())),
        ("int", [V::Small(n)]) => Ok(V::Small(*n)),
        ("int", [V::Float(x)]) if *x >= i64::MIN as f64 && *x < 9223372036854775808.0 => {
            Ok(V::Small(*x as i64))
        }
        ("int", [arg]) => Ok(V::from_item(Item::Int(numeric::integer(arg)?))),
        ("float", [V::Str(s)]) => s
            .trim()
            .parse::<f64>()
            .map(V::Float)
            .map_err(|_| Kind::ValueError.error("invalid float")),
        ("float", [arg]) => Ok(V::Float(numeric::number(arg)?)),
        ("len", [V::Integers(a)]) => Ok(V::Small(a.len() as i64)),
        ("len", [V::Floats(a)]) => Ok(V::Small(a.len() as i64)),
        ("len", [V::List(l)]) => Ok(V::Small(l.len() as i64)),
        ("len", [V::Char(_)]) => Ok(V::Small(1)),
        ("ord", [V::Char(c)]) => Ok(V::Small(*c as i64)),
        ("len", [V::Dict(d) | V::DictView(d, _)]) => Ok(V::Int(d.len().into())),
        ("len", [V::Set(s)]) => Ok(V::Small(s.len() as i64)),
        ("ord", [V::Str(s)]) => match (s.chars().next(), s.chars().nth(1)) {
            (Some(c), None) => Ok(V::Small(c as i64)),
            _ => Err(Kind::TypeError.error("ord() expected a character")),
        },
        ("len", [V::Tuple(items)]) => Ok(V::Int(items.len().into())),
        ("len", [V::Str(s)]) => Ok(V::Int(s.chars().count().into())),
        ("range", _) => {
            let nums =
                args.iter()
                    .map(|a| match a {
                        V::Small(n) => Ok(*n),
                        V::Int(n) => i64::try_from(n)
                            .map_err(|_| Kind::OverflowError.error("range argument")),
                        _ => Err(Kind::TypeError.error("expected integer")),
                    })
                    .collect::<std::result::Result<Vec<_>, _>>()?;
            match nums[..] {
                [end] => Ok(V::Range(0, end, 1)),
                [a, b] => Ok(V::Range(a, b, 1)),
                [_, _, 0] => Err(Kind::ValueError.error("range() arg 3 must not be zero")),
                [a, b, s] => Ok(V::Range(a, b, s)),
                _ => Err(Kind::TypeError.error("range arguments")),
            }
        }
        _ => Err(Kind::TypeError.error(format!("invalid arguments to {name}"))),
    }
}
struct Frame<'a> {
    code: &'a Code,
    blocks: Vec<unwind::Block<'a>>,
    adaptive: adaptive::Adaptive,
    pc: usize,
    stack: Vec<V<'a>>,
    locals: Vec<Option<V<'a>>>,
}
impl<'a> Frame<'a> {
    fn new(code: &'a Code) -> Self {
        Self {
            code,
            blocks: vec![],
            adaptive: Default::default(),
            pc: 0,
            stack: vec![],
            locals: vec![],
        }
    }
    fn pop(&mut self) -> Result<V<'a>> {
        self.stack.pop().ok_or(Fault::System("stack underflow"))
    }

    fn record(&self, exception: &mut Exception) {
        if let Some(span) = self.code.location(self.pc.saturating_sub(1)) {
            exception.record(fault::TraceFrame {
                function: self.code.name.clone(),
                span,
            });
        }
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
    fn from_str(name: &str) -> std::result::Result<Self, String> {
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
pub fn execute(code: &Code, output: &mut impl Write) -> std::result::Result<(), String> {
    execute_with_engine(code, output, Engine::default()).map(|_| ())
}
pub fn execute_with_engine(
    code: &Code,
    output: &mut impl Write,
    engine: Engine,
) -> std::result::Result<Stats, String> {
    Program::new(code, engine).run(output)
}

/// Render Python diagnostics with the source available to the CLI.
pub fn execute_with_source(
    code: &Code,
    output: &mut impl Write,
    engine: Engine,
    filename: &str,
    source: &str,
) -> std::result::Result<Stats, String> {
    dispatch(&mut Program::new(code, engine), output)
        .map_err(|error| error.diagnostic(filename, source))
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
    pub fn run(&mut self, output: &mut impl Write) -> std::result::Result<Stats, String> {
        dispatch(self, output).map_err(|error| error.to_string())
    }
}

struct Execution<'a> {
    heap: Heap<'a>,
    stats: Stats,
    globals: HashMap<&'a str, V<'a>>,
    callers: Vec<Frame<'a>>,
    spare: Vec<Frame<'a>>,
    frame: Frame<'a>,
}

fn dispatch(program: &mut Program<'_>, output: &mut impl Write) -> Result<Stats> {
    let mut state = Execution {
        heap: Heap::default(),
        stats: Stats::default(),
        globals: HashMap::new(),
        callers: Vec::new(),
        spare: Vec::new(),
        frame: Frame::new(program.code),
    };
    loop {
        let mut exception = match state.run(program, output) {
            Ok(()) => return Ok(state.stats),
            Err(Fault::Python(mut exception)) => {
                if let Some(active) = state
                    .frame
                    .active_exception()
                    .or_else(|| state.callers.iter().rev().find_map(Frame::active_exception))
                {
                    exception.set_context(active);
                }
                state.frame.record(&mut exception);
                exception
            }
            Err(Fault::Propagate(exception)) => exception,
            Err(other) => return Err(other),
        };
        loop {
            match state
                .frame
                .transfer(Reason::Exception(exception), &mut state.globals)
            {
                Ok(_) => break,
                Err(Fault::Propagate(mut escaping)) => {
                    let Some(parent) = state.callers.pop() else {
                        return Err(Fault::Python(escaping));
                    };
                    state.frame = parent;
                    state.frame.record(&mut escaping);
                    exception = escaping;
                }
                Err(other) => return Err(other),
            }
        }
    }
}

impl<'a> Execution<'a> {
    fn run(&mut self, program: &mut Program<'a>, output: &mut impl Write) -> Result<()> {
        let engine = program.engine;
        let Self {
            heap,
            stats,
            globals,
            callers,
            spare,
            frame,
        } = self;
        loop {
            if heap.needs_collection() {
                heap::collect(
                    heap,
                    globals.values().cloned(),
                    callers.iter().chain(std::iter::once(&*frame)),
                );
            }
            let ins = frame
                .code
                .get(frame.pc)
                .ok_or(Fault::System("invalid instruction pointer"))?;
            frame.pc += 1;
            let value = match ins {
                I::Try(end) => {
                    frame.protect(*end, Scope::Try);
                    continue;
                }
                I::Finally { start, end } => {
                    frame.protect(*start, Scope::Finally { end: *end });
                    continue;
                }
                I::EnterHandler { end, binding } => {
                    frame.enter_handler(*end, binding.as_ref(), globals)?;
                    continue;
                }
                I::MatchException => {
                    let kind = frame.pop()?;
                    let Some(V::Exception(exception)) = frame.stack.last() else {
                        return Err(Fault::System("missing exception"));
                    };
                    V::Bool(kind.matches_exception(exception.kind)?)
                }
                I::Propagate => {
                    let V::Exception(exception) = frame.pop()? else {
                        return Err(Fault::System("missing exception"));
                    };
                    return Err(Fault::Propagate(exception));
                }
                I::Reraise => {
                    if let Some(exception) = frame.active_exception() {
                        return Err(Fault::Propagate(exception.clone()));
                    }
                    if let Some(exception) = callers.iter().rev().find_map(Frame::active_exception)
                    {
                        return Err(Fault::Python(exception.clone()));
                    }
                    return Err(Kind::RuntimeError.error("No active exception to reraise"));
                }
                I::Raise | I::RaiseFrom => {
                    let cause = if matches!(ins, I::RaiseFrom) {
                        Some(match frame.pop()? {
                            V::None => None,
                            V::Exception(exception) => Some(exception),
                            V::ExceptionType(kind) => Some(Exception::new(kind, String::new())),
                            _ => {
                                return Err(Kind::TypeError
                                    .error("exception causes must derive from BaseException"));
                            }
                        })
                    } else {
                        None
                    };
                    let mut exception = match frame.pop()? {
                        V::Exception(exception) => exception,
                        V::ExceptionType(kind) => Exception::new(kind, String::new()),
                        _ => {
                            return Err(
                                Kind::TypeError.error("exceptions must derive from BaseException")
                            );
                        }
                    };
                    if let Some(cause) = cause {
                        exception.set_cause(cause);
                    }
                    return Err(Fault::Python(exception));
                }
                I::Int(s) => V::Int(s.parse().map_err(|_| Kind::ValueError.error("integer"))?),
                I::Str(s) => V::Str(s.clone()),
                I::Bool(b) => V::Bool(*b),
                I::None => V::None,
                I::Small(n) => V::Small(*n),
                I::Float(x) => V::Float(*x),
                I::ImportModule(name) => V::Module(name),
                I::ImportFrom(module, name) => V::Export(modules::Export::lookup(module, name)?),
                I::Slice => {
                    let step = frame.pop()?;
                    let stop = frame.pop()?;
                    V::Slice(Box::new([frame.pop()?, stop, step]))
                }
                I::Copy => frame
                    .stack
                    .last()
                    .ok_or(Fault::System("missing operand"))?
                    .clone(),
                I::CopyIndex => {
                    let [.., object, index] = frame.stack.as_slice() else {
                        return Err(Fault::System("missing operands"));
                    };
                    sequence::get(heap, object.clone(), index.clone())?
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
                        (Unary::Neg, x) => binary(heap, V::Small(0), Op::Sub, x)?,
                        (Unary::Pos, x @ (V::Float(_) | V::Int(_) | V::Small(_))) => x,
                        (Unary::Pos, V::Bool(x)) => V::Small(i64::from(x)),
                        (Unary::Invert, x @ (V::Small(_) | V::Int(_) | V::Bool(_))) => {
                            V::Int(!numeric::integer(&x)?)
                        }
                        _ => return Err(Kind::TypeError.error("invalid unary operand")),
                    }
                }
                I::CompareNext(op, target) => {
                    let right = frame.pop()?;
                    let result = binary(heap, frame.pop()?, *op, right.clone())?;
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
                        .ok_or(Fault::System("missing items"))?;
                    V::List(heap.list(frame.stack.split_off(start)))
                }
                I::Unpack(count) => {
                    let values = match frame.pop()? {
                        V::Tuple(t) => t.to_vec(),
                        x => sequence::items(x)?,
                    };
                    if values.len() != *count {
                        return Err(Kind::ValueError.error("incorrect number of values to unpack"));
                    }
                    frame.stack.extend(values.into_iter().rev());
                    continue;
                }
                I::Set(count) => {
                    let set = Set::default();
                    let start = frame
                        .stack
                        .len()
                        .checked_sub(*count)
                        .ok_or(Fault::System("missing items"))?;
                    for item in frame.stack.drain(start..) {
                        set.add(item.key()?)
                            .map_err(|_| Fault::Unsupported("NaN key".into()))?;
                    }
                    V::Set(set)
                }
                I::Dict(count) => {
                    let d = heap.dict();
                    let start = frame
                        .stack
                        .len()
                        .checked_sub(count.checked_mul(2).ok_or(Fault::System("invalid count"))?)
                        .ok_or(Fault::System("missing items"))?;
                    for pair in frame.stack[start..].as_chunks::<2>().0 {
                        d.set(pair[0].key()?, pair[1].clone())
                            .map_err(|_| Fault::Unsupported("NaN key".into()))?;
                    }
                    frame.stack.truncate(start);
                    V::Dict(d)
                }
                I::Method(name, argc) => {
                    let start = frame
                        .stack
                        .len()
                        .checked_sub(*argc)
                        .ok_or(Fault::System("missing arguments"))?;
                    let obj = start
                        .checked_sub(1)
                        .ok_or(Fault::System("missing receiver"))?;
                    let value = match (&frame.stack[obj], name.as_str(), &frame.stack[start..]) {
                        (V::Module(module), name, args) => {
                            modules::Export::lookup(module, name)?.call(heap, args)?
                        }
                        (V::Match(text), "group", [] | [V::Small(0)]) => V::Str(text.clone()),
                        (V::List(l), "append", [x]) => {
                            l.append(x.clone());
                            V::None
                        }
                        (V::Set(s), "add", [x]) => {
                            s.add(x.key()?)
                                .map_err(|_| Fault::Unsupported("NaN key".into()))?;
                            V::None
                        }
                        (V::Dict(d), "keys", []) => V::DictView(d.clone(), sequence::View::Keys),
                        (V::Dict(d), "values", []) => {
                            V::DictView(d.clone(), sequence::View::Values)
                        }
                        (V::Dict(d), "items", []) => V::DictView(d.clone(), sequence::View::Items),
                        (V::Dict(d), "get", [key] | [key, _]) => d
                            .get(key.key()?)
                            .map_err(|_| Fault::Unsupported("NaN key".into()))?
                            .unwrap_or_else(|| {
                                frame.stack.get(start + 1).cloned().unwrap_or(V::None)
                            }),
                        (V::Str(s), "replace", [V::Str(old), V::Str(new)]) => {
                            if new.len() > old.len()
                                && s.match_indices(old)
                                    .count()
                                    .saturating_mul(new.len() - old.len())
                                    .saturating_add(s.len())
                                    > 64 * 1024 * 1024
                            {
                                return Err(Kind::MemoryError.error("string too large"));
                            }
                            V::Str(s.replace(old, new))
                        }
                        _ => return Err(Fault::Unsupported(format!("method {name}"))),
                    };
                    frame.stack.truncate(obj);
                    value
                }
                I::Index => {
                    let index = frame.pop()?;
                    sequence::get(heap, frame.pop()?, index)?
                }
                I::Tuple(count) => {
                    let start = frame
                        .stack
                        .len()
                        .checked_sub(*count)
                        .ok_or(Fault::System("missing tuple items"))?;
                    V::Tuple(frame.stack.split_off(start).into())
                }
                I::Function(code) => {
                    let start = frame
                        .stack
                        .len()
                        .checked_sub(code.defaults)
                        .ok_or(Fault::System("missing function defaults"))?;
                    V::Function(std::rc::Rc::new(function::Callable {
                        code,
                        defaults: frame.stack.split_off(start),
                    }))
                }
                I::Local(slot) => {
                    let local = frame
                        .locals
                        .get(*slot)
                        .and_then(Option::as_ref)
                        .ok_or_else(|| {
                            let name = frame.code.local_name(*slot).unwrap_or("?");
                            Kind::UnboundLocalError.error(format!("cannot access local variable '{name}' where it is not associated with a value"))
                        })?;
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
                                    .ok_or(Fault::System("invalid local"))? = Some(value);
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
                        .ok_or(Fault::System("invalid local"))? = Some(v);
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
                            "iter" => V::Builtin("iter"),
                            "next" => V::Builtin("next"),
                            "dict" => V::Builtin("dict"),
                            "set" => V::Builtin("set"),
                            "int" => V::Builtin("int"),
                            "float" => V::Builtin("float"),
                            _ => V::ExceptionType(Kind::builtin(n).ok_or_else(|| {
                                Kind::NameError.error(format!("name '{n}' is not defined"))
                            })?),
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
                            .ok_or(Fault::System("missing operand"))? = result;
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
                            .ok_or(Fault::System("missing operand"))? = result;
                        continue;
                    }
                    let b = frame.pop()?;
                    binary(heap, frame.pop()?, *op, b)?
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
                            stats,
                        )
                    {
                        // The single native exit is the instruction after the backedge.
                        continue;
                    }
                    frame.pc =
                        if engine == Engine::Adaptive && *pc < frame.pc && !frame.locals.is_empty()
                        {
                            frame
                                .adaptive
                                .backedge(frame.code, *pc, &mut frame.locals, stats)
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
                I::Iter => match frame.pop()? {
                    range @ V::Range(..) => range,
                    other => sequence::iterator(other)?,
                },
                I::Next(end) => {
                    if let Some(iter @ (V::Iter(_) | V::Matches(_))) = frame.stack.last() {
                        if let Some(item) = sequence::next(iter)? {
                            frame.stack.push(item);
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
                        return Err(Fault::System("invalid iterator"));
                    };
                    frame
                        .stack
                        .push(V::Range(a.checked_add(s).unwrap_or(b), b, s));
                    V::Small(a)
                }
                I::Call(argc) | I::CallKeywords(argc, _) => {
                    let keywords = match ins {
                        I::CallKeywords(_, names) => names.as_slice(),
                        _ => &[],
                    };
                    let start = frame
                        .stack
                        .len()
                        .checked_sub(*argc + keywords.len())
                        .ok_or(Fault::System("missing arguments"))?;
                    let callee = start
                        .checked_sub(1)
                        .ok_or(Fault::System("missing callable"))?;
                    if !keywords.is_empty() && !matches!(frame.stack[callee], V::Function(_)) {
                        return Err(Fault::Unsupported("keyword arguments for builtins".into()));
                    }
                    match frame.stack[callee] {
                        V::Export(function) => {
                            let result = function.call(heap, &frame.stack[start..])?;
                            frame.stack.truncate(callee);
                            result
                        }
                        V::ExceptionType(kind) => {
                            let message = match &frame.stack[start..] {
                                [] => String::new(),
                                [arg] if kind == Kind::KeyError => {
                                    arg.repr(&mut HashSet::new(), 0)?
                                }
                                [arg] => arg.display()?,
                                _ => {
                                    return Err(Fault::Unsupported(
                                        "multi-argument exception".into(),
                                    ));
                                }
                            };
                            frame.stack.truncate(callee);
                            V::Exception(Exception::new(kind, message))
                        }
                        V::Builtin(name) => {
                            let result = builtin(heap, name, &frame.stack[start..], output)?;
                            frame.stack.truncate(callee);
                            result
                        }
                        V::Function(ref function) => {
                            if callers.len() >= 990 {
                                return Err(
                                    Kind::RecursionError.error("maximum recursion depth exceeded")
                                );
                            }
                            let body = &function.code.body;
                            let mut next = if let Some(reused) = spare.pop() {
                                stats.frames_reused += 1;
                                reused
                            } else {
                                Frame::new(body)
                            };
                            next.code = body;
                            next.pc = 0;
                            let function = function.clone();
                            function.bind(
                                frame.stack.drain(start..),
                                *argc,
                                keywords,
                                &mut next.locals,
                            )?;
                            frame.stack.pop();
                            callers.push(std::mem::replace(frame, next));
                            continue;
                        }
                        _ => return Err(Kind::TypeError.error("object is not callable")),
                    }
                }
                I::Return | I::Leave { .. } | I::EndFinally => {
                    let reason = match ins {
                        I::Return => Reason::Return(frame.pop()?),
                        I::Leave {
                            target,
                            pop_iterator,
                        } => Reason::Jump {
                            target: *target,
                            pop_iterator: *pop_iterator,
                        },
                        I::EndFinally => frame.resume()?,
                        _ => unreachable!(),
                    };
                    let Some(result) = frame.transfer(reason, globals)? else {
                        continue;
                    };
                    let Some(parent) = callers.pop() else {
                        return Ok(());
                    };
                    // Keep only empty buffers. A return inside a for loop can
                    // leave live iterators on the stack.
                    if spare.len() < 64 && frame.stack.capacity() + frame.locals.capacity() <= 1024
                    {
                        frame.stack.clear();
                        frame.locals.clear();
                        frame.adaptive = Default::default();
                        spare.push(std::mem::replace(frame, parent));
                    } else {
                        *frame = parent;
                    }
                    result
                }
            };
            frame.stack.push(value);
        }
    }
}
