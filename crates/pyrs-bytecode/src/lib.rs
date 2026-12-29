// SPDX-License-Identifier: MIT OR Apache-2.0
pub use pyrs_ast::Op;
#[derive(Debug)]
pub enum Instruction {
    Int(String),
    Small(i64),
    Tuple(usize),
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
    Function(usize, usize, Code),
    Jump(usize),
    JumpFalse(usize),
    Iter,
    Next(usize),
}
pub type Code = Vec<Instruction>;
