// SPDX-License-Identifier: MPL-2.0
//! Adapter from the Ruff syntax tree to the py.rs syntax tree. Every construct
//! outside the supported subset is rejected with an explicit error.
use pyrs_ast::{
    Comprehension as C, Expr as E, FPart, Function, Handler, Op, Span, Stmt as S, Target, Unary,
};
use ruff_python_ast::{
    self as ast, BoolOp, CmpOp, ConversionFlag, Expr, InterpolatedStringElement, Number, Operator,
    Stmt, UnaryOp,
};
use ruff_text_size::Ranged;
type Renames = Vec<(String, String)>;
type Result<T> = std::result::Result<T, String>;

fn unsupported<T>(what: &str) -> Result<T> {
    Err(format!("NotImplementedError: {what} is not supported yet"))
}

#[derive(Default)]
struct Ctx {
    hidden: usize,
    line_starts: Vec<usize>,
}

fn operator(op: Operator) -> Result<Op> {
    Ok(match op {
        Operator::Add => Op::Add,
        Operator::Sub => Op::Sub,
        Operator::Mult => Op::Mul,
        Operator::Pow => Op::Pow,
        Operator::Div => Op::Div,
        Operator::FloorDiv => Op::FloorDiv,
        Operator::Mod => Op::Mod,
        Operator::BitAnd => Op::BitAnd,
        Operator::BitOr => Op::BitOr,
        Operator::BitXor => Op::BitXor,
        Operator::LShift => Op::LShift,
        Operator::RShift => Op::RShift,
        Operator::MatMult => return unsupported("matrix multiplication"),
    })
}
fn comparison(op: CmpOp) -> Op {
    match op {
        CmpOp::Lt => Op::Lt,
        CmpOp::LtE => Op::Le,
        CmpOp::Gt => Op::Gt,
        CmpOp::GtE => Op::Ge,
        CmpOp::Eq => Op::Eq,
        CmpOp::NotEq => Op::Ne,
        CmpOp::In => Op::In,
        CmpOp::NotIn => Op::NotIn,
        CmpOp::Is => Op::Is,
        CmpOp::IsNot => Op::IsNot,
    }
}

/// Rename comprehension variables so they never leak into the enclosing scope.
fn rename_expr(e: &mut E, from: &str, to: &str) {
    let r = |e: &mut E| rename_expr(e, from, to);
    match e {
        E::Name(n) if n == from => *n = to.into(),
        E::Binary(a, _, b) | E::And(a, b) | E::Or(a, b) | E::Index(a, b) => {
            r(a);
            r(b)
        }
        E::Unary(_, a) | E::Attribute(a, _) | E::Located(_, a) => r(a),
        E::Compare(a, rest) => {
            r(a);
            rest.iter_mut().for_each(|(_, e)| r(e))
        }
        E::Tuple(v) | E::List(v) | E::Set(v) => v.iter_mut().for_each(r),
        E::Dict(items) => items.iter_mut().for_each(|(k, v)| {
            r(k);
            r(v)
        }),
        E::Slice(a, b, c) => [a, b, c]
            .into_iter()
            .flatten()
            .for_each(|e| rename_expr(e, from, to)),
        E::Conditional(a, b, c) => {
            r(a);
            r(b);
            r(c)
        }
        E::Call(f, args, kw) => {
            r(f);
            args.iter_mut().for_each(r);
            kw.iter_mut().for_each(|(_, e)| r(e))
        }
        E::Method(o, _, args) => {
            r(o);
            args.iter_mut().for_each(r)
        }
        E::Lambda(f) => {
            if !f.params.iter().any(|p| p == from)
                && let Some(S::Return(body)) = f.body.first_mut()
            {
                r(body)
            }
            f.defaults.iter_mut().for_each(r)
        }
        E::ListComp(elt, gens) => {
            r(elt);
            rename_gens(gens, from, to)
        }
        E::DictComp(k, v, gens) => {
            r(k);
            r(v);
            rename_gens(gens, from, to)
        }
        E::FString(parts) => rename_parts(parts, from, to),
        _ => {}
    }
}
fn rename_parts(parts: &mut [FPart], from: &str, to: &str) {
    for part in parts {
        if let FPart::Value(e, _, spec) = part {
            rename_expr(e, from, to);
            rename_parts(spec, from, to)
        }
    }
}
fn rename_gens(gens: &mut [C], from: &str, to: &str) {
    for g in gens {
        rename_target(&mut g.target, from, to);
        rename_expr(&mut g.iter, from, to);
        g.ifs.iter_mut().for_each(|e| rename_expr(e, from, to))
    }
}
fn rename_target(t: &mut Target, from: &str, to: &str) {
    match t {
        Target::Name(n) if n == from => *n = to.into(),
        Target::Name(_) => {}
        Target::Index(a, b) => {
            rename_expr(a, from, to);
            rename_expr(b, from, to)
        }
        Target::Attr(a, _) => rename_expr(a, from, to),
        Target::Tuple(v) => v.iter_mut().for_each(|t| rename_target(t, from, to)),
    }
}
fn target_names(t: &Target, out: &mut Vec<String>) {
    match t {
        Target::Name(n) => out.push(n.clone()),
        Target::Tuple(v) => v.iter().for_each(|t| target_names(t, out)),
        _ => {}
    }
}

impl Ctx {
    fn span(&self, node: &impl Ranged) -> Span {
        let position = |offset: usize| {
            let line = self.line_starts.partition_point(|&start| start <= offset);
            (line, offset - self.line_starts[line - 1])
        };
        let (line, column) = position(node.range().start().to_usize());
        let (end_line, end_column) = position(node.range().end().to_usize());
        Span {
            line,
            column,
            end_line,
            end_column,
        }
    }

    fn exprs(&mut self, v: &[Expr]) -> Result<Vec<E>> {
        v.iter().map(|e| self.expr(e)).collect()
    }
    fn boxed(&mut self, e: &Expr) -> Result<Box<E>> {
        Ok(Box::new(self.expr(e)?))
    }
    fn opt(&mut self, e: &Option<Box<Expr>>) -> Result<Option<Box<E>>> {
        e.as_deref().map(|e| self.boxed(e)).transpose()
    }
    fn target(&mut self, e: &Expr) -> Result<Target> {
        Ok(match e {
            Expr::Name(n) => Target::Name(n.id.to_string()),
            Expr::Subscript(s) => Target::Index(self.expr(&s.value)?, self.expr(&s.slice)?),
            Expr::Attribute(a) => Target::Attr(self.expr(&a.value)?, a.attr.to_string()),
            Expr::Tuple(t) => Target::Tuple(
                t.elts
                    .iter()
                    .map(|e| self.target(e))
                    .collect::<Result<_>>()?,
            ),
            Expr::List(t) => Target::Tuple(
                t.elts
                    .iter()
                    .map(|e| self.target(e))
                    .collect::<Result<_>>()?,
            ),
            Expr::Starred(_) => return unsupported("starred assignment"),
            _ => return Err("SyntaxError: cannot assign to expression".into()),
        })
    }
    fn generators(&mut self, gens: &[ast::Comprehension]) -> Result<(Vec<C>, Renames)> {
        let mut out = vec![];
        let mut renames: Vec<(String, String)> = vec![];
        for g in gens {
            if g.is_async {
                return unsupported("async comprehension");
            }
            let mut target = self.target(&g.target)?;
            let mut iter = self.expr(&g.iter)?;
            let mut ifs = self.exprs(&g.ifs)?;
            // The first iterable is evaluated in the enclosing scope.
            for (from, to) in &renames {
                rename_target(&mut target, from, to);
                if !out.is_empty() || !renames.is_empty() {
                    rename_expr(&mut iter, from, to);
                }
                ifs.iter_mut().for_each(|e| rename_expr(e, from, to));
            }
            let mut names = vec![];
            target_names(&target, &mut names);
            for name in names {
                self.hidden += 1;
                let hidden = format!(".{}{name}", self.hidden);
                rename_target(&mut target, &name, &hidden);
                ifs.iter_mut().for_each(|e| rename_expr(e, &name, &hidden));
                renames.push((name, hidden));
            }
            out.push(C { target, iter, ifs });
        }
        Ok((out, renames))
    }
    fn comprehension(&mut self, elt: &Expr, gens: &[ast::Comprehension]) -> Result<E> {
        let (gens, renames) = self.generators(gens)?;
        let mut elt = self.expr(elt)?;
        for (from, to) in &renames {
            rename_expr(&mut elt, from, to);
        }
        Ok(E::ListComp(Box::new(elt), gens))
    }
    fn fstring(
        &mut self,
        elements: &[InterpolatedStringElement],
        out: &mut Vec<FPart>,
    ) -> Result<()> {
        for element in elements {
            match element {
                InterpolatedStringElement::Literal(l) => out.push(FPart::Lit(l.value.to_string())),
                InterpolatedStringElement::Interpolation(i) => {
                    if i.debug_text.is_some() {
                        return unsupported("self-documenting f-string expression");
                    }
                    let conversion = match i.conversion {
                        ConversionFlag::None => None,
                        ConversionFlag::Str => Some('s'),
                        ConversionFlag::Repr => Some('r'),
                        ConversionFlag::Ascii => Some('a'),
                    };
                    let mut spec = vec![];
                    if let Some(s) = &i.format_spec {
                        self.fstring(&s.elements, &mut spec)?;
                    }
                    out.push(FPart::Value(self.boxed(&i.expression)?, conversion, spec));
                }
            }
        }
        Ok(())
    }
    fn params(
        &mut self,
        p: Option<&ast::Parameters>,
    ) -> Result<(Vec<String>, Vec<E>, Option<String>)> {
        let Some(p) = p else {
            return Ok((vec![], vec![], None));
        };
        if !p.posonlyargs.is_empty() || !p.kwonlyargs.is_empty() || p.kwarg.is_some() {
            return unsupported("keyword-only, positional-only or ** parameters");
        }
        let mut names = vec![];
        let mut defaults = vec![];
        for a in &p.args {
            let name = a.name().to_string();
            if names.contains(&name) {
                return Err("SyntaxError: duplicate argument in function definition".into());
            }
            names.push(name);
            if let Some(d) = &a.default {
                defaults.push(self.expr(d)?);
            } else if !defaults.is_empty() {
                return Err(
                    "SyntaxError: parameter without a default follows parameter with a default"
                        .into(),
                );
            }
        }
        Ok((
            names,
            defaults,
            p.vararg.as_ref().map(|v| v.name.to_string()),
        ))
    }
    fn call(&mut self, c: &ast::ExprCall) -> Result<E> {
        let mut args = vec![];
        for a in &c.arguments.args {
            args.push(match a {
                Expr::Starred(_) => return unsupported("argument unpacking"),
                Expr::Generator(_) => return unsupported("generator expression in this position"),
                _ => self.expr(a)?,
            });
        }
        let mut keywords = vec![];
        for k in &c.arguments.keywords {
            let Some(name) = &k.arg else {
                return unsupported("keyword argument unpacking");
            };
            keywords.push((name.to_string(), self.expr(&k.value)?));
        }
        if let Expr::Attribute(attr) = c.func.as_ref()
            && keywords.is_empty()
        {
            return Ok(E::Method(
                self.boxed(&attr.value)?,
                attr.attr.to_string(),
                args,
            ));
        }
        Ok(E::Call(self.boxed(&c.func)?, args, keywords))
    }
    fn expr(&mut self, e: &Expr) -> Result<E> {
        let expr = match e {
            Expr::BoolOp(b) => {
                let mut values = b.values.iter().rev();
                let mut acc = self.expr(
                    values
                        .next()
                        .ok_or("SyntaxError: empty boolean operation")?,
                )?;
                for v in values {
                    let left = self.boxed(v)?;
                    acc = match b.op {
                        BoolOp::And => E::And(left, Box::new(acc)),
                        BoolOp::Or => E::Or(left, Box::new(acc)),
                    };
                }
                acc
            }
            Expr::BinOp(b) => {
                E::Binary(self.boxed(&b.left)?, operator(b.op)?, self.boxed(&b.right)?)
            }
            Expr::UnaryOp(u) => {
                let op = match u.op {
                    UnaryOp::USub => Unary::Neg,
                    UnaryOp::UAdd => Unary::Pos,
                    UnaryOp::Not => Unary::Not,
                    UnaryOp::Invert => Unary::Invert,
                };
                // Fold negative literals so that -9223372036854775808 stays small.
                match (op, self.expr(&u.operand)?) {
                    (Unary::Neg, E::Int(i)) if !i.starts_with('-') => E::Int(format!("-{i}")),
                    (Unary::Neg, E::Float(f)) => E::Float(-f),
                    (op, operand) => E::Unary(op, Box::new(operand)),
                }
            }
            Expr::Lambda(l) => {
                let (params, defaults, vararg) = self.params(l.parameters.as_deref())?;
                E::Lambda(Box::new(Function {
                    name: "<lambda>".into(),
                    params,
                    defaults,
                    vararg,
                    decorators: vec![],
                    body: vec![S::Return(self.expr(&l.body)?)],
                }))
            }
            Expr::If(i) => E::Conditional(
                self.boxed(&i.test)?,
                self.boxed(&i.body)?,
                self.boxed(&i.orelse)?,
            ),
            Expr::Dict(d) => {
                let mut items = vec![];
                for item in &d.items {
                    let Some(key) = &item.key else {
                        return unsupported("dictionary unpacking");
                    };
                    items.push((self.expr(key)?, self.expr(&item.value)?));
                }
                E::Dict(items)
            }
            Expr::ListComp(l) => self.comprehension(&l.elt, &l.generators)?,
            Expr::DictComp(d) => {
                let Some(key) = &d.key else {
                    return unsupported("dictionary unpacking");
                };
                let (gens, renames) = self.generators(&d.generators)?;
                let mut key = self.expr(key)?;
                let mut value = self.expr(&d.value)?;
                for (from, to) in &renames {
                    rename_expr(&mut key, from, to);
                    rename_expr(&mut value, from, to);
                }
                E::DictComp(Box::new(key), Box::new(value), gens)
            }
            Expr::Compare(c) if c.ops.len() == 1 => E::Binary(
                self.boxed(&c.operands[0])?,
                comparison(c.ops[0]),
                self.boxed(&c.operands[1])?,
            ),
            Expr::Compare(c) => E::Compare(
                self.boxed(&c.operands[0])?,
                c.ops
                    .iter()
                    .zip(c.operands[1..].iter())
                    .map(|(op, e)| Ok((comparison(*op), self.expr(e)?)))
                    .collect::<Result<_>>()?,
            ),
            Expr::Call(c) => self.call(c)?,
            Expr::FString(f) => {
                let mut parts = vec![];
                for part in f.value.iter() {
                    match part {
                        ast::FStringPartRef::Literal(l) => {
                            parts.push(FPart::Lit(l.value.to_string()))
                        }
                        ast::FStringPartRef::FString(f) => self.fstring(&f.elements, &mut parts)?,
                    }
                }
                E::FString(parts)
            }
            Expr::StringLiteral(s) => E::Str(s.value.to_str().to_string()),
            Expr::NumberLiteral(n) => match &n.value {
                Number::Int(i) => E::Int(i.to_string()),
                Number::Float(f) => E::Float(*f),
                Number::Complex { .. } => return unsupported("complex numbers"),
            },
            Expr::BooleanLiteral(b) => E::Bool(b.value),
            Expr::NoneLiteral(_) => E::None,
            Expr::Attribute(a) => E::Attribute(self.boxed(&a.value)?, a.attr.to_string()),
            Expr::Subscript(s) => E::Index(self.boxed(&s.value)?, self.boxed(&s.slice)?),
            Expr::Slice(s) => {
                E::Slice(self.opt(&s.lower)?, self.opt(&s.upper)?, self.opt(&s.step)?)
            }
            Expr::Name(n) => E::Name(n.id.to_string()),
            Expr::List(l) => E::List(self.exprs(&l.elts)?),
            Expr::Tuple(t) => E::Tuple(self.exprs(&t.elts)?),
            Expr::Named(_) => return unsupported("assignment expression"),
            Expr::Set(s) => E::Set(self.exprs(&s.elts)?),
            Expr::SetComp(_) => return unsupported("set comprehension"),
            Expr::Generator(_) => return unsupported("generator expression in this position"),
            Expr::Await(_) | Expr::Yield(_) | Expr::YieldFrom(_) => {
                return unsupported("generators and coroutines");
            }
            Expr::TString(_) => return unsupported("template string"),
            Expr::BytesLiteral(_) => return unsupported("bytes"),
            Expr::EllipsisLiteral(_) => return unsupported("Ellipsis"),
            Expr::Starred(_) => return unsupported("starred expression"),
            Expr::IpyEscapeCommand(_) => return Err("SyntaxError: invalid syntax".into()),
        };
        Ok(match expr {
            E::Binary(..)
            | E::Name(..)
            | E::Compare(..)
            | E::Index(..)
            | E::Call(..)
            | E::Method(..)
            | E::Unary(..) => E::Located(self.span(e), Box::new(expr)),
            _ => expr,
        })
    }
    fn function(&mut self, f: &ast::StmtFunctionDef) -> Result<Function> {
        if f.is_async || f.type_params.is_some() {
            return unsupported("async or generic function");
        }
        let (params, defaults, vararg) = self.params(Some(&f.parameters))?;
        Ok(Function {
            name: f.name.to_string(),
            params,
            defaults,
            vararg,
            decorators: f
                .decorator_list
                .iter()
                .map(|d| self.expr(&d.expression))
                .collect::<Result<_>>()?,
            body: self.block(&f.body, Scope::Function, false)?,
        })
    }
    fn block(&mut self, stmts: &[Stmt], scope: Scope, in_loop: bool) -> Result<Vec<S>> {
        stmts
            .iter()
            .map(|s| {
                Ok(S::Located(
                    self.span(s),
                    Box::new(self.stmt(s, scope, in_loop)?),
                ))
            })
            .collect()
    }
    fn stmt(&mut self, s: &Stmt, scope: Scope, in_loop: bool) -> Result<S> {
        Ok(match s {
            Stmt::FunctionDef(f) => S::Def(Box::new(self.function(f)?)),
            Stmt::ClassDef(c) => {
                if c.type_params.is_some() {
                    return unsupported("generic class");
                }
                let mut bases = vec![];
                if let Some(args) = &c.arguments {
                    if !args.keywords.is_empty() {
                        return unsupported("class keywords");
                    }
                    bases = self.exprs(&args.args)?;
                }
                let decorators = c
                    .decorator_list
                    .iter()
                    .map(|d| self.expr(&d.expression))
                    .collect::<Result<_>>()?;
                S::Class(
                    c.name.to_string(),
                    bases,
                    decorators,
                    self.block(&c.body, Scope::Class, false)?,
                )
            }
            Stmt::Return(r) if scope == Scope::Function => S::Return(
                r.value
                    .as_deref()
                    .map(|e| self.expr(e))
                    .transpose()?
                    .unwrap_or(E::None),
            ),
            Stmt::Return(_) => return Err("SyntaxError: 'return' outside function".into()),
            Stmt::Delete(d) => S::Delete(
                d.targets
                    .iter()
                    .map(|t| self.target(t))
                    .collect::<Result<_>>()?,
            ),
            Stmt::Assign(a) => S::Assign(
                a.targets
                    .iter()
                    .map(|t| self.target(t))
                    .collect::<Result<_>>()?,
                self.expr(&a.value)?,
            ),
            Stmt::AugAssign(a) => {
                let target = self.target(&a.target)?;
                if matches!(target, Target::Tuple(_)) {
                    return Err("SyntaxError: illegal expression for augmented assignment".into());
                }
                S::AugAssign(target, operator(a.op)?, self.expr(&a.value)?)
            }
            // Annotations are evaluated lazily in Python 3.14 and are not introspectable here.
            Stmt::AnnAssign(a) => match &a.value {
                Some(v) => S::Assign(vec![self.target(&a.target)?], self.expr(v)?),
                None => S::Pass,
            },
            Stmt::For(f) if !f.is_async => S::For(
                self.target(&f.target)?,
                self.expr(&f.iter)?,
                self.block(&f.body, scope, true)?,
                self.block(&f.orelse, scope, in_loop)?,
            ),
            Stmt::While(w) => S::While(
                self.expr(&w.test)?,
                self.block(&w.body, scope, true)?,
                self.block(&w.orelse, scope, in_loop)?,
            ),
            Stmt::If(i) => {
                let mut tail = vec![];
                for clause in i.elif_else_clauses.iter().rev() {
                    let body = self.block(&clause.body, scope, in_loop)?;
                    tail = match &clause.test {
                        Some(test) => vec![S::If(self.expr(test)?, body, tail)],
                        None => body,
                    };
                }
                S::If(
                    self.expr(&i.test)?,
                    self.block(&i.body, scope, in_loop)?,
                    tail,
                )
            }
            Stmt::Raise(r) => match (r.exc.as_deref(), r.cause.as_deref()) {
                (Some(exc), Some(cause)) => S::RaiseFrom(self.expr(exc)?, self.expr(cause)?),
                (exc, None) => S::Raise(exc.map(|e| self.expr(e)).transpose()?),
                _ => return Err("SyntaxError: missing exception".into()),
            },
            Stmt::Try(t) if !t.is_star => {
                let mut handlers = vec![];
                for h in &t.handlers {
                    let ast::ExceptHandler::ExceptHandler(h) = h;
                    handlers.push(Handler {
                        kind: h.type_.as_deref().map(|e| self.expr(e)).transpose()?,
                        name: h.name.as_ref().map(|n| n.to_string()),
                        body: self.block(&h.body, scope, in_loop)?,
                    });
                }
                S::Try(
                    self.block(&t.body, scope, in_loop)?,
                    handlers,
                    self.block(&t.orelse, scope, in_loop)?,
                    self.block(&t.finalbody, scope, in_loop)?,
                )
            }
            Stmt::Assert(a) => S::Assert(
                self.expr(&a.test)?,
                a.msg.as_deref().map(|e| self.expr(e)).transpose()?,
            ),
            Stmt::Import(i) if !i.is_lazy && i.names.len() == 1 => {
                let alias = &i.names[0];
                S::Import(
                    alias.name.to_string(),
                    alias.asname.as_ref().map(|n| n.to_string()),
                )
            }
            Stmt::Import(i) if !i.is_lazy => {
                return Err(format!(
                    "NotImplementedError: import several modules in one statement ({} names)",
                    i.names.len()
                ));
            }
            Stmt::ImportFrom(i) if !i.is_lazy && i.level == 0 => {
                let module = i
                    .module
                    .as_ref()
                    .ok_or("SyntaxError: invalid import")?
                    .to_string();
                let mut names = vec![];
                for alias in &i.names {
                    if alias.name.as_str() == "*" {
                        return unsupported("wildcard import");
                    }
                    names.push((
                        alias.name.to_string(),
                        alias.asname.as_ref().map(|n| n.to_string()),
                    ));
                }
                S::ImportFrom(module, names)
            }
            Stmt::Global(g) => S::Global(g.names.iter().map(|n| n.to_string()).collect()),
            Stmt::Nonlocal(n) if scope == Scope::Function => {
                S::Nonlocal(n.names.iter().map(|n| n.to_string()).collect())
            }
            Stmt::Nonlocal(_) => {
                return Err("SyntaxError: nonlocal declaration not allowed at module level".into());
            }
            Stmt::Expr(e) => S::Eval(self.expr(&e.value)?),
            Stmt::Pass(_) => S::Pass,
            Stmt::Break(_) if in_loop => S::Break,
            Stmt::Break(_) => return Err("SyntaxError: 'break' outside loop".into()),
            Stmt::Continue(_) if in_loop => S::Continue,
            Stmt::Continue(_) => return Err("SyntaxError: 'continue' not properly in loop".into()),
            Stmt::With(_) => return unsupported("with statement"),
            Stmt::Match(_) => return unsupported("match statement"),
            Stmt::TypeAlias(_) => return unsupported("type alias"),
            _ => return unsupported("statement"),
        })
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Scope {
    Module,
    Function,
    Class,
}

pub fn parse(source: &str) -> Result<Vec<S>> {
    let parsed =
        ruff_python_parser::parse_module(source).map_err(|e| format!("SyntaxError: {e}"))?;
    let mut line_starts = vec![0];
    line_starts.extend(source.match_indices('\n').map(|(i, _)| i + 1));
    Ctx {
        hidden: 0,
        line_starts,
    }
    .block(&parsed.syntax().body, Scope::Module, false)
}
