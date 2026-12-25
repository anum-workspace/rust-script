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

The first compiler subset consists of named functions, local declarations, primitive literals, basic expressions, calls, returns, block-based `if`/`else` and `while` statements, synchronous string `throw`/`try`/`catch`, one-dimensional arrays of primitive values, inferred local records, local expression-bodied arrow closures, local function modules, inferred generic functions, and the initial class subset described below. General source files use the `.rss` extension; `.rsx` is reserved for future UI source files.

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
- Named function declarations appear at module scope. Function overloading, nested function declarations, and ordinary function expressions are deferred. The supported arrow-closure subset is specified separately below.
- Function names in a module are unique and visible throughout that module, including before their declaration. Calls must match the declared parameter count and types.
- Parameter names are unique within a function. A non-`void` function must return a value of its declared type on every path; an `if`/`else` whose two branches return satisfies this rule. Loops are not assumed to execute. A `void` function may fall through or use `return;`, but may not return a value.
- The initial executable entry point is `int function main()`. Its returned integer must fit in the platform's signed 32-bit process exit-code range; an out-of-range value is a runtime error.
- A module is one `.rss` source file. Functions are private unless explicitly exported; imports are specified below.

### Core I/O

The initial standard output operation is `print(string)`:

```rust
int function main() {
    print("Hello, RustScript!");
    return 0;
}
```

`print` writes its string argument followed by a newline to standard output and returns `void`. `readLine()` reads one UTF-8 line from standard input:

```rust
int function main() {
    try {
        string name = readLine();
        print("Hello " + name);
        return 0;
    } catch (string error) {
        print(error);
        return 1;
    }
}
```

Rules:

- `print` accepts exactly one `string`. Formatting and printing other value types are deferred.
- A standard-output failure throws a string beginning with `"standard output error: "`.
- `readLine()` takes no arguments, returns `string`, and is synchronous and blocking. It removes the trailing line feed and an immediately preceding carriage return; a final line without a line ending is returned as-is. An empty line is a valid empty string.
- End-of-input before a line is available throws the string `"end of input"`. Other standard-input failures throw a string beginning with `"standard input error: "`. These errors propagate through calls and can be caught by `try`/`catch`.
- `await readLine()` is invalid. A local callable binding or declared function with either built-in's name takes precedence over that built-in.

### Modules, imports, and exports

Modules use relative source paths and named function imports:

```rust
// math.rss
export int function add(int left, int right) {
    return left + right;
}

// main.rss
import { add as sum } from "./math.rss";

int function main() {
    return sum(20, 22);
}
```

Rules:

- `import { name } from "./path.rss";` imports an exported function under its original name; `as localName` optionally gives it a local alias. Multiple names may be comma-separated.
- Imports use explicit relative paths beginning with `./` or `../` and ending in `.rss`. Paths are resolved relative to the importing file. Package names, search paths, extension inference, directory indexes, and absolute paths are not supported.
- `.rsx` is the planned extension for RustScript UI source. UI parsing and CLI support are not implemented yet; `.rsx` files cannot currently be imported as `.rss` modules.
- A named function is private to its module unless declared with `export` before its type, such as `export int function add(...)`. Only named functions can be exported. There are no default exports, wildcard imports, re-exports, or exported variables.
- Functions in a module can call that module's private or exported functions and its imported functions. An import alias cannot duplicate another import alias or a function declared in the same module. Local bindings can shadow imported function names.
- A caller cannot use an unexported function from another module. Export and import names are checked at compile time.
- Dependency cycles are compile-time errors. Every module reachable from the entry source is lexed, parsed, and checked; `check` and `build` start from the supplied entry path and resolve its complete local dependency graph.
- `build` requires `int function main()` in the entry module. A function named `main` in another module is an ordinary function and does not become the executable entry point.
- Imports do not introduce runtime module loading. Resolved functions are compiled into the same native executable.

### Generic functions

Generic named functions declare type parameters after the function name. Calls infer type arguments from their arguments:

```rust
T function identity<T>(T value) {
    return value;
}

int function main() {
    return identity(42);
}
```

Rules:

- Generic parameters are supported on named functions only. Use `T function identity<T>(T value)`; the return type remains before `function`, and type parameters are declared after the function name.
- Type parameter names are unique within the declaration. Each type parameter must appear in at least one parameter type so a call can infer it.
- Calls infer type arguments from argument types. Explicit type arguments are not supported. Repeated uses of the same type parameter must infer the same type.
- In this initial subset, type arguments may be primitive types or one-dimensional primitive arrays. Records, closures, `void`, and other types are not supported as type arguments.
- Type parameters are opaque: generic bodies may pass, store, assign, and return values of that type, but cannot apply operators, access fields, or index them. Constraints and type-dependent operations are deferred.
- A type parameter may be used directly as a parameter type, return type, or local type inside its generic function. Type composition such as `T[]`, generic records/classes, and generic type declarations are not supported.
- Generic functions use static native specialization; no dynamic type checks or runtime generic dispatch are introduced.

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
- Bindings are block-scoped and become visible at their declaration. A binding is not initialized while its initializer is being evaluated, so reading it in its own initializer is an error. Nested blocks may shadow outer local bindings; duplicate names in the same scope are errors.
- Assignment is allowed only to mutable locals and does not change a binding's type.
- Assignment is a statement of the form `name = expression;`. Assignment expressions, chained assignment, and compound assignment operators are not in v0.
- These rules describe binding mutability. Array indexed mutation is specified in the Arrays section. Record field mutation is specified in the Records section; a `const` record binding prevents rebinding but does not make its fields immutable.

### Control flow

The initial control-flow subset supports `if`/`else` and `while` statements. Every body must be a braced block:

```rust
if (count < 10) {
    count = count + 1;
} else {
    count = 0;
}

while (count < 10) {
    count = count + 1;
}
```

Rules:

- Conditions are evaluated as `bool`; there is no truthy/falsy conversion.
- `if` evaluates its condition once and executes exactly one branch. `else` is optional.
- `while` evaluates its condition before every iteration and repeats while it is `true`.
- Branch and loop bodies introduce lexical scopes. Their locals are not visible after the body.
- `else if`, single-statement unbraced bodies, `break`, `continue`, and `for` loops are not supported yet.
- A non-`void` function is considered to return on all paths only when execution must reach a return statement. An `if` guarantees return only when it has an `else` and both blocks guarantee return. A `while` is never assumed to execute, even when its condition is the literal `true`.

### Synchronous error handling

The initial error-handling subset throws strings and catches them with a typed catch binding:

```rust
void function fail() {
    throw "operation failed";
}

int function main() {
    try {
        fail();
        return 2;
    } catch (string message) {
        if (message == "operation failed") {
            return 0;
        } else {
            return 1;
        }
    }
}
```

Rules:

- `throw expression;` requires an expression of type `string`. It exits the current function and propagates through calls until a matching `try` catches it.
- A `try` must have a `catch (string name)` block. The catch binding is immutable, has type `string`, and is scoped to the catch block.
- A catch handles thrown RustScript strings from its try block, including throws propagated by called functions and local closures. Rethrowing a caught string with `throw name;` is allowed.
- A thrown string that reaches the executable entry point is printed to standard error with the `RustScript uncaught error:` prefix and terminates with exit status 1.
- Runtime failures such as integer overflow and invalid array access are not thrown strings and cannot be caught by this construct. They terminate the program as runtime errors.
- Non-string thrown values, `finally`, and user-defined error types are not supported yet.

### Async functions and `await`

Async named functions use the `async` modifier before the return type. The return type describes the value produced after awaiting:

```rust
async int function addOne(int value) {
    return value + 1;
}

async int function main() {
    return await addOne(41);
}
```

Rules:

- The modifier order is `async returnType function name(...)`. Async functions still require explicit parameter and return types.
- `await functionName(arguments)` directly awaits one async named-function call. `await` is valid only inside an async function, and every async function call must be awaited.
- Async function calls do not produce first-class task values in this subset. They cannot be stored, passed, returned, or used as arrow closures. Synchronous functions cannot be awaited.
- An async `int function main()` is a valid entry point. The generated native program drives it with a single-threaded executor.
- Awaited RustScript async calls run on that same thread. Task spawning, parallel execution, async I/O, timers, cancellation, and external wake sources are not supported yet.
- A thrown string from an awaited call propagates through `await` and can be caught by a surrounding `try`/`catch`.

### Classes

The initial class subset supports typed fields, one required constructor, synchronous typed methods, and `new` construction:

```rust
class Counter {
    int value;

    constructor(int initial) {
        this.value = initial;
    }

    int function add(int amount) {
        this.value = this.value + amount;
        return this.value;
    }
}

int function main() {
    Counter counter = new Counter(40);
    return counter.add(2);
}
```

Rules:

- Every class declares a constructor. Its explicitly typed parameters must correspond one-to-one with its fields.
- A constructor body may contain only direct `this.field = parameter;` assignments. Every field and parameter must appear exactly once; field defaults, computed initialization, and additional statements are not supported.
- Class methods use the normal typed `returnType function name(...)` form and are called as `instance.method(arguments)`. Methods are synchronous and non-generic.
- `new ClassName(arguments)` checks argument count and types against the constructor parameters.
- Class values have shared-reference semantics. Assigning an instance to another binding creates an alias; field mutations through either alias are visible through both. `const` prevents rebinding the instance, not mutation of its fields.
- Classes have no inheritance, access modifiers, static members, or destructors in this subset. Class declarations are not exported or imported between modules; their names must be unique in the resolved program.

### Arrays

V0 supports one-dimensional arrays containing values of one primitive type:

```rust
int[] function update(int[] values) {
    values[0] = values[0] + 1;
    return values;
}

int function main() {
    int[] numbers = [1, 2, 3];
    let inferred = [4, 5];
    const string[] labels = [];
    return update(numbers)[0];
}
```

Rules:

- Array type syntax is a primitive type followed by `[]`, such as `int[]` or `string[]`. Arrays may be used for function parameters and return types.
- Array literals use square brackets. All elements must have the same primitive type; implicit conversions and nested arrays are not supported.
- A non-empty literal infers its element type. An empty literal requires an array type context, such as a typed declaration, parameter, or return type.
- Indexing is zero-based and requires an `int` index. Reading an element produces a value of the element type.
- Indexed assignment uses `array[index] = value;`. It requires a mutable array binding and a value matching the element type. An immutable `const` array binding cannot be mutated through an index.
- The read-only `array.length` property returns the element count as an `int`.
- `array.push(value)` appends one element of the array's element type and returns the new length as an `int`. It requires a mutable local array binding; it may be used as a method-call statement when the returned length is ignored.
- `array.includes(value)` checks whether an element equal to `value` exists and returns `bool`. The argument must have the array's element type; equality follows the language's primitive `==` rules.
- Arrays have value semantics: assigning, passing, or returning an array produces an independent array value. Mutating one copy does not mutate another.
- Negative or out-of-range indices are runtime errors. Multidimensional arrays and array equality are not supported yet.

### Records

Records are local, structurally typed objects with fixed field sets:

```rust
const user = { name: "Ada", age: 36 };
let alias = user;
alias.age = 37;
```

Rules:

- Record literals use `{ identifier: expression, ... }`; a trailing comma is allowed. Field names must be unique identifiers, and every field value must have a primitive type (`int`, `float`, `bool`, `char`, or `string`). Empty records are allowed. Nested records and arrays or other records as field values are not supported.
- A local record's shape is inferred from its initializer. Shapes are structural: two records have the same type when they contain exactly the same field names with the same types. Field order does not affect type identity. Shapes are closed; adding fields later is not allowed.
- Read a field with `record.field`. Assign to an existing field of a named local with `record.field = expression;`. The assigned value must match the field's type. Reading or assigning an unknown field is a compile-time error.
- Records have shared-reference semantics. Assigning a record to another local copies its reference, not its fields; mutation through any alias is visible through every alias. Rebinding still follows the local binding's mutability. A `const` binding cannot be rebound, but its record fields may be mutated.
- This initial record slice supports inferred local records only. Records cannot yet appear in function parameter or return types. Record methods, nested property mutation, dynamic field addition, reflection, and record equality are not supported.

### Arrow functions and closures

Arrow functions are expression-bodied closures with explicitly typed, parenthesized parameters and an inferred return type:

```rust
int function main() {
    let offset = 10;
    let addOffset = (int value) => value + offset;
    offset = 20;
    return addOffset(22);
}
```

Rules:

- Parameter lists are parenthesized, including the empty list `()`. Every parameter requires a type, such as `(int value)`; untyped and single-parameter shorthand forms are not supported yet.
- The body is one expression. Its type is the closure's return type. Block bodies, statement bodies, and explicit closure return annotations are deferred.
- A closure is stored in a local binding and called by that binding's name. Argument count and types must match. The local's inferred function type must match if the binding is reassigned.
- Closures capture lexically visible local bindings as shared live cells. Reassigning a captured mutable binding after closure creation is visible when the closure is called. Captures are owned, so a closure may outlive a nested block in its defining named function.
- Closures cannot be passed to or returned from named functions; function-valued named-function parameters and returns are not supported. An arrow closure also cannot return another closure in this subset.
- Captured closure cycles are not collected yet; mutually capturing/reassigned closures may retain their shared cells until process exit.

### Expressions and statements

The initial expression subset includes integer, floating-point, boolean, character, and string literals; local names; parentheses; function calls; arrow closures; unary `-` and `!`; arithmetic operators; comparisons; equality; and boolean `&&` / `||`.

- `&&` and `||` short-circuit and require boolean operands. RustScript has no truthy/falsy conversion.
- Arithmetic operands must have the same numeric type. `+` also concatenates two strings. It does not coerce values.
- Comparisons require operands of the same numeric type. Equality and inequality require operands of the same primitive type.
- Named function calls and local closure calls require arguments matching their signatures.
- From highest to lowest precedence, operators are: function call; unary `-` and `!`; `*`, `/`, `%`; `+`, `-`; `<`, `<=`, `>`, `>=`; `==`, `!=`; `&&`; `||`. Binary operators associate left to right; parentheses override precedence.
- `%` is defined for `int` operands only. Integer division truncates toward zero, and integer remainder has the sign of the left operand.
- A declaration, assignment, call, or return is terminated by a semicolon. Semicolons are mandatory in v0; automatic semicolon insertion is not part of the language.
- Initial statements are declarations, simple, indexed, and record/class-field assignments, function-call, method-call, and awaited-call statements, returns, string throws, `try`/`catch`, standalone nested blocks, `if`/`else`, and `while`. Other expression statements are not allowed.
- Blocks use braces. `if` and `while` syntax and return-flow behavior are defined in the Control flow section.
- Line comments begin with `//`; block comments use `/*` and `*/` and do not nest.
- Identifiers use ASCII letters, `_`, or `$` initially, followed by any of those or decimal digits. Names are case-sensitive.

### Initial types and literals

The v0 primitive type names are `int`, `float`, `bool`, `char`, `string`, and `void`. Their representations and checking rules are defined in [TYPE_SYSTEM.md](./TYPE_SYSTEM.md).

Integer literals are decimal digit sequences and have type `int`. Positive literal values must fit in signed 64-bit range; the minimum `int` value can be written as `-9223372036854775807 - 1`. Floating-point literals have a decimal point with digits on both sides, or an exponent, and have type `float` (for example, `1.25` or `1e3`). A float literal that overflows binary64 is a compile-time error. Boolean literals are `true` and `false`. Character literals use single quotes and contain one Unicode scalar value; string literals use double quotes and contain UTF-8 text. Raw line breaks are not allowed in either literal. Both literal forms support `\\`, `\'`, `\"`, `\n`, `\r`, and `\t` escapes; Unicode escapes are deferred.

### Errors and conversions

- There are no implicit conversions in v0. In particular, `int` and `float` are not interchangeable.
- Explicit casts are not part of v0.
- Integer arithmetic overflow and integer division by zero are runtime errors, never wrapping or silently coerced. A v0 runtime error terminates the program with a nonzero process status.
- RustScript string throws are catchable with `try`/`catch`; runtime failures such as overflow and invalid array access are not.
- `null` and `undefined` are not values in v0. There are no optional or uninitialized values.
- Invalid types, names, declarations, or calls are compile-time errors with source locations.
- Invalid characters, malformed numeric or quoted literals, and unterminated block comments are lexical errors. Diagnostic locations use 1-based lines and columns; source spans use half-open UTF-8 byte offsets, with columns counting Unicode scalar values.

## Staged Features

These features are design directions, not part of the current compiler subset:

- Generic type declarations/constraints, unions, optional types, and dynamic values
- Broader async facilities such as task values, task spawning, async I/O, timers, and cancellation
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
