// SPDX-License-Identifier: GPL-3.0-or-later
use super::{Code, Stats, V};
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
        stats: &mut Stats,
    ) -> bool {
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
            let compiled = NativeLoop::compile(code, start, end);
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
        for &slot in native.slots() {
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
            locals[slot] = Some(V::Small(scratch[slot]));
        }
        stats.jit_entries += 1;
        true
    }
}
