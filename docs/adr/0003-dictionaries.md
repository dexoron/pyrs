# 0003. Initial dictionary ownership

The MPL object crate owns a shared dictionary handle. Cloning the handle
preserves identity and changes are visible through aliases. Integer and boolean
keys normalize to the same mathematical integer. Values retain their types.
The VM evaluates operands before mutation and takes no borrow across a call.

For now dictionaries are created empty and accept only int, bool, str and None.
Nested mutable objects need traversal and cycle collection first. Iteration and
dictionary repr require insertion order and are outside this subset. Immutable
tuples share their storage so indexing a tree does not recursively copy it.
