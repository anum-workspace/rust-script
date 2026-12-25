#![forbid(unsafe_code)]

fn main() {
    std::process::exit(rustscript_compiler::cli::run(std::env::args_os().skip(1)));
}
