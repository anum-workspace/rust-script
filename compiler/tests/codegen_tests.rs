use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};

use rustscript_compiler::codegen::{compile_to_executable, generate, CodegenError};
use rustscript_compiler::lexer::lex;
use rustscript_compiler::parser::parse;

static NEXT_TEMP_DIR: AtomicUsize = AtomicUsize::new(0);

struct TestDirectory(PathBuf);

impl TestDirectory {
    fn new() -> Self {
        let id = NEXT_TEMP_DIR.fetch_add(1, Ordering::Relaxed);
        let path =
            std::env::temp_dir().join(format!("rustscript_codegen_{}_{}", std::process::id(), id));
        fs::create_dir(&path).expect("create isolated test directory");
        Self(path)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TestDirectory {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).expect("remove isolated test directory");
    }
}

#[test]
fn generates_and_runs_native_program_with_calls_strings_and_exit_code() {
    let tokens = lex(r#"
string function combine(string left, string right) {
    return left + right;
}

int function add(int left, int right) {
    return left + right;
}

int function main() {
    let text = combine("rust", "script");
    const copy = text;
    return add(40, 2);
}
"#)
    .expect("source should lex");
    let program = parse(&tokens).expect("source should parse");
    let generated = generate(&program).expect("program should generate");
    assert!(generated.contains("checked_add"));
    assert!(generated.contains("format!(\"{}{}\""));
    assert!(generated.contains("std::process::exit"));

    let directory = TestDirectory::new();
    let source_path = directory.path().join("generated.rs");
    let executable_path = directory.path().join(if cfg!(windows) {
        "program.exe"
    } else {
        "program"
    });
    compile_to_executable(&program, &source_path, &executable_path)
        .expect("generated Rust should compile");

    let output = Command::new(&executable_path)
        .output()
        .expect("run generated native executable");
    assert_eq!(output.status.code(), Some(42));
}

#[test]
fn monomorphizes_inferred_generic_functions_for_native_code() {
    let tokens = lex(r#"
T function identity<T>(T value) { return value; }

T function select<T, U>(bool choose, int[] ignoredValues, T value, U ignored) {
    if (choose) {
        return value;
    } else {
        return identity(value);
    }
}

int function main() {
    int number = select(true, [], 20, "unused");
    string label = identity("rustscript");
    int[] values = identity([20, 22]);
    return number + values[1];
}
"#)
    .expect("source should lex");
    let program = parse(&tokens).expect("source should parse");
    let generated = generate(&program).expect("generic program should generate");
    assert!(generated.contains("Clone + 'static"));

    let directory = TestDirectory::new();
    let source_path = directory.path().join("generated.rs");
    let executable_path = directory.path().join(if cfg!(windows) {
        "generic.exe"
    } else {
        "generic"
    });
    compile_to_executable(&program, &source_path, &executable_path)
        .expect("generic Rust output should compile");

    let output = Command::new(&executable_path)
        .output()
        .expect("run generic native executable");
    assert_eq!(output.status.code(), Some(42));
}

#[test]
fn runs_awaited_native_async_functions_from_async_main() {
    let tokens = lex(r#"
async int function addOne(int value) {
    return value + 1;
}

async int function main() {
    int value = await addOne(20);
    return await addOne(value) + 20;
}
"#)
    .expect("source should lex");
    let program = parse(&tokens).expect("source should parse");
    let generated = generate(&program).expect("async program should generate");
    assert!(generated.contains("async fn"));
    assert!(generated.contains("pub fn block_on"));
    assert!(generated.contains("__rs_runtime::block_on"));

    let directory = TestDirectory::new();
    let source_path = directory.path().join("async.rs");
    let executable_path = directory
        .path()
        .join(if cfg!(windows) { "async.exe" } else { "async" });
    compile_to_executable(&program, &source_path, &executable_path)
        .expect("async Rust output should compile");

    let output = Command::new(&executable_path)
        .output()
        .expect("run generated async executable");
    assert_eq!(output.status.code(), Some(42));
}

#[test]
fn awaited_async_throws_are_caught_by_try_catch() {
    let tokens = lex(r#"
async void function fail() {
    throw "async failure";
}

async int function main() {
    try {
        await fail();
        return 1;
    } catch (string message) {
        if (message == "async failure") {
            return 42;
        } else {
            return 0;
        }
    }
}
"#)
    .expect("source should lex");
    let program = parse(&tokens).expect("source should parse");
    let directory = TestDirectory::new();
    let source_path = directory.path().join("async_error.rs");
    let executable_path = directory.path().join(if cfg!(windows) {
        "async_error.exe"
    } else {
        "async_error"
    });
    compile_to_executable(&program, &source_path, &executable_path)
        .expect("async error program should compile");

    let output = Command::new(&executable_path)
        .output()
        .expect("run generated async error executable");
    assert_eq!(output.status.code(), Some(42));

    let uncaught_tokens =
        lex("async int function main() { throw \"async uncaught\"; }").expect("source should lex");
    let uncaught_program = parse(&uncaught_tokens).expect("source should parse");
    let uncaught_source_path = directory.path().join("async_uncaught.rs");
    let uncaught_executable_path = directory.path().join(if cfg!(windows) {
        "async_uncaught.exe"
    } else {
        "async_uncaught"
    });
    compile_to_executable(
        &uncaught_program,
        &uncaught_source_path,
        &uncaught_executable_path,
    )
    .expect("uncaught async throw program should compile");
    let output = Command::new(&uncaught_executable_path)
        .output()
        .expect("run uncaught async executable");
    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&output.stderr)
        .contains("RustScript uncaught error: async uncaught"));
}

#[test]
fn rejects_invalid_programs_before_writing_generated_source() {
    let tokens = lex("int function main() { return true; }").expect("source should lex");
    let program = parse(&tokens).expect("source should parse");
    let directory = TestDirectory::new();
    let source_path = directory.path().join("generated.rs");
    let executable_path = directory.path().join("program");

    let error = compile_to_executable(&program, &source_path, &executable_path)
        .expect_err("type-invalid program should be rejected");
    assert!(matches!(error, CodegenError::Diagnostics(_)));
    assert!(!source_path.exists());
}

#[test]
fn generated_integer_overflow_is_a_runtime_error() {
    let tokens =
        lex("int function main() { return 9223372036854775807 + 1; }").expect("source should lex");
    let program = parse(&tokens).expect("source should parse");
    let directory = TestDirectory::new();
    let source_path = directory.path().join("generated.rs");
    let executable_path = directory.path().join(if cfg!(windows) {
        "program.exe"
    } else {
        "program"
    });
    compile_to_executable(&program, &source_path, &executable_path)
        .expect("generated Rust should compile");

    let output = Command::new(&executable_path)
        .output()
        .expect("run generated native executable");
    assert!(!output.status.success());
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("RustScript integer overflow"),
        "overflow should report a RustScript runtime error"
    );
}

#[test]
fn generates_and_runs_if_else_and_while_control_flow() {
    let tokens = lex(r#"
int function select(int value) {
    if (value > 0) {
        return 7;
    } else {
        return 8;
    }
}

int function main() {
    let count = 0;
    while (count < 3) {
        count = count + 1;
    }
    return select(count);
}
"#)
    .expect("source should lex");
    let program = parse(&tokens).expect("source should parse");
    let directory = TestDirectory::new();
    let source_path = directory.path().join("generated.rs");
    let executable_path = directory.path().join(if cfg!(windows) {
        "program.exe"
    } else {
        "program"
    });
    compile_to_executable(&program, &source_path, &executable_path)
        .expect("control flow code should compile");

    let output = Command::new(&executable_path)
        .output()
        .expect("run generated native executable");
    assert_eq!(output.status.code(), Some(7));
}

#[test]
fn generates_and_runs_typed_arrays_with_indexed_mutation() {
    let tokens = lex(r#"
int[] function create() {
    return [1, 2, 3];
}

void function consume(int[] values) {}

int function main() {
    let values = create();
    values[0] = values[0] + values[1];
    let copy = values;
    copy[0] = 9;
    int[] empty = [];
    consume(empty);
    return values[0];
}
"#)
    .expect("source should lex");
    let program = parse(&tokens).expect("source should parse");
    let directory = TestDirectory::new();
    let source_path = directory.path().join("generated.rs");
    let executable_path = directory.path().join(if cfg!(windows) {
        "program.exe"
    } else {
        "program"
    });
    compile_to_executable(&program, &source_path, &executable_path)
        .expect("array program should compile");

    let output = Command::new(&executable_path)
        .output()
        .expect("run generated native executable");
    assert_eq!(output.status.code(), Some(3));
}

#[test]
fn generated_array_index_errors_are_runtime_errors() {
    let cases = [
        (
            "int function main() { let values = [1]; return values[-1]; }",
            "array index must be non-negative",
        ),
        (
            "int function main() { let values = [1]; return values[1]; }",
            "array index out of bounds",
        ),
    ];

    for (index, (source, expected_message)) in cases.into_iter().enumerate() {
        let tokens = lex(source).expect("source should lex");
        let program = parse(&tokens).expect("source should parse");
        let directory = TestDirectory::new();
        let source_path = directory.path().join("generated.rs");
        let executable_path = directory.path().join(if cfg!(windows) {
            format!("program_{index}.exe")
        } else {
            format!("program_{index}")
        });
        compile_to_executable(&program, &source_path, &executable_path)
            .expect("array index program should compile");

        let output = Command::new(&executable_path)
            .output()
            .expect("run generated native executable");
        assert!(!output.status.success());
        assert!(
            String::from_utf8_lossy(&output.stderr).contains(expected_message),
            "expected runtime error `{expected_message}`"
        );
    }
}

#[test]
fn generated_records_share_mutations_across_aliases() {
    let tokens = lex(r#"
int function main() {
    const user = { name: "Ada", age: 1 };
    let alias = user;
    alias.age = alias.age + 39;
    const other = { age: 2, name: "Grace" };
    return user.age + other.age;
}
"#)
    .expect("source should lex");
    let program = parse(&tokens).expect("source should parse");
    let generated = generate(&program).expect("record program should generate");
    assert!(generated.contains("Rc<RefCell<__RsRecord0>>"));
    assert!(generated.contains("borrow_mut()"));

    let directory = TestDirectory::new();
    let source_path = directory.path().join("generated.rs");
    let executable_path = directory.path().join(if cfg!(windows) {
        "program.exe"
    } else {
        "program"
    });
    compile_to_executable(&program, &source_path, &executable_path)
        .expect("record program should compile");

    let output = Command::new(&executable_path)
        .output()
        .expect("run generated native executable");
    assert_eq!(output.status.code(), Some(42));
}

#[test]
fn generated_closures_observe_live_captures_after_block_exit() {
    let tokens = lex(r#"
int function main() {
    let add = (int left, int right) => left + right;
    let numbers = [1];
    numbers[0] = numbers[0] + 1;
    const state = { count: numbers[0] };
    state.count = state.count + 1;
    let value = 10;
    let read = () => add(value, 0);
    value = value + 1;
    {
        let local = 30;
        read = () => add(value, local);
    }
    value = value + 1;
    return read() + state.count;
}
"#)
    .expect("source should lex");
    let program = parse(&tokens).expect("source should parse");
    let generated = generate(&program).expect("closure program should generate");
    assert!(generated.contains("Rc<dyn Fn() -> Result<i64, String>>"));
    assert!(generated.contains("borrow_mut()"));

    let directory = TestDirectory::new();
    let source_path = directory.path().join("generated.rs");
    let executable_path = directory.path().join(if cfg!(windows) {
        "program.exe"
    } else {
        "program"
    });
    compile_to_executable(&program, &source_path, &executable_path)
        .expect("closure program should compile");

    let output = Command::new(&executable_path)
        .output()
        .expect("run generated native executable");
    assert_eq!(output.status.code(), Some(45));
}

#[test]
fn catches_thrown_strings_across_function_calls_and_reports_uncaught_errors() {
    let tokens = lex(r#"
string function fail() {
    throw "failure";
}

void function forward() {
    fail();
}

int function main() {
    let invoke = () => forward();
    try {
        invoke();
        return 1;
    } catch (string message) {
        let matches = () => message == "failure";
        if (matches()) {
            return 42;
        } else {
            return 0;
        }
    }
}
"#)
    .expect("source should lex");
    let program = parse(&tokens).expect("source should parse");
    let directory = TestDirectory::new();
    let source_path = directory.path().join("generated.rs");
    let executable_path = directory.path().join(if cfg!(windows) {
        "caught.exe"
    } else {
        "caught"
    });
    compile_to_executable(&program, &source_path, &executable_path)
        .expect("try/catch program should compile");

    let output = Command::new(&executable_path)
        .output()
        .expect("run generated native executable");
    assert_eq!(output.status.code(), Some(42));

    let uncaught_tokens =
        lex("int function main() { throw \"uncaught\"; }").expect("source should lex");
    let uncaught_program = parse(&uncaught_tokens).expect("source should parse");
    let uncaught_source_path = directory.path().join("uncaught.rs");
    let uncaught_executable_path = directory.path().join(if cfg!(windows) {
        "uncaught.exe"
    } else {
        "uncaught"
    });
    compile_to_executable(
        &uncaught_program,
        &uncaught_source_path,
        &uncaught_executable_path,
    )
    .expect("uncaught-throw program should compile");
    let output = Command::new(&uncaught_executable_path)
        .output()
        .expect("run uncaught-throw executable");
    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&output.stderr).contains("RustScript uncaught error: uncaught"));
}

#[test]
fn requires_the_documented_main_entry_point() {
    let tokens = lex("int function helper() { return 1; }").expect("source should lex");
    let program = parse(&tokens).expect("source should parse");

    let diagnostics = generate(&program).expect_err("executable requires main");
    assert!(diagnostics.iter().any(|diagnostic| diagnostic
        .message
        .contains("requires `int function main()`")));
}

#[test]
fn generates_and_runs_classes_with_shared_instances_and_mutating_methods() {
    let tokens = lex(r#"
class Counter {
    int value;
    string label;
    constructor(int initial, string text) {
        this.label = text;
        this.value = initial;
    }
    int function add(int amount) {
        this.value = this.value + amount;
        return this.value;
    }
    string function getLabel() {
        return this.label;
    }
}

int function main() {
    Counter original = new Counter(40, "shared");
    Counter alias = original;
    string label = alias.getLabel();
    int changed = alias.add(2);
    if (original.value == 42 && label == "shared") {
        return changed;
    } else {
        return 0;
    }
}
"#)
    .expect("source should lex");
    let program = parse(&tokens).expect("source should parse");
    let generated = generate(&program).expect("class program should generate");
    assert!(generated.contains("Rc<RefCell<"));

    let directory = TestDirectory::new();
    let source_path = directory.path().join("classes.rs");
    let executable_path = directory.path().join(if cfg!(windows) {
        "classes.exe"
    } else {
        "classes"
    });
    compile_to_executable(&program, &source_path, &executable_path)
        .expect("class Rust output should compile");

    let output = Command::new(&executable_path)
        .output()
        .expect("run generated class executable");
    assert_eq!(output.status.code(), Some(42));
}

#[test]
fn builtin_print_writes_a_utf8_line_to_standard_output() {
    let tokens = lex(r#"
int function main() {
    print("Hello, RustScript!");
    return 0;
}
"#)
    .expect("source should lex");
    let program = parse(&tokens).expect("source should parse");

    let directory = TestDirectory::new();
    let source_path = directory.path().join("print.rs");
    let executable_path = directory
        .path()
        .join(if cfg!(windows) { "print.exe" } else { "print" });
    compile_to_executable(&program, &source_path, &executable_path)
        .expect("program using print should compile");

    let output = Command::new(&executable_path)
        .output()
        .expect("run generated print executable");
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(output.stdout, b"Hello, RustScript!\n");
}

#[test]
fn read_line_handles_utf8_input_and_catches_end_of_input() {
    let tokens = lex(r#"
int function main() {
    string empty = readLine();
    string crlf = readLine();
    string finalLine = readLine();
    print(empty);
    print(crlf);
    print(finalLine);
    return 0;
}
"#)
    .expect("source should lex");
    let program = parse(&tokens).expect("source should parse");
    let directory = TestDirectory::new();
    let source_path = directory.path().join("read_line.rs");
    let executable_path = directory.path().join(if cfg!(windows) {
        "read_line.exe"
    } else {
        "read_line"
    });
    compile_to_executable(&program, &source_path, &executable_path)
        .expect("program using readLine should compile");

    let mut child = Command::new(&executable_path)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("start readLine executable");
    child
        .stdin
        .take()
        .expect("child stdin should be piped")
        .write_all("\r\nRustScript\r\nfinal line".as_bytes())
        .expect("write input line");
    let output = child
        .wait_with_output()
        .expect("wait for readLine executable");
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(output.stdout, b"\nRustScript\nfinal line\n");

    let eof_tokens = lex(r#"
int function main() {
    try {
        readLine();
        return 1;
    } catch (string error) {
        if (error == "end of input") {
            return 42;
        } else {
            return 0;
        }
    }
}
"#)
    .expect("EOF program should lex");
    let eof_program = parse(&eof_tokens).expect("EOF program should parse");
    let eof_source_path = directory.path().join("read_line_eof.rs");
    let eof_executable_path = directory.path().join(if cfg!(windows) {
        "read_line_eof.exe"
    } else {
        "read_line_eof"
    });
    compile_to_executable(&eof_program, &eof_source_path, &eof_executable_path)
        .expect("EOF handling program should compile");
    let output = Command::new(&eof_executable_path)
        .stdin(Stdio::null())
        .output()
        .expect("run EOF handling executable");
    assert_eq!(output.status.code(), Some(42));
}

#[test]
fn arrays_support_length_and_push_including_from_a_live_closure() {
    let tokens = lex(r#"
int function main() {
    int[] values = [];
    let append = (int value) => values.push(value);
    int firstLength = append(40);
    int secondLength = append(2);
    bool contains = values.includes(2);
    if (contains && values.length == secondLength && firstLength == 1) {
        return values[0] + values[1];
    } else {
        return 0;
    }
}
"#)
    .expect("source should lex");
    let program = parse(&tokens).expect("source should parse");

    let directory = TestDirectory::new();
    let source_path = directory.path().join("arrays.rs");
    let executable_path = directory.path().join(if cfg!(windows) {
        "arrays.exe"
    } else {
        "arrays"
    });
    compile_to_executable(&program, &source_path, &executable_path)
        .expect("array collection operations should compile");

    let output = Command::new(&executable_path)
        .output()
        .expect("run generated array executable");
    assert_eq!(output.status.code(), Some(42));
}
