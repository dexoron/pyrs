// SPDX-License-Identifier: GPL-3.0-or-later
//! Guarded arithmetic blocks for loops. The original code stays immutable.
use super::{I, Op, Scalar, V, scalar_binary};

#[derive(Clone, Copy)]
enum Input {
    Constant(i64),
    Local(usize),
}
impl Input {
    fn decode(ins: &I) -> Option<Self> {
        match ins {
            I::Small(n) => Some(Self::Constant(*n)),
            I::Local(i) => Some(Self::Local(*i)),
            _ => None,
        }
    }
    fn read(self, locals: &[Option<V<'_>>]) -> Option<i64> {
        match self {
            Self::Constant(n) => Some(n),
            Self::Local(i) => match locals.get(i)? {
                Some(V::Small(n)) => Some(*n),
                _ => None,
            },
        }
    }
}

// These forms preserve the operand order of the original stack code.
// In particular, do not reassociate an expression across possible overflow.
enum Expr {
    Load(Input),
    Binary(Input, Op, Input),
    Left(Input, Op, Input, Op, Input),
    Right(Input, Op, Input, Op, Input),
    Chain(Input, Op, Input, Op, Input, Op, Input),
    Pair(Input, Op, Input, Input, Op, Input, Op),
    Extended(Box<(Expr, Op, Input)>),
}
impl Expr {
    fn decode(ops: &[&I]) -> Option<Self> {
        let read = Input::decode;
        Some(match ops {
            [a] => Expr::Load(read(a)?),
            [a, b, I::Binary(op)] => Expr::Binary(read(a)?, *op, read(b)?),
            [a, b, I::Binary(op), c, I::Binary(outer)] => {
                Expr::Left(read(a)?, *op, read(b)?, *outer, read(c)?)
            }
            [a, b, c, I::Binary(op), I::Binary(outer)] => {
                Expr::Right(read(a)?, *outer, read(b)?, *op, read(c)?)
            }
            [a, b, I::Binary(op), c, I::Binary(mid), d, I::Binary(outer)] => {
                Expr::Chain(read(a)?, *op, read(b)?, *mid, read(c)?, *outer, read(d)?)
            }
            [
                a,
                b,
                I::Binary(first),
                c,
                d,
                I::Binary(second),
                I::Binary(outer),
            ] => Self::Pair(
                read(a)?,
                *first,
                read(b)?,
                read(c)?,
                *second,
                read(d)?,
                *outer,
            ),
            [head @ .., rhs, I::Binary(op)] if head.len() >= 7 => {
                Self::Extended(Box::new((Self::decode(head)?, *op, read(rhs)?)))
            }
            _ => return None,
        })
    }
    fn eval(&self, locals: &[Option<V<'_>>]) -> Option<Scalar> {
        let read = |input: Input| input.read(locals);
        match *self {
            Self::Load(a) => Some(Scalar::Int(read(a)?)),
            Self::Binary(a, op, b) => scalar_binary(read(a)?, op, read(b)?),
            Self::Left(a, op, b, outer, c) => {
                let Scalar::Int(n) = scalar_binary(read(a)?, op, read(b)?)? else {
                    return None;
                };
                scalar_binary(n, outer, read(c)?)
            }
            Self::Chain(a, Op::Mul, b, Op::Add, c, Op::RShift, Input::Constant(shift))
                if (0..64).contains(&shift) =>
            {
                let product = read(a)?.checked_mul(read(b)?)?;
                Some(Scalar::Int(product.checked_add(read(c)?)? >> shift))
            }
            Self::Chain(a, op, b, middle, c, outer, d) => {
                let Scalar::Int(n) = scalar_binary(read(a)?, op, read(b)?)? else {
                    return None;
                };
                let Scalar::Int(n) = scalar_binary(n, middle, read(c)?)? else {
                    return None;
                };
                scalar_binary(n, outer, read(d)?)
            }
            Self::Pair(a, first, b, c, second, d, outer) => {
                let Scalar::Int(left) = scalar_binary(read(a)?, first, read(b)?)? else {
                    return None;
                };
                let Scalar::Int(right) = scalar_binary(read(c)?, second, read(d)?)? else {
                    return None;
                };
                scalar_binary(left, outer, right)
            }
            Self::Extended(ref tail) => {
                let (expr, op, operand) = tail.as_ref();
                let Scalar::Int(left) = expr.eval(locals)? else {
                    return None;
                };
                scalar_binary(left, *op, read(*operand)?)
            }
            Self::Right(a, outer, b, op, c) => {
                let left = read(a)?;
                let Scalar::Int(n) = scalar_binary(read(b)?, op, read(c)?)? else {
                    return None;
                };
                scalar_binary(left, outer, n)
            }
        }
    }
}
enum Exit {
    Store(usize),
    Branch(usize),
}
struct Block {
    expr: Expr,
    exit: Exit,
    next: usize,
}
impl Block {
    // Follow forward joins but never speculate across calls, writes or branches.
    fn decode(code: &[I], start: usize) -> Option<Self> {
        let mut pc = start;
        let mut ops = [code.get(start)?; 11];
        let mut used = 0;
        for _ in 0..14 {
            let ins = code.get(pc)?;
            pc += 1;
            match ins {
                I::Small(_) | I::Local(_) | I::Binary(_) if used < ops.len() => {
                    ops[used] = ins;
                    used += 1;
                }
                I::Jump(target) if *target >= pc => pc = *target,
                I::SetLocal(_) | I::JumpFalse(_) => {
                    let expr = Expr::decode(&ops[..used])?;

                    let exit = match ins {
                        I::SetLocal(slot) => Exit::Store(*slot),
                        I::JumpFalse(target) => Exit::Branch(*target),
                        _ => return None,
                    };
                    let next = match code.get(pc) {
                        Some(I::Jump(target)) => *target,
                        _ => pc,
                    };
                    return Some(Self { expr, exit, next });
                }
                _ => return None,
            }
        }
        None
    }

    // Only commit at the exit. A failed guard replays this expression
    // at its original PC with the operand stack and locals untouched.
    fn apply(&self, locals: &mut [Option<V<'_>>]) -> Option<usize> {
        let result = self.expr.eval(locals)?;
        match self.exit {
            Exit::Store(slot) => *locals.get_mut(slot)? = Some(result.value()),
            Exit::Branch(target) if matches!(result, Scalar::Int(0) | Scalar::Bool(false)) => {
                return Some(target);
            }
            Exit::Branch(_) => {}
        }
        Some(self.next)
    }
}

pub(super) struct Adaptive {
    remaining: u8,
    blocks: Vec<Option<Block>>,
}
impl Default for Adaptive {
    fn default() -> Self {
        Self {
            remaining: 16,
            blocks: vec![],
        }
    }
}
impl Adaptive {
    pub fn backedge(
        &mut self,
        code: &[I],
        mut pc: usize,
        locals: &mut [Option<V<'_>>],
        stats: &mut super::Stats,
    ) -> usize {
        if self.remaining != 0 {
            self.remaining -= 1;
            if self.remaining != 0 {
                return pc;
            }
            // Limit the per-frame memory budget for unusually large functions.
            if code.len() <= 4096 {
                self.blocks = (0..code.len()).map(|i| Block::decode(code, i)).collect();
            }
        }
        while let Some(Some(block)) = self.blocks.get(pc) {
            let Some(next) = block.apply(locals) else {
                stats.guard_failures += 1;
                break;
            };
            stats.blocks_executed += 1;
            pc = next;
        }
        pc
    }
}
