// SPDX-License-Identifier: GPL-3.0-or-later
use super::{Fault, Heap, Item, Kind, Result, V, numeric, sequence};
use std::rc::Rc;

#[derive(Clone, Copy)]
pub(super) enum Export {
    Sqrt,
    Loads,
    FindIter,
    I64Array,
    F64Array,
}

impl Export {
    pub fn lookup(module: &str, name: &str) -> Result<Self> {
        Ok(match (module, name) {
            ("math", "sqrt") => Self::Sqrt,
            ("json", "loads") => Self::Loads,
            ("re", "finditer") => Self::FindIter,
            ("pyrs", "i64array") => Self::I64Array,
            ("pyrs", "f64array") => Self::F64Array,
            _ => {
                return Err(
                    Kind::ImportError.error(format!("cannot import name '{name}' from '{module}'"))
                );
            }
        })
    }

    pub fn call<'a>(self, heap: &mut Heap<'a>, args: &[V<'a>]) -> Result<V<'a>> {
        match (self, args) {
            (Self::Sqrt, [value]) => {
                let x = numeric::number(value)?;
                if x < 0.0 {
                    return Err(Kind::ValueError.error("math domain error"));
                }
                Ok(V::Float(x.sqrt()))
            }
            (Self::Loads, [V::Str(text)]) => loads(heap, text),
            (Self::FindIter, [V::Str(pattern), V::Str(text)]) => Ok(V::Matches(Rc::new(
                std::cell::RefCell::new(Matches::new(pattern, text)?),
            ))),
            (Self::I64Array, [size]) => sequence::array("i64array", size),
            (Self::F64Array, [size]) => sequence::array("f64array", size),
            _ => Err(Kind::TypeError.error("invalid module function arguments")),
        }
    }
}

fn loads<'a>(heap: &mut Heap<'a>, input: &str) -> Result<V<'a>> {
    let value: serde_json::Value =
        serde_json::from_str(input).map_err(|e| Kind::JSONDecodeError.error(format!("{e}")))?;
    from_json(heap, value)
}

fn from_json<'a>(heap: &mut Heap<'a>, value: serde_json::Value) -> Result<V<'a>> {
    use serde_json::Value;
    Ok(match value {
        Value::Null => V::None,
        Value::Bool(b) => V::Bool(b),
        Value::String(s) => V::Str(s),
        Value::Number(n) if n.is_i64() => {
            V::Small(n.as_i64().ok_or(Fault::System("JSON integer"))?)
        }
        Value::Number(n) if n.is_f64() => V::Float(
            n.as_f64()
                .ok_or_else(|| Kind::OverflowError.error("JSON number"))?,
        ),
        Value::Number(n) => V::Int(
            n.to_string()
                .parse()
                .map_err(|_| Kind::ValueError.error("JSON integer"))?,
        ),
        Value::Array(items) => {
            let values = items
                .into_iter()
                .map(|item| from_json(heap, item))
                .collect::<Result<_>>()?;
            V::List(heap.list(values))
        }
        Value::Object(entries) => {
            let dict = heap.dict();
            for (key, value) in entries {
                dict.set(Item::Str(key), from_json(heap, value)?)
                    .map_err(|_| Fault::System("JSON string key"))?;
            }
            V::Dict(dict)
        }
    })
}

#[derive(Clone)]
pub(super) struct Matches {
    pattern: regex::Regex,
    text: Rc<str>,
    offset: usize,
}
impl Matches {
    pub fn new(pattern: &str, text: &str) -> Result<Self> {
        let pattern =
            regex::Regex::new(pattern).map_err(|e| Kind::PatternError.error(format!("{e}")))?;
        Ok(Self {
            pattern,
            text: text.into(),
            offset: 0,
        })
    }
    pub fn next<'a>(&mut self) -> Result<Option<V<'a>>> {
        let Some(m) = self.pattern.find_at(&self.text, self.offset) else {
            return Ok(None);
        };
        if m.is_empty() {
            return Err(Fault::Unsupported("empty regex matches".into()));
        }
        self.offset = m.end();
        Ok(Some(V::Match(m.as_str().into())))
    }
}
