// SPDX-License-Identifier: MPL-2.0
//! Fixed-length, zero-initialized numeric buffers with shared ownership.
use std::{cell::RefCell, rc::Rc};

#[derive(Clone)]
pub struct Array<T>(Rc<RefCell<Vec<T>>>);

impl<T: Copy + Default> Array<T> {
    pub fn zeros(size: usize) -> Result<Self, std::collections::TryReserveError> {
        let mut items = Vec::new();
        items.try_reserve_exact(size)?;
        items.resize(size, T::default());
        Ok(Self(Rc::new(RefCell::new(items))))
    }
    pub fn len(&self) -> usize {
        self.0.borrow().len()
    }
    pub fn is_empty(&self) -> bool {
        self.0.borrow().is_empty()
    }
    pub fn get(&self, idx: usize) -> Option<T> {
        self.0.borrow().get(idx).copied()
    }
    pub fn set(&self, idx: usize, value: T) -> bool {
        let mut items = self.0.borrow_mut();
        let Some(slot) = items.get_mut(idx) else {
            return false;
        };
        *slot = value;
        true
    }
    pub fn identical(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}
