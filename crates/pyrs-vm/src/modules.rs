// SPDX-License-Identifier: GPL-3.0-or-later
use super::{Item, List, Result, V};
use std::rc::Rc;

pub(super) fn loads(input: &str) -> Result<V<'static>> {
    let value: serde_json::Value =
        serde_json::from_str(input).map_err(|e| format!("JSONDecodeError: {e}"))?;
    fn scalar(value: serde_json::Value) -> Result<Item> {
        Ok(match value {
            serde_json::Value::Null => Item::None,
            serde_json::Value::Bool(b) => Item::Bool(b),
            serde_json::Value::String(s) => Item::Str(s),
            serde_json::Value::Number(n) => {
                if let Some(i) = n.as_i64() {
                    Item::Small(i)
                } else if n.is_f64() {
                    Item::Float(n.as_f64().ok_or("OverflowError: JSON number")?)
                } else {
                    Item::Int(
                        n.to_string()
                            .parse()
                            .map_err(|_| "ValueError: JSON integer")?,
                    )
                }
            }
            _ => return Err("NotImplementedError: nested JSON containers".into()),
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
        let pattern = regex::Regex::new(pattern).map_err(|e| format!("PatternError: {e}"))?;
        Ok(Self {
            pattern,
            text: text.into(),
            offset: 0,
        })
    }
    pub fn next(&mut self) -> Result<Option<V<'static>>> {
        let Some(m) = self.pattern.find_at(&self.text, self.offset) else {
            return Ok(None);
        };
        if m.is_empty() {
            return Err("NotImplementedError: empty regex matches".into());
        }
        self.offset = m.end();
        Ok(Some(V::Match(m.as_str().into())))
    }
}
