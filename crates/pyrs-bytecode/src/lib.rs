// SPDX-License-Identifier: MIT OR Apache-2.0
pub use pyrs_ast::{Op, Unary};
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
    /// Protected instructions end before the jump at end. Handlers start at end + 1.
    Try {
        end: usize,
        depth: usize,
    },
    MatchException,
    Raise,
    Function(Function),
    Jump(usize),
    JumpFalse(usize),
    Iter,
    Next(usize),
}
pub type Code = Vec<Instruction>;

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
