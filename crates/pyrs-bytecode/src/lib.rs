// SPDX-License-Identifier: MIT OR Apache-2.0
pub use pyrs_ast::{Op, Span, Unary};

#[derive(Debug, Clone)]
pub enum Binding {
    Global(String),
    Local(usize),
}
#[derive(Debug, Clone)]
pub struct Function {
    pub params: Vec<String>,
    pub defaults: usize,
    pub vararg: bool,
    pub slots: usize,
    pub body: Code,
}

#[derive(Debug, Clone)]
pub enum Instruction {
    Int(String),
    Small(i64),
    Tuple(usize),
    Index,
    SetIndex,
    Dict(usize),
    Set(usize),
    Float(f64),
    List(usize),
    Unary(Unary),
    Copy,
    Unpack(usize),
    CopyIndex,
    StoreAugmented,
    Slice,
    ImportModule(String),
    ImportFrom(String, String),
    JumpTrue(usize),
    CompareNext(Op, usize),
    Method(String, usize),
    Local(usize),
    SetLocal(usize),
    Str(String),
    Bool(bool),
    None,
    Load(String),
    Store(String),
    Binary(Op),
    Pop,
    Call(usize),
    CallKeywords(usize, Vec<String>),
    Return,
    Try(usize),
    Finally {
        start: usize,
        end: usize,
    },
    EnterHandler {
        end: usize,
        binding: Option<Binding>,
    },
    Leave {
        target: usize,
        pop_iterator: bool,
    },
    EndFinally,
    MatchException,
    Raise,
    RaiseFrom,
    Reraise,
    Propagate,
    Function(Function),
    Jump(usize),
    JumpFalse(usize),
    Iter,
    Next(usize),
}
/// Source locations are outside the instruction stream so loop offsets stay stable.
#[derive(Debug, Clone)]
pub struct Code {
    pub name: String,
    instructions: Vec<Instruction>,
    locations: Vec<(usize, Span)>,
    locals: Vec<String>,
}

impl Code {
    pub fn new(name: &str) -> Self {
        Self {
            name: name.into(),
            instructions: Vec::new(),
            locations: Vec::new(),
            locals: Vec::new(),
        }
    }

    pub fn set_locals(&mut self, names: Vec<String>) {
        self.locals = names;
    }

    pub fn local_name(&self, slot: usize) -> Option<&str> {
        self.locals.get(slot).map(String::as_str)
    }

    pub fn locate(&mut self, pc: usize, span: Span) {
        if let Some((last, previous)) = self.locations.last_mut() {
            if *last == pc {
                *previous = span;
                return;
            }
            if *previous == span {
                return;
            }
        }
        self.locations.push((pc, span));
    }

    pub fn location(&self, pc: usize) -> Option<Span> {
        let i = self.locations.partition_point(|(start, _)| *start <= pc);
        i.checked_sub(1).map(|index| self.locations[index].1)
    }

    /// Python 3.14 warns when a transfer exits a finally suite.
    pub fn finally_warnings(&self) -> Vec<(usize, &'static str)> {
        let mut warnings = Vec::new();
        let mut suites = Vec::new();
        for (pc, ins) in self.instructions.iter().enumerate() {
            suites.retain(|range: &std::ops::Range<usize>| pc < range.end);
            let keyword = match ins {
                Instruction::Function(f) => {
                    warnings.extend(f.body.finally_warnings());
                    continue;
                }
                Instruction::Finally { start, end } => {
                    suites.push(*start..*end);
                    continue;
                }
                Instruction::Return if suites.iter().any(|range| range.contains(&pc)) => "return",
                Instruction::Leave { target, .. }
                    if suites
                        .iter()
                        .any(|range| range.contains(&pc) && !range.contains(target)) =>
                {
                    if *target < pc { "continue" } else { "break" }
                }
                _ => continue,
            };
            if let Some(span) = self.location(pc) {
                warnings.push((span.line, keyword));
            }
        }
        warnings
    }
}

impl std::ops::Deref for Code {
    type Target = Vec<Instruction>;
    fn deref(&self) -> &Self::Target {
        &self.instructions
    }
}

impl std::ops::DerefMut for Code {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.instructions
    }
}

/// Format jump targets as indices into the current code object.
pub fn disassemble(code: &[Instruction], out: &mut impl std::io::Write) -> std::io::Result<()> {
    fn listing(
        code: &[Instruction],
        out: &mut impl std::io::Write,
        indent: usize,
    ) -> std::io::Result<()> {
        for (pc, ins) in code.iter().enumerate() {
            write!(out, "{:indent$}{pc:04}  ", "")?;
            if let Instruction::Function(f) = ins {
                let argc = f.params.len();
                let slots = f.slots;
                writeln!(out, "Function(args={argc}, locals={slots})")?;
                listing(&f.body, out, indent + 4)?;
            } else {
                writeln!(out, "{ins:?}")?;
            }
        }
        Ok(())
    }
    listing(code, out, 0)
}
