// SPDX-License-Identifier: GPL-3.0-or-later
use super::numeric;
use super::{Fault, Item, Kind, Result, V};
use pyrs_object::{Array, List};
use std::{cell::RefCell, rc::Rc};

pub(super) fn iterator(value: V<'_>) -> Result<V<'_>> {
    match value {
        V::Iter(_) | V::Matches(_) => Ok(value),
        V::Char(c) => iterator(V::Str(c.to_string())),
        _ => Ok(V::Iter(Rc::new(RefCell::new(Iter::new(value)?)))),
    }
}

pub(super) fn next<'a>(value: &V<'a>) -> Result<Option<V<'a>>> {
    match value {
        V::Iter(iter) => iter.borrow_mut().next(),
        V::Matches(matches) => matches.borrow_mut().next(),
        _ => Err(Kind::TypeError.error("object is not an iterator")),
    }
}

#[derive(Clone, Copy)]
pub(super) enum View {
    Keys,
    Values,
    Items,
}

pub(super) struct Iter<'a> {
    source: V<'a>,
    position: usize,
    initial_len: usize,
    exhausted: bool,
}

impl<'a> Iter<'a> {
    fn new(source: V<'a>) -> Result<Self> {
        let initial_len = match &source {
            V::List(l) => l.len(),
            V::Tuple(t) => t.len(),
            V::Dict(d) | V::DictView(d, _) => d.len(),
            V::Set(s) => s.len(),
            V::Range(..) | V::Str(_) => 0,
            _ => return Err(Kind::TypeError.error("object is not iterable")),
        };
        Ok(Self {
            source,
            position: 0,
            initial_len,
            exhausted: false,
        })
    }

    fn next(&mut self) -> Result<Option<V<'a>>> {
        if self.exhausted {
            return Ok(None);
        }
        let i = self.position;
        let item = match &mut self.source {
            V::Range(n, end, step) => {
                if (*step > 0 && *n >= *end) || (*step < 0 && *n <= *end) {
                    None
                } else {
                    let item = V::Small(*n);
                    *n = n.checked_add(*step).unwrap_or(*end);
                    Some(item)
                }
            }
            V::Str(s) => {
                if let Some(ch) = s[i..].chars().next() {
                    self.position += ch.len_utf8();
                    return Ok(Some(V::Char(ch)));
                }
                None
            }
            V::List(l) => l.get(i).map(V::from_item),
            V::Tuple(t) => t.get(i).cloned(),
            V::Dict(d) | V::DictView(d, _) => {
                if d.len() != self.initial_len {
                    return Err(
                        Kind::RuntimeError.error("dictionary changed size during iteration")
                    );
                }
                let pair = d.entry(i);
                pair.map(|(key, value)| match self.source {
                    V::DictView(_, View::Values) => V::from_item(value),
                    V::DictView(_, View::Items) => {
                        V::Tuple([V::from_item(key), V::from_item(value)].into())
                    }
                    _ => V::from_item(key),
                })
            }
            V::Set(s) => {
                if s.len() != self.initial_len {
                    return Err(Kind::RuntimeError.error("Set changed size during iteration"));
                }
                s.get(i).map(V::from_item)
            }
            _ => return Err(Fault::System("invalid iterator")),
        };
        if item.is_some() {
            self.position += 1;
        } else {
            self.exhausted = true;
        }
        Ok(item)
    }
}

fn bound(value: &V<'_>) -> Result<Option<i128>> {
    Ok(Some(match value {
        V::None => return Ok(None),
        V::Small(n) => i128::from(*n),
        V::Bool(b) => i128::from(*b),
        V::Int(n) => i64::try_from(n)
            .unwrap_or(if n.sign() == num_bigint::Sign::Minus {
                i64::MIN
            } else {
                i64::MAX
            })
            .into(),
        _ => return Err(Kind::TypeError.error("slice indices must be integers or None")),
    }))
}

struct Slice {
    start: i128,
    stop: i128,
    step: i128,
}

impl Slice {
    fn normalize(bounds: &[V<'_>; 3], len: usize) -> Result<Self> {
        let step = bound(&bounds[2])?.unwrap_or(1);
        if step == 0 {
            return Err(Kind::ValueError.error("slice step cannot be zero"));
        }
        let len = len as i128;
        let (low, high) = if step < 0 { (-1, len - 1) } else { (0, len) };
        let limit = |v: &V<'_>, default| -> Result<i128> {
            Ok(match bound(v)? {
                None => default,
                Some(i) => (if i < 0 { i + len } else { i }).clamp(low, high),
            })
        };
        let (first, last) = if step < 0 { (high, low) } else { (low, high) };
        Ok(Self {
            start: limit(&bounds[0], first)?,
            stop: limit(&bounds[1], last)?,
            step,
        })
    }

    fn indices(&self) -> impl Iterator<Item = usize> {
        let mut i = self.start;
        std::iter::from_fn(move || {
            if if self.step > 0 {
                i >= self.stop
            } else {
                i <= self.stop
            } {
                return None;
            }
            let index = i as usize;
            i += self.step;
            Some(index)
        })
    }
}

fn index(value: V<'_>, len: usize) -> Result<usize> {
    let i = match value {
        V::Small(i) => i,
        V::Bool(b) => i64::from(b),
        V::Int(n) => i64::try_from(n).map_err(|_| Kind::IndexError.error("index out of range"))?,
        _ => return Err(Kind::TypeError.error("index must be an integer")),
    };
    let pos = if i < 0 {
        usize::try_from(i.unsigned_abs())
            .ok()
            .and_then(|n| len.checked_sub(n))
    } else {
        usize::try_from(i).ok()
    };
    pos.filter(|&n| n < len)
        .ok_or_else(|| Kind::IndexError.error("index out of range"))
}

pub(super) fn get<'a>(container: V<'a>, idx: V<'a>) -> Result<V<'a>> {
    match container {
        V::Integers(a) => Ok(V::Small(
            a.get(index(idx, a.len())?)
                .ok_or_else(|| Kind::IndexError.error("array index"))?,
        )),
        V::Floats(a) => Ok(V::Float(
            a.get(index(idx, a.len())?)
                .ok_or_else(|| Kind::IndexError.error("array index"))?,
        )),
        V::Dict(d) => d
            .get(idx.key()?)
            .map_err(|_| Fault::Unsupported("NaN key".into()))?
            .map(V::from_item)
            .ok_or_else(|| Kind::KeyError.error("missing key")),
        V::List(l) if let V::Slice(bounds) = idx => {
            let slice = Slice::normalize(&bounds, l.len())?;
            Ok(V::List(List::new(
                slice.indices().filter_map(|i| l.get(i)).collect(),
            )))
        }
        V::List(l) => Ok(V::from_item(
            l.get(index(idx, l.len())?)
                .ok_or_else(|| Kind::IndexError.error("list index"))?,
        )),
        V::Tuple(t) if let V::Slice(bounds) = idx => {
            let slice = Slice::normalize(&bounds, t.len())?;
            if slice.start == 0 && slice.stop == t.len() as i128 && slice.step == 1 {
                return Ok(V::Tuple(t));
            }
            Ok(V::Tuple(slice.indices().map(|i| t[i].clone()).collect()))
        }
        V::Tuple(t) => Ok(t[index(idx, t.len())?].clone()),
        V::Str(s) if let V::Slice(bounds) = idx => {
            let chars: Vec<_> = s.chars().collect();
            let slice = Slice::normalize(&bounds, chars.len())?;
            Ok(V::Str(slice.indices().map(|i| chars[i]).collect()))
        }
        V::Char(c) => get(V::Str(c.to_string()), idx),
        V::Str(s) => {
            let pos = index(idx, s.chars().count())?;
            Ok(V::Char(
                s.chars()
                    .nth(pos)
                    .ok_or_else(|| Kind::IndexError.error("string index"))?,
            ))
        }
        _ => Err(Kind::TypeError.error("object is not subscriptable")),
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
            .set(idx.key()?, value.scalar()?)
            .map_err(|_| Fault::Unsupported("NaN key".into())),
        V::List(l) if let V::Slice(bounds) = idx => {
            let slice = Slice::normalize(&bounds, l.len())?;
            // Snapshot before mutation, including when the right side aliases l.
            let items = list(value)?.snapshot();
            if slice.step == 1 {
                let start = slice.start as usize;
                let stop = slice.stop.max(slice.start) as usize;
                l.replace_range(start..stop, items);
            } else {
                if slice.indices().count() != items.len() {
                    return Err(Kind::ValueError.error("extended slice length mismatch"));
                }
                for (i, item) in slice.indices().zip(items) {
                    l.set(i, item);
                }
            }
            Ok(())
        }
        V::Tuple(_) | V::Str(_) | V::Char(_) => {
            Err(Kind::TypeError.error("object does not support item assignment"))
        }
        V::List(l) => {
            let pos = index(idx, l.len())?;
            if !l.set(pos, value.scalar()?) {
                return Err(Kind::IndexError.error("list index"));
            }
            Ok(())
        }
        _ => Err(Kind::TypeError.error("object does not support item assignment")),
    }
}

pub(super) fn list(value: V<'_>) -> Result<List> {
    let items = match value {
        V::List(l) => l.snapshot(),
        V::Dict(_) | V::DictView(..) | V::Set(_) | V::Iter(_) | V::Range(..) => {
            let iter = iterator(value)?;
            let mut items = Vec::new();
            while let Some(item) = next(&iter)? {
                if items.len() >= 2_000_000 {
                    return Err(Kind::MemoryError.error("list too large"));
                }
                items.push(item.scalar()?);
            }
            items
        }
        V::Char(c) => vec![Item::Str(c.to_string())],
        V::Tuple(t) => t.iter().map(V::scalar).collect::<Result<_>>()?,
        V::Str(s) => s.chars().map(|c| Item::Str(c.to_string())).collect(),
        _ => return Err(Kind::TypeError.error("object is not iterable")),
    };
    Ok(List::new(items))
}

fn as_integer(value: &V<'_>) -> Result<i64> {
    match value {
        V::Small(n) => Ok(*n),
        V::Bool(b) => Ok(i64::from(*b)),
        V::Int(n) => i64::try_from(n).map_err(|_| Kind::OverflowError.error("integer outside i64")),
        _ => Err(Kind::TypeError.error("expected integer")),
    }
}

pub(super) fn array<'a>(kind: &str, value: &V<'a>) -> Result<V<'a>> {
    let n = as_integer(value)?;
    if n < 0 {
        return Err(Kind::ValueError.error("negative array size"));
    }
    if n > 8_388_608 {
        return Err(Kind::MemoryError.error("array too large"));
    }
    let n = n as usize;
    if kind == "i64array" {
        Array::zeros(n).map(V::Integers)
    } else {
        Array::zeros(n).map(V::Floats)
    }
    .map_err(|_| Kind::MemoryError.error("array allocation failed"))
}
