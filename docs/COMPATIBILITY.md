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

### Stage 2: Broader Language Features

Add functions, closures, classes, modules, generics, union types, async, and more complete expression behavior.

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
