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

The keyword remains part of the declaration grammar; do not silently switch to keyword-free C declarations. Preserve the familiar `let`, `const`, expression, array, object, arrow-function, and JSX directions as staged language features. Each feature is supported only after its syntax and semantics are specified, implemented, and tested.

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

**Exit condition:** The compiler rejects invalid programs before code generation and accepts the initial documented subset.

### Step 6 — Generate Rust and compile a minimal executable

- Define a small typed intermediate representation if it simplifies backend correctness.
- Map RustScript types and operations to Rust representations with explicit handling for strings and other owned data.
- Generate Rust into a separate build directory, never into user source files.
- Compile and run a minimal program, including a function call and returned value.
- Test observable behavior as well as generated-code structure.

**Exit condition:** A documented RustScript program compiles to and runs as a native executable; generated Rust compiler failures are surfaced clearly.

### Step 7 — Deliver a minimal CLI and end-to-end checks

- Implement the smallest useful commands, initially `check` and `build` (and `run` if it can be supported without obscuring build errors).
- Define input-file handling, exit codes, diagnostics, and output locations.
- Add end-to-end tests from source input through checking or native execution.
- Document exactly which syntax the first release supports.

**Exit condition:** A user can invoke the CLI on a sample program, receive actionable errors for invalid input, and run a successful native build.

### Step 8 — Grow core language features incrementally

In this order, expand the tested subset:

1. Control flow: conditionals, loops, and their typing rules.
2. Arrays and object/record literals, including access and mutation rules.
3. Arrow functions and closures, with capture and lifetime behavior defined.
4. Modules, imports, and exports.
5. Generics and additional type forms.
6. Error handling and asynchronous operations.
7. Classes or an explicitly chosen alternative object model.

For each feature, specify syntax and semantics first, then implement lexer/parser support, type checking, code generation, diagnostics, and focused tests. Avoid accepting syntax that the backend cannot implement correctly.

**Exit condition:** Each feature has documented behavior, tests at its relevant compiler stages, and known limitations recorded in compatibility documentation.

### Step 9 — Establish runtime and standard library foundations

- Add only runtime operations required by implemented language features.
- Define stable interfaces for I/O, collections, async support, and native resources as they are introduced.
- Keep platform-specific code behind explicit interfaces.
- Test runtime behavior independently from parsing and code generation.

**Exit condition:** Runtime and standard-library APIs used by language examples have documented contracts and tests.

### Step 10 — Add JSX and native UI as a separate language layer

- Specify JSX parsing and its relationship to components, properties, events, and state.
- Implement a minimal component representation and one native rendering path.
- Add compile-time diagnostics and UI integration tests.
- Keep JSX/UI support optional; it must not complicate ordinary console programs or require a browser engine.
- Add styling syntax only after layout and style semantics are defined.

**Exit condition:** A small documented UI program builds and behaves correctly on a supported platform, with platform requirements stated.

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
- **M5 — Native UI:** A minimal JSX component builds to a native UI target.
- **M6 — Ecosystem:** Tooling and compatibility expand based on tests and user needs.

## Definition of Done

A language feature is complete only when:

1. Its syntax and semantics are documented.
2. Its implementation covers parsing, analysis, and code generation as applicable.
3. Focused tests cover successful use and important invalid cases.
4. Diagnostics are actionable and preserve source locations.
5. Examples and compatibility claims match what actually works.
6. Relevant build, test, format, and lint checks pass.
