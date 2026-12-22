<h1 align="center">RattleLuau</h1>

<p align="center">
  A compiler from <a href="https://github.com/anthropics/rattle">Rattle</a>'s Rust dialect to readable Luau for Roblox, with no dependencies.
</p>

<p align="center">
  <a href="https://github.com/Layfate/RattleLuau/actions/workflows/ci.yml"><img src="https://github.com/Layfate/RattleLuau/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
  <a href="https://rustup.rs"><img src="https://img.shields.io/badge/rust-1.88%2B-orange" alt="Rust 1.88 or newer"></a>
  <a href="#license"><img src="https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue" alt="License: MIT OR Apache-2.0"></a>
</p>

<p align="center">
  <a href="#getting-started">Getting started</a> ·
  <a href="docs/LANGUAGE.md">Language and API reference</a> ·
  <a href="examples/crystal-mine">Example game</a> ·
  <a href="CONTRIBUTING.md">Contributing</a>
</p>

RattleLuau lets you write whole Roblox games in Rust, with its enums, traits, pattern matching and type checker, and turns them into Luau that you can read and debug in Studio:

- **The same answer as Rust, or an error.** Integers overflow, lists are bounds-checked and copies are copies, as in Rust. What Luau can't do faithfully is refused when you build. [What differs](docs/LANGUAGE.md#where-luau-differs) is a short list.
- **All of Roblox's API, typed.** More than 600 classes and 600 enums, with their properties, methods and events, generated from Roblox's API dump.
- **Data that is checked.** Remotes, data stores and attributes carry your own structs and enums. What a client sends has the right type, or never reaches your code.
- **Errors that you can act on.** Each points at the line, says what is wrong and, where it can, how to fix it.
- **Rust's own tools.** rust-analyzer completes Roblox's API, `cargo check` finds ownership errors, and `cargo test` tests your game's rules without Roblox.
- **Self-contained scripts.** Each holds the few helpers that it uses, so there is nothing to install in your game.

## Status

**New, and not yet used in a published game.** Specifically:

- **Tested on every push**, on Linux, Windows and macOS: [against rustc](#testing), against Roblox's API, and by playing whole games in a stand-in for Roblox.
- **Not yet tested in Roblox itself.** The stand-in knows the API's names and types, not everything that the engine does.
- **A large part of Rust, not all of it.** The [reference](docs/LANGUAGE.md) lists what works, what doesn't, and what to use instead.
- **Nothing is proved about the Luau.** Rattle's proofs are about the machine code that Rattle makes. RattleLuau accepts `.rt` files and skips their contracts.

## Example

```rust
use roblox::*;

#[derive(Clone, Copy)]
enum Floor {
    Lava,
    Ice { slip: f64 },
}

fn step_on(floor: Floor, humanoid: &Humanoid) {
    match floor {
        Floor::Lava => humanoid.take_damage(25.0),
        Floor::Ice { slip } => humanoid.set_walk_speed(16.0 + slip),
    }
}

fn main() {
    let floors = [("Lava", Floor::Lava), ("Pond", Floor::Ice { slip: 20.0 })];
    for (name, floor) in floors {
        let part = workspace().wait_for::<Part>(name);
        part.touched().connect(move |hit| {
            let Some(character) = hit.parent() else { return };
            if let Some(humanoid) = character.find_first_child_of_class::<Humanoid>() {
                step_on(floor, &humanoid);
            }
        });
    }
}
```

The compiler turns the enum and `step_on` into this:

```luau
type Floor = { tag: "Lava" } | { tag: "Ice", slip: number }
```

```luau
local function step_on(floor: Floor, humanoid: Humanoid): ()
	if floor.tag == "Lava" then
		humanoid:TakeDamage(25)
	else
		local slip = floor.slip
		humanoid.WalkSpeed = 16 + slip
	end
end
```

## Getting started

You need [Rust](https://rustup.rs) 1.88 or newer, and [Rojo](https://rojo.space) to get the scripts into Roblox Studio.

```sh
cargo install --git https://github.com/Layfate/RattleLuau
rattleluau new my-game
cd my-game
rattleluau watch     # compiles after each change
rojo serve           # in another terminal
```

Connect with Rojo's plugin in Studio and press Play. The new project is a small game in which players collect coins. [Crystal Mine](examples/crystal-mine) is a larger one, with saved progress, a shop and tests.

A file's name says what it becomes:

| File | Becomes |
|---|---|
| `src/server/main.server.rs` | A Script |
| `src/client/main.client.rs` | A LocalScript |
| `src/shared/lib.rs` | Part of each script that says `use shared::…` |
| Any other, such as `src/shop.rs` | A ModuleScript, for scripts written in Luau |

## Using it

### Errors

```rust,refused
use roblox::*;

fn main() {
    let door = workspace().wait_for::<Part>("Door");
    door.set_anchord(true);
}
```

```text
error: `Part` has no method `set_anchord`
 --> src/server/main.server.rs:5:10
  |
5 |     door.set_anchord(true);
  |          ^^^^^^^^^^^
  = help: did you mean `set_anchored`?
```

After an error, the Luau from the last good build stays as it was.

### Remotes

```rust
use roblox::*;

#[derive(Clone, Debug)]
enum Request {
    Buy { item: String, count: u32 },
    Leave,
}

fn main() {
    let shop = ReplicatedStorage::service().wait_for::<RemoteEvent>("Shop");
    shop.on_server_event(move |player, request: Request| match request {
        Request::Buy { item, count } => println!("{player} buys {count} of {item}"),
        Request::Leave => println!("{player} leaves the shop"),
    });
}
```

If a client sends something else, the handler doesn't run and the output says why:

```text
ReplicatedStorage.Shop: dropped bad data from Cid: count: expected a whole number that fits `u32`, got string
```

### Data stores

What can be saved is known when you build:

```rust,refused
use roblox::*;

#[derive(Clone, Debug)]
struct Pet {
    name: String,
    model: Model,
}

fn main() {
    let store = DataStoreService::service().get_data_store("Pets");
    let pet = Pet { name: "Rex".to_string(), model: Model::new() };
    if let Err(why) = store.set_async("rex", &pet) {
        warn(&why);
    }
}
```

```text
error: `Pet` can't be saved or sent as JSON, since it holds `Model`
  --> src/server/main.server.rs:12:23
   |
12 |     if let Err(why) = store.set_async("rex", &pet) {
   |                       ^^^^^^^^^^^^^^^^^^^^^^^^^^^^
   = help: an instance can't be stored: keep its name, or what is needed to make it again
```

Loading gives a `Result`. Saved data that doesn't fit the type is an `Err`, not a surprise later on.

### Shared rules, tested without Roblox

`src/shared/lib.rs` is an ordinary crate, and `cargo test --lib` runs its tests:

```rust,module
/// The price of an upgrade.
pub fn price(level: u32) -> u32 {
    50 * level.pow(2)
}

#[cfg(test)]
mod tests {
    #[test]
    fn upgrades_get_expensive() {
        assert_eq!([1, 2, 10].map(super::price), [50, 200, 5000]);
    }
}
```

The [reference](docs/LANGUAGE.md) also covers how Roblox's names look in Rust, using Luau modules from Rust and the other way around, and writing Luau inline.

## The `rattleluau` command

```text
rattleluau new NAME       Start a project in a new folder
rattleluau build [PATH]   Compile a project's `src` to `out`, or one file
rattleluau check [PATH]   Look for errors, and write nothing
rattleluau watch [PATH]   Build again after each change
```

| Option | |
|---|---|
| `-o`, `--out PATH` | Where the Luau goes; `-` prints one file's Luau |
| `--fast` | Skip `cargo check`, which finds ownership errors |

Only the search for ownership errors needs `cargo`. Without it, the rest works and a note says what was left out.

## Testing

- **Against rustc.** `rustc` and RattleLuau both compile each program in [`tests/run`](tests/run). Both run, and have to print the same text and panic with the same message. `luau-analyze` has to find nothing wrong with the Luau.
- **Refusals.** [`tests/fail`](tests/fail) holds code that mustn't compile, with the exact message.
- **Against Roblox's API.** A stand-in for Roblox knows each member and type from the API dump, and fails on any that doesn't fit. The tests call every generated function in it, more than 7,000, and play whole games.
- **This page.** Its examples are compiled, and the Luau and the errors that it shows are compared with the compiler's.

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

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md). A program that gives another answer than Rust is the most useful report of all.

## License

Either of [MIT](LICENSE-MIT) or [Apache 2.0](LICENSE-APACHE), at your option. The scripts that RattleLuau writes from your code are yours.
