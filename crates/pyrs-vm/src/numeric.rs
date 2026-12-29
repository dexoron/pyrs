// SPDX-License-Identifier: GPL-3.0-or-later
use super::{Op, Result, V};
use num_bigint::BigInt;

pub(super) fn number(value: &V<'_>) -> Result<f64> {
    match value {
        V::Float(x) => Ok(*x),
        V::Small(n) => Ok(*n as f64),
        V::Bool(b) => Ok(u8::from(*b) as f64),
        V::Int(n) => n
            .to_string()
            .parse::<f64>()
            .ok()
            .filter(|x| x.is_finite())
            .ok_or_else(|| "OverflowError: int too large to convert to float".into()),
        _ => Err("TypeError: expected a number".into()),
    }
}

pub(super) fn integer(value: &V<'_>) -> Result<BigInt> {
    match value {
        V::Small(n) => Ok((*n).into()),
        V::Int(n) => Ok(n.clone()),
        V::Bool(b) => Ok(u8::from(*b).into()),
        V::Float(x) if x.is_nan() => Err("ValueError: cannot convert NaN to integer".into()),
        V::Float(x) if x.is_infinite() => {
            Err("OverflowError: cannot convert infinity to integer".into())
        }
        V::Float(x) => format!("{:.0}", x.trunc())
            .parse()
            .map_err(|_| "ValueError: integer".into()),
        V::Str(s) => s
            .trim()
            .parse()
            .map_err(|_| "ValueError: invalid integer".into()),
        _ => Err("TypeError: expected a number".into()),
    }
}

pub(super) fn float_op<'a>(a: f64, op: Op, b: f64) -> Result<V<'a>> {
    if b == 0.0 && matches!(op, Op::Div | Op::FloorDiv | Op::Mod) {
        return Err("ZeroDivisionError: float division by zero".into());
    }
    Ok(match op {
        Op::Add => V::Float(a + b),
        Op::Sub => V::Float(a - b),
        Op::Mul => V::Float(a * b),
        Op::Div => V::Float(a / b),
        Op::Pow if a == 0.0 && b < 0.0 => {
            return Err("ZeroDivisionError: zero to negative power".into());
        }
        Op::Pow if a < 0.0 && b.fract() != 0.0 => {
            return Err("NotImplementedError: complex power".into());
        }
        Op::Pow => V::Float(a.powf(b)),
        Op::Lt => V::Bool(a < b),
        Op::Le => V::Bool(a <= b),
        Op::Gt => V::Bool(a > b),
        Op::Ge => V::Bool(a >= b),
        Op::Eq => V::Bool(a == b),
        Op::Ne => V::Bool(a != b),
        _ => return Err("NotImplementedError: float operation".into()),
    })
}
