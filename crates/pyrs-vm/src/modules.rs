// SPDX-License-Identifier: GPL-3.0-or-later
use super::{Fault, Item, Kind, List, Result, V, numeric, sequence};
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

    pub fn call<'a>(self, args: &[V<'a>]) -> Result<V<'a>> {
        match (self, args) {
            (Self::Sqrt, [value]) => {
                let x = numeric::number(value)?;
                if x < 0.0 {
                    return Err(Kind::ValueError.error("math domain error"));
                }
                Ok(V::Float(x.sqrt()))
            }
            (Self::Loads, [V::Str(text)]) => loads(text),
            (Self::FindIter, [V::Str(pattern), V::Str(text)]) => Ok(V::Matches(Rc::new(
                std::cell::RefCell::new(Matches::new(pattern, text)?),
            ))),
            (Self::I64Array, [size]) => sequence::array("i64array", size),
            (Self::F64Array, [size]) => sequence::array("f64array", size),
            _ => Err(Kind::TypeError.error("invalid module function arguments")),
        }
    }
}

fn loads<'a>(input: &str) -> Result<V<'a>> {
    let value: serde_json::Value =
        serde_json::from_str(input).map_err(|e| Kind::JSONDecodeError.error(format!("{e}")))?;
    fn scalar(value: serde_json::Value) -> Result<Item> {
        Ok(match value {
            serde_json::Value::Null => Item::None,
            serde_json::Value::Bool(b) => Item::Bool(b),
            serde_json::Value::String(s) => Item::Str(s),
            serde_json::Value::Number(n) => {
                if let Some(i) = n.as_i64() {
                    Item::Small(i)
                } else if n.is_f64() {
                    Item::Float(
                        n.as_f64()
                            .ok_or_else(|| Kind::OverflowError.error("JSON number"))?,
                    )
                } else {
                    Item::Int(
                        n.to_string()
                            .parse()
                            .map_err(|_| Kind::ValueError.error("JSON integer"))?,
                    )
                }
            }
            _ => return Err(Fault::Unsupported("nested JSON containers".into())),
        })
    }
    if let serde_json::Value::Array(items) = value {
        Ok(V::List(List::new(
            items.into_iter().map(scalar).collect::<Result<_>>()?,
        )))
    } else {
        Ok(V::from_item(scalar(value)?))
    }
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
