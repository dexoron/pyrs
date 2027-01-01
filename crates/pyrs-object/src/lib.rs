// SPDX-License-Identifier: MPL-2.0
//! Shared collections with scalar keys and runtime-defined payloads.
use indexmap::IndexMap;
use num_bigint::BigInt;
use num_traits::FromPrimitive;
use std::{cell::RefCell, rc::Rc};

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
    Float(u64),
    Str(String),
    None,
}
#[derive(Debug)]
pub struct UnsupportedKey;
impl TryFrom<&Scalar> for Key {
    type Error = UnsupportedKey;
    fn try_from(value: &Scalar) -> Result<Key, UnsupportedKey> {
        Ok(match value {
            Scalar::Int(n) => Key::Int(n.clone()),
            Scalar::Small(n) => Key::Int((*n).into()),
            Scalar::Float(x) if x.is_nan() => return Err(UnsupportedKey),
            Scalar::Float(x) if x.fract() == 0.0 => {
                Key::Int(BigInt::from_f64(*x).ok_or(UnsupportedKey)?)
            }
            Scalar::Float(x) => Key::Float(x.to_bits()),
            Scalar::Bool(b) => Key::Int(u8::from(*b).into()),
            Scalar::Str(s) => Key::Str(s.clone()),
            Scalar::None => Key::None,
        })
    }
}

type Entries<T> = IndexMap<Key, (Scalar, T)>;

#[derive(Clone)]
pub struct Dict<T = Scalar>(Rc<RefCell<Entries<T>>>);
impl<T> Default for Dict<T> {
    fn default() -> Self {
        Self(Rc::new(RefCell::new(IndexMap::new())))
    }
}
impl<T: Clone> Dict<T> {
    pub fn len(&self) -> usize {
        self.0.borrow().len()
    }
    pub fn is_empty(&self) -> bool {
        self.0.borrow().is_empty()
    }
    pub fn set(&self, key: Scalar, value: T) -> Result<(), UnsupportedKey> {
        let canonical = Key::try_from(&key)?;
        // Keep the first key object even when a numerically equal key updates it.
        match self.0.borrow_mut().entry(canonical) {
            indexmap::map::Entry::Occupied(mut entry) => entry.get_mut().1 = value,
            indexmap::map::Entry::Vacant(entry) => {
                entry.insert((key, value));
            }
        }
        Ok(())
    }
    pub fn get(&self, key: Scalar) -> Result<Option<T>, UnsupportedKey> {
        Ok(self
            .0
            .borrow()
            .get(&Key::try_from(&key)?)
            .map(|(_, v)| v.clone()))
    }
    pub fn entry(&self, index: usize) -> Option<(Scalar, T)> {
        self.0
            .borrow()
            .get_index(index)
            .map(|(_, pair)| pair.clone())
    }
    pub fn identical(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
    pub fn identity(&self) -> usize {
        Rc::as_ptr(&self.0) as usize
    }
    pub fn visit_values(&self, mut visit: impl FnMut(&T)) {
        for (_, value) in self.0.borrow().values() {
            visit(value);
        }
    }
}

#[derive(Default, Clone)]
pub struct Set(Rc<RefCell<IndexMap<Key, Scalar>>>);
impl Set {
    pub fn len(&self) -> usize {
        self.0.borrow().len()
    }
    pub fn is_empty(&self) -> bool {
        self.0.borrow().is_empty()
    }
    pub fn add(&self, item: Scalar) -> Result<(), UnsupportedKey> {
        self.0
            .borrow_mut()
            .entry(Key::try_from(&item)?)
            .or_insert(item);
        Ok(())
    }
    pub fn contains(&self, item: &Scalar) -> Result<bool, UnsupportedKey> {
        Ok(self.0.borrow().contains_key(&Key::try_from(item)?))
    }
    pub fn get(&self, index: usize) -> Option<Scalar> {
        self.0
            .borrow()
            .get_index(index)
            .map(|(_, item)| item.clone())
    }
    pub fn identical(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

#[derive(Clone)]
pub struct List<T = Scalar>(Rc<RefCell<Vec<T>>>);
impl<T> Default for List<T> {
    fn default() -> Self {
        Self(Rc::new(RefCell::new(Vec::new())))
    }
}
impl<T: Clone> List<T> {
    pub fn new(items: Vec<T>) -> Self {
        Self(Rc::new(RefCell::new(items)))
    }
    pub fn len(&self) -> usize {
        self.0.borrow().len()
    }
    pub fn is_empty(&self) -> bool {
        self.0.borrow().is_empty()
    }
    pub fn get(&self, index: usize) -> Option<T> {
        self.0.borrow().get(index).cloned()
    }
    pub fn set(&self, index: usize, value: T) -> bool {
        let mut items = self.0.borrow_mut();
        let Some(slot) = items.get_mut(index) else {
            return false;
        };
        *slot = value;
        true
    }
    pub fn append(&self, value: T) {
        self.0.borrow_mut().push(value)
    }
    pub fn replace_range(&self, range: std::ops::Range<usize>, values: Vec<T>) {
        self.0.borrow_mut().splice(range, values);
    }
    pub fn snapshot(&self) -> Vec<T> {
        self.0.borrow().clone()
    }
    pub fn identical(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
    pub fn identity(&self) -> usize {
        Rc::as_ptr(&self.0) as usize
    }
    pub fn visit_values(&self, mut visit: impl FnMut(&T)) {
        for value in self.0.borrow().iter() {
            visit(value);
        }
    }
}

mod array;
pub use array::Array;
mod heap;
pub use heap::Heap;
