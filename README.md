<h1 align="center">RattleLuau</h1>

<p align="center">
  Write Roblox games in Rust, or in <a href="https://github.com/anthropics/rattle">Rattle</a>, and get Luau that you can read.
</p>

<p align="center">
  <a href="https://github.com/Layfate/RattleLuau/actions/workflows/ci.yml"><img src="https://github.com/Layfate/RattleLuau/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
  <a href="#license"><img src="https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue" alt="License: MIT OR Apache-2.0"></a>
</p>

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

`rattleluau build` turns `step_on` into this:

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

- **The same answer as Rust, or an error.** Integers overflow, lists are bounds-checked and copies are copies, as in Rust. What Luau can't do faithfully is refused when you build, with the line and what to do instead. [What differs](docs/LANGUAGE.md#where-luau-differs) is a short list.
- **All of Roblox's API, typed.** Services, instances, events, enums and datatypes are generated from Roblox's API dump: `part.set_anchord(true)` is an error before you press Play.
- **Data that you can trust.** Remotes, data stores and attributes carry your own structs and enums. What arrives is checked, so a cheating client can't send a `Buy` with text for a price.
- **Rust's own tools.** `rust-analyzer` completes Roblox's API, `cargo check` finds ownership errors, and `cargo test` tests the rules of your game without Roblox.
- **Nothing to install in your game.** Each script holds the few helpers that it uses.

## Status

**New, and not yet used in a published game.** The output is tested against `rustc`'s and in a stand-in for Roblox, [as described below](#how-it-is-tested), not in Roblox itself. The language is [a large part of Rust](docs/LANGUAGE.md), not all of it.

Rattle's proofs are about the machine code that Rattle makes. RattleLuau accepts `.rt` files and skips their contracts: **they say nothing about the Luau.**

## Start a game

You need [Rust](https://rustup.rs) 1.88 or newer, and [Rojo](https://rojo.space) to get the scripts into Roblox Studio.

```sh
cargo install --git https://github.com/Layfate/RattleLuau
rattleluau new my-game
cd my-game
rattleluau watch     # compiles after each change
rojo serve           # in another terminal; connect with Rojo's plugin in Studio
```

That is a small game in which players collect coins. [Crystal Mine](examples/crystal-mine) is a larger one, with saved progress, a shop and tests.

| File | Becomes |
|---|---|
| `src/server/main.server.rs` | a Script |
| `src/client/main.client.rs` | a LocalScript |
| `src/shared/lib.rs` | part of each script that says `use shared::…` |
| any other, such as `src/shop.rs` | a ModuleScript, for scripts written in Luau |

A file that another one loads with `mod name;` becomes part of that script.

| Command | |
|---|---|
| `rattleluau new NAME` | Starts a project in a new folder |
| `rattleluau build [PATH]` | Compiles a project's `src` to `out`, or one file |
| `rattleluau check [PATH]` | Looks for errors, and writes nothing |
| `rattleluau watch [PATH]` | Builds again after each change |

`--out PATH` puts the Luau elsewhere (`-` prints one file's), and `--fast` skips `cargo check`. Without `cargo`, everything works but the search for ownership errors, and a note says so.

**[The language and Roblox's API](docs/LANGUAGE.md)** has the rest.

## How it is tested

- **Against Rust.** `rustc` and RattleLuau both compile each program in [`tests/run`](tests/run). Both run, and have to print the same text and panic with the same message. `luau-analyze` has to find nothing wrong with the Luau.
- **Refusals.** [`tests/fail`](tests/fail) holds code that must not compile, with the exact message.
- **Against Roblox's API.** A stand-in for Roblox knows each member and type from the API dump and fails on any that doesn't fit. The tests call every generated function in it once, and play whole games, the starter and Crystal Mine included.
- **These documents.** Each example in them is compiled, and the Luau that they show is compared.

## Development

```sh
LUAU=path/to/luau cargo test
```

The tests need `luau` and `luau-analyze`, side by side, from [Luau's releases](https://github.com/luau-lang/luau/releases). `ONLY=lists` runs some of the programs in `tests/run`, and `BLESS=1` writes down what `tests/fail` and `tests/roblox` give instead of comparing it.

After Roblox changes its API, get a new `API-Dump.json` and run:

```sh
node tools/apigen.mjs API-Dump.json > lib/roblox_api.rs
node tools/mockgen.mjs API-Dump.json > tests/roblox/api.luau
```

The compiler has no dependencies. A script goes through `lexer`, `parser`, `program` (names), `check` (types), `emit` (which functions are used, and with which types), `body` (statements) and `luau` (text). [`lib/std.rs`](lib/std.rs) and [`lib/roblox.rs`](lib/roblox.rs) are the libraries, in Rust.

## License

[MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), as you like. The scripts that it writes are yours.
