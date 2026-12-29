// SPDX-License-Identifier: GPL-3.0-or-later
use super::numeric;
use super::{Item, Result, V};
use pyrs_object::{Array, List};

fn index(value: V<'_>, len: usize) -> Result<usize> {
    let i = match value {
        V::Small(i) => i,
        V::Bool(b) => i64::from(b),
        V::Int(n) => i64::try_from(n).map_err(|_| "IndexError: index out of range")?,
        _ => return Err("TypeError: index must be an integer".into()),
    };
    let pos = if i < 0 {
        usize::try_from(i.unsigned_abs())
            .ok()
            .and_then(|n| len.checked_sub(n))
    } else {
        usize::try_from(i).ok()
    };
    pos.filter(|&n| n < len)
        .ok_or_else(|| "IndexError: index out of range".into())
}

pub(super) fn get<'a>(container: V<'a>, idx: V<'a>) -> Result<V<'a>> {
    match container {
        V::Integers(a) => Ok(V::Small(
            a.get(index(idx, a.len())?)
                .ok_or("IndexError: array index")?,
        )),
        V::Floats(a) => Ok(V::Float(
            a.get(index(idx, a.len())?)
                .ok_or("IndexError: array index")?,
        )),
        V::Dict(d) => d
            .get(idx.scalar()?)
            .map_err(|_| "NotImplementedError: float key")?
            .map(V::from_item)
            .ok_or_else(|| "KeyError: missing key".into()),
        V::List(l) if matches!(idx, V::Slice) => Ok(V::List(List::new(l.snapshot()))),
        V::List(l) => Ok(V::from_item(
            l.get(index(idx, l.len())?)
                .ok_or("IndexError: list index")?,
        )),
        V::Tuple(t) if matches!(idx, V::Slice) => Ok(V::Tuple(t)),
        V::Tuple(t) => Ok(t[index(idx, t.len())?].clone()),
        V::Str(s) => {
            let pos = index(idx, s.chars().count())?;
            Ok(V::Char(
                s.chars().nth(pos).ok_or("IndexError: string index")?,
            ))
        }
        _ => Err("TypeError: object is not subscriptable".into()),
    }
}

pub(super) fn set(container: V<'_>, idx: V<'_>, value: V<'_>) -> Result<()> {
    match container {
        V::Integers(a) => {
            let pos = index(idx, a.len())?;
            let n = as_integer(&value)?;
            a.set(pos, n);
            Ok(())
        }
        V::Floats(a) => {
            let pos = index(idx, a.len())?;
            a.set(pos, numeric::number(&value)?);
            Ok(())
        }
        V::Dict(d) => d
            .set(idx.scalar()?, value.scalar()?)
            .map_err(|_| "NotImplementedError: float key".into()),
        V::List(l) => {
            let pos = index(idx, l.len())?;
            if !l.set(pos, value.scalar()?) {
                return Err("IndexError: list index".into());
            }
            Ok(())
        }
        _ => Err("TypeError: object does not support item assignment".into()),
    }
}

pub(super) fn list(value: V<'_>) -> Result<List> {
    let items = match value {
        V::List(l) => l.snapshot(),
        V::Tuple(t) => t.iter().map(V::scalar).collect::<Result<_>>()?,
        V::Str(s) => s.chars().map(|c| Item::Str(c.to_string())).collect(),
        V::Range(mut n, end, step) => {
            let mut items = vec![];
            while if step > 0 { n < end } else { n > end } {
                if items.len() >= 2_000_000 {
                    return Err("MemoryError: list too large".into());
                }
                items.push(Item::Small(n));
                n = n.checked_add(step).unwrap_or(end);
            }
            items
        }
        _ => return Err("TypeError: object is not iterable".into()),
    };
    Ok(List::new(items))
}

fn as_integer(value: &V<'_>) -> Result<i64> {
    match value {
        V::Small(n) => Ok(*n),
        V::Bool(b) => Ok(i64::from(*b)),
        V::Int(n) => i64::try_from(n).map_err(|_| "OverflowError: integer outside i64".into()),
        _ => Err("TypeError: expected integer".into()),
    }
}

pub(super) fn array(kind: &str, value: &V<'_>) -> Result<V<'static>> {
    let n = as_integer(value)?;
    if n < 0 {
        return Err("ValueError: negative array size".into());
    }
    if n > 8_388_608 {
        return Err("MemoryError: array too large".into());
    }
    let n = n as usize;
    if kind == "i64array" {
        Array::zeros(n).map(V::Integers)
    } else {
        Array::zeros(n).map(V::Floats)
    }
    .map_err(|_| "MemoryError: array allocation failed".into())
}
