<h1 align="center">RattleLuau</h1>

<p align="center">
  Write Roblox games in Rust. Get readable Luau.
</p>

<p align="center">
  <a href="https://github.com/Layfate/RattleLuau/actions/workflows/ci.yml"><img src="https://github.com/Layfate/RattleLuau/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
  <a href="https://rustup.rs"><img src="https://img.shields.io/badge/rust-1.88%2B-orange" alt="Rust 1.88 or newer"></a>
  <a href="#license"><img src="https://img.shields.io/badge/license-MIT%20%7C%20Apache--2.0-blue" alt="License: MIT and Apache 2.0"></a>
</p>

RattleLuau compiles the Rust dialect of [Rattle](https://github.com/anthropics/rattle) to Luau that you can read and debug in Studio.

- **Faithful to Rust.** Code gives the same answer as in Rust or is refused, with a [short list of exceptions](docs/LANGUAGE.md#where-luau-differs).
- **Typed Roblox API.** More than 600 classes, generated from Roblox's API dump.
- **Checked data.** Remotes, data stores and attributes carry your own structs and enums.
- **Rust's tools.** Works with rust-analyzer, `cargo check` and `cargo test`.
- **No dependencies.** There is nothing to install in your game.

> [!NOTE]
> RattleLuau is new. It is tested against `rustc` and a stand-in for Roblox's API, but not yet in Roblox itself.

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
    let part = workspace().wait_for::<Part>("Pond");
    part.touched().connect(move |hit| {
        let Some(character) = hit.parent() else { return };
        if let Some(humanoid) = character.find_first_child_of_class::<Humanoid>() {
            step_on(Floor::Ice { slip: 20.0 }, &humanoid);
        }
    });
}
```

`step_on` becomes:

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

Mistakes are caught when you build:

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

## Getting started

You need [Rust](https://rustup.rs) 1.88 or newer and [Rojo](https://rojo.space).

```sh
cargo install --git https://github.com/Layfate/RattleLuau
rattleluau new my-game
cd my-game
rattleluau watch     # compiles after each change
rojo serve           # in another terminal
```

Connect with Rojo's plugin in Studio and press Play.

## Commands

| Command | |
|---|---|
| `rattleluau new NAME` | Start a project in a new folder |
| `rattleluau build [PATH]` | Compile a project, or one file |
| `rattleluau check [PATH]` | Look for errors, and write nothing |
| `rattleluau watch [PATH]` | Build again after each change |

`--out PATH` sets where the Luau goes. `--fast` skips `cargo check`, which finds ownership errors.

## Documentation

- [Language and API reference](docs/LANGUAGE.md): what works, what doesn't, remotes, data stores and Luau modules
- [Crystal Mine](examples/crystal-mine): a larger example, with saved progress, a shop and tests
- [Contributing](CONTRIBUTING.md): how to test a change, and how the project is laid out

## License

RattleLuau is open source under the [MIT License](LICENSE-MIT). It is also available under the [Apache License 2.0](LICENSE-APACHE).

You own the Luau that it generates from your code.
