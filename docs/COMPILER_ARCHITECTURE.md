# RustScript Compiler Architecture

## Goal

Build a modular compiler that transforms RustScript source into optimized native applications while preserving defined language semantics.

## Proposed Pipeline

```text
Source files
    |
    v
Lexing and parsing
    |
    v
AST and source diagnostics
    |
    v
Module/dependency resolution
    |
    v
Semantic analysis
    |
    v
Type inference and checking
    |
    v
Typed IR
    |
    v
Optimization passes
    |
    v
Native application/UI IR
    |
    v
Rust code generation
    |
    v
Cargo + rustc + native linker
    |
    v
Native executable
```

This is an initial conceptual pipeline. The compiler may add, merge, or replace stages when supported by clear architectural reasoning.

## Frontend

Responsibilities:
- Source loading
- Lexical analysis
- Parsing
- AST construction
- Source spans
- Syntax diagnostics
- JSX/TSX parsing or transformation

Prefer mature parser infrastructure where appropriate, while maintaining RustScript's semantic control.

## AST

The AST should represent source structure and preserve source locations for diagnostics.

It should include the language's expressions, statements, declarations, functions, modules, type syntax, and JSX constructs as implemented.

Do not use the AST as the only representation for all compiler stages.

## Module Resolution

Resolve:
- Relative local modules
- Named function imports and exports
- Package dependencies
- Supported package entry points
- Build configuration

Detect missing modules, invalid exports, and dependency cycles according to the language's module rules.

The initial implementation resolves explicit relative `.rss` paths from the importing file, checks named function exports, rejects dependency cycles, and gives each source module a distinct function-symbol namespace before semantic analysis and code generation. `.rsx` is reserved for future UI sources. Package resolution and runtime module loading remain future work.

## Semantic Analysis

Validate:
- Scope and symbol resolution
- Declarations and mutability
- Function calls
- Property access
- Type constraints
- Control flow
- Module boundaries
- Component properties
- Native API calls

## Typed IR

The typed IR should contain resolved symbols, inferred types, control flow, expressions, data dependencies, component definitions, state operations, and native operations.

It should be stable enough to support multiple optimization passes and code-generation strategies.

## Optimization

Potential passes:
- Constant folding
- Constant propagation
- Dead-code elimination
- Dead-store elimination
- Common subexpression elimination
- Function inlining
- Type specialization
- Allocation reduction
- Static style resolution
- UI tree optimization

Every optimization must be semantics-preserving and covered by tests.

## Rust Backend

Generate Rust code or Rust runtime calls from the typed/native IR.

Keep generated code separate from source files. Use Cargo and rustc for final compilation and linking.

Generated Rust is an implementation detail; RustScript users should not need to maintain it.

The initial backend emits Rust for the documented v0 AST and invokes `rustc` for an executable with `int function main()`. Checked integer operations must preserve RustScript overflow behavior across debug and optimized builds; generated compilation failures must be surfaced rather than treated as success.

## Diagnostics

Diagnostics should include source location, explanation, expected/actual information where relevant, and safe suggestions when possible.

Do not silently modify source behavior to avoid errors.

## Testing

Each stage should have:
- Unit tests
- Integration tests
- Regression tests
- Golden tests where useful
- End-to-end compile-and-run tests

Test both compiler output and observable program behavior.
