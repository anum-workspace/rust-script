# RustScript — Copilot Master Specification

## Project Identity

RustScript is a new programming language, compiler, and native application platform. It aims to combine approachable JavaScript-inspired syntax and modern web development concepts with native execution, safety, and performance.

**Tagline: Write Easy. Compile Best.**

RustScript is not merely a JavaScript-to-Rust transpiler. Its long-term goal is to analyze source code, infer and check types, optimize semantics-preserving transformations, compile UI descriptions, manage resources, and generate native applications.

## Core Mission

Developers should focus on expressing application intent. The compiler and runtime should handle as much complexity as safely possible:

- Parsing and semantic analysis
- Type inference and checking
- Dependency resolution
- Memory and resource management
- Safety analysis
- Optimization
- Native UI compilation and rendering
- Native code generation
- Diagnostics and tooling

The default final application must not require a browser engine, WebView, Node.js, V8, or JavaScript VM. Optional compatibility layers may be used for features that cannot yet be compiled statically.

## Philosophy

### Human-first

Prefer readable, familiar, expressive syntax. Avoid exposing low-level implementation details in ordinary application code.

### Native-first

Compile to native application code and native runtime operations. Do not make browser execution the default architecture.

### Compatibility-first, but honest

Support JavaScript-inspired syntax, TypeScript-style annotations, JSX-inspired UI syntax in `.rsx` files, React-inspired components and hooks, Tailwind-style utility classes, ES modules, and npm workflows progressively. General RustScript source modules use `.rss`.

Syntax compatibility, semantic compatibility, browser API compatibility, and arbitrary package compatibility are distinct goals. Document and test each separately.

### Compiler-first complexity

Use static analysis, inference, optimization, and generated code to reduce developer burden. The compiler may suggest corrections but must never silently change intended program behavior.

### Safety by construction

Avoid requiring manual ownership, lifetimes, raw pointers, or resource cleanup for ordinary code. Generate safe mechanisms or reject unsafe operations. Isolate and justify unsafe native code.

### Performance without unnecessary complexity

Prefer compile-time work, static resolution, native data structures, efficient layouts, and minimal runtime overhead. Every optimization must preserve observable semantics.

## Language Direction

Use JavaScript-inspired syntax where practical:

```js
const count = 10;

function add(a, b) {
  return a + b;
}

const multiply = (a, b) => a * b;
```

The language should aim for:

- Type inference by default
- Optional explicit type annotations
- Primitive and compound types
- Union types
- Generics
- Closures
- Classes and objects
- Modules
- Async/await
- JSX/TSX
- Component properties and state
- Controlled dynamic values for unknown data and compatibility boundaries

RustScript must define its own semantics where JavaScript's dynamic behavior conflicts with static compilation. Features such as `eval`, prototype mutation, reflection, implicit coercion, and arbitrary dynamic property changes require explicit design decisions.

## Native UI

Developers should be able to express layouts using JSX-inspired `.rsx` files and familiar component patterns. The compiler should translate supported UI descriptions into native component trees, layout data, event handlers, and rendering operations.

Do not require a browser DOM or React JavaScript runtime in the default native application.

The UI architecture should be modular and backend-independent. Evaluate layout, rendering, windowing, accessibility, and platform technologies based on performance, portability, maturity, maintenance, and licensing.

## Compiler Architecture

A possible pipeline:

1. Source loading and lexical analysis
2. Parsing and AST construction
3. Module and dependency resolution
4. Semantic analysis
5. Type inference and checking
6. Typed intermediate representation
7. Optimization
8. Native UI/application IR
9. Rust code generation
10. Cargo/rustc compilation and native linking

The architecture may add or change IR stages when doing so improves correctness, analysis, or optimization.

Use mature parser libraries when appropriate. Do not write infrastructure from scratch without a clear benefit.

## Optimization

Potential future passes include constant folding, constant propagation, dead-code elimination, dead-store elimination, common subexpression elimination, function inlining, type specialization, allocation reduction, static style resolution, and UI-tree optimization.

Do not implement speculative optimizations before the semantic model and test suite are stable.

## Runtime

Keep runtime modules small and composable. Possible modules include native UI, events, state, async execution, memory/resource support, networking, filesystem, native APIs, and dynamic compatibility.

Include only required runtime components in an application where practical.

## Compatibility

Use staged compatibility:

1. A defined, testable static subset
2. Broader language syntax and semantics
3. JSX and native UI support
4. Package compatibility categories
5. Optional runtime fallbacks for dynamic behavior
6. Compatibility test suites and reports

Never claim full JavaScript, React, CSS, or npm compatibility without evidence.

## Developer Experience

Long-term CLI goals:

```bash
rspt new my-app
rspt dev
rspt check
rspt test
rspt build
rspt build --release
rspt package
rspt clean
rspt doctor
```

Desired tooling includes incremental builds, diagnostics, IDE integration, source maps, live reload, debugging, profiling, cross-platform builds, and packaging.

## Engineering Rules for Copilot

- Read project documentation and inspect existing code before changing architecture.
- Implement small, coherent, testable increments.
- Do not turn the project into a simple transpiler.
- Do not require developers to write Rust for normal application code.
- Do not introduce a mandatory browser or JavaScript VM runtime.
- Do not silently change source semantics.
- Do not generate unsafe Rust without a documented reason.
- Do not advertise placeholder features as implemented.
- Add tests for every language feature and regression.
- Run relevant tests and checks; report results accurately.
- Update documentation when behavior or architecture changes.
- Prefer maintainable, modular code and avoid unnecessary dependencies.
- Explain tradeoffs before major architectural decisions.

## Implementation Workflow

For substantial tasks:

1. Understand the feature and acceptance criteria.
2. Inspect related files and current architecture.
3. Identify dependencies and semantic questions.
4. Propose a concise plan.
5. Implement the smallest useful slice.
6. Add unit, integration, and regression tests.
7. Run checks and fix failures.
8. Update documentation.
9. Report completed work, test results, and known limitations.

## Final Vision

Developers write approachable JavaScript-inspired code and familiar UI declarations. RustScript performs the difficult analysis and compilation work, producing safe, efficient native applications.

**Write Easy. Compile Best.**
