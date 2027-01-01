# Dependency provenance

- [Ruff](https://github.com/astral-sh/ruff) parser and AST 0.0.25, MIT. Used via Cargo for lexing and parsing.
- [num-bigint](https://github.com/rust-num/num-bigint) 0.4.8, MIT OR Apache-2.0. Integer operations.
- [num-traits](https://github.com/rust-num/num-traits), MIT OR Apache-2.0. Numeric conversions.
- [indexmap](https://github.com/indexmap-rs/indexmap), MIT OR Apache-2.0. Ordered hash tables.
- [CPython](upstream.toml) is an external test oracle. No upstream files are vendored.

Cargo.lock records exact transitive dependencies. Review their notices and
redistribution requirements before distributing binaries.

The optional Cranelift backend uses cranelift-codegen, cranelift-frontend,
cranelift-module and cranelift-jit from the Wasmtime project, distributed
under Apache-2.0 WITH LLVM-exception. See Cargo.lock for pinned versions.

The built-in re and json subsets use regex 1.13.2 and serde_json 1.0.157.
Both crates are available under MIT OR Apache-2.0. See Cargo.lock for dependencies.
