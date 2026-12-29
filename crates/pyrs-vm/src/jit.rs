// SPDX-License-Identifier: GPL-3.0-or-later
use super::{Code, I, Op, Stats, V};
use pyrs_jit_cranelift::{NativeLoop, SLOTS};
use std::{collections::HashMap, time::Instant};

// A program owns this cache and borrows the entire immutable code tree.
// Distinct nested code vectors therefore have stable, unique addresses.
#[derive(Default)]
pub(super) struct Cache(HashMap<(usize, usize), Site>);
enum Site {
    Warming(u8),
    Native(Box<NativeLoop>),
    Disabled,
}

impl Cache {
    pub(super) fn try_loop(
        &mut self,
        code: &Code,
        start: usize,
        end: usize,
        locals: &mut [Option<V<'_>>],
        stack: &mut Vec<V<'_>>,
        stats: &mut Stats,
    ) -> bool {
        let range = if matches!(code.get(start), Some(I::Next(_))) {
            let Some(V::Range(next, stop, 1)) = stack.last() else {
                return false;
            };
            if next >= stop || locals.len() > SLOTS - 2 {
                return false;
            }
            Some((*next, *stop))
        } else {
            None
        };
        let key = (code.as_ptr() as usize, end);
        if self.0.len() >= 64 && !self.0.contains_key(&key) {
            return false;
        }
        let site = self.0.entry(key).or_insert(Site::Warming(16));
        if let Site::Warming(remaining) = site {
            *remaining -= 1;
            if *remaining != 0 {
                return false;
            }
            let before = Instant::now();
            let compiled = if range.is_some() {
                compile_range(code, start, end, locals.len())
            } else {
                NativeLoop::compile(code, start, end)
            };
            stats.jit_ns += before.elapsed().as_nanos();
            *site = match compiled {
                Some(native) => {
                    stats.jit_compiled += 1;
                    Site::Native(Box::new(native))
                }
                None => {
                    stats.jit_rejected += 1;
                    Site::Disabled
                }
            };
        }
        let Site::Native(native) = site else {
            return false;
        };
        let mut scratch = [0i64; SLOTS];
        if let Some((next, stop)) = range {
            scratch[locals.len()] = next;
            scratch[locals.len() + 1] = stop;
        }
        for &slot in native.slots() {
            if slot >= locals.len() && range.is_some() {
                continue;
            }
            let Some(Some(V::Small(value))) = locals.get(slot) else {
                stats.jit_bailouts += 1;
                return false;
            };
            scratch[slot] = *value;
        }
        if !native.run(&mut scratch) {
            stats.jit_bailouts += 1;
            return false;
        }
        for &slot in native.slots() {
            if let Some(local) = locals.get_mut(slot) {
                *local = Some(V::Small(scratch[slot]))
            }
        }
        if range.is_some() {
            stack.pop();
        }
        stats.jit_entries += 1;
        true
    }
}

// Lower a unit-step iterator to two private integer slots. The user-visible
// target may be overwritten inside the body, so it cannot be the counter.
fn compile_range(code: &Code, start: usize, end: usize, counter: usize) -> Option<NativeLoop> {
    if end <= start + 1
        || end - start > 180
        || !matches!(code.get(start),Some(I::Next(exit)) if *exit==end+1)
    {
        return None;
    }
    let I::SetLocal(target) = code[start + 1] else {
        return None;
    };
    if target >= counter {
        return None;
    }
    let mut lowered = vec![
        I::Local(counter),
        I::Local(counter + 1),
        I::Binary(Op::Lt),
        I::JumpFalse(0),
        I::Local(counter),
        I::SetLocal(target),
        I::Local(counter),
        I::Small(1),
        I::Binary(Op::Add),
        I::SetLocal(counter),
    ];
    let base = lowered.len();
    for ins in &code[start + 2..end] {
        let relocate = |pc: usize| {
            (start + 2..=end)
                .contains(&pc)
                .then(|| base + pc - start - 2)
        };
        lowered.push(match ins {
            I::JumpFalse(pc) => I::JumpFalse(relocate(*pc)?),
            I::Jump(pc) => I::Jump(relocate(*pc)?),
            I::Local(slot) | I::SetLocal(slot) if *slot >= counter => return None,
            _ => ins.clone(),
        });
    }
    let last = lowered.len();
    lowered.push(I::Jump(0));
    lowered[3] = I::JumpFalse(last + 1);
    NativeLoop::compile(&lowered, 0, last)
}
