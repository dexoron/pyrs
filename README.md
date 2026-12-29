# py.rs

See the [combined GNU, musl and linker benchmarks](docs/linkers.md) (Russian).

Python, reimplemented in Rust. [Русский](README_ru.md)

Experimental work toward Preview 1. The [CPython target](upstream.toml) identifies the test oracle. Only a small subset runs today.

[Collatz comparison across eight Python configurations](docs/collatz.md) (Russian). The VM supports integer //, %, &, >>, simple name +=, conditional expressions and basic tuples. String elements in printed tuples are pending.

The default adaptive VM specializes short integer expressions in hot function loops. Use `--engine=vm` for baseline dispatch and `--stats` to print counters to stderr. [Benchmarks and optional PGO build](docs/adaptive.md) (Russian).

## Build and run

Use stable Rust with edition 2024 support on Linux.

```sh
cargo build --locked
cargo run -- --version --verbose
cargo run -- --engine=adaptive --stats examples/fib.py
cargo run -- -c 'print(2**100, "Python" * 3)'
```

UTF-8 files, -c and standard input through EOF are supported. Use trusted input only. There is no resource isolation.

## Build profiles

- `cargo build --profile fast` for short development cycles without debug symbols.
- `cargo build --profile max` for optimized execution with full LTO.
- `cargo build-native` for the same optimizations plus CPU features of the build machine. Use this alias to enable native code generation. Only run the result on compatible CPUs.

See [measurements and reproduction steps](docs/build-profiles.md) (Russian).

## Status

- Implemented for selected cases: integer addition, subtraction, multiplication, nonnegative powers and comparisons, Unicode strings, booleans, None, assignments, if/elif/else, while, for over range, positional functions, recursion, print and string len.
- Experimental: stack VM, local scope and errors. Range uses signed 64-bit arguments. Power and string repetition have size limits. Diagnostics lack Python tracebacks.
- Unsupported: general division, floats, lists and dictionaries, exception handling, imports, standard library and interactive REPL.
- Planned next: source locations, shared mutable objects, lists and exception handlers. JIT and AOT are long-term goals.

## Architecture and contributing

The [design record](docs/adr/0001-interpreter.md) describes the Ruff adapter, independent AST, compiler, bytecode and VM. Execution requires no Python installation. Add regression cases for behavior changes and run:

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
python3.14 tests/differential.py target/debug/pyrs
python3.14 tests/loop_oracle.py target/debug/pyrs
```

Both Python checks require CPython 3.14.11. The differential suite checks stdout, exit status and error class. The loop suite checks generated programs. Substitute the actual binary path for custom Cargo targets. The local benchmarks cover only the workloads listed in the report.

[Licensing](LICENSING.md) · [Dependencies](THIRD-PARTY-NOTICES.md)
