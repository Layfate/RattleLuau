# RattleLuau implementation plan

**Goal:** compile whole Roblox scripts from Rattle's Rust dialect to readable Luau.
**Spec:** `docs/superpowers/specs/2026-12-22-rattleluau-design.md`
**Execution:** native, in one session. The author approved building straight from the design.

## Global constraints
- No dependencies in the compiler. Rust 2024, no unsafe code.
- Same answer as Rust, or an error.
- Every feature lands with a program in `tests/run`, `tests/fail` or `tests/roblox`.

## Review focus
1. Evaluation order when an operand needs statements: earlier operands keep their value.
2. A `Copy` struct that is changed after being copied: the original doesn't change.
3. `Vec<Option<T>>` with `None` inside: length, iteration and `get` stay right.
4. `-0` from integer arithmetic: never printed.
5. A `move` closure that captures a `mut` number: it has its own copy.

## Tasks
- [x] 1. `span.rs`, `lexer.rs`, `ast.rs`, `parser.rs`: `parse(file, src) -> Result<ast::File, Diag>`; contracts in `.rt` skipped.
- [x] 2. `items.rs`, `derive.rs`: modules, `use`, definitions, derives written as Rust text.
- [x] 3. `types.rs`, `infer.rs`, `check.rs`: typed bodies (`hir.rs`), method lookup, coercions, exhaustiveness.
- [x] 4. `lib/std.rs`, `lib/rt.luau`, `emit.rs`: monomorphize and print.
- [x] 5. `tests/run` differential harness: the five review-focus programs first.
- [x] 6. `tools/apigen.mjs`, `lib/roblox.rs`: the API as a crate; `tests/roblox`.
- [x] 7. `project.rs`, `main.rs`: `new`, `build`, `check` (with `cargo check`), `watch`.
- [x] 8. README, language reference, CI, example game.
