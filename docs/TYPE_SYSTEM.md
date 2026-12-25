# RustScript Type System

## Goal

RustScript is statically typed. The initial system combines explicit function signatures with inference for local declarations, keeping common code concise without guessing function interfaces.

## V0 Types

| Type | Meaning |
|---|---|
| `int` | Signed 64-bit integer |
| `float` | IEEE 754 binary64 floating-point value |
| `bool` | `true` or `false` |
| `char` | One Unicode scalar value |
| `string` | UTF-8 text managed by the RustScript runtime |
| `void` | No returned value; permitted only as a function return type |
| `int[]`, `float[]`, `bool[]`, `char[]`, `string[]` | One-dimensional, homogeneous arrays of the named primitive type |
| Class type | Shared reference to an instance of a declared class |
| Inferred record | Closed structural shape with primitive fields; local-only and shared by reference |
| Inferred function value | Parameter and return types from an arrow closure; local-only in this subset |

Integer literals have type `int`; positive literal values must fit in signed 64-bit range. The minimum `int` value can be written as `-9223372036854775807 - 1`. Floating-point literals have type `float` and use a decimal point with digits on both sides or an exponent. Numeric literals have no suffixes in v0.

## Function Signatures

Function return and parameter types are explicit and mandatory:

```rust
int function add(int left, int right) {
    return left + right;
}
```

The compiler checks every call against the declared parameter count and types, and checks return statements against the declared return type. There is no parameter or return-type inference in v0.

Every non-`void` function must return its declared type on every path. An `if` statement guarantees return only when it has an `else` and both branches guarantee return. A `while` loop is never assumed to execute, so it cannot by itself guarantee return. A `void` function may fall through or use `return;`, but cannot return a value.

The initial built-ins are `print(string)`, which returns `void` and may throw a string on standard-output failure, and synchronous `readLine()`, which returns `string` and may throw a string on end-of-input or standard-input failure. A declared function or local callable binding with the same name takes precedence over the built-in.

## Module Interfaces

Each `.rss` file has its own function namespace. A function is visible only within its declaring module unless its declaration uses `export`. A named import resolves to an exported function signature; aliases affect only the importing module's local name. Calls are checked against the imported declaration's exact parameter and return types.

Imports are relative to the importing file, require an explicit `.rss` extension, and currently support only named functions. Private functions are not callable from other modules. Duplicate local/import names, missing modules, missing exports, and dependency cycles are compile-time errors. Module resolution is static; imported code is included in the native executable without runtime loading. `.rsx` is reserved for future UI source files and is not part of this module system yet.

Class declarations are module-local and cannot be exported or imported. Class names must be unique across the resolved module graph in this subset.

## Error Propagation

- `throw expression;` requires `expression` to have type `string`.
- A `catch (string name)` binding is immutable and visible only in its catch block.
- Throws propagate through named-function and local-closure calls until caught. They do not change a function's declared return type.
- Runtime failures such as checked arithmetic overflow or invalid array access are not catchable string throws.

## Async Functions

- An async function's declared return type is the type of its awaited value, not a task type.
- Async calls are valid only as the direct operand of `await`; the call must be awaited, and `await` is allowed only in async functions.
- Awaiting a synchronous function is a type error. Async results are not first-class values in this subset.
- Async calls propagate string throws through `await` using the same catch rules as synchronous calls.

## Generic Function Types

Named functions may declare type parameters after their names:

```rust
T function identity<T>(T value) {
    return value;
}
```

- Calls infer generic types from arguments; explicit type arguments are not supported.
- Every declared type parameter must occur in a parameter type. Repeated occurrences must infer the same type.
- This subset permits primitive and one-dimensional primitive-array type arguments. Records, closures, and `void` are excluded from generic arguments to preserve their existing function-boundary restrictions.
- A type parameter is opaque. It may be passed, stored, assigned, and returned, but operators and type-specific access require future constraints.
- Generic type parameters may appear directly in function parameter/return types and local annotations. Type composition (`T[]`), generic type declarations, constraints, and generic operations are deferred.

## Local Declaration Types

Local declarations may be explicitly typed or inferred from an initializer:

```rust
int age = 25;
let count = 0;
const string name = "Ada";
const greeting = "Hello";
```

- A type-first declaration such as `int age = 25;` is mutable and explicitly typed.
- `let name = expression;` is mutable and infers its type from the initializer.
- `const [type] name = expression;` is immutable and either checks the supplied type or infers it.
- Initializers are required. The inferred type is the initializer's type; contextual conversions are not performed.
- Assignment to a mutable local must preserve its type. Assignment to an immutable local is a type error.
- A binding is not initialized while its initializer is evaluated; reading it there is an error. Duplicate names in the same scope are errors, while nested blocks may shadow outer bindings.
- Arrays infer from a non-empty homogeneous literal. Empty literals require an array type context; nested arrays are not supported. Array values are independent values when assigned, passed, or returned.
- Array indexing requires an `int` and returns the element type. Indexed mutation requires a mutable array binding. Negative and out-of-range indices fail at runtime.
- The read-only `.length` property has type `int`. `.push(value)` requires a mutable local array binding and a value matching its element type; it appends the value and returns the new length as `int`. `.includes(value)` takes one value of the element type and returns `bool` using primitive `==` semantics. Array aliases remain independent copies.
- Record literals infer closed structural shapes from primitive-valued fields. Shapes compare by field names and types, regardless of field order. Records use shared-reference semantics: aliases observe each other's field mutations. `const` prevents rebinding but permits record-field mutation.
- Record fields can only contain primitive values in this subset. Record fields are accessed and assigned by name; unknown fields and mismatched field types are errors. Records are local-only and cannot yet be used as function parameters or return values.
- Class values can be used in function signatures and locals. They use shared-reference semantics: assigning an instance copies its reference, and all aliases observe field mutations. Class fields are mutable; `const` restricts rebinding only.
- Each class requires a constructor whose parameters map one-to-one to fields. Its body must consist solely of one direct `this.field = parameter;` assignment per field, with every parameter used exactly once. Constructor computations, defaults, and extra statements are rejected.
- Methods have typed parameters and return types and may read or mutate `this` fields. Async methods, generic methods, inheritance, access modifiers, static members, and user-defined destruction are not supported.
- Arrow closure parameters require explicit types; the expression body determines the return type. Local function values are callable and are assignment-compatible only when their parameter and return types match exactly.
- Closures capture visible bindings by shared live reference. Changes made to a captured mutable binding after closure creation are visible when the closure runs. An owned capture can outlive a nested block in the same named function, but closures cannot cross named-function parameter or return boundaries. Closure bodies are expression-only and cannot return another closure yet.
- Closure capture cycles are not collected in this subset and can retain their captured cells until process exit.
- Type mismatch diagnostics report the expected and actual types and source location where available.

## Operations and Conversions

- Arithmetic is defined for two `int` operands or two `float` operands of the same type.
- `+` also concatenates two `string` values. No other implicit string conversion is performed.
- Comparisons require two values of the same numeric type. Equality and inequality require two values of the same primitive type.
- Equality compares integers, booleans, and characters by value; strings by their UTF-8 contents without Unicode normalization; and floating-point values using IEEE 754 equality.
- Unary `-` requires a numeric value; unary `!` and boolean operators require `bool` operands. `&&` and `||` short-circuit.
- `%` is defined for `int` operands only. Integer division truncates toward zero, and integer remainder has the sign of the left operand.
- There are no implicit conversions, including between `int` and `float`. Explicit casts are deferred.
- Integer arithmetic, including unary negation, is checked. Overflow and integer division by zero produce runtime errors; operations must not silently wrap.
- `float` operations follow IEEE 754 binary64 behavior.
- `int function main()` returns a signed 64-bit `int`; its process exit code must fit in signed 32-bit range or execution fails with a runtime error.
- `if` and `while` conditions must have type `bool`. Branch and loop bodies have nested lexical scopes.
- Arrays are not equality-comparable and have no implicit conversion to or from another type.

## Nullability and Initialization

V0 has no `null`, `undefined`, optional types, or uninitialized local values. Every local declaration has an initializer. Optional and nullable types require a separate design decision before implementation.

## Deferred Type Features

The following are outside the v0 type system and require future specifications:

- Tuples, nested records, record parameters/returns, and record equality
- Function-valued named-function parameters/returns, block-bodied closures, and returning closures
- Generic type declarations, constraints, and type-dependent operations
- Union and optional types
- Dynamic values and runtime checks
- Type narrowing and exhaustiveness checking
- Native resource handles and FFI safety

## Type Diagnostics

Type diagnostics should explain:

- The expected type and actual type
- The expression, declaration, argument, or return involved
- The source location
- A possible correction, when one is safe to suggest

## Future Design Questions

These questions are intentionally left open until the corresponding features are scheduled:

- Generic constraints and specialization
- Function variance
- Type narrowing and exhaustiveness
- Dynamic conversion rules
- FFI type safety
- String indexing and length semantics
