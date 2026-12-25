# RustScript

**Write Easy. Compile Best.**

RustScript is a language, compiler, and native application platform inspired by JavaScript, TypeScript, Rust, and modern web UI development.

Its goal is to let developers write familiar JavaScript-inspired code, JSX, and web-style UI declarations while compiling applications into native executables—without requiring a browser engine, WebView, Node.js, or JavaScript VM in the default runtime.

## Vision

- Human-first syntax and developer experience
- Native-first execution
- Static typing with automatic inference
- Familiar JavaScript-inspired language features
- JSX and React-inspired component development
- Tailwind-style compile-time styling
- Compiler-led safety, optimization, and resource management
- Modular runtime and native rendering backends
- Honest, tested compatibility rather than broad unsupported claims

## Status

RustScript is an early-stage project. The directory structure and design documents define the intended direction; they do not imply that every feature is implemented.

## Documentation

- [Development Workflow](docs/DEVELOPMENT.md)
- [Philosophy](docs/PHILOSOPHY.md)
- [Language Specification](docs/LANGUAGE_SPEC.md)
- [Type System](docs/TYPE_SYSTEM.md)
- [Compiler Architecture](docs/COMPILER_ARCHITECTURE.md)
- [Native UI](docs/NATIVE_UI.md)
- [Runtime](docs/RUNTIME.md)
- [Compatibility](docs/COMPATIBILITY.md)
- [Roadmap](docs/ROADMAP.md)
- [Copilot Engineering Guide](COPILOT.md)
- [Agent Instructions](AGENTS.md)

## Intended Workflow

The long-term developer experience may look like:

```bash
rspt new my-app
cd my-app
rspt dev
rspt check
rspt build --release
rspt package
```

These commands are design goals and should not be considered available until implemented.

## Development Principles

1. Correctness before optimization.
2. Safety before raw performance.
3. Native execution by default.
4. Familiar syntax without pretending all JavaScript semantics are trivial to compile.
5. Modular stages and replaceable backends.
6. Small, tested implementation increments.
7. Clear diagnostics and honest feature status.

## License

See [LICENSE](LICENSE).
