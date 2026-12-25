# RustScript Philosophy

## The Central Idea

**Write Easy. Compile Best.**

RustScript aims to make native application development approachable by combining familiar JavaScript-inspired syntax and modern UI concepts with a compiler that performs complex analysis and native code generation.

The developer expresses intent. The toolchain determines a safe and efficient implementation when it can do so without changing program behavior.

## Principles

### Human-first syntax

A language should help people express ideas clearly. Common tasks should not require excessive declarations or low-level ceremony.

### Native-first output

The default target is a native executable, not a web page inside a browser shell. Native windowing, rendering, events, and system integration belong to the platform architecture.

### Compiler-led complexity

The compiler should perform parsing, type inference, checking, dependency analysis, optimization, and code generation. It should explain errors clearly and offer safe suggestions.

### Safety by construction

Ordinary application code should not require manual pointer management, ownership annotations, or resource cleanup. Safety should be enforced through language rules, analysis, and carefully designed runtime abstractions.

### Familiar ecosystem

RustScript should reuse developer knowledge from JavaScript, TypeScript, JSX, React, Tailwind, and npm where technically feasible.

### Honest compatibility

Compatibility is a measurable engineering target. Syntax accepted by the parser does not prove equivalent behavior or package support. Compatibility claims must be backed by documented behavior and tests.

### Correctness before performance

The compiler may optimize only when it can preserve observable semantics. If it cannot prove a transformation safe, it should avoid that transformation or require explicit developer intent.

### Progressive implementation

Build a small, correct compiler first. Add language features, UI support, ecosystem integration, and advanced optimization in stages.

## What RustScript Is Not

- Not just a text-based JavaScript-to-Rust transpiler
- Not a browser-based application framework
- Not a promise that every npm package will work automatically
- Not a replacement for Rust in every low-level systems task
- Not a reason to sacrifice correctness for benchmark claims

## Long-Term Goal

Make native software development feel as approachable as modern web development while preserving native execution, strong analysis, safety, and optimization opportunities.
