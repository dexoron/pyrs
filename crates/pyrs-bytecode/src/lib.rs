// SPDX-License-Identifier: MIT OR Apache-2.0
pub use pyrs_ast::{Op, Unary};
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
    Return,
    /// Protected instructions end before the jump at end. Handlers start at end + 1.
    Try {
        end: usize,
        depth: usize,
    },
    MatchException,
    Raise,
    Function(usize, usize, Code),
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
            if let Instruction::Function(argc, slots, body) = ins {
                writeln!(out, "Function(args={argc}, locals={slots})")?;
                listing(body, out, indent + 4)?;
            } else {
                writeln!(out, "{ins:?}")?;
            }
        }
        Ok(())
    }
    listing(code, out, 0)
}
