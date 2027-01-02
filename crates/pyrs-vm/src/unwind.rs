// SPDX-License-Identifier: GPL-3.0-or-later
use super::{Exception, Fault, Frame, Result, V};
use pyrs_bytecode::Binding;
use std::collections::HashMap;

pub(super) enum Reason<'a> {
    Jump { target: usize, pop_iterator: bool },
    Return(V<'a>),
    Exception(Exception),
}

pub(super) enum Scope<'a> {
    Try,
    Finally {
        end: usize,
    },
    Handler {
        exception: Exception,
        binding: Option<&'a Binding>,
    },
    Cleanup(Reason<'a>),
}

pub(super) struct Block<'a> {
    start: usize,
    end: usize,
    depth: usize,
    scope: Scope<'a>,
}

impl<'a> Frame<'a> {
    pub fn protect(&mut self, end: usize, scope: Scope<'a>) {
        self.blocks.push(Block {
            start: self.pc,
            end,
            depth: self.stack.len(),
            scope,
        });
    }

    pub fn active_exception(&self) -> Option<&Exception> {
        self.blocks
            .iter()
            .rev()
            .find_map(|block| match &block.scope {
                Scope::Handler { exception, .. } | Scope::Cleanup(Reason::Exception(exception)) => {
                    Some(exception)
                }
                _ => None,
            })
    }

    pub fn enter_handler(
        &mut self,
        end: usize,
        binding: Option<&'a Binding>,
        globals: &mut HashMap<&'a str, V<'a>>,
    ) -> Result<()> {
        let V::Exception(exception) = self.pop()? else {
            return Err(Fault::System("missing exception"));
        };
        match binding {
            Some(Binding::Global(name)) => {
                globals.insert(name, V::Exception(exception.clone()));
            }
            Some(Binding::Local(index)) => {
                *self
                    .locals
                    .get_mut(*index)
                    .ok_or(Fault::System("invalid handler slot"))? =
                    Some(V::Exception(exception.clone()));
            }
            None => {}
        }
        self.protect(end, Scope::Handler { exception, binding });
        Ok(())
    }

    pub fn resume(&mut self) -> Result<Reason<'a>> {
        match self.blocks.pop() {
            Some(Block {
                scope: Scope::Cleanup(reason),
                ..
            }) => Ok(reason),
            _ => Err(Fault::System("missing finally block")),
        }
    }

    /// Execute cleanups inside out. A transfer inside a block keeps that block live.
    pub fn transfer(
        &mut self,
        reason: Reason<'a>,
        globals: &mut HashMap<&'a str, V<'a>>,
    ) -> Result<Option<V<'a>>> {
        while let Some(block) = self.blocks.last() {
            if let Reason::Jump { target, .. } = reason
                && (block.start..block.end).contains(&target)
            {
                break;
            }
            let block = self
                .blocks
                .pop()
                .ok_or(Fault::System("missing protected block"))?;
            self.stack.truncate(block.depth);
            match block.scope {
                Scope::Try => {
                    if let Reason::Exception(exception) = reason {
                        self.pc = block.end;
                        self.stack.push(V::Exception(exception));
                        return Ok(None);
                    }
                }
                Scope::Finally { end } => {
                    self.pc = block.end;
                    self.protect(end, Scope::Cleanup(reason));
                    return Ok(None);
                }
                Scope::Handler { binding, .. } => match binding {
                    Some(Binding::Global(name)) => {
                        globals.remove(name.as_str());
                    }
                    Some(Binding::Local(index)) => self.locals[*index] = None,
                    None => {}
                },
                // A new transfer from a finally suite replaces its pending transfer.
                Scope::Cleanup(_) => {}
            }
        }
        match reason {
            Reason::Return(value) => Ok(Some(value)),
            Reason::Exception(exception) => Err(Fault::Propagate(exception)),
            Reason::Jump {
                target,
                pop_iterator,
            } => {
                if pop_iterator {
                    self.pop()?;
                }
                self.pc = target;
                Ok(None)
            }
        }
    }
}

impl<'a> Block<'a> {
    pub fn pending_return(&self) -> Option<&V<'a>> {
        match &self.scope {
            Scope::Cleanup(Reason::Return(value)) => Some(value),
            _ => None,
        }
    }
}
