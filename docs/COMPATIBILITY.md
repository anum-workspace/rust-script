# RustScript Compatibility Strategy

## Compatibility Is Not One Feature

RustScript must distinguish:

1. Syntax compatibility — source syntax can be parsed.
2. Language semantic compatibility — source behavior matches defined JavaScript behavior.
3. API compatibility — expected browser, Node, or framework APIs exist.
4. Package compatibility — dependencies work correctly in RustScript.
5. Tooling compatibility — familiar package managers, editors, and workflows function.

One level does not imply another.

## Staged Strategy

### Stage 1: Defined Static Subset

Support a documented subset of JavaScript-inspired syntax with RustScript's static semantics.

The current implemented subset includes typed named functions, inferred generic functions with primitive/primitive-array type arguments, async named functions with direct awaited calls, primitive types and locals, calls, returns, operators, block-based `if`/`else` and `while`, synchronous string `throw`/`try`/`catch`, one-dimensional homogeneous primitive arrays with indexing, mutation, `.length`, `.push`, and `.includes`, inferred local structural records with shared field mutation, expression-bodied arrow closures with typed parameters and live captures, static local modules with named function imports/exports, classes with typed fields, restricted constructors, synchronous methods, and shared-reference instances, plus `print(string)` and synchronous `readLine()`. Async execution is single-threaded and has no task spawning or async I/O. Generic type parameters are opaque and do not support operators. Only string throws are catchable; runtime failures such as overflow and invalid array access terminate the program. Records cannot yet appear in function signatures and support only primitive-valued fields. Closures cannot cross named-function boundaries. Class declarations cannot be imported/exported, have no inheritance or access modifiers, and require constructors consisting only of direct field-to-parameter assignments. `print` writes one string followed by a newline; output errors propagate as catchable strings. `readLine` blocks, strips a line ending, and represents EOF or input failures as catchable string throws; structured I/O error types are not supported. Modules require explicit relative `.rss` paths and reject dependency cycles. `.rsx` is reserved for future UI sources and is not supported yet. Exact behavior and exclusions are specified in [LANGUAGE_SPEC.md](./LANGUAGE_SPEC.md) and [TYPE_SYSTEM.md](./TYPE_SYSTEM.md). This is not general JavaScript or TypeScript compatibility.

### Stage 2: Broader Language Features

Add generic type declarations and constraints, union types, broader async facilities, and more complete expression behavior.

### Stage 3: JSX and Native UI

Compile supported JSX and component patterns into native structures.

### Stage 4: Package Integration

Resolve npm packages and classify compatibility.

### Stage 5: Runtime Fallbacks

Provide optional compatibility mechanisms for dynamic behaviors that cannot yet be compiled statically.

### Stage 6: Compatibility Tests

Build conformance suites, package tests, and migration diagnostics.

## Package Categories

A package may be classified as:
- Native statically compiled
- RustScript-compatible
- Compatible through optional runtime support
- Unsupported
- Partially supported with documented limitations

## Known Challenges

Potential obstacles include:
- `eval` and runtime code generation
- Prototype mutation
- Reflection
- Dynamic property creation
- Browser DOM assumptions
- Node-specific APIs
- JavaScript engine extensions
- Native addon dependencies
- Runtime-specific scheduling
- Dynamic coercion and object identity

## Policy

Do not claim that arbitrary JavaScript, React, CSS, or npm packages work automatically.

Publish compatibility claims only when backed by tests and documented behavior.

When a dependency is unsupported, provide a useful diagnostic and a practical alternative where possible.
