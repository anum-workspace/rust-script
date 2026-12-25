use rustscript_compiler::diagnostics::Diagnostic;
use rustscript_compiler::lexer::lex;
use rustscript_compiler::parser::parse;
use rustscript_compiler::semantic::analyze;

fn analyze_source(source: &str) -> Result<(), Vec<Diagnostic>> {
    let tokens = lex(source).expect("source should lex");
    let program = parse(&tokens).expect("source should parse");
    analyze(&program)
}

#[test]
fn accepts_typed_functions_inference_scopes_and_forward_calls() {
    let result = analyze_source(
        r#"
int function main() {
    int total = twice(20);
    let answer = total + 2;
    {
        const answer = "shadowed in this nested scope";
        print(answer);
    }
    return answer;
}

int function twice(int value) {
    return value * 2;
}

void function print(string value) {
    return;
}
"#,
    );

    assert_eq!(result, Ok(()));
}

#[test]
fn accepts_inferred_generic_function_calls_and_nested_type_parameters() {
    let result = analyze_source(
        r#"
T function identity<T>(T value) {
    T copy = value;
    return copy;
}

T function again<T>(T value) {
    return identity(value);
}

T function first<T, U>(T value, U ignored) {
    return value;
}

T function keepValue<T>(int[] ignored, T value) {
    return value;
}

int function main() {
    int number = again(40);
    string label = identity("value");
    bool active = identity(true);
    int[] values = identity([1, 2]);
    return first(number, label) + keepValue([], values[0]);
}
"#,
    );

    assert_eq!(result, Ok(()));
}

#[test]
fn rejects_unknown_uninferred_or_operated_on_generic_types() {
    let unknown = analyze_source("T function identity(T value) { return value; }")
        .expect_err("undeclared type parameters must fail");
    assert_has_message(&unknown, "unknown type parameter `T`");

    let uninferred = analyze_source(
        "int function unused<T>(int value) { return value; } \
         int function main() { return unused(1); }",
    )
    .expect_err("generic parameters must be inferable from a parameter");
    assert_has_message(
        &uninferred,
        "type parameter `T` must appear in a parameter type",
    );

    let conflicting = analyze_source(
        "T function same<T>(T left, T right) { return left; } \
         int function main() { return same(1, \"text\"); }",
    )
    .expect_err("one type parameter cannot infer conflicting types");
    assert_has_message(
        &conflicting,
        "type parameter `T` was inferred as `int` and `string`",
    );

    let operation = analyze_source("T function add<T>(T left, T right) { return left + right; }")
        .expect_err("unconstrained type parameters cannot be used with operators");
    assert_has_message(
        &operation,
        "operator `+` is not defined for types `T` and `T`",
    );
}

#[test]
fn accepts_valid_operator_types_and_short_circuit_operands() {
    let result = analyze_source(
        r#"
bool function compare(float left, float right) {
    return left <= right && !(left == right) || false;
}

string function combine(string left, string right) {
    return left + right;
}

int function remainder(int left, int right) {
    return left % right;
}
"#,
    );

    assert_eq!(result, Ok(()));
}

#[test]
fn reports_unknown_names_and_function_values() {
    let diagnostics =
        analyze_source("int function main() { let x = absent; let y = main; return x; }")
            .expect_err("unknown variables and function values should fail");

    assert_has_message(&diagnostics, "unknown variable `absent`");
    assert_has_message(&diagnostics, "function `main` cannot be used as a value");
}

#[test]
fn reports_duplicate_functions_parameters_and_local_bindings() {
    let diagnostics = analyze_source(
        r#"
int function duplicate(int value, int value) {
    int local = 1;
    let local = 2;
    {
        int local = 3;
    }
    return value;
}
int function duplicate() { return 0; }
"#,
    )
    .expect_err("same-scope duplicate names should fail");

    assert_has_message(&diagnostics, "parameter `value` is already declared");
    assert_has_message(
        &diagnostics,
        "variable `local` is already declared in this scope",
    );
    assert_has_message(&diagnostics, "function `duplicate` is already declared");
}

#[test]
fn reports_mutability_and_initializer_errors() {
    let diagnostics = analyze_source(
        r#"
int function main() {
    const int fixed = 1;
    fixed = 2;
    int wrong = true;
    let self = self;
    return 0;
}
"#,
    )
    .expect_err("invalid bindings should fail");

    assert_has_message(&diagnostics, "cannot assign to immutable variable `fixed`");
    assert_has_message(&diagnostics, "type mismatch: expected `int`, found `bool`");
    assert_has_message(
        &diagnostics,
        "variable `self` cannot be read in its own initializer",
    );
}

#[test]
fn reports_call_and_return_type_errors() {
    let diagnostics = analyze_source(
        r#"
int function expects_int(int value) { return value; }
int function bad() {
    expects_int();
    expects_int(true);
    return "not an int";
}
int function missing_return() { let value = 1; }
void function bad_void() { return 2; }
"#,
    )
    .expect_err("invalid call and return types should fail");

    assert_has_message(&diagnostics, "expects 1 argument(s), found 0");
    assert_has_message(&diagnostics, "expected `int`, found `bool`");
    assert_has_message(&diagnostics, "expected `int`, found `string`");
    assert_has_message(&diagnostics, "may finish without returning `int`");
    assert_has_message(&diagnostics, "void function cannot return a value");
}

#[test]
fn checks_operator_types_and_void_call_usage() {
    let diagnostics = analyze_source(
        r#"
void function do_nothing() {}
int function main() {
    let value = do_nothing();
    let invalid = true + 1;
    return 0;
}
"#,
    )
    .expect_err("invalid operators and void values should fail");

    assert_has_message(
        &diagnostics,
        "void expression cannot initialize variable `value`",
    );
    assert_has_message(
        &diagnostics,
        "operator `+` is not defined for types `bool` and `int`",
    );
}

#[test]
fn allows_void_calls_as_statements_and_nested_blocks_to_return() {
    let result = analyze_source(
        r#"
void function log_value(int value) {}
int function main() {
    {
        return 7;
    }
}
void function run() {
    log_value(7);
}
"#,
    );

    assert_eq!(result, Ok(()));
}

#[test]
fn requires_boolean_control_flow_conditions() {
    let diagnostics =
        analyze_source("int function main() { if (1) { return 1; } while (\"yes\") {} return 0; }")
            .expect_err("if and while conditions must be bool");

    assert_eq!(
        diagnostics
            .iter()
            .filter(|diagnostic| diagnostic.message.contains("expected `bool`"))
            .count(),
        2
    );
}

#[test]
fn checks_returns_across_branches_without_assuming_loops_execute() {
    let diagnostics = analyze_source(
        r#"
int function both_branches_return(bool condition) {
    if (condition) {
        return 1;
    } else {
        return 2;
    }
}
int function one_branch_returns(bool condition) {
    if (condition) {
        return 1;
    }
}
int function loop_may_not_run() {
    while (true) {
        return 1;
    }
}
"#,
    )
    .expect_err("partial branches and loops do not guarantee a return");

    assert_eq!(
        diagnostics
            .iter()
            .filter(|diagnostic| diagnostic.message.contains("may finish without returning"))
            .count(),
        2
    );
    assert!(diagnostics
        .iter()
        .all(|diagnostic| diagnostic.span.start.line >= 1));
}

#[test]
fn checks_string_throws_catch_bindings_and_try_control_flow() {
    let valid = analyze_source(
        r#"
string function fail() {
    throw "failure";
}

int function main() {
    try {
        fail();
        return 1;
    } catch (string message) {
        if (message == "failure") {
            return 42;
        } else {
            return 0;
        }
    }
}
"#,
    );
    assert_eq!(valid, Ok(()));

    let diagnostics = analyze_source(
        r#"
void function invalid() {
    try {
        throw 1;
    } catch (string message) {
        message = "changed";
    }
}
"#,
    )
    .expect_err("throws must be strings and catch bindings immutable");
    assert_has_message(&diagnostics, "expected `string`, found `int`");
    assert_has_message(
        &diagnostics,
        "cannot assign to immutable variable `message`",
    );
}

#[test]
fn checks_async_calls_are_awaited_only_inside_async_functions() {
    let valid = analyze_source(
        r#"
async int function value() {
    return 42;
}

async int function main() {
    return await value();
}
"#,
    );
    assert_eq!(valid, Ok(()));

    let unawaited = analyze_source(
        r#"
async int function value() { return 42; }
int function main() { return value(); }
"#,
    )
    .expect_err("async calls must be awaited");
    assert_has_message(
        &unawaited,
        "async function `value` must be called with `await`",
    );

    let invalid_await = analyze_source(
        r#"
int function sync_value() { return 42; }
int function sync_caller() { return await sync_value(); }
async int function async_caller() { return await sync_value(); }
async int function async_closure_caller() {
    let callback = () => await async_value();
    return 0;
}
async int function async_value() { return 7; }
"#,
    )
    .expect_err("await must be inside an async function and target async functions");
    assert_has_message(
        &invalid_await,
        "`await` is only allowed inside an async function",
    );
    assert_has_message(
        &invalid_await,
        "cannot await synchronous function `sync_value`",
    );
}

#[test]
fn accepts_typed_inferred_and_empty_arrays_with_context() {
    let result = analyze_source(
        r#"
int[] function identity(int[] values) {
    return values;
}
void function consume(string[] values) {}
int function main() {
    int[] numbers = [1, 2, 3];
    let inferred = [4, 5];
    const string[] empty = [];
    consume(empty);
    return identity(numbers)[1] + inferred[0];
}
"#,
    );

    assert_eq!(result, Ok(()));
}

#[test]
fn reports_invalid_array_elements_indexes_and_mutations() {
    let diagnostics = analyze_source(
        r#"
int function main() {
    let values = [1, true];
    let empty = [];
    values[false] = 2;
    const int[] fixed = [1];
    fixed[0] = 2;
    int scalar = 3;
    scalar[0] = 1;
    return scalar[0];
}
"#,
    )
    .expect_err("invalid array operations should fail");

    assert_has_message(&diagnostics, "expected `int`, found `bool`");
    assert_has_message(
        &diagnostics,
        "cannot infer the element type of an empty array",
    );
    assert!(
        diagnostics
            .iter()
            .filter(|diagnostic| diagnostic.message.contains("expected `int`, found `bool`"))
            .count()
            >= 2,
        "expected errors for mixed elements and a boolean index: {diagnostics:?}"
    );
    assert_has_message(
        &diagnostics,
        "cannot mutate array through immutable variable `fixed`",
    );
    assert_has_message(
        &diagnostics,
        "cannot assign an array element through `scalar`",
    );
    assert_has_message(
        &diagnostics,
        "cannot index value of type `int`; expected an array",
    );
}

#[test]
fn accepts_structural_records_and_shared_mutation_through_aliases() {
    let result = analyze_source(
        r#"
int function main() {
    const user = { name: "Ada", age: 36 };
    let alias = user;
    alias.age = 42;
    let same_shape = { age: 1, name: "Grace" };
    let reordered = { age: 0, name: "First" };
    reordered = { name: "Second", age: 2 };
    return user.age + same_shape.age + reordered.age;
}
"#,
    );

    assert_eq!(result, Ok(()));
}

#[test]
fn rejects_unknown_fields_wrong_field_types_duplicates_and_nested_records() {
    let field_diagnostics = analyze_source(
        r#"
int function main() {
    let user = { age: 36 };
    user.missing = 2;
    user.age = true;
    return user.age;
}
"#,
    )
    .expect_err("invalid record field operations should fail");

    assert_has_message(&field_diagnostics, "record has no field `missing`");
    assert_has_message(&field_diagnostics, "expected `int`, found `bool`");

    let literal_diagnostics = analyze_source(
        r#"
int function main() {
    let user = { age: 36, age: 37, child: { age: 1 } };
    let array_field = { values: [1, 2] };
    return 0;
}
"#,
    )
    .expect_err("duplicate fields and nested records should fail");
    assert_has_message(
        &literal_diagnostics,
        "record field `age` is already declared",
    );
    assert_has_message(
        &literal_diagnostics,
        "record fields must have primitive types",
    );
}

#[test]
fn record_assignment_requires_the_same_closed_structural_shape() {
    let diagnostics = analyze_source(
        r#"
int function main() {
    let user = { age: 36 };
    user = { score: 42 };
    return user.age;
}
"#,
    )
    .expect_err("a different closed shape should not be assignable");

    assert_has_message(
        &diagnostics,
        "type mismatch: expected `{age: int}`, found `{score: int}`",
    );
}

#[test]
fn checks_arrow_types_calls_and_live_capture_scopes() {
    let result = analyze_source(
        r#"
int function main() {
    let value = 10;
    let read = () => value;
    value = 12;
    {
        let local = 30;
        read = () => value + local;
    }
    value = 13;
    return read();
}
"#,
    );
    assert_eq!(result, Ok(()));
}

#[test]
fn reports_invalid_arrow_parameters_and_calls() {
    let diagnostics = analyze_source(
        r#"
int function main() {
    let add = (int left, int right) => left + right;
    let duplicate = (int value, int value) => value;
    let not_callable = 3;
    let typed = (int value) => value;
    typed = (float value) => value;
    add(true);
    not_callable();
    return duplicate(1, 2);
}
"#,
    )
    .expect_err("invalid lambda parameters and invocations should fail");

    assert_has_message(&diagnostics, "lambda parameter `value` is already declared");
    assert_has_message(&diagnostics, "expects 2 argument(s), found 1");
    assert_has_message(&diagnostics, "expected `int`, found `bool`");
    assert_has_message(
        &diagnostics,
        "value `not_callable` of type `int` is not callable",
    );
    assert_has_message(
        &diagnostics,
        "type mismatch: expected `(int) -> int`, found `(float) -> float`",
    );
}

#[test]
fn defers_returning_closures_across_function_boundaries() {
    let diagnostics =
        analyze_source("int function main() { let nested = () => () => 1; return 0; }")
            .expect_err("closures cannot cross closure function boundaries yet");
    assert_has_message(
        &diagnostics,
        "an arrow function cannot return another closure in this subset",
    );
}

#[test]
fn checks_class_fields_constructors_and_methods() {
    let result = analyze_source(
        r#"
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
    Counter alias = counter;
    return alias.add(2);
}
"#,
    );
    assert_eq!(result, Ok(()));

    let diagnostics = analyze_source(
        r#"
class Counter {
    int value;
    constructor(string initial) {
        this.value = initial;
    }
    int function read() {
        return this.missing;
    }
}
int function main() { return 0; }
"#,
    )
    .expect_err("invalid constructor field types and unknown fields should fail");
    assert_has_message(&diagnostics, "expected `int`, found `string`");
    assert_has_message(&diagnostics, "class `Counter` has no field `missing`");
}

#[test]
fn checks_the_builtin_print_signature() {
    assert_eq!(
        analyze_source(
            r#"
int function main() {
    print("hello");
    return 0;
}
"#
        ),
        Ok(())
    );

    let diagnostics = analyze_source(
        r#"
int function main() {
    print(42);
    print("one", "two");
    return 0;
}
"#,
    )
    .expect_err("print accepts exactly one string");
    assert_has_message(&diagnostics, "expected `string`, found `int`");
    assert_has_message(&diagnostics, "expects 1 argument(s), found 2");
}

#[test]
fn checks_read_line_signature_and_synchronous_behavior() {
    assert_eq!(
        analyze_source(
            r#"
int function main() {
    try {
        string line = readLine();
        return 0;
    } catch (string error) {
        return 1;
    }
}
"#
        ),
        Ok(())
    );

    let diagnostics = analyze_source(
        r#"
async int function bad() {
    return await readLine("unexpected");
}
int function main() { return 0; }
"#,
    )
    .expect_err("readLine is synchronous and takes no arguments");
    assert_has_message(&diagnostics, "cannot await synchronous function `readLine`");
    assert_has_message(&diagnostics, "expects 0 argument(s), found 1");
}

#[test]
fn checks_array_length_and_mutating_push() {
    assert_eq!(
        analyze_source(
            r#"
int function main() {
    int[] values = [];
    int count = values.push(42);
    bool present = values.includes(42);
    if (present) {
        return values.length + count;
    } else {
        return 0;
    }
}
"#
        ),
        Ok(())
    );

    let diagnostics = analyze_source(
        r#"
int function main() {
    const int[] fixed = [];
    fixed.push(1);
    int[] values = [];
    values.push(true);
    values.includes("not an int");
    values.pop();
    return values.length;
}
"#,
    )
    .expect_err("array push must be mutable and type-correct");
    assert_has_message(
        &diagnostics,
        "cannot mutate array through immutable variable `fixed`",
    );
    assert_has_message(&diagnostics, "expected `int`, found `bool`");
    assert_has_message(&diagnostics, "expected `int`, found `string`");
    assert_has_message(&diagnostics, "array type `int[]` has no method `pop`");
}

fn assert_has_message(diagnostics: &[Diagnostic], message: &str) {
    assert!(
        diagnostics
            .iter()
            .any(|diagnostic| diagnostic.message.contains(message)),
        "expected diagnostic containing `{message}`, got {diagnostics:?}"
    );
    assert!(
        diagnostics
            .iter()
            .filter(|diagnostic| diagnostic.message.contains(message))
            .all(|diagnostic| diagnostic.span.start.line >= 1 && diagnostic.span.start.column >= 1),
        "diagnostic should carry a source location: {diagnostics:?}"
    );
}
