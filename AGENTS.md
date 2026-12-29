# py.rs development

Keep the runtime independent. Use CPython only for reference and testing.
Keep Ruff types inside pyrs-parser. Reject unsupported constructs explicitly.
Respect LICENSING.md and add SPDX headers. Update both READMEs when changing behavior.
Run cargo fmt --all --check, cargo clippy --workspace --all-targets -- -D warnings,
cargo test --workspace and the differential suite described in README.md.
Record significant design changes in docs/adr. Keep upstream.toml pinned.
Commit and push completed work to dexoron/pyrs without asking again.
Keep this repository private. Publishing releases still requires owner approval.
