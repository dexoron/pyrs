// SPDX-License-Identifier: GPL-3.0-or-later
use super::{Fault, Kind, Op, Result, V};
use num_bigint::BigInt;
use std::cmp::Ordering;

pub(super) fn compare_mixed(int: &V<'_>, float: f64, op: Op, reverse: bool) -> Result<bool> {
    let order = if float.is_nan() {
        return Ok(op == Op::Ne);
    } else if float.is_infinite() {
        if float.is_sign_positive() {
            Ordering::Less
        } else {
            Ordering::Greater
        }
    } else {
        let whole = integer(&V::Float(float))?;
        integer(int)?.cmp(&whole).then_with(|| {
            if float.fract() > 0.0 {
                Ordering::Less
            } else if float.fract() < 0.0 {
                Ordering::Greater
            } else {
                Ordering::Equal
            }
        })
    };
    let order = if reverse { order.reverse() } else { order };
    Ok(match op {
        Op::Lt => order.is_lt(),
        Op::Le => order.is_le(),
        Op::Gt => order.is_gt(),
        Op::Ge => order.is_ge(),
        Op::Eq => order.is_eq(),
        Op::Ne => order.is_ne(),
        _ => return Err(Fault::System("invalid comparison")),
    })
}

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
            .ok_or_else(|| Kind::OverflowError.error("int too large to convert to float")),
        _ => Err(Kind::TypeError.error("expected a number")),
    }
}

pub(super) fn integer(value: &V<'_>) -> Result<BigInt> {
    match value {
        V::Small(n) => Ok((*n).into()),
        V::Int(n) => Ok(n.clone()),
        V::Bool(b) => Ok(u8::from(*b).into()),
        V::Float(x) if x.is_nan() => Err(Kind::ValueError.error("cannot convert NaN to integer")),
        V::Float(x) if x.is_infinite() => {
            Err(Kind::OverflowError.error("cannot convert infinity to integer"))
        }
        V::Float(x) => format!("{:.0}", x.trunc())
            .parse()
            .map_err(|_| Kind::ValueError.error("integer")),
        V::Str(s) => s
            .trim()
            .parse()
            .map_err(|_| Kind::ValueError.error("invalid integer")),
        _ => Err(Kind::TypeError.error("expected a number")),
    }
}

pub(super) fn float_op<'a>(a: f64, op: Op, b: f64) -> Result<V<'a>> {
    if b == 0.0 && matches!(op, Op::Div | Op::FloorDiv | Op::Mod) {
        return Err(Kind::ZeroDivisionError.error("float division by zero"));
    }
    Ok(match op {
        Op::Add => V::Float(a + b),
        Op::Sub => V::Float(a - b),
        Op::Mul => V::Float(a * b),
        Op::Div => V::Float(a / b),
        Op::FloorDiv | Op::Mod => {
            // Correct truncating remainder to the divisor's sign, including signed zero.
            let mut remainder = a % b;
            let mut quotient = (a - remainder) / b;
            if remainder == 0.0 {
                remainder = 0.0_f64.copysign(b);
            } else if (remainder < 0.0) != (b < 0.0) {
                remainder += b;
                quotient -= 1.0;
            }
            if op == Op::Mod {
                V::Float(remainder)
            } else if quotient == 0.0 {
                V::Float(0.0_f64.copysign(a / b))
            } else {
                V::Float(quotient.round())
            }
        }
        Op::Pow if a == 0.0 && b < 0.0 => {
            return Err(Kind::ZeroDivisionError.error("zero to negative power"));
        }
        Op::Pow if a < 0.0 && b.fract() != 0.0 => {
            return Err(Fault::Unsupported("complex power".into()));
        }
        Op::Pow => V::Float(a.powf(b)),
        Op::Lt => V::Bool(a < b),
        Op::Le => V::Bool(a <= b),
        Op::Gt => V::Bool(a > b),
        Op::Ge => V::Bool(a >= b),
        Op::Eq => V::Bool(a == b),
        Op::Ne => V::Bool(a != b),
        _ => return Err(Fault::Unsupported("float operation".into())),
    })
}
