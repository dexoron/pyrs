// SPDX-License-Identifier: MPL-2.0
use pyrs_ast::{Expr as E, Op, Stmt as S};
use ruff_python_ast::{CmpOp, Expr, Number, Operator, Stmt, UnaryOp};
type Result<T> = std::result::Result<T, String>;
fn name(e: &Expr) -> Result<String> {
    if let Expr::Name(n) = e {
        Ok(n.id.to_string())
    } else {
        Err("NotImplementedError: assignment target".into())
    }
}
fn expression(e: &Expr) -> Result<E> {
    Ok(match e {
        Expr::Dict(d) if d.items.is_empty() => E::Dict,
        Expr::Call(c)
            if c.arguments.keywords.is_empty() && matches!(c.func.as_ref(), Expr::Attribute(_)) =>
        {
            let Expr::Attribute(attr) = c.func.as_ref() else {
                return Err("NotImplementedError: attribute".into());
            };
            E::Method(
                Box::new(expression(&attr.value)?),
                attr.attr.to_string(),
                c.arguments
                    .args
                    .iter()
                    .map(expression)
                    .collect::<Result<_>>()?,
            )
        }
        Expr::Subscript(s) => E::Index(
            Box::new(expression(&s.value)?),
            Box::new(expression(&s.slice)?),
        ),
        Expr::Tuple(t) => E::Tuple(t.elts.iter().map(expression).collect::<Result<_>>()?),
        Expr::If(i) => E::Conditional(
            Box::new(expression(&i.test)?),
            Box::new(expression(&i.body)?),
            Box::new(expression(&i.orelse)?),
        ),
        Expr::Name(_) => E::Name(name(e)?),
        Expr::NoneLiteral(_) => E::None,
        Expr::BooleanLiteral(b) => E::Bool(b.value),
        Expr::NumberLiteral(n) => match &n.value {
            Number::Int(i) => E::Int(i.to_string()),
            _ => return Err("NotImplementedError: non-integer literal".into()),
        },
        Expr::StringLiteral(s) => E::Str(s.value.to_str().to_string()),
        Expr::UnaryOp(u) if u.op == UnaryOp::USub => E::Binary(
            Box::new(E::Int("0".into())),
            Op::Sub,
            Box::new(expression(&u.operand)?),
        ),
        Expr::BinOp(b) => E::Binary(
            Box::new(expression(&b.left)?),
            match b.op {
                Operator::Add => Op::Add,
                Operator::Sub => Op::Sub,
                Operator::Mult => Op::Mul,
                Operator::Pow => Op::Pow,
                Operator::Div => Op::Div,
                Operator::FloorDiv => Op::FloorDiv,
                Operator::Mod => Op::Mod,
                Operator::BitAnd => Op::BitAnd,
                Operator::RShift => Op::RShift,
                _ => return Err("NotImplementedError: operator".into()),
            },
            Box::new(expression(&b.right)?),
        ),
        Expr::Compare(c) if c.ops.len() == 1 => E::Binary(
            Box::new(expression(&c.operands[0])?),
            match c.ops[0] {
                CmpOp::Lt => Op::Lt,
                CmpOp::LtE => Op::Le,
                CmpOp::Gt => Op::Gt,
                CmpOp::GtE => Op::Ge,
                CmpOp::Eq => Op::Eq,
                CmpOp::NotEq => Op::Ne,
                _ => return Err("NotImplementedError: comparison".into()),
            },
            Box::new(expression(&c.operands[1])?),
        ),
        Expr::Call(c) if c.arguments.keywords.is_empty() => E::Call(
            Box::new(expression(&c.func)?),
            c.arguments
                .args
                .iter()
                .map(expression)
                .collect::<Result<_>>()?,
        ),
        _ => return Err("NotImplementedError: expression".into()),
    })
}
// Plain int annotations are deferred in Python 3.14. Annotation introspection
// is outside the current subset, so no name lookup is needed at definition time.
fn supported_hint(hint: Option<&Expr>) -> bool {
    hint.is_none() || matches!(hint,Some(Expr::Name(n)) if n.id.as_str()=="int")
}
fn block(stmts: &[Stmt], function: bool) -> Result<Vec<S>> {
    stmts
        .iter()
        .map(|s| {
            Ok(match s {
                Stmt::AugAssign(a) if a.op == Operator::Add => {
                    let n = name(&a.target)?;
                    S::Assign(
                        n.clone(),
                        E::Binary(
                            Box::new(E::Name(n)),
                            Op::Add,
                            Box::new(expression(&a.value)?),
                        ),
                    )
                }
                Stmt::Pass(_) => S::Pass,
                Stmt::Expr(e) => S::Eval(expression(&e.value)?),
                Stmt::Assign(a) if a.targets.len() == 1 => {
                    if let Expr::Subscript(target) = &a.targets[0] {
                        S::SetIndex(
                            expression(&target.value)?,
                            expression(&target.slice)?,
                            expression(&a.value)?,
                        )
                    } else {
                        S::Assign(name(&a.targets[0])?, expression(&a.value)?)
                    }
                }
                Stmt::If(i) => {
                    let mut tail = vec![];
                    for clause in i.elif_else_clauses.iter().rev() {
                        let body = block(&clause.body, function)?;
                        tail = if let Some(test) = &clause.test {
                            vec![S::If(expression(test)?, body, tail)]
                        } else {
                            body
                        };
                    }
                    S::If(expression(&i.test)?, block(&i.body, function)?, tail)
                }
                Stmt::While(w) if w.orelse.is_empty() => {
                    S::While(expression(&w.test)?, block(&w.body, function)?)
                }
                Stmt::For(f) if !f.is_async && f.orelse.is_empty() => S::For(
                    name(&f.target)?,
                    expression(&f.iter)?,
                    block(&f.body, function)?,
                ),
                Stmt::Return(r) if function => S::Return(
                    r.value
                        .as_deref()
                        .map(expression)
                        .transpose()?
                        .unwrap_or(E::None),
                ),
                Stmt::Return(_) => return Err("SyntaxError: 'return' outside function".into()),
                Stmt::FunctionDef(f)
                    if !function
                        && !f.is_async
                        && f.decorator_list.is_empty()
                        && f.type_params.is_none()
                        && supported_hint(f.returns.as_deref()) =>
                {
                    let p = &f.parameters;
                    if !p.posonlyargs.is_empty()
                        || !p.kwonlyargs.is_empty()
                        || p.vararg.is_some()
                        || p.kwarg.is_some()
                        || p.args.iter().any(|a| {
                            a.default.is_some()
                                || !supported_hint(a.parameter.annotation.as_deref())
                        })
                    {
                        return Err("NotImplementedError: function signature".into());
                    }
                    let mut args = vec![];
                    for a in &p.args {
                        let arg = a.name().to_string();
                        if args.contains(&arg) {
                            return Err("SyntaxError: duplicate argument".into());
                        }
                        args.push(arg);
                    }
                    S::Def(f.name.to_string(), args, block(&f.body, true)?)
                }
                _ => return Err("NotImplementedError: statement".into()),
            })
        })
        .collect()
}
pub fn parse(source: &str) -> Result<Vec<S>> {
    let parsed =
        ruff_python_parser::parse_module(source).map_err(|e| format!("SyntaxError: {e}"))?;
    block(&parsed.syntax().body, false)
}
