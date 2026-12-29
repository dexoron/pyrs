// SPDX-License-Identifier: GPL-3.0-or-later
mod adaptive;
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
            V::Small(n) => Item::Int((*n).into()),
            V::Str(s) => Item::Str(s.clone()),
            V::Bool(b) => Item::Bool(*b),
            V::None => Item::None,
            _ => return Err("NotImplementedError: non-scalar dictionary item".into()),
        })
    }
    fn from_item(item: Item) -> Self {
        match item {
            Item::Int(n) => i64::try_from(&n).map(V::Small).unwrap_or(V::Int(n)),
            Item::Bool(b) => V::Bool(b),
            Item::Str(s) => V::Str(s),
            Item::None => V::None,
        }
    }

    fn truth(&self) -> bool {
        match self {
            V::Small(n) => *n != 0,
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
    fn display(&self) -> Result<String> {
        Ok(match self {
            V::Small(n) => n.to_string(),
            V::Tuple(v) => {
                let mut parts = vec![];
                for item in v.iter() {
                    if matches!(item, V::Str(_)) {
                        return Err("NotImplementedError: string repr".into());
                    }
                    parts.push(item.display()?);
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
        Op::RShift if b >= 0 => Some(a >> b.min(63)),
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
    match (a, b) {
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
            I::Dict => V::Dict(Dict::default()),
            I::SetIndex => {
                let idx = frame.pop()?;
                let V::Dict(d) = frame.pop()? else {
                    return Err("TypeError: object does not support item assignment".into());
                };
                d.set(idx.scalar()?, frame.pop()?.scalar()?);
                continue;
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
                    (V::Dict(d), "get", [key] | [key, _]) => d
                        .get(key.scalar()?)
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
                let idx = frame.pop()?;
                let container = frame.pop()?;
                if let V::Dict(d) = container {
                    let item = d.get(idx.scalar()?).ok_or("KeyError: missing key")?;
                    frame.stack.push(V::from_item(item));
                    continue;
                }
                let V::Tuple(items) = container else {
                    return Err("NotImplementedError: indexing this type".into());
                };
                let index = match idx {
                    V::Small(i) => i,
                    V::Int(n) => {
                        i64::try_from(n).map_err(|_| "IndexError: tuple index out of range")?
                    }
                    V::Bool(b) => i64::from(b),
                    _ => return Err("TypeError: tuple indices must be integers".into()),
                };
                let pos = if index < 0 {
                    items.len().checked_sub(index.unsigned_abs() as usize)
                } else {
                    Some(index as usize)
                };
                pos.and_then(|i| items.get(i))
                    .ok_or("IndexError: tuple index out of range")?
                    .clone()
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
                        _ => return Err(format!("NameError: name '{n}' is not defined")),
                    }
                }
            }
            I::Pop => {
                frame.pop()?;
                continue;
            }
            I::Binary(op) => {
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
            I::JumpFalse(pc) => {
                if !frame.pop()?.truth() {
                    frame.pc = *pc
                }
                continue;
            }
            I::Iter => {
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
                if let Some(V::Chars(s, pos)) = frame.stack.last_mut() {
                    if let Some(ch) = s[*pos..].chars().next() {
                        *pos += ch.len_utf8();
                        frame.stack.push(V::Str(ch.to_string()));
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
