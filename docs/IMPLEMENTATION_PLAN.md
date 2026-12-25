# RustScript Implementation Plan

## Purpose

This plan turns RustScript's design goals into an incremental, testable language and toolchain. The repository is currently a design-stage skeleton, so the first milestone is a small working compiler rather than broad syntax or ecosystem compatibility.

## Language Direction

RustScript will use JavaScript-inspired syntax and features, with explicit C-family type declarations where they improve clarity. Keep the `function` keyword in typed function declarations:

```rust
int function add(int a, int b) {
    return a + b;
}
```

The keyword remains part of the declaration grammar; do not silently switch to keyword-free C declarations. Preserve familiar `let`, `const`, expression, array, object, arrow-function, and JSX directions. V0 supports primitive arrays; richer array and object features remain staged until their syntax and semantics are specified, implemented, and tested.

## Step-by-Step Plan

### Step 1 — Resolve the initial language rules

Before implementing syntax, record decisions in `LANGUAGE_SPEC.md` and `TYPE_SYSTEM.md`:

- Function declaration form, including mandatory `function`, return type position, parameter types, and whether return types can be omitted.
- Which declarations are supported initially: typed declarations, `let`, and `const`; mutability and inference rules for each.
- Initial primitive types and their representations, including integer widths, floating-point behavior, strings, booleans, characters, and `void`.
- Conversion rules, overflow behavior, nullability, and behavior for uninitialized or missing values.
- Initial grammar for expressions, blocks, function calls, and semicolons.
- Clear non-goals for the first compiler milestone.

**Status: Complete.** The initial rules and deliberately deferred features are recorded in [LANGUAGE_SPEC.md](./LANGUAGE_SPEC.md) and [TYPE_SYSTEM.md](./TYPE_SYSTEM.md).

**Exit condition:** A small set of examples has one unambiguous parse and defined behavior; known open questions are recorded rather than guessed in the implementation.

### Step 2 — Make the compiler workspace build

- Populate the Cargo manifests and crate entry points for the compiler and any required runtime crate.
- Establish formatting, lint, test, and CI commands.
- Add a minimal test harness and a documented local development workflow.
- Keep this foundation minimal; do not add dependencies without an immediate need.

**Status: Complete.** The compiler and runtime crates are in the Cargo workspace; local checks and CI are documented in [DEVELOPMENT.md](./DEVELOPMENT.md).

**Exit condition:** The workspace builds and runs an empty test suite using documented commands.

### Step 3 — Implement source locations, diagnostics, and lexing

- Define source spans and a diagnostic representation shared by compiler stages.
- Tokenize identifiers, keywords (including `function`, `let`, and `const`), primitive literals, comments, punctuation, and operators needed by the initial grammar.
- Report invalid characters and malformed literals with source locations.
- Add focused lexer tests for normal tokens, source positions, and malformed input.

**Status: Complete.** The lexer and shared diagnostic types are implemented in the compiler crate, with focused coverage in its test suite.

**Exit condition:** Lexer tests establish token kinds, source positions, and useful failure diagnostics.

### Step 4 — Define the AST and parse the first language subset

- Add AST nodes for typed functions, parameters, blocks, variable declarations, return statements, and the initial expression set.
- Parse the required declaration form, for example `int function add(int a, int b) { ... }`.
- Parse `let` and `const` declarations according to the rules from Step 1.
- Add parser tests for valid programs, precedence, missing tokens, and invalid declaration forms.
- Keep type syntax represented in the AST; do not discard annotations during parsing.

**Status: Complete.** The AST and parser cover the documented v0 declarations and expression grammar; parser tests verify AST structure, precedence, and syntax diagnostics.

**Exit condition:** Representative programs parse into stable AST structures, and syntax errors point to the relevant source.

### Step 5 — Add name resolution and type checking

- Track scopes, declared names, mutability, and function signatures.
- Check argument counts and types, return types, initializer compatibility, and operator operand types.
- Implement inference only where the language rules explicitly allow it.
- Produce diagnostics that state the expected and actual types where applicable.
- Add semantic tests for valid code and common errors such as unknown names, reassignment to constants, and mismatched returns.

**Status: Complete.** Semantic analysis now checks v0 scopes, bindings, calls, operators, and return behavior; focused tests cover valid and invalid programs.

**Exit condition:** The compiler rejects invalid programs before code generation and accepts the initial documented subset.

### Step 6 — Generate Rust and compile a minimal executable

- Define a small typed intermediate representation if it simplifies backend correctness.
- Map RustScript types and operations to Rust representations with explicit handling for strings and other owned data.
- Generate Rust into a separate build directory, never into user source files.
- Compile and run a minimal program, including a function call and returned value.
- Test observable behavior as well as generated-code structure.

**Status: Complete.** The compiler generates Rust for the checked v0 subset, invokes `rustc`, and verifies a native program's exit status and checked-overflow behavior.

**Exit condition:** A documented RustScript program compiles to and runs as a native executable; generated Rust compiler failures are surfaced clearly.

### Step 7 — Deliver a minimal CLI and end-to-end checks

- Implement the smallest useful commands, initially `check` and `build` (and `run` if it can be supported without obscuring build errors).
- Define input-file handling, exit codes, diagnostics, and output locations.
- Add end-to-end tests from source input through checking or native execution.
- Document exactly which syntax the first release supports.

**Status: Complete.** The `rustscript` CLI supports `check` and `build`, documents output and exit behavior, and is covered by end-to-end tests.

**Exit condition:** A user can invoke the CLI on a sample program, receive actionable errors for invalid input, and run a successful native build.

### Step 8 — Grow core language features incrementally

In this order, expand the tested subset:

1. Control flow: conditionals, loops, and their typing rules.
2. Arrays and object/record literals, including access and mutation rules.
3. Arrow functions and closures, with capture and lifetime behavior defined.
4. Modules, imports, and exports.
5. Generics and additional type forms.
6. Synchronous error handling and asynchronous operations as separate slices.
7. Classes or an explicitly chosen alternative object model.

**Status: Complete for the defined initial core-language slices.** Braced `if`/`else`, `while`, one-dimensional homogeneous primitive arrays, inferred local structural records with shared aliases and closed primitive fields, expression-bodied arrow closures with explicit parameter types and live captures, static relative modules with named function imports/exports, inferred generic named functions, string `throw`/`try`/`catch`, async named functions and direct awaited calls, and the initial class model are implemented. Generic type declarations/constraints, task values and spawning, asynchronous I/O, and expanded object-oriented features are deferred follow-on work, not prerequisites for this step's initial exit condition.

For each feature, specify syntax and semantics first, then implement lexer/parser support, type checking, code generation, diagnostics, and focused tests. Avoid accepting syntax that the backend cannot implement correctly.

**Modules/imports/exports: Complete for the initial local-module subset.** Imports use named functions from explicit relative `.rss` paths; functions are private unless explicitly exported, aliases are supported, and dependency cycles are rejected. The CLI resolves the reachable module graph before analysis/build, and native code generation keeps module function symbols distinct. Package resolution and runtime loading are deferred. `.rsx` is reserved for future UI sources.

**Generic functions: Complete for the initial inferred, pass-through subset.** Generic functions infer type parameters from arguments and compile natively. Initial type arguments are primitives and primitive arrays; generic values are opaque, and explicit type arguments, generic type declarations, constraints, and type-dependent operations remain deferred.

**Synchronous error handling: Complete for the initial string subset.** String throws propagate through function and closure calls, typed catch blocks handle them, and uncaught throws terminate the executable with a diagnostic. Runtime faults remain distinct and are not catchable; async calls propagate throws through `await`, while custom error types are deferred.

**Async/await: Complete for the initial single-threaded call subset.** Async named functions can be awaited directly from async functions, including an async entry point, and thrown strings propagate through awaited calls. The generated executable uses a safe single-threaded polling executor; task values, spawning, parallelism, asynchronous I/O, timers, and cancellation remain deferred.

**Classes: Complete for the initial shared-reference subset.** Classes have concrete typed fields, a required constructor that assigns every field directly from one typed parameter, synchronous typed methods, `new` construction, and shared mutable instances. Constructors cannot compute values or contain other statements. Async/generic methods, inheritance, access modifiers, static members, class import/export, and broader object lifecycle behavior remain deferred.

**Exit condition:** Each feature has documented behavior, tests at its relevant compiler stages, and known limitations recorded in compatibility documentation.

### Step 9 — Establish runtime and standard library foundations

- Add only runtime operations required by implemented language features.
- Define stable interfaces for I/O, collections, async support, and native resources as they are introduced.
- Keep platform-specific code behind explicit interfaces.
- Test runtime behavior independently from parsing and code generation.

**Status: In progress — initial I/O, collection, and async execution helpers.** `print(string)` writes one UTF-8 line; blocking `readLine()` reads a line and reports output, EOF, and input errors through catchable string throws. Shared `rustscript-runtime::io`, `rustscript-runtime::collections`, and `rustscript-runtime::executor` helpers are independently unit-tested and embedded into generated executables without a separately installed runtime dependency. Arrays expose read-only `.length` and `.includes(value)`, plus mutable-local `.push(value)`, which returns the new length and works through live closure captures. The executor remains single-threaded with no external wake sources. Native integration tests check observable output, input, collections, and async execution. Formatting APIs, structured I/O error types, broader async services, and native resource interfaces remain pending.

**Exit condition:** Runtime and standard-library APIs used by language examples have documented contracts and tests.

### Step 10 — Add `.rsx` native UI as a separate language layer

- Specify JSX-inspired `.rsx` parsing and its relationship to components, properties, events, and state.
- Implement a minimal component representation and one native rendering path.
- Add compile-time diagnostics and UI integration tests.
- Keep `.rsx` UI support optional; it must not complicate ordinary `.rss` programs or require a browser engine.
- Add styling syntax only after layout and style semantics are defined.

**Exit condition:** A small documented `.rsx` UI program builds and behaves correctly on a supported platform, with platform requirements stated.

### Step 11 — Add developer tooling and compatibility deliberately

- Add editor/LSP support against the compiler's diagnostics and syntax model.
- Add package and dependency resolution only after local module semantics are stable.
- Classify compatibility separately for syntax, semantics, APIs, packages, and tooling.
- Back compatibility claims with conformance tests; do not claim general JavaScript, React, or npm compatibility without evidence.

**Exit condition:** Tooling and compatibility features have documented supported subsets and automated checks.

## Milestones

- **M1 — Runnable foundation:** Workspace builds; lexer and parser tests run.
- **M2 — Typed core:** Typed functions, variables, basic expressions, semantic checks, and diagnostics work.
- **M3 — Native MVP:** A small RustScript program compiles and runs natively through the CLI.
- **M4 — Core language:** Control flow, collections, closures, and modules are implemented in documented increments.
- **M5 — Native UI:** A minimal `.rsx` component builds to a native UI target.
- **M6 — Ecosystem:** Tooling and compatibility expand based on tests and user needs.

## Definition of Done

A language feature is complete only when:

1. Its syntax and semantics are documented.
2. Its implementation covers parsing, analysis, and code generation as applicable.
3. Focused tests cover successful use and important invalid cases.
4. Diagnostics are actionable and preserve source locations.
5. Examples and compatibility claims match what actually works.
6. Relevant build, test, format, and lint checks pass.
