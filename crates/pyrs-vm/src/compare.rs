// SPDX-License-Identifier: GPL-3.0-or-later
use super::{Fault, Heap, Kind, Op, Result, V, binary};
use std::{collections::HashSet, rc::Rc};

pub(super) fn equal<'a>(heap: &mut Heap<'a>, a: &V<'a>, b: &V<'a>) -> Result<bool> {
    compare(heap, a, b, &mut HashSet::new())
}

fn compare<'a>(
    heap: &mut Heap<'a>,
    a: &V<'a>,
    b: &V<'a>,
    active: &mut HashSet<(usize, usize)>,
) -> Result<bool> {
    let pair = match (a, b) {
        (V::List(l), V::List(r)) => (l.identity(), r.identity()),
        (V::Dict(l), V::Dict(r)) => (l.identity(), r.identity()),
        (V::Tuple(l), V::Tuple(r)) => (l.as_ptr() as usize, r.as_ptr() as usize),
        (V::Set(l), V::Set(r)) => {
            if l.len() != r.len() {
                return Ok(false);
            }
            for i in 0..l.len() {
                let key = l.get(i).ok_or(Fault::System("missing set item"))?;
                if !r
                    .contains(&key)
                    .map_err(|_| Fault::Unsupported("NaN key".into()))?
                {
                    return Ok(false);
                }
            }
            return Ok(true);
        }
        (V::List(_) | V::Dict(_) | V::Tuple(_) | V::Set(_), _)
        | (_, V::List(_) | V::Dict(_) | V::Tuple(_) | V::Set(_)) => return Ok(false),
        (V::Str(_) | V::Char(_), V::Int(_) | V::Small(_) | V::Float(_) | V::Bool(_))
        | (V::Int(_) | V::Small(_) | V::Float(_) | V::Bool(_), V::Str(_) | V::Char(_)) => {
            return Ok(false);
        }
        (V::Iter(l), V::Iter(r)) => return Ok(Rc::ptr_eq(l, r)),
        _ => {
            return Ok(matches!(
                binary(heap, a.clone(), Op::Eq, b.clone())?,
                V::Bool(true)
            ));
        }
    };
    if pair.0 == pair.1 {
        return Ok(true);
    }
    if active.len() >= 256 || !active.insert(pair) {
        return Err(Kind::RecursionError.error("maximum recursion depth exceeded in comparison"));
    }
    let result = match (a, b) {
        (V::List(l), V::List(r)) => sequence(heap, &l.snapshot(), &r.snapshot(), active)?,
        (V::Tuple(l), V::Tuple(r)) => sequence(heap, l, r, active)?,
        (V::Dict(l), V::Dict(r)) => {
            if l.len() != r.len() {
                return Ok(false);
            }
            for i in 0..l.len() {
                let (key, value) = l.entry(i).ok_or(Fault::System("missing dictionary item"))?;
                let Some(other) = r
                    .get(key)
                    .map_err(|_| Fault::Unsupported("NaN key".into()))?
                else {
                    return Ok(false);
                };
                if !compare(heap, &value, &other, active)? {
                    return Ok(false);
                }
            }
            true
        }
        _ => return Err(Fault::System("invalid comparison")),
    };
    active.remove(&pair);
    Ok(result)
}

fn sequence<'a>(
    heap: &mut Heap<'a>,
    left: &[V<'a>],
    right: &[V<'a>],
    active: &mut HashSet<(usize, usize)>,
) -> Result<bool> {
    if left.len() != right.len() {
        return Ok(false);
    }
    for (a, b) in left.iter().zip(right) {
        if !compare(heap, a, b, active)? {
            return Ok(false);
        }
    }
    Ok(true)
}
