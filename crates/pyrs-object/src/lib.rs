// SPDX-License-Identifier: MPL-2.0
//! Initial shared dictionary handle. Restrict payloads to acyclic scalars until
//! container traversal and cycle collection are available.
use num_bigint::BigInt;
use std::{cell::RefCell, collections::HashMap, rc::Rc};

#[derive(Clone, Debug)]
pub enum Scalar {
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
impl From<Scalar> for Key {
    fn from(value: Scalar) -> Key {
        match value {
            Scalar::Int(n) => Key::Int(n),
            Scalar::Bool(b) => Key::Int(u8::from(b).into()),
            Scalar::Str(s) => Key::Str(s),
            Scalar::None => Key::None,
        }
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
    pub fn set(&self, key: Scalar, value: Scalar) {
        self.0.borrow_mut().insert(key.into(), value);
    }
    pub fn get(&self, key: Scalar) -> Option<Scalar> {
        self.0.borrow().get(&key.into()).cloned()
    }
}
