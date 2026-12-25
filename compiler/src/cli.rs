use std::ffi::OsString;
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

use crate::codegen::{self, CodegenError};
use crate::diagnostics::Diagnostic;
use crate::module_resolver::{self, ModuleDiagnostic, ResolvedModules};
use crate::semantic;

const HELP: &str = "\
RustScript compiler

Usage:
  rustscript check <source>
  rustscript build <source> [--output <executable>]
  rustscript --help

Commands:
  check    Resolve, parse, and type-check a source module graph
  build    Compile a source module graph to a native executable

By default, build writes generated Rust and the executable under
<source-directory>/.rustscript/<source-name>/.
";

#[derive(Debug)]
struct CliError {
    message: String,
    exit_code: i32,
}

impl CliError {
    fn usage(message: impl Into<String>) -> Self {
        Self {
            message: format!("error: {}\n\n{HELP}", message.into()),
            exit_code: 2,
        }
    }

    fn failure(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            exit_code: 1,
        }
    }
}

impl fmt::Display for CliError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.message)
    }
}

/// Run the RustScript command-line interface with arguments excluding argv[0].
pub fn run(arguments: impl IntoIterator<Item = OsString>) -> i32 {
    match run_command(arguments) {
        Ok(()) => 0,
        Err(error) => {
            eprintln!("{error}");
            error.exit_code
        }
    }
}

fn run_command(arguments: impl IntoIterator<Item = OsString>) -> Result<(), CliError> {
    let arguments: Vec<_> = arguments.into_iter().collect();
    let Some(command) = arguments.first().and_then(|value| value.to_str()) else {
        if arguments.is_empty() {
            println!("{HELP}");
            return Ok(());
        }
        return Err(CliError::usage("command must be valid UTF-8"));
    };

    match command {
        "--help" | "-h" => {
            if arguments.len() != 1 {
                return Err(CliError::usage("help does not accept additional arguments"));
            }
            println!("{HELP}");
            Ok(())
        }
        "check" => check_command(&arguments[1..]),
        "build" => build_command(&arguments[1..]),
        _ => Err(CliError::usage(format!("unknown command `{command}`"))),
    }
}

fn check_command(arguments: &[OsString]) -> Result<(), CliError> {
    if arguments.len() != 1 {
        return Err(CliError::usage("check expects exactly one source path"));
    }

    let source_path = PathBuf::from(&arguments[0]);
    let modules = resolve_modules(&source_path)?;
    semantic::analyze(&modules.program).map_err(|diagnostics| {
        CliError::failure(render_module_graph_diagnostics(
            &source_path,
            &modules,
            diagnostics,
        ))
    })?;
    println!("checked {}", source_path.display());
    Ok(())
}

fn build_command(arguments: &[OsString]) -> Result<(), CliError> {
    let Some(source_arg) = arguments.first() else {
        return Err(CliError::usage("build expects a source path"));
    };
    let source_path = PathBuf::from(source_arg);
    let mut output_path = None;
    let mut index = 1;
    while index < arguments.len() {
        let option = arguments[index]
            .to_str()
            .ok_or_else(|| CliError::usage("build option must be valid UTF-8"))?;
        if option != "--output" && option != "-o" {
            return Err(CliError::usage(format!("unknown build option `{option}`")));
        }
        if output_path.is_some() {
            return Err(CliError::usage("build accepts only one output path"));
        }
        index += 1;
        let Some(value) = arguments.get(index) else {
            return Err(CliError::usage(format!("{option} requires a path")));
        };
        output_path = Some(PathBuf::from(value));
        index += 1;
    }

    let modules = resolve_modules(&source_path)?;
    semantic::analyze(&modules.program).map_err(|diagnostics| {
        CliError::failure(render_module_graph_diagnostics(
            &source_path,
            &modules,
            diagnostics,
        ))
    })?;
    if !modules
        .program
        .functions
        .iter()
        .any(|function| function.symbol == "main")
    {
        return Err(CliError::failure(format!(
            "{}:1:1: error: an executable requires `int function main()`",
            source_path.display()
        )));
    }
    let (generated_rust_path, executable_path) = build_paths(&source_path, output_path.as_deref())?;
    create_parent_directory(&generated_rust_path)?;
    create_parent_directory(&executable_path)?;
    if same_path(&generated_rust_path, &executable_path)? {
        return Err(CliError::failure(
            "generated Rust source and executable output paths must be different",
        ));
    }

    codegen::compile_to_executable(&modules.program, &generated_rust_path, &executable_path)
        .map_err(|error| codegen_error(&source_path, &modules, error))?;
    println!("built {}", executable_path.display());
    Ok(())
}

fn resolve_modules(source_path: &Path) -> Result<ResolvedModules, CliError> {
    module_resolver::resolve(source_path)
        .map_err(|diagnostics| CliError::failure(render_module_diagnostics(diagnostics)))
}

fn build_paths(
    source_path: &Path,
    requested_output_path: Option<&Path>,
) -> Result<(PathBuf, PathBuf), CliError> {
    let source_directory = source_path.parent().unwrap_or_else(|| Path::new("."));
    let source_name = source_path
        .file_stem()
        .filter(|name| !name.is_empty())
        .ok_or_else(|| {
            CliError::failure(format!(
                "source path `{}` has no file name",
                source_path.display()
            ))
        })?;
    let build_directory = source_directory.join(".rustscript").join(source_name);
    let generated_rust_path = build_directory.join("generated.rs");
    let executable_path = match requested_output_path {
        Some(path) => path.to_path_buf(),
        None => {
            let mut executable_name = PathBuf::from(source_name);
            if cfg!(windows) {
                executable_name.set_extension("exe");
            }
            build_directory.join(executable_name)
        }
    };
    Ok((generated_rust_path, executable_path))
}

fn create_parent_directory(path: &Path) -> Result<(), CliError> {
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(parent).map_err(|error| {
        CliError::failure(format!(
            "failed to create output directory `{}`: {error}",
            parent.display()
        ))
    })
}

fn same_path(left: &Path, right: &Path) -> Result<bool, CliError> {
    let left_parent = left.parent().unwrap_or_else(|| Path::new("."));
    let right_parent = right.parent().unwrap_or_else(|| Path::new("."));
    let left_parent = fs::canonicalize(left_parent).map_err(|error| {
        CliError::failure(format!(
            "failed to resolve output directory `{}`: {error}",
            left_parent.display()
        ))
    })?;
    let right_parent = fs::canonicalize(right_parent).map_err(|error| {
        CliError::failure(format!(
            "failed to resolve output directory `{}`: {error}",
            right_parent.display()
        ))
    })?;
    Ok(left_parent.join(left.file_name().unwrap_or_default())
        == right_parent.join(right.file_name().unwrap_or_default()))
}

fn render_module_diagnostics(diagnostics: Vec<ModuleDiagnostic>) -> String {
    diagnostics
        .iter()
        .map(|entry| {
            format!(
                "{}:{}:{}: error: {}",
                entry.path.display(),
                entry.diagnostic.span.start.line,
                entry.diagnostic.span.start.column,
                entry.diagnostic.message
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn render_module_graph_diagnostics(
    entry_path: &Path,
    modules: &ResolvedModules,
    diagnostics: Vec<Diagnostic>,
) -> String {
    diagnostics
        .iter()
        .map(|diagnostic| {
            let source_path = modules
                .path_for_offset(diagnostic.span.start.offset)
                .unwrap_or(entry_path);
            format!(
                "{}:{}:{}: error: {}",
                source_path.display(),
                diagnostic.span.start.line,
                diagnostic.span.start.column,
                diagnostic.message
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn codegen_error(source_path: &Path, modules: &ResolvedModules, error: CodegenError) -> CliError {
    match error {
        CodegenError::Diagnostics(diagnostics) => CliError::failure(
            render_module_graph_diagnostics(source_path, modules, diagnostics),
        ),
        other => CliError::failure(other.to_string()),
    }
}
