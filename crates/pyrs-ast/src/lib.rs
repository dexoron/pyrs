// SPDX-License-Identifier: MIT OR Apache-2.0
//! The py.rs syntax tree. Parser types never leak past `pyrs-parser`.

/// One-based lines and zero-based UTF-8 byte columns. The end is exclusive.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Span {
    pub line: usize,
    pub column: usize,
    pub end_line: usize,
    pub end_column: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Op {
    Add,
    Sub,
    Mul,
    Pow,
    Div,
    FloorDiv,
    Mod,
    BitAnd,
    BitOr,
    BitXor,
    LShift,
    RShift,
    Lt,
    Le,
    Gt,
    Ge,
    Eq,
    Ne,
    In,
    NotIn,
    Is,
    IsNot,
}
impl Op {
    pub fn is_comparison(self) -> bool {
        matches!(
            self,
            Op::Lt
                | Op::Le
                | Op::Gt
                | Op::Ge
                | Op::Eq
                | Op::Ne
                | Op::In
                | Op::NotIn
                | Op::Is
                | Op::IsNot
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unary {
    Neg,
    Pos,
    Not,
    Invert,
}

#[derive(Debug, Clone)]
pub enum FPart {
    Lit(String),
    /// Expression, conversion (`s`, `r`, `a` or none) and a nested format spec.
    Value(Box<Expr>, Option<char>, Vec<FPart>),
}

#[derive(Debug, Clone)]
pub struct Comprehension {
    pub target: Target,
    pub iter: Expr,
    pub ifs: Vec<Expr>,
}

#[derive(Debug, Clone)]
pub enum Expr {
    Located(Span, Box<Expr>),
    Int(String),
    Float(f64),
    Str(String),
    Bool(bool),
    None,
    Name(String),
    Binary(Box<Expr>, Op, Box<Expr>),
    Unary(Unary, Box<Expr>),
    And(Box<Expr>, Box<Expr>),
    Or(Box<Expr>, Box<Expr>),
    /// Chained comparison `a < b < c` with at least two operators.
    Compare(Box<Expr>, Vec<(Op, Expr)>),
    Tuple(Vec<Expr>),
    List(Vec<Expr>),
    Set(Vec<Expr>),
    Dict(Vec<(Expr, Expr)>),
    Index(Box<Expr>, Box<Expr>),
    Slice(Option<Box<Expr>>, Option<Box<Expr>>, Option<Box<Expr>>),
    Attribute(Box<Expr>, String),
    Conditional(Box<Expr>, Box<Expr>, Box<Expr>),
    Call(Box<Expr>, Vec<Expr>, Vec<(String, Expr)>),
    Method(Box<Expr>, String, Vec<Expr>),
    Lambda(Box<Function>),
    ListComp(Box<Expr>, Vec<Comprehension>),
    DictComp(Box<Expr>, Box<Expr>, Vec<Comprehension>),
    FString(Vec<FPart>),
}

#[derive(Debug, Clone)]
pub enum Target {
    Name(String),
    Index(Expr, Expr),
    Attr(Expr, String),
    Tuple(Vec<Target>),
}

#[derive(Debug, Clone)]
pub struct Function {
    pub name: String,
    pub params: Vec<String>,
    /// Defaults for the last `defaults.len()` positional parameters.
    pub defaults: Vec<Expr>,
    pub vararg: Option<String>,
    pub decorators: Vec<Expr>,
    pub body: Vec<Stmt>,
}

#[derive(Debug, Clone)]
pub struct Handler {
    pub kind: Option<Expr>,
    pub name: Option<String>,
    pub body: Vec<Stmt>,
}

#[derive(Debug, Clone)]
pub enum Stmt {
    Located(Span, Box<Stmt>),
    /// `a = b = value`
    Assign(Vec<Target>, Expr),
    AugAssign(Target, Op, Expr),
    Eval(Expr),
    If(Expr, Vec<Stmt>, Vec<Stmt>),
    While(Expr, Vec<Stmt>, Vec<Stmt>),
    For(Target, Expr, Vec<Stmt>, Vec<Stmt>),
    Break,
    Continue,
    Def(Box<Function>),
    Class(String, Vec<Expr>, Vec<Expr>, Vec<Stmt>),
    Return(Expr),
    Global(Vec<String>),
    Nonlocal(Vec<String>),
    Try(Vec<Stmt>, Vec<Handler>, Vec<Stmt>, Vec<Stmt>),
    Raise(Option<Expr>),
    RaiseFrom(Expr, Expr),
    Assert(Expr, Option<Expr>),
    /// `import a.b as c`: module path and binding.
    Import(String, Option<String>),
    ImportFrom(String, Vec<(String, Option<String>)>),
    Delete(Vec<Target>),
    Pass,
}
