// SPDX-License-Identifier: MIT OR Apache-2.0
#[derive(Clone, Copy, Debug)]
pub enum Op {
    Add,
    Sub,
    Mul,
    Pow,
    Div,
    FloorDiv,
    Mod,
    BitAnd,
    RShift,
    Lt,
    Le,
    Gt,
    Ge,
    Eq,
    Ne,
}
#[derive(Debug)]
pub enum Expr {
    Int(String),
    Str(String),
    Bool(bool),
    None,
    Name(String),
    Binary(Box<Expr>, Op, Box<Expr>),
    Tuple(Vec<Expr>),
    Index(Box<Expr>, Box<Expr>),
    Conditional(Box<Expr>, Box<Expr>, Box<Expr>),
    Dict,
    Method(Box<Expr>, String, Vec<Expr>),
    Call(Box<Expr>, Vec<Expr>),
}
#[derive(Debug)]
pub enum Stmt {
    Assign(String, Expr),
    SetIndex(Expr, Expr, Expr),
    Eval(Expr),
    If(Expr, Vec<Stmt>, Vec<Stmt>),
    While(Expr, Vec<Stmt>),
    For(String, Expr, Vec<Stmt>),
    Def(String, Vec<String>, Vec<Stmt>),
    Return(Expr),
    Pass,
}
