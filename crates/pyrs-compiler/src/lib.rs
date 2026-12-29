// SPDX-License-Identifier: GPL-3.0-or-later
use pyrs_ast::{Expr, Stmt};
use pyrs_bytecode::{Code, Instruction as I};
fn emit(e: &Expr, out: &mut Code) {
    let op = match e {
        Expr::Int(i) => I::Int(i.clone()),
        Expr::Str(s) => I::Str(s.clone()),
        Expr::Bool(b) => I::Bool(*b),
        Expr::None => I::None,
        Expr::Name(n) => I::Load(n.clone()),
        Expr::Binary(a, op, b) => {
            emit(a, out);
            emit(b, out);
            I::Binary(*op)
        }
        Expr::Call(f, args) => {
            emit(f, out);
            for arg in args {
                emit(arg, out)
            }
            I::Call(args.len())
        }
    };
    out.push(op)
}
fn block(body: &[Stmt], out: &mut Code) {
    for stmt in body {
        match stmt {
            Stmt::Pass => {}
            Stmt::Assign(n, e) => {
                emit(e, out);
                out.push(I::Store(n.clone()))
            }
            Stmt::Eval(e) => {
                emit(e, out);
                out.push(I::Pop)
            }
            Stmt::Return(e) => {
                emit(e, out);
                out.push(I::Return)
            }
            Stmt::Def(n, args, body) => {
                out.push(I::Function(args.clone(), compile(body)));
                out.push(I::Store(n.clone()))
            }
            Stmt::If(test, yes, no) => {
                emit(test, out);
                let branch = out.len();
                out.push(I::JumpFalse(0));
                block(yes, out);
                let end = out.len();
                out.push(I::Jump(0));
                out[branch] = I::JumpFalse(out.len());
                block(no, out);
                out[end] = I::Jump(out.len());
            }
            Stmt::While(test, body) => {
                let start = out.len();
                emit(test, out);
                let exit = out.len();
                out.push(I::JumpFalse(0));
                block(body, out);
                out.push(I::Jump(start));
                out[exit] = I::JumpFalse(out.len());
            }
            Stmt::For(n, e, body) => {
                emit(e, out);
                out.push(I::Iter);
                let start = out.len();
                out.push(I::Next(0));
                out.push(I::Store(n.clone()));
                block(body, out);
                out.push(I::Jump(start));
                out[start] = I::Next(out.len());
            }
        }
    }
}
pub fn compile(body: &[Stmt]) -> Code {
    let mut code = vec![];
    block(body, &mut code);
    code.extend([I::None, I::Return]);
    code
}
