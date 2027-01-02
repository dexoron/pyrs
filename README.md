# py.rs

See the [combined GNU, musl and linker benchmarks](docs/linkers.md) (Russian).

Python, reimplemented in Rust. [Русский](README_ru.md)

[Development roadmap](ROADMAP.md) · [Python 3.14 compatibility matrix](PYTHON_COMPATIBILITY.md) (Russian)

Experimental work toward Preview 1. The [CPython target](upstream.toml) identifies the test oracle. Only a small subset runs today.

[Collatz comparison across eight Python configurations](docs/collatz.md) (Russian). The VM supports integer //, %, &, >>, simple name +=, conditional expressions and basic tuples.

The default adaptive VM specializes short integer expressions in hot function loops. Use `--engine=vm` for baseline dispatch and `--stats` to print counters to stderr. [Benchmarks and optional PGO build](docs/adaptive.md) (Russian).

## Experimental Cranelift JIT

The optional JIT compiles eligible integer while loops and unit-step range loops inside functions. The default build still uses the adaptive VM. Run the same script with `--engine=vm`, `--engine=adaptive` or `--engine=cranelift` in a JIT-enabled build. The last option also accepts `--engine=jit`. Check `jit_entries` for successful native executions.

```sh
cargo run --locked -p pyrs-cli --features cranelift -- --engine=jit --stats examples/jit_loop.py
benchmark/run.sh --suite native --quick --tests collatz collatz_opt mandelbrot
```

[Architecture in Russian](docs/architecture-ru.md) · [Benchmark variants](benchmark/README.md)

## Benchmarks

[Optional numeric arrays](docs/pyrs-library-ru.md) (Russian).

Run `benchmark/run.sh --quick --tests collatz fibonacci --only pyrs cp314`. The [Linux benchmark guide](benchmark/README.md) covers setup, shared sources, measurements and PNG/CSV/Markdown reports.

The benchmark runner checks the selected workloads against CPython 3.14.11 before timing. Set `CP314` to the pinned interpreter if automatic discovery selects another version. The separate `tests/compatibility.py` suite reports the fraction of 30 fixed language probes matching CPython per engine. Unsupported programs count toward the total.

Lists and insertion-ordered dictionaries support nested values, shared references and cycles. The VM collects unreachable cycles during execution. Slices copy references, and recursive output uses Python's ellipsis markers. Dictionary keys and set elements currently use scalar values. The VM supports `iter`, `next`, dictionary views, mixed integer/float comparisons and float floor division and remainder. Built-in exports support direct calls and `from ... import ...` for math.sqrt, json.loads, re.finditer and the pyrs arrays. JSON objects retain input key order. See the [development history](docs/plan-ru.md) and [design record](docs/adr/0007-objects-ru.md) in Russian.

## Build and run

Use stable Rust with edition 2024 support on Linux.

```sh
cargo build --locked
cargo run -- --version --verbose
cargo run -- --engine=adaptive --stats examples/fib.py
cargo run -- -c 'print(2**100, "Python" * 3)'
```

UTF-8 files, -c and standard input through EOF are supported. Use trusted input only. There is no resource isolation.

## Command line

Use `cargo run --` in place of `pyrs` when running from the workspace. Put options before the file, `-c CODE` or `-` (stdin until EOF).

| Command | Result |
| --- | --- |
| `pyrs -h`, `pyrs --help` | Usage, examples and exit codes |
| `pyrs -V`, `pyrs --version` | py.rs version, partial CPython compatibility target and selected engine |
| `pyrs -VV`, `pyrs --version --verbose` | Also print the build target, compiler, optimization level and platform details |
| `pyrs --check examples/fib.py` | Parse and compile the supported subset silently |
| `pyrs --emit-ast -c 'print(6 * 7)'` | Show the internal syntax tree |
| `pyrs --emit-bytecode examples/fib.py` | List instructions with indices local to each function |
| `pyrs --engine=vm --stats examples/fib.py` | Execute with baseline dispatch and report counters on stderr |
| `pyrs -- -script.py` | Run a filename beginning with a dash |

Choose one inspection mode. These modes skip execution, so runtime errors such as division by zero are outside the scope of `--check`. The dumps are experimental. Exit codes are 0 for success, 1 for program errors and 2 for usage or input errors.

## Build profiles

- `cargo build --profile fast` for short development cycles without debug symbols.
- `cargo build --profile max` for optimized execution with full LTO.
- `cargo build-native` for the same optimizations plus CPU features of the build machine. Use this alias to enable native code generation. Only run the result on compatible CPUs.

See [measurements and reproduction steps](docs/build-profiles.md) (Russian).

## Status

- Implemented for selected cases: integer addition, subtraction, multiplication, nonnegative powers and comparisons, Unicode strings, booleans, None, assignments, if/elif/else, while, for over range, positional functions, recursion, print and string len.
- Experimental: stack VM, local scope and errors. Range uses signed 64-bit arguments. Power and string repetition have size limits.
- Exceptions support `except … as`, tuples of exception classes, bare handlers, `else`, `finally`, re-raising and `raise … from …`. The CLI prints source locations, call frames and chained exceptions. [Exception design](docs/adr/0008-exceptions-ru.md) (Russian).
- User functions accept positional and named arguments, defaults and `*args`. Defaults are evaluated once per definition. Closures, keyword-only parameters and argument unpacking are pending.
- Unsupported: general imports, most of the standard library and interactive REPL. Set iteration currently follows insertion order.
- Planned next: module loading, packages and relative imports.

## Architecture and contributing

The [design record](docs/adr/0001-interpreter.md) describes the Ruff adapter, independent AST, compiler, bytecode and VM. Execution requires no Python installation. Add regression cases for behavior changes and run:

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
python3.14 tests/differential.py target/debug/pyrs
python3.14 tests/loop_oracle.py target/debug/pyrs
python3.14 tests/compatibility.py target/debug/pyrs
```

These checks require CPython 3.14.11. The differential suite and semantic probes compare stdout, exit status and error class. The loop suite checks generated programs. Substitute the actual binary path for custom Cargo targets. The local benchmarks cover only the workloads listed in the report.

[Licensing](LICENSING.md) · [Dependencies](THIRD-PARTY-NOTICES.md)
