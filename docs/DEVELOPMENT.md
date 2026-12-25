# Development Workflow

## Prerequisites

- Rust stable with Cargo, rustfmt, and Clippy installed.

The Cargo workspace contains compiler and runtime crates. The CLI is a binary target of the compiler crate; the UI crate is not yet a workspace member.

## Current CLI

The `rustscript` binary is part of the compiler crate. Run it from the repository root with Cargo:

```powershell
cargo run -p rustscript-compiler -- check path\to\main.rss
cargo run -p rustscript-compiler -- build path\to\main.rss
cargo run -p rustscript-compiler -- build path\to\main.rss --output path\to\app.exe
```

RustScript source modules use `.rss`. `check` resolves the entry source file and its reachable local imports, then runs lexing, parsing, and semantic analysis for the module graph. Module imports use explicit relative `.rss` paths. `.rsx` is reserved for future UI source files and is not accepted by the current CLI. The command exits with status `0` on success, `1` for source or I/O errors, and `2` for usage errors.

`build` also requires `int function main()` in the entry module and invokes `rustc`. Imported functions are linked into the same native executable. By default, it writes `generated.rs` and the executable under `<source-directory>\.rustscript\<source-name>\`. `--output` (or `-o`) selects a different executable path; generated Rust remains in the `.rustscript` directory beside the input source. Output directories are created as needed. Build failures are reported and do not produce a success message.

Only the syntax defined as v0 in the [language specification](./LANGUAGE_SPEC.md) is supported. This CLI does not yet provide `run`, project creation, package management, or UI builds.

## Checks

Run these commands from the repository root:

```powershell
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo build --workspace
```

`cargo test --workspace` is the project test entry point. Add unit tests beside their code and integration tests under each crate's `tests/` directory.

The CI workflow runs the formatting, Clippy, and test commands on pushes and pull requests.
