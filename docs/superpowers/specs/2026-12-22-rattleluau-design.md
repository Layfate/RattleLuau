# RattleLuau design

Approved 2026-12-22.

## Intent
Write Roblox game scripts in Rattle's Rust dialect and get readable Luau that
runs in Studio. It is meant to be the main tool for Rattle on Roblox: used by
its author first, then public.

## Goals
- `build`, `check`, `watch` and `new` commands, on Windows, macOS and Linux,
  without a Rattle toolchain.
- Structs, enums, `match`, traits, generics, closures, `Option`/`Result`,
  `Vec`, `HashMap`, strings, iterators.
- Typed Roblox services, instances, events and remotes, generated from
  Roblox's API dump.
- `coins.server.rs` becomes `coins.server.luau`; likewise `.client.rs`. Any
  other root becomes a ModuleScript.
- `.rt` files work: contracts and proofs are skipped, with a notice.
- Errors point at the exact line and suggest a fix.

## The rule that decides everything else
**Same answer as Rust, or an error. Never a silently different answer.**
Unsupported code is refused at compile time. What only shows at run time stops
the script with a message.

## Non-goals for v1
Async, threads, unsafe code, procedural macros, and ownership checking when
Rust isn't installed.

## Anti-goals
- Claiming that Rattle's proofs cover the Luau. They cover x86 machine code.
- Output that nobody can read or debug in Studio.

## Approaches
| | Trade-off |
|---|---|
| **Own parser and type checker (chosen)** | Readable output, runs anywhere; supports a subset |
| Rattle's MIR | Exact, but Linux-only, hours to bootstrap, unreadable output |
| WebAssembly to Luau | Whole language, unreadable, awkward with Instances |

## How it works
`source -> lexer -> parser -> names -> type checker -> monomorphizer -> Luau`

- **Library in Rust.** `lib/std.rs` and `lib/roblox.rs` declare every type and
  method in Rust syntax. A body is either ordinary Rust, compiled like user
  code, or `luau!("...")`, a template that is pasted at the call.
  The same `roblox.rs` is a real crate for `cargo check` and rust-analyzer.
- **Each script is self-contained.** Only the reachable functions, and only
  the runtime helpers that they use, are written to it.
- **Generics are monomorphized**, so each operation's exact type is known.

### Representation
| Rust | Luau |
|---|---|
| Integers up to 32 bits, floats | number, checked after each operation |
| `i64`, `u64`, `isize`, `usize` | number; a result beyond 2^53 panics, since Luau can't hold it |
| `String`, `&str`, `char` | string |
| Struct, tuple, `Vec`, array | table |
| Enum with only unit variants | its variant's name, a string |
| Other enums | `{ tag = "Name", ... }` |
| `Option<T>` | `T?`; `Some(None)` has a sentinel |
| `&T`, `Box<T>` | as `T` |
| `&mut T` | the table, or a `{ t, k }` cell for a value that isn't a table |

Containers and iterators hold elements as `Some(x)`, so no table has a hole.

## Testing
Each program in `tests/run` is compiled by rustc and by RattleLuau. Both run,
and the output, and the panic message if any, must match. `tests/fail` holds
programs that must be refused, with their exact error. Roblox programs are
checked against the same crate with rustc and type-checked as Luau.

## My calls
- No dependencies. Rust 2024.
- `f32` arithmetic rounds as in Rust; the Roblox API uses `f64`.
- `RefCell` doesn't detect a double borrow, `Drop` impls are refused.
