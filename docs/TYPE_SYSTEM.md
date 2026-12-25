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

Integer literals have type `int`; positive literal values must fit in signed 64-bit range. The minimum `int` value can be written as `-9223372036854775807 - 1`. Floating-point literals have type `float` and use a decimal point with digits on both sides or an exponent. Numeric literals have no suffixes in v0.

## Function Signatures

Function return and parameter types are explicit and mandatory:

```rust
int function add(int left, int right) {
    return left + right;
}
```

The compiler checks every call against the declared parameter count and types, and checks return statements against the declared return type. There is no parameter or return-type inference in v0.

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

## Nullability and Initialization

V0 has no `null`, `undefined`, optional types, or uninitialized local values. Every local declaration has an initializer. Optional and nullable types require a separate design decision before implementation.

## Deferred Type Features

The following are outside the v0 type system and require future specifications:

- Arrays, tuples, records/objects, and property mutation
- Function values, closures, and function types
- Generics and generic constraints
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

- Array and object structural versus nominal typing
- Generic constraints and specialization
- Function variance
- Type narrowing and exhaustiveness
- Dynamic conversion rules
- FFI type safety
- String indexing and length semantics
