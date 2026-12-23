# Contributing

Thanks for helping. The most useful contributions right now:

1. **Wrong answers.** A program that compiles, and does something else than it does in Rust. The smallest one that shows it is the best report.
2. **Reports from Roblox Studio.** The tests play games in a stand-in for Roblox, which doesn't know everything that the engine does.
3. **Missing parts of the standard library.** Most are a few lines of Rust in `lib/std.rs`.

## Checking a change

The tests need `luau` and `luau-analyze`, side by side, from [Luau's releases](https://github.com/luau-lang/luau/releases).

```sh
cargo fmt
cargo clippy --all-targets -- -D warnings
LUAU=path/to/luau cargo test
```

In PowerShell, set it first: `$env:LUAU = "C:\path\to\luau.exe"`.

| To | Do |
|---|---|
| Run some of the programs in `tests/run` | `ONLY=lists cargo test --test run` |
| Write down what `tests/fail` and `tests/roblox` give, instead of comparing it | `BLESS=1 cargo test`, then read the diff |

Add a test for every change: a program in `tests/run` for something that should work, a case in `tests/fail` for something that should be refused, and a game in `tests/roblox` for something that needs Roblox.

## How it is tested

- **Against rustc.** `rustc` and RattleLuau both compile each program in `tests/run`. Both have to print the same text and panic with the same message, and `luau-analyze` has to find nothing wrong with the Luau.
- **Refusals.** `tests/fail` holds code that mustn't compile, with the exact message.
- **Against Roblox's API.** A stand-in for Roblox fails on any member or type that isn't in the API dump. The tests call every generated function in it, and play whole games.
- **The documents.** Their examples are compiled, and the Luau and the errors that they show are compared with the compiler's.

## Project layout

| Path | What |
|---|---|
| `src/` | The compiler: `lexer.rs`, `parser.rs`, `program.rs` (names), `check.rs` and `solve.rs` (types), `emit.rs` and `body.rs` (Luau), `project.rs` (the commands) |
| `lib/std.rs` | Rust's standard library, as far as it is supported |
| `lib/roblox.rs`, `lib/roblox_api.rs` | Roblox's API: the part written by hand, and the part generated from the dump |
| `lib/rt.luau` | The helpers that scripts take what they need from |
| `lib/new/` | The game that `rattleluau new` starts with |
| `examples/crystal-mine/` | A larger game |
| `tests/` | The programs, refusals and games described above |
| `tools/` | The generators for Roblox's API |

## Rules for the compiler

- **The same answer as Rust, or an error.** If Luau can't do something faithfully, refuse it when it compiles, or stop the script with a message. Never let it give a different answer.
- **No dependencies, no `unsafe`.** CI checks the first, and the compiler the second.
- **An error says what to do**, in a `help` line, wherever there is something to do.
- **The Luau stays readable.** Look at it for a program or two after a change.

## The library

`lib/std.rs` and `lib/roblox.rs` declare types and functions in Rust. A body is ordinary Rust, or `luau!("..")`, a template that is written in place of the call:

```text
pub fn magnitude(&self) -> f64 { luau!("$self.Magnitude") }
```

`lib/roblox_api.rs` is generated. After Roblox changes its API, get a new `API-Dump.json` and run:

```sh
node tools/apigen.mjs API-Dump.json > lib/roblox_api.rs
node tools/mockgen.mjs API-Dump.json > tests/roblox/api.luau
```

## Commits

Keep commits focused, with a message that says what changed and why.
