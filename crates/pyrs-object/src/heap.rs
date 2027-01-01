// SPDX-License-Identifier: MPL-2.0
use super::{Dict, Entries, List};
use std::{cell::RefCell, collections::HashSet, rc::Weak};

/// One registry per execution. Weak handles let acyclic objects drop immediately.
pub struct Heap<T> {
    lists: Vec<Weak<RefCell<Vec<T>>>>,
    dictionaries: Vec<Weak<RefCell<Entries<T>>>>,
    threshold: usize,
}

impl<T> Default for Heap<T> {
    fn default() -> Self {
        Self {
            lists: Vec::new(),
            dictionaries: Vec::new(),
            threshold: 256,
        }
    }
}

impl<T: Clone> Heap<T> {
    pub fn list(&mut self, values: Vec<T>) -> List<T> {
        let list = List::new(values);
        self.lists.push(std::rc::Rc::downgrade(&list.0));
        list
    }

    pub fn dict(&mut self) -> Dict<T> {
        let dict = Dict::default();
        self.dictionaries.push(std::rc::Rc::downgrade(&dict.0));
        dict
    }

    pub fn needs_collection(&self) -> bool {
        self.lists.len() + self.dictionaries.len() >= self.threshold
    }
}

impl<T> Heap<T> {
    /// The caller supplies the identities reachable from its complete root set.
    pub fn sweep(&mut self, live: &HashSet<usize>) {
        self.lists.retain(|weak| {
            if live.contains(&(weak.as_ptr() as usize)) {
                return true;
            }
            if let Some(list) = weak.upgrade() {
                list.borrow_mut().clear();
            }
            false
        });
        self.dictionaries.retain(|weak| {
            if live.contains(&(weak.as_ptr() as usize)) {
                return true;
            }
            if let Some(dict) = weak.upgrade() {
                dict.borrow_mut().clear();
            }
            false
        });
        // Avoid rescanning a large live graph after every small allocation.
        self.threshold = (self.lists.len() + self.dictionaries.len())
            .saturating_mul(2)
            .max(256);
    }
}

impl<T> Drop for Heap<T> {
    fn drop(&mut self) {
        // No objects escape Program::run, including on an error path.
        self.sweep(&HashSet::new());
    }
}
