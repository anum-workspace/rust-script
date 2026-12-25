# RustScript Language Specification — Working Draft

## Status

This document defines the initial RustScript language contract (v0). It is a design specification, not a claim that the features are implemented. A feature is supported only when its implementation and tests match this document.

## Design Goals

- Familiar JavaScript-inspired syntax and programming experience
- Static typing with inference for local declarations
- Explicit types for function signatures
- Native compilation with compiler-managed memory
- Clear semantics rather than accidental JavaScript compatibility
- JSX and native UI as later, optional language layers
- Strong source diagnostics

## Initial Language Subset

The first compiler subset consists of named functions, local declarations, primitive literals, basic expressions, calls, and returns. Control flow, arrays, objects, closures, modules, and JSX are staged features, not part of the initial subset.

### Functions

A typed function declaration uses a return type followed by the required `function` keyword, its name, and explicitly typed parameters:

```rust
int function add(int a, int b) {
    return a + b;
}

string function greet(string name) {
    return "Hello " + name;
}

void function logName(string name) {
    return;
}
```

Rules:

- The `function` keyword is mandatory. Keyword-free C-style declarations are not RustScript function declarations.
- The return type and every parameter type are required in v0. Use `void` for a function that returns no value.
- Function declarations are named and appear at module scope. Function overloading, nested function declarations, function expressions, and arrow functions are deferred.
- Function names in a module are unique and visible throughout that module, including before their declaration. Calls must match the declared parameter count and types.
- A non-`void` function must return a value of its declared type. A `void` function may fall through or use `return;`, but may not return a value.
- The initial executable entry point is `int function main()`. Its returned integer is the process exit code.
- In v0, a module is one source file. Imports and cross-file visibility are deferred.

### Variables and mutability

The initial subset supports three declaration forms:

```rust
int age = 25;                    // Mutable, explicitly typed
let count = 0;                   // Mutable, type inferred from initializer
const string name = "Ada";       // Immutable, explicitly typed
const greeting = "Hello";        // Immutable, type inferred from initializer
```

Rules:

- `let name = expression;` declares a mutable local whose type is inferred from its initializer.
- `const [type] name = expression;` declares an immutable local. The type may be written before the name or inferred from the initializer.
- `type name = expression;` declares a mutable, explicitly typed local.
- Every local must have an initializer. The initializer must match the declared type exactly.
- Bindings are block-scoped and become visible at their declaration. Nested blocks may shadow outer local bindings.
- Assignment is allowed only to mutable locals and does not change a binding's type.
- Assignment is a statement of the form `name = expression;`. Assignment expressions, chained assignment, and compound assignment operators are not in v0.
- These rules describe binding mutability. Mutation semantics for arrays and objects will be specified when those types are introduced.

### Expressions and statements

The initial expression subset includes integer, floating-point, boolean, character, and string literals; local names; parentheses; function calls; unary `-` and `!`; arithmetic operators; comparisons; equality; and boolean `&&` / `||`.

- `&&` and `||` short-circuit and require boolean operands. RustScript has no truthy/falsy conversion.
- Arithmetic operands must have the same numeric type. `+` also concatenates two strings. It does not coerce values.
- Comparisons require operands of the same numeric type. Equality and inequality require operands of the same primitive type.
- Function calls require a named function and arguments matching its signature.
- From highest to lowest precedence, operators are: function call; unary `-` and `!`; `*`, `/`, `%`; `+`, `-`; `<`, `<=`, `>`, `>=`; `==`, `!=`; `&&`; `||`. Binary operators associate left to right; parentheses override precedence.
- `%` is defined for `int` operands only. Integer division truncates toward zero, and integer remainder has the sign of the left operand.
- A declaration, assignment, call, or return is terminated by a semicolon. Semicolons are mandatory in v0; automatic semicolon insertion is not part of the language.
- Initial statements are declarations, simple assignments, function-call statements, returns, and standalone nested blocks. Other expression statements are not allowed.
- Blocks use braces. The initial subset has no conditionals or loops; those will be specified with their implementation.
- Line comments begin with `//`; block comments use `/*` and `*/` and do not nest.
- Identifiers use ASCII letters, `_`, or `$` initially, followed by any of those or decimal digits. Names are case-sensitive.

### Initial types and literals

The v0 primitive type names are `int`, `float`, `bool`, `char`, `string`, and `void`. Their representations and checking rules are defined in [TYPE_SYSTEM.md](./TYPE_SYSTEM.md).

Integer literals are decimal digit sequences and have type `int`. Positive literal values must fit in signed 64-bit range; the minimum `int` value can be written as `-9223372036854775807 - 1`. Floating-point literals have a decimal point with digits on both sides, or an exponent, and have type `float` (for example, `1.25` or `1e3`). A float literal that overflows binary64 is a compile-time error. Boolean literals are `true` and `false`. Character literals use single quotes and contain one Unicode scalar value; string literals use double quotes and contain UTF-8 text. Raw line breaks are not allowed in either literal. Both literal forms support `\\`, `\'`, `\"`, `\n`, `\r`, and `\t` escapes; Unicode escapes are deferred.

### Errors and conversions

- There are no implicit conversions in v0. In particular, `int` and `float` are not interchangeable.
- Explicit casts are not part of v0.
- Integer arithmetic overflow and integer division by zero are runtime errors, never wrapping or silently coerced. A v0 runtime error terminates the program with a nonzero process status.
- `null` and `undefined` are not values in v0. There are no optional or uninitialized values.
- Invalid types, names, declarations, or calls are compile-time errors with source locations.
- Invalid characters, malformed numeric or quoted literals, and unterminated block comments are lexical errors. Diagnostic locations use 1-based lines and columns; source spans use half-open UTF-8 byte offsets, with columns counting Unicode scalar values.

## Staged Features

These features are design directions, not part of the initial compiler subset:

- Control flow, arrays, objects/records, and property access
- Arrow functions, closures, and function values
- Modules, imports, and exports
- Generics, unions, optional types, and dynamic values
- Classes or an alternative object model
- Error handling and async/await
- JSX, components, native UI, and styling
- Interoperability with native APIs and package ecosystems

Each feature requires a syntax and semantics decision before implementation. JSX and UI support must compile to RustScript's native component representation; they do not imply a browser DOM or JavaScript runtime.

## JavaScript Compatibility Boundaries

RustScript is JavaScript-inspired, not automatically JavaScript-compatible. It does not inherit JavaScript behavior unless RustScript explicitly specifies it. In particular, v0 has no implicit coercion, `null`/`undefined`, dynamic property creation, prototype mutation, reflection, or `eval`.

## Compatibility Policy

A feature is supported only when:

1. Its syntax and semantics are documented.
2. Its implementation is present.
3. Tests cover normal and important edge cases.
4. Known limitations are documented.

Update this specification as design decisions are implemented or deliberately revised.
