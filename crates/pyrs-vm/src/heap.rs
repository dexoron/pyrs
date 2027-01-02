// SPDX-License-Identifier: GPL-3.0-or-later
use super::{Frame, Heap, V};
use std::{collections::HashSet, rc::Rc};

pub(super) fn collect<'a, 'f>(
    heap: &mut Heap<'a>,
    globals: impl Iterator<Item = V<'a>>,
    frames: impl Iterator<Item = &'f Frame<'a>>,
) where
    'a: 'f,
{
    let mut pending: Vec<_> = globals.collect();
    for frame in frames {
        pending.extend(frame.locals.iter().flatten().cloned());
        pending.extend(frame.stack.iter().cloned());
        pending.extend(
            frame
                .blocks
                .iter()
                .filter_map(|block| block.pending_return())
                .cloned(),
        );
    }
    let mut live = HashSet::new();
    while let Some(value) = pending.pop() {
        match value {
            V::List(list) if live.insert(list.identity()) => {
                list.visit_values(|item| pending.push(item.clone()));
            }
            V::Dict(dict) | V::DictView(dict, _) if live.insert(dict.identity()) => {
                dict.visit_values(|item| pending.push(item.clone()));
            }
            V::Tuple(tuple) if live.insert(tuple.as_ptr() as usize) => {
                pending.extend(tuple.iter().cloned());
            }
            V::Iter(iter) if live.insert(Rc::as_ptr(&iter) as usize) => {
                pending.push(iter.borrow().source.clone());
            }
            V::Function(function) if live.insert(Rc::as_ptr(&function) as usize) => {
                pending.extend(function.defaults.iter().cloned());
            }
            V::Slice(bounds) => pending.extend(*bounds),
            _ => {}
        }
    }
    heap.sweep(&live);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Item, sequence};

    #[test]
    fn cycles_are_reclaimed_and_iterator_roots_survive() {
        let mut heap = Heap::default();
        let list = heap.list(Vec::new());
        let dict = heap.dict();
        let iter = sequence::iterator(V::List(list.clone())).unwrap_or_else(|_| panic!("iterator"));
        let V::Iter(handle) = &iter else {
            panic!("iterator")
        };
        let weak = Rc::downgrade(handle);
        dict.set(Item::Str("self".into()), iter.clone()).unwrap();
        list.append(V::Dict(dict));
        drop(list);

        collect(&mut heap, std::iter::once(iter.clone()), std::iter::empty());
        let Ok(Some(V::Dict(found))) = sequence::next(&iter) else {
            panic!("lost dictionary")
        };
        assert_eq!(found.len(), 1);
        drop(found);
        drop(iter);
        assert!(weak.upgrade().is_some());
        collect(&mut heap, std::iter::empty(), std::iter::empty());
        assert!(weak.upgrade().is_none());
    }

    #[test]
    fn dropping_execution_breaks_cycles_even_without_a_collection() {
        let mut heap = Heap::default();
        let list = heap.list(Vec::new());
        let Ok(V::Iter(iter)) = sequence::iterator(V::List(list.clone())) else {
            panic!("iterator")
        };
        let weak = Rc::downgrade(&iter);
        list.append(V::Iter(iter));
        drop(list);
        drop(heap);
        assert!(weak.upgrade().is_none());
    }
}
