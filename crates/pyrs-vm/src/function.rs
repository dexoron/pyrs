// SPDX-License-Identifier: GPL-3.0-or-later
use super::{Fault, Kind, Result, V};
use pyrs_bytecode::Function;

pub(super) struct Callable<'a> {
    pub code: &'a Function,
    pub defaults: Vec<V<'a>>,
}

impl<'a> Callable<'a> {
    pub fn bind(
        &self,
        mut values: impl Iterator<Item = V<'a>>,
        positional: usize,
        keywords: &[String],
        locals: &mut Vec<Option<V<'a>>>,
    ) -> Result<()> {
        let arity = self.code.params.len();
        if self.defaults.len() > arity || self.code.slots < arity + usize::from(self.code.vararg) {
            return Err(Fault::System("invalid function signature"));
        }
        if positional > arity && !self.code.vararg {
            return Err(Kind::TypeError.error("too many positional arguments"));
        }
        locals.resize(self.code.slots, None);
        for slot in &mut locals[..positional.min(arity)] {
            *slot = values.next();
        }
        if self.code.vararg {
            let extra = values
                .by_ref()
                .take(positional.saturating_sub(arity))
                .collect();
            locals[arity] = Some(V::Tuple(extra));
        }
        for name in keywords {
            let index = self
                .code
                .params
                .iter()
                .position(|param| param == name)
                .ok_or_else(|| {
                    Kind::TypeError.error(format!("unexpected keyword argument '{name}'"))
                })?;
            if locals[index].is_some() {
                return Err(Kind::TypeError.error(format!("multiple values for argument '{name}'")));
            }
            locals[index] = Some(
                values
                    .next()
                    .ok_or(Fault::System("missing keyword value"))?,
            );
        }
        let required = arity - self.defaults.len();
        if locals[..required].iter().any(Option::is_none) {
            return Err(Kind::TypeError.error("missing required positional argument"));
        }
        for (slot, default) in locals[required..arity].iter_mut().zip(&self.defaults) {
            if slot.is_none() {
                *slot = Some(default.clone());
            }
        }
        Ok(())
    }
}
