# Development Workflow

## Prerequisites

- Rust stable with Cargo, rustfmt, and Clippy installed.

The initial Cargo workspace contains the compiler and runtime crates. The CLI and UI scaffolds are not workspace members until their implementation begins.

## Checks

Run these commands from the repository root:

```powershell
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo build --workspace
```

`cargo test --workspace` is the project test entry point. The initial crates have no behavior or tests yet; as implementation begins, add unit tests beside their code and integration tests under each crate's `tests/` directory.

The CI workflow runs the formatting, Clippy, and test commands on pushes and pull requests.
