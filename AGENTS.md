# RustScript Agent Instructions

These instructions apply to all work in this repository.

## Before Working

- Read `README.md` and relevant documents under `docs/`.
- Read `COPILOT.md` for the project vision and engineering principles.
- Inspect the existing implementation before proposing or making structural changes.
- Treat the current code as authoritative for what is implemented; documents describe goals, not proof of completion.

## Core Constraints

- RustScript is a language and native compilation platform, not merely a JavaScript-to-Rust text converter.
- Native execution is the default goal.
- Do not make a browser engine, WebView, Node.js, V8, or JavaScript VM mandatory for ordinary native applications.
- Preserve source semantics. Never silently rewrite behavior to make compilation easier.
- Distinguish syntax compatibility from semantic, browser API, and package compatibility.
- Prefer static analysis and compile-time work when safe.
- Keep dynamic behavior explicit and isolated.
- Do not require application developers to write Rust for ordinary RustScript features.
- Avoid unsafe Rust unless necessary, justified, isolated, and documented.

## Implementation Rules

- Work in small increments.
- Keep compiler stages and runtime modules modular.
- Prefer mature libraries over unnecessary reinvention.
- Add tests for new behavior and regression tests for bugs.
- Run relevant tests, formatting, and lint checks when available.
- Do not claim checks passed unless they were actually run.
- Keep generated code separate from user source.
- Update documentation and compatibility notes when behavior changes.
- Clearly identify unfinished features and limitations.
- Avoid adding dependencies without a concrete reason.

## Task Completion Report

When finishing a task, summarize:
- What changed
- Important design decisions
- Files created or modified
- Tests and checks executed
- Actual results
- Known limitations or follow-up work

For major architectural questions, present the options and tradeoffs before committing to a direction.
