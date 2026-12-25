# RustScript Roadmap

## Status

This roadmap is an intended progression, not a declaration that the listed features are complete. Prioritize a small, working compiler and revise the plan based on implementation evidence.

For the detailed implementation sequence and milestone exit conditions, see [IMPLEMENTATION_PLAN.md](./IMPLEMENTATION_PLAN.md).

## Phase 1 — Compiler Foundation

- [ ] Repository and workspace structure
- [x] CLI with `check` and `build`
- [ ] Source loading
- [ ] Lexer
- [ ] Parser
- [ ] AST
- [ ] Source spans and diagnostics
- [ ] Primitive expressions
- [ ] Variable declarations
- [ ] Basic functions
- [ ] Rust code generation
- [ ] Compile and run a minimal native executable
- [ ] Unit and end-to-end tests

## Phase 2 — Static Type System

- [ ] Primitive types
- [ ] Type inference
- [ ] Type checking
- [ ] Function signatures
- [ ] Explicit annotations
- [x] Inferred generic functions (opaque primitive and primitive-array parameters)
- [x] Primitive arrays (one-dimensional subset)
- [x] Inferred local structural records (closed primitive fields; no function signatures yet)
- [ ] Union types
- [ ] Generic type declarations and constraints
- [ ] Controlled dynamic type
- [ ] Type diagnostics and tests

## Phase 3 — Language Features

- [x] Local modules with named function imports and exports
- [x] Local expression-bodied arrow closures (no named-function parameters or returns)
- [x] Classes (initial shared-reference subset)
- [x] Synchronous string throw/catch
- [x] Async named functions and direct `await` (single-threaded subset)
- [ ] Standard library foundations
- [ ] Semantic compatibility tests

## Phase 4 — Native UI Foundation

- [ ] JSX-inspired `.rsx` parsing
- [ ] Component representation
- [ ] Native window
- [ ] Layout foundation
- [ ] Text
- [ ] Button
- [ ] Input controls
- [ ] Event handling
- [ ] State management
- [ ] Native rendering integration
- [ ] UI integration tests

## Phase 5 — Styling

- [ ] Style representation
- [ ] Colors and backgrounds
- [ ] Spacing and sizing
- [ ] Typography
- [ ] Flex layout
- [ ] Grid layout
- [ ] Tailwind-style class processing
- [ ] Responsive constraints
- [ ] Style diagnostics

## Phase 6 — Developer Tooling

- [ ] Project generator
- [ ] Build command
- [ ] Check command
- [ ] Test command
- [ ] Incremental compilation
- [ ] Development execution
- [ ] Live reload
- [ ] IDE diagnostics
- [ ] Debugging support
- [ ] Packaging

## Phase 7 — Ecosystem and Optimization

- [ ] npm dependency resolution
- [ ] Compatibility categories
- [ ] Package compatibility tests
- [ ] Optional dynamic compatibility runtime
- [ ] Optimization passes
- [ ] Profiling tools
- [ ] Binary-size analysis
- [ ] Performance benchmarks
- [ ] Linux release target
- [ ] Windows target
- [ ] macOS target

## Definition of Done

A feature is considered implemented only when:
- Its behavior is documented.
- Its code is present.
- Relevant tests pass.
- Known limitations are documented.
- It integrates with the existing architecture.
- The project does not falsely advertise unsupported behavior.
