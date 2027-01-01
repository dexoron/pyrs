// SPDX-License-Identifier: GPL-3.0-or-later
use pyrs_ast::{Expr, Stmt, Target};
use pyrs_bytecode::{Code, Instruction as I};
type Result<T> = std::result::Result<T, String>;
fn emit(e: &Expr, out: &mut Code) -> Result<()> {
    let op = match e {
        Expr::Int(i) => i
            .parse()
            .map(I::Small)
            .unwrap_or_else(|_| I::Int(i.clone())),
        Expr::Index(value, index) => {
            emit(value, out)?;
            emit(index, out)?;
            I::Index
        }
        Expr::Tuple(elts) => {
            for e in elts {
                emit(e, out)?
            }
            I::Tuple(elts.len())
        }
        Expr::Conditional(test, yes, no) => {
            emit(test, out)?;
            let branch = out.len();
            out.push(I::JumpFalse(0));
            emit(yes, out)?;
            let end = out.len();
            out.push(I::Jump(0));
            out[branch] = I::JumpFalse(out.len());
            emit(no, out)?;
            out[end] = I::Jump(out.len());
            return Ok(());
        }
        Expr::Str(s) => I::Str(s.clone()),
        Expr::Bool(b) => I::Bool(*b),
        Expr::None => I::None,
        Expr::Name(n) => I::Load(n.clone()),
        Expr::Binary(a, op, b) => {
            emit(a, out)?;
            emit(b, out)?;
            I::Binary(*op)
        }
        Expr::Float(n) => I::Float(*n),
        Expr::List(items) | Expr::Set(items) => {
            for item in items {
                emit(item, out)?
            }
            if matches!(e, Expr::Set(_)) {
                I::Set(items.len())
            } else {
                I::List(items.len())
            }
        }
        Expr::Dict(items) => {
            for (k, v) in items {
                emit(k, out)?;
                emit(v, out)?
            }
            I::Dict(items.len())
        }
        Expr::Unary(op, value) => {
            emit(value, out)?;
            I::Unary(*op)
        }
        Expr::Slice(start, stop, step) => {
            for bound in [start, stop, step] {
                if let Some(value) = bound {
                    emit(value, out)?;
                } else {
                    out.push(I::None);
                }
            }
            I::Slice
        }
        Expr::And(a, b) | Expr::Or(a, b) => {
            emit(a, out)?;
            out.push(I::Copy);
            let jump = out.len();
            out.push(I::Pop);
            out.push(I::Pop);
            emit(b, out)?;
            out[jump] = if matches!(e, Expr::And(..)) {
                I::JumpFalse(out.len())
            } else {
                I::JumpTrue(out.len())
            };
            return Ok(());
        }
        Expr::Compare(a, rest) => {
            emit(a, out)?;
            let mut jumps = vec![];
            for (i, (op, right)) in rest.iter().enumerate() {
                emit(right, out)?;
                if i + 1 == rest.len() {
                    out.push(I::Binary(*op))
                } else {
                    jumps.push((out.len(), *op));
                    out.push(I::CompareNext(*op, 0))
                }
            }
            for (pc, op) in jumps {
                out[pc] = I::CompareNext(op, out.len())
            }
            return Ok(());
        }
        Expr::Method(obj, name, args) => {
            emit(obj, out)?;
            for arg in args {
                emit(arg, out)?
            }
            I::Method(name.clone(), args.len())
        }
        Expr::Call(f, args, kw) => {
            emit(f, out)?;
            for arg in args {
                emit(arg, out)?
            }
            if kw.is_empty() {
                I::Call(args.len())
            } else {
                for (_, value) in kw {
                    emit(value, out)?;
                }
                I::CallKeywords(
                    args.len(),
                    kw.iter().map(|(name, _)| name.clone()).collect(),
                )
            }
        }
        _ => return Err("NotImplementedError: expression in compiler".into()),
    };
    out.push(op);
    Ok(())
}
fn store(target: &Target, out: &mut Code) -> Result<()> {
    match target {
        Target::Name(n) => out.push(I::Store(n.clone())),
        Target::Index(obj, index) => {
            emit(obj, out)?;
            emit(index, out)?;
            out.push(I::SetIndex)
        }
        Target::Tuple(items) => {
            out.push(I::Unpack(items.len()));
            for item in items {
                store(item, out)?
            }
        }
        _ => return Err("NotImplementedError: attribute assignment".into()),
    }
    Ok(())
}
struct Loop {
    start: usize,
    iterator: bool,
    breaks: Vec<usize>,
}
fn block(body: &[Stmt], out: &mut Code, loops: &mut Vec<Loop>) -> Result<()> {
    for stmt in body {
        match stmt {
            Stmt::Pass => {}
            Stmt::Import(module, alias)
                if matches!(module.as_str(), "math" | "json" | "re" | "pyrs") =>
            {
                out.push(I::ImportModule(module.clone()));
                out.push(I::Store(alias.as_ref().unwrap_or(module).clone()))
            }
            Stmt::ImportFrom(module, names)
                if matches!(module.as_str(), "math" | "json" | "re" | "pyrs") =>
            {
                for (name, alias) in names {
                    out.push(I::ImportFrom(module.clone(), name.clone()));
                    out.push(I::Store(alias.as_ref().unwrap_or(name).clone()));
                }
            }
            Stmt::Assign(targets, e) => {
                emit(e, out)?;
                for (i, target) in targets.iter().enumerate() {
                    if i + 1 < targets.len() {
                        out.push(I::Copy)
                    }
                    store(target, out)?;
                }
            }
            Stmt::AugAssign(target, op, e) => {
                match target {
                    Target::Name(n) => out.push(I::Load(n.clone())),
                    Target::Index(obj, index) => {
                        emit(obj, out)?;
                        emit(index, out)?;
                        out.push(I::CopyIndex)
                    }
                    _ => return Err("NotImplementedError: augmented target".into()),
                }
                emit(e, out)?;
                out.push(I::Binary(*op));
                if matches!(target, Target::Index(..)) {
                    out.push(I::StoreAugmented)
                } else {
                    store(target, out)?
                }
            }
            Stmt::Break | Stmt::Continue => {
                let current = loops.last_mut().ok_or("SyntaxError: outside loop")?;
                if matches!(stmt, Stmt::Break) {
                    if current.iterator {
                        out.push(I::Pop)
                    }
                    current.breaks.push(out.len());
                    out.push(I::Jump(0))
                } else {
                    out.push(I::Jump(current.start))
                }
            }
            Stmt::Eval(e) => {
                emit(e, out)?;
                out.push(I::Pop)
            }
            Stmt::Return(e) => {
                emit(e, out)?;
                out.push(I::Return)
            }
            Stmt::Raise(Some(e)) => {
                emit(e, out)?;
                out.push(I::Raise)
            }
            Stmt::Try(body, handlers, otherwise, final_body) if final_body.is_empty() => {
                let start = out.len();
                let depth = loops.iter().filter(|l| l.iterator).count();
                out.push(I::Try { end: 0, depth });
                block(body, out, loops)?;
                let end = out.len();
                out[start] = I::Try { end, depth };
                out.push(I::Jump(0));
                let mut exits = Vec::new();
                for handler in handlers {
                    if handler.name.is_some() {
                        return Err("NotImplementedError: exception binding".into());
                    }
                    let skip = match &handler.kind {
                        Some(Expr::Name(name)) => {
                            out.push(I::Load(name.clone()));
                            out.push(I::MatchException);
                            let pc = out.len();
                            out.push(I::JumpFalse(0));
                            Some(pc)
                        }
                        None => None,
                        _ => return Err("NotImplementedError: exception handler type".into()),
                    };
                    out.push(I::Pop);
                    block(&handler.body, out, loops)?;
                    exits.push(out.len());
                    out.push(I::Jump(0));
                    if let Some(pc) = skip {
                        out[pc] = I::JumpFalse(out.len());
                    }
                }
                out.push(I::Raise);
                out[end] = I::Jump(out.len());
                block(otherwise, out, loops)?;
                for pc in exits {
                    out[pc] = I::Jump(out.len());
                }
            }
            Stmt::Def(f) if f.decorators.is_empty() => {
                let (n, args) = (&f.name, &f.params);
                let mut code = compile(&f.body)?;
                // Python binds a name throughout the function, even before its first assignment.
                let mut names: std::collections::HashMap<_, _> = args
                    .iter()
                    .cloned()
                    .enumerate()
                    .map(|(i, name)| (name, i))
                    .collect();
                if let Some(vararg) = &f.vararg
                    && names.insert(vararg.clone(), args.len()).is_some()
                {
                    return Err("SyntaxError: duplicate argument in function definition".into());
                }
                for ins in &code {
                    if let I::Store(name) = ins {
                        let slot = names.len();
                        names.entry(name.clone()).or_insert(slot);
                    }
                }
                for ins in &mut code {
                    match ins {
                        I::Load(name) | I::Store(name) => {
                            if let Some(&slot) = names.get(name) {
                                *ins = if matches!(ins, I::Load(_)) {
                                    I::Local(slot)
                                } else {
                                    I::SetLocal(slot)
                                };
                            }
                        }
                        _ => {}
                    }
                }
                for default in &f.defaults {
                    emit(default, out)?;
                }
                out.push(I::Function(pyrs_bytecode::Function {
                    params: args.clone(),
                    defaults: f.defaults.len(),
                    vararg: f.vararg.is_some(),
                    slots: names.len(),
                    body: code,
                }));
                out.push(I::Store(n.clone()))
            }
            Stmt::If(test, yes, no) => {
                emit(test, out)?;
                let branch = out.len();
                out.push(I::JumpFalse(0));
                block(yes, out, loops)?;
                let end = out.len();
                out.push(I::Jump(0));
                out[branch] = I::JumpFalse(out.len());
                block(no, out, loops)?;
                out[end] = I::Jump(out.len());
            }
            Stmt::While(_, body, otherwise) | Stmt::For(_, _, body, otherwise) => {
                let iterator = matches!(stmt, Stmt::For(..));
                if let Stmt::For(_, e, ..) = stmt {
                    emit(e, out)?;
                    out.push(I::Iter)
                }
                let start = out.len();
                if let Stmt::While(test, ..) = stmt {
                    emit(test, out)?
                }
                let exit = out.len();
                if let Stmt::For(target, ..) = stmt {
                    out.push(I::Next(0));
                    store(target, out)?
                } else {
                    out.push(I::JumpFalse(0))
                }
                loops.push(Loop {
                    start,
                    iterator,
                    breaks: vec![],
                });
                block(body, out, loops)?;
                out.push(I::Jump(start));
                out[exit] = if iterator {
                    I::Next(out.len())
                } else {
                    I::JumpFalse(out.len())
                };
                let current = loops.pop().expect("loop pushed before compiling its body");
                block(otherwise, out, loops)?;
                for pc in current.breaks {
                    out[pc] = I::Jump(out.len())
                }
            }
            _ => return Err("NotImplementedError: statement in compiler".into()),
        }
    }
    Ok(())
}
pub fn compile(body: &[Stmt]) -> Result<Code> {
    let mut code = vec![];
    block(body, &mut code, &mut vec![])?;
    code.extend([I::None, I::Return]);
    Ok(code)
}
