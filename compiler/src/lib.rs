#![forbid(unsafe_code)]

//! RustScript compiler implementation.

pub mod ast;
pub mod cli;
pub mod codegen;
pub mod diagnostics;
pub mod lexer;
pub mod module_resolver;
pub mod parser;
pub mod semantic;
pub mod type_inference;
pub mod types;
