#![forbid(unsafe_code)]

//! Runtime support for RustScript programs.

pub mod collections;
pub mod executor;
pub mod io;

/// Runtime source embedded into generated executables that use runtime helpers.
pub const GENERATED_RUNTIME_SOURCE: &str = concat!(
    include_str!("io.rs"),
    "\n",
    include_str!("collections.rs"),
    "\n",
    include_str!("executor.rs")
);
