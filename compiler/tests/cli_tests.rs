use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicUsize, Ordering};

static NEXT_TEMP_DIR: AtomicUsize = AtomicUsize::new(0);

struct TestDirectory(PathBuf);

impl TestDirectory {
    fn new() -> Self {
        let id = NEXT_TEMP_DIR.fetch_add(1, Ordering::Relaxed);
        let path =
            std::env::temp_dir().join(format!("rustscript_cli_{}_{}", std::process::id(), id));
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

fn run_cli(arguments: &[&std::ffi::OsStr]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_rustscript"))
        .args(arguments)
        .output()
        .expect("run RustScript CLI")
}

#[test]
fn check_accepts_v0_source_and_rejects_invalid_source_with_location() {
    let directory = TestDirectory::new();
    let valid_path = directory.path().join("valid.rss");
    fs::write(
        &valid_path,
        "int function main() { let answer = 42; return answer; }",
    )
    .expect("write valid source");

    let output = run_cli(&[std::ffi::OsStr::new("check"), valid_path.as_os_str()]);
    assert_eq!(output.status.code(), Some(0));
    assert!(String::from_utf8_lossy(&output.stdout).contains("checked"));

    let invalid_path = directory.path().join("invalid.rss");
    fs::write(&invalid_path, "int function main() { return true; }").expect("write invalid source");
    let output = run_cli(&[std::ffi::OsStr::new("check"), invalid_path.as_os_str()]);
    assert_eq!(output.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("invalid.rss:1:"));
    assert!(stderr.contains("expected `int`, found `bool`"));
}

#[test]
fn requires_rss_source_and_rejects_unimplemented_rsx_modules() {
    let directory = TestDirectory::new();
    let ui_path = directory.path().join("screen.rsx");
    fs::write(&ui_path, "int function main() { return 0; }").expect("write UI source");
    let output = run_cli(&[std::ffi::OsStr::new("check"), ui_path.as_os_str()]);
    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&output.stderr)
        .contains("RustScript source files must use the `.rss` extension"));

    let source_path = directory.path().join("entry.rss");
    fs::write(
        &source_path,
        "import { App } from \"./screen.rsx\";\nint function main() { return 0; }",
    )
    .expect("write source importing UI file");
    let output = run_cli(&[std::ffi::OsStr::new("check"), source_path.as_os_str()]);
    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&output.stderr)
        .contains("module imports must target `.rss` source files"));
}

#[test]
fn build_creates_generated_rust_and_runs_executable() {
    let directory = TestDirectory::new();
    let source_path = directory.path().join("hello.rss");
    fs::write(
        &source_path,
        r#"
int function add(int left, int right) {
    return left + right;
}
int function main() {
    return add(20, 22);
}
"#,
    )
    .expect("write RustScript source");
    let executable_name = if cfg!(windows) { "hello.exe" } else { "hello" };
    let requested_executable = directory.path().join("output").join(executable_name);

    let output = run_cli(&[
        std::ffi::OsStr::new("build"),
        source_path.as_os_str(),
        std::ffi::OsStr::new("--output"),
        requested_executable.as_os_str(),
    ]);
    assert_eq!(
        output.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(String::from_utf8_lossy(&output.stdout).contains("built"));

    let generated_rust = directory
        .path()
        .join(".rustscript")
        .join("hello")
        .join("generated.rs");
    assert!(generated_rust.is_file());
    assert!(requested_executable.is_file());

    let execution = Command::new(&requested_executable)
        .output()
        .expect("run built native executable");
    assert_eq!(execution.status.code(), Some(42));
}

#[test]
fn reports_usage_errors_and_missing_entry_point() {
    let usage = run_cli(&[std::ffi::OsStr::new("unknown")]);
    assert_eq!(usage.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&usage.stderr).contains("Usage:"));

    let directory = TestDirectory::new();
    let source_path = directory.path().join("library.rss");
    fs::write(&source_path, "int function helper() { return 1; }").expect("write library source");
    let build = run_cli(&[std::ffi::OsStr::new("build"), source_path.as_os_str()]);
    assert_eq!(build.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&build.stderr)
        .contains("an executable requires `int function main()`"));
}

#[test]
fn builds_across_modules_with_aliases_and_same_named_functions() {
    let directory = TestDirectory::new();
    let library_path = directory.path().join("math.rss");
    fs::write(
        &library_path,
        r#"
int function increment(int value) { return value + 1; }
export int function add(int left, int right) {
    return increment(left) + increment(right) - 2;
}
export T function identity<T>(T value) { return value; }
"#,
    )
    .expect("write library module");
    let source_path = directory.path().join("main.rss");
    fs::write(
        &source_path,
        r#"
import { add as sum, identity } from "./math.rss";
int function add(int value) { return value; }
int function main() {
    let importedResult = sum(identity(20), identity(21));
    let sum = (int value) => value + 1;
    return add(importedResult) + sum(0);
}
"#,
    )
    .expect("write entry module");
    let executable_name = if cfg!(windows) {
        "modules.exe"
    } else {
        "modules"
    };
    let executable_path = directory.path().join(executable_name);

    let output = run_cli(&[
        std::ffi::OsStr::new("build"),
        source_path.as_os_str(),
        std::ffi::OsStr::new("--output"),
        executable_path.as_os_str(),
    ]);
    assert_eq!(
        output.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let execution = Command::new(&executable_path)
        .output()
        .expect("run executable with imported function");
    assert_eq!(execution.status.code(), Some(42));
}

#[test]
fn catches_throws_from_imported_functions() {
    let directory = TestDirectory::new();
    let library_path = directory.path().join("errors.rss");
    fs::write(
        &library_path,
        "export void function fail() { throw \"module failure\"; }",
    )
    .expect("write error module");
    let source_path = directory.path().join("main.rss");
    fs::write(
        &source_path,
        r#"
import { fail } from "./errors.rss";
int function main() {
    try {
        fail();
        return 1;
    } catch (string message) {
        if (message == "module failure") {
            return 42;
        } else {
            return 0;
        }
    }
}
"#,
    )
    .expect("write entry module");
    let executable_path = directory.path().join(if cfg!(windows) {
        "imported_error.exe"
    } else {
        "imported_error"
    });

    let output = run_cli(&[
        std::ffi::OsStr::new("build"),
        source_path.as_os_str(),
        std::ffi::OsStr::new("--output"),
        executable_path.as_os_str(),
    ]);
    assert_eq!(
        output.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let execution = Command::new(&executable_path)
        .output()
        .expect("run executable with imported throw");
    assert_eq!(execution.status.code(), Some(42));
}

#[test]
fn awaits_async_functions_imported_from_modules() {
    let directory = TestDirectory::new();
    let library_path = directory.path().join("async_math.rss");
    fs::write(
        &library_path,
        "export async int function addOne(int value) { return value + 1; }",
    )
    .expect("write async library module");
    let source_path = directory.path().join("main.rss");
    fs::write(
        &source_path,
        r#"
import { addOne as increment } from "./async_math.rss";
async int function main() {
    return await increment(41);
}
"#,
    )
    .expect("write async entry module");
    let executable_path = directory.path().join(if cfg!(windows) {
        "async_import.exe"
    } else {
        "async_import"
    });

    let output = run_cli(&[
        std::ffi::OsStr::new("build"),
        source_path.as_os_str(),
        std::ffi::OsStr::new("--output"),
        executable_path.as_os_str(),
    ]);
    assert_eq!(
        output.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let execution = Command::new(&executable_path)
        .output()
        .expect("run executable with imported async function");
    assert_eq!(execution.status.code(), Some(42));
}

#[test]
fn reports_private_exports_missing_modules_and_dependency_cycles() {
    let directory = TestDirectory::new();
    let library_path = directory.path().join("private.rss");
    fs::write(&library_path, "int function hidden() { return 1; }").expect("write private module");
    let source_path = directory.path().join("private_main.rss");
    fs::write(
        &source_path,
        "import { hidden } from \"./private.rss\";\nint function main() { return hidden(); }",
    )
    .expect("write importing source");
    let output = run_cli(&[std::ffi::OsStr::new("check"), source_path.as_os_str()]);
    assert_eq!(output.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("does not export function `hidden`"));
    assert!(stderr.contains("private_main.rss:1:"));

    let missing_path = directory.path().join("missing_main.rss");
    fs::write(
        &missing_path,
        "import { absent } from \"./absent.rss\";\nint function main() { return 0; }",
    )
    .expect("write source with missing module");
    let output = run_cli(&[std::ffi::OsStr::new("check"), missing_path.as_os_str()]);
    assert_eq!(output.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("failed to resolve module"));
    assert!(stderr.contains("missing_main.rss:1:"));

    let entry_path = directory.path().join("cycle_main.rss");
    let other_path = directory.path().join("cycle_other.rss");
    fs::write(
        &entry_path,
        "import { link } from \"./cycle_other.rss\";\nint function main() { return 0; }",
    )
    .expect("write cycle entry");
    fs::write(
        &other_path,
        "import { main } from \"./cycle_main.rss\";\nint function link() { return 0; }",
    )
    .expect("write cycle dependency");
    let output = run_cli(&[std::ffi::OsStr::new("check"), entry_path.as_os_str()]);
    assert_eq!(output.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("module dependency cycle detected"));
    assert!(stderr.contains("cycle_other.rss:1:"));
}

#[test]
fn attributes_dependency_diagnostics_and_requires_entry_main_in_root_module() {
    let directory = TestDirectory::new();
    let dependency_path = directory.path().join("dependency.rss");
    fs::write(
        &dependency_path,
        "export int function value() { return true; }",
    )
    .expect("write dependency with semantic error");
    let source_path = directory.path().join("entry.rss");
    fs::write(
        &source_path,
        "import { value } from \"./dependency.rss\";\nint function main() { return value(); }",
    )
    .expect("write entry module");
    let output = run_cli(&[std::ffi::OsStr::new("check"), source_path.as_os_str()]);
    assert_eq!(output.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("dependency.rss:1:"));
    assert!(stderr.contains("expected `int`, found `bool`"));

    fs::write(&dependency_path, "export int function main() { return 0; }")
        .expect("write dependency main function");
    fs::write(&source_path, "import { main } from \"./dependency.rss\";")
        .expect("write entry without its own main");
    let output = run_cli(&[std::ffi::OsStr::new("build"), source_path.as_os_str()]);
    assert_eq!(output.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("entry.rss:1:1"));
    assert!(stderr.contains("an executable requires `int function main()`"));
}
