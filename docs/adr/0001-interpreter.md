# 0001. First interpreter pipeline

Accepted for the initial subset.

CPython separates parsing, instruction generation, control flow and assembly
(see InternalDocs/compiler.md at the upstream pin). We currently patch absolute
branch targets directly in a stack instruction vector. This avoids a separate
optimization pass until control flow becomes more complex. Bytecode is internal,
in memory only, without .pyc compatibility.

Ruff provides indentation, Unicode tokenization and a broad grammar. Its internal
API can change, so pin it and lower only supported nodes into pyrs-ast. The
adapter currently loses spans and does not guarantee 3.14 grammar diagnostics.
Add spans and version checks before expanding error reporting.

Frames own their operand stacks and locals. The VM keeps a separate caller stack
and module namespace. Function values borrow immutable code. Integers and strings
have value semantics. Before adding mutable containers, introduce shared object
handles in an MPL object crate and test aliasing, identity and cycle collection.
Avoid a dependency from that crate on the VM. No unsafe code or native backend is needed here.
