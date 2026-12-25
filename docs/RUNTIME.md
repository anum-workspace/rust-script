# RustScript Runtime

## Goal

Provide only the runtime services needed by a compiled application, keeping the default native runtime small, safe, and modular.

## Runtime Modules

Potential modules:
- Core types and utilities
- Native UI
- Event dispatch
- State management
- Async execution
- Memory and resource management
- Networking
- Filesystem
- Native platform APIs
- Dynamic values
- Compatibility support

These are design candidates, not necessarily implemented modules.

## Implemented Core Operations

The compiler lowers `print(string)` and `readLine()` through the shared, safe `rustscript-runtime::io` implementation. `print` writes one UTF-8 string followed by a newline and returns `void`; output errors propagate as catchable strings. `readLine` uses buffered standard input, strips CRLF/LF endings, and returns a string; EOF and input errors also propagate as catchable strings. The compiler embeds the same runtime source in generated executables, so they do not depend on a separately installed runtime library. Formatting APIs, structured I/O error types, and a linkable RustScript runtime ABI are not implemented yet.

Primitive arrays lower to Rust `Vec` values. Shared `rustscript-runtime::collections` helpers implement read-only `.length`, mutable-local `.push(value)` (returning the new length), and read-only `.includes(value)`. `includes` uses Rust's primitive equality implementation, matching RustScript's primitive `==` behavior. Array copies remain independent values. The compiler embeds these helpers in generated executables rather than linking a separate runtime library.

Async entry points use the shared safe `rustscript-runtime::executor::block_on` helper. It polls on the current thread with a no-op waker, which is sufficient for the currently supported RustScript async call tree. It does not support external wake sources, asynchronous I/O, task spawning, or concurrency.

## Modular Inclusion

A console application should not need to bundle the UI runtime.

A static native UI application should not require a JavaScript VM.

Dynamic compatibility features may require additional runtime modules. The compiler should include required components where practical and report runtime dependencies clearly.

## Memory and Resources

The language should avoid requiring manual memory management in ordinary application code.

Potential implementation strategies:
- Stack allocation
- Static allocation
- Arena allocation
- Reference counting
- Copy-on-write
- Compile-time ownership analysis
- Scoped resource cleanup
- Carefully designed native handles

Choose strategies based on semantics, safety, and measured performance. Do not use unsafe code to bypass unresolved memory-model questions.

## Events

The runtime should define:
- Event dispatch
- Handler lifetime
- UI event propagation
- Cancellation
- Error behavior
- Threading guarantees

## Async

Async operations should compile to a native execution model.

Define:
- Task scheduling
- Await behavior
- Cancellation
- Error propagation
- Blocking boundaries
- Concurrency guarantees

Do not introduce parallel execution if it changes observable behavior.

## Native APIs

Expose platform features through safe, documented interfaces.

Native resource handles should have clear ownership and cleanup behavior. Unsafe platform operations should be isolated behind audited boundaries.

## Compatibility Runtime

A compatibility runtime may support selected dynamic JavaScript behaviors or package features that cannot be compiled statically.

It must remain optional when possible, clearly documented, and isolated from statically compiled code.
