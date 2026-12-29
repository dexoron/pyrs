// SPDX-License-Identifier: MPL-2.0
//! Initial shared dictionary handle. Restrict payloads to acyclic scalars until
//! container traversal and cycle collection are available.
use num_bigint::BigInt;
use std::{cell::RefCell, collections::HashMap, rc::Rc};

#[derive(Clone, Debug)]
pub enum Scalar {
    Small(i64),
    Float(f64),
    Int(BigInt),
    Str(String),
    Bool(bool),
    None,
}
#[derive(Hash, PartialEq, Eq)]
enum Key {
    Int(BigInt),
    Str(String),
    None,
}
#[derive(Debug)]
pub struct UnsupportedKey;
impl TryFrom<Scalar> for Key {
    type Error = UnsupportedKey;
    fn try_from(value: Scalar) -> Result<Key, UnsupportedKey> {
        Ok(match value {
            Scalar::Int(n) => Key::Int(n),
            Scalar::Small(n) => Key::Int(n.into()),
            Scalar::Float(_) => return Err(UnsupportedKey),
            Scalar::Bool(b) => Key::Int(u8::from(b).into()),
            Scalar::Str(s) => Key::Str(s),
            Scalar::None => Key::None,
        })
    }
}

#[derive(Default, Clone)]
pub struct Dict(Rc<RefCell<HashMap<Key, Scalar>>>);
impl Dict {
    pub fn len(&self) -> usize {
        self.0.borrow().len()
    }
    pub fn is_empty(&self) -> bool {
        self.0.borrow().is_empty()
    }
    pub fn set(&self, key: Scalar, value: Scalar) -> Result<(), UnsupportedKey> {
        self.0.borrow_mut().insert(key.try_into()?, value);
        Ok(())
    }
    pub fn get(&self, key: Scalar) -> Result<Option<Scalar>, UnsupportedKey> {
        Ok(self.0.borrow().get(&key.try_into()?).cloned())
    }
}

/// Shared, acyclic storage for the scalar subset of Python lists.
#[derive(Clone, Default)]
pub struct List(Rc<RefCell<Vec<Scalar>>>);
impl List {
    pub fn new(items: Vec<Scalar>) -> Self {
        Self(Rc::new(RefCell::new(items)))
    }
    pub fn len(&self) -> usize {
        self.0.borrow().len()
    }
    pub fn is_empty(&self) -> bool {
        self.0.borrow().is_empty()
    }
    pub fn get(&self, index: usize) -> Option<Scalar> {
        self.0.borrow().get(index).cloned()
    }
    pub fn set(&self, index: usize, value: Scalar) -> bool {
        let mut items = self.0.borrow_mut();
        let Some(slot) = items.get_mut(index) else {
            return false;
        };
        *slot = value;
        true
    }
    pub fn append(&self, value: Scalar) {
        self.0.borrow_mut().push(value)
    }
    pub fn snapshot(&self) -> Vec<Scalar> {
        self.0.borrow().clone()
    }
    pub fn identical(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

mod array;
pub use array::Array;
