# The language and Roblox's API

RattleLuau compiles a large part of Rust 2024, the dialect that [Rattle](https://github.com/anthropics/rattle) uses. This page lists what is there, what isn't, and how Roblox looks from Rust.

- [What works](#what-works)
- [What doesn't](#what-doesnt)
- [Where Luau differs](#where-luau-differs)
- [Files](#files)
- [Roblox's API](#robloxs-api)
- [Remotes, data stores and attributes](#remotes-data-stores-and-attributes)
- [Luau from Rust, and Rust from Luau](#luau-from-rust-and-rust-from-luau)
- [Rattle's contracts](#rattles-contracts)

## What works

| | |
|---|---|
| Types | structs, enums, tuples, arrays, slices, `type`, `const` generics, `impl Trait`, `dyn Trait` |
| Traits | default methods, supertraits, associated types and constants, generic and blanket impls, operators |
| Derives | `Clone`, `Copy`, `Debug`, `Default`, `PartialEq`, `Eq`, `PartialOrd`, `Ord`, `Hash` |
| Patterns | everything in `match`, `if let` and its chains, `let … else`, slice patterns, guards, `@` |
| Control flow | labeled loops, `break` with a value, `?` on `Option` and `Result` |
| Closures | `Fn`, `FnMut`, `FnOnce`, `move`, boxed or returned |
| Smart pointers | `Box`, `Rc`, `Arc`, `Cell`, `RefCell`, `Cow` |
| Collections | `Vec`, `VecDeque`, `HashMap`, `HashSet`, `BTreeMap`, `BTreeSet`, `BinaryHeap` |
| Iterators | the usual adapters, and your own with `impl Iterator` |
| Text | `String`, `&str`, `char`, bytes, and `format!` with widths, precision, `{:?}`, `{:#?}`, `{:x}` and `{:b}` |
| Macros | `println!`, `format!`, `write!`, `vec!`, `matches!`, `assert!`, `assert_eq!`, `panic!`, `todo!`, `unreachable!` and their relatives |

`#[cfg(test)]` and `#[test]` are left out of the Luau, so tests can sit next to the code that they test.

A method of the standard library that is missing gives an error with its name. It is never something else in disguise.

## What doesn't

| Refused | Instead |
|---|---|
| `async` | Roblox calls that wait simply return when they are done. `task::spawn` runs code beside. |
| Threads, `Mutex`, channels | A script is one thread: use `Rc<RefCell<_>>`. |
| `macro_rules!`, procedural macros | Write a function. |
| `unsafe`, raw pointers, `extern` | |
| `impl Drop` | Luau can't run code when a value goes away. Write a method such as `destroy(self)`. |
| `static mut`, `thread_local!` | Make the value in `main`. |
| `i128`, `u128` | |
| `split_at_mut`, and `&mut` to part of a list | Change the list by index. |
| `rc::Weak`, `Rc::strong_count` | Luau frees cycles, so an `Rc` does where Rust needs a `Weak`. |
| `std::fs`, `std::time`, `std::process` | Scripts can't reach the computer. `clock()` gives seconds. |
| Other crates | |

## Where Luau differs

Three things are not as in Rust:

1. **64-bit integers are exact up to 2⁵³.** All of Luau's numbers are `f64`. A result of `i64`, `u64`, `isize` or `usize` beyond 9,007,199,254,740,992 stops the script with a message instead of being slightly wrong, so these types have no `MAX` and no `wrapping_*`. `i32`, `u32` and smaller are complete.
2. **`RefCell` doesn't notice a second borrow.** Rust panics if something is borrowed while it is being changed. The Luau goes on, with both looking at the same value. Avoid holding a `borrow_mut()` while calling something that waits.
3. **Only ASCII letters change case.** `to_uppercase` and `to_lowercase` stop the script for other letters.

The last digit of `powi`, `powf`, `sin`, `ln` and the like can differ too, as it does in Rust from one platform to the next.

Arithmetic always checks for overflow, as a debug build does. Use `wrapping_add`, `checked_add` or `saturating_add` where that isn't what you want.

A panic is a Luau error: it ends the thread that it happens in, such as one event handler, and the rest of the game goes on. `pcall` turns one into an `Err`:

```rust
use roblox::*;

fn main() {
    let list = [1, 2, 3];
    match pcall(|| list[list.len()]) {
        Ok(n) => println!("{n}"),
        Err(why) => warn(&why),
    }
}
```

## Files

Each file in `src` that no other file loads with `mod` is a script. Its name says which kind:

- `name.server.rs` is a Script and `name.client.rs` a LocalScript. Both start at `fn main()`.
- Any other is a [ModuleScript](#luau-from-rust-and-rust-from-luau).

`src/shared/lib.rs` is the crate `shared`. Each script gets a copy of what it uses. A `static` or `const` there is not a way to share something that changes: scripts talk through remotes, bindable events and attributes.

`Cargo.toml` is written for you, so that `rust-analyzer` and `cargo check` know the scripts. Remove its first line to look after it yourself. Code that doesn't touch Roblox can be tested with `cargo test --lib`.

## Roblox's API

`use roblox::*;` brings everything. Names follow Rust's customs:

| Luau | Rust |
|---|---|
| `part.Anchored` | `part.anchored()` |
| `part.Anchored = true` | `part.set_anchored(true)` |
| `part:GetMass()` | `part.get_mass()` |
| `Instance.new("Part")` | `Part::new()` |
| `game:GetService("Players")` | `Players::service()` |
| `Enum.Material.Neon` | `Enum::Material::Neon` |
| `part.Touched:Connect(f)` | `part.touched().connect(f)` |
| `part.Parent = nil` | `part.clear_parent()` |
| `part:IsA("BasePart")` | `part.is_a::<BasePart>()` |
| `task.wait(1)` | `task::wait(1.0)` |
| `Vector3.new(0, 5, 0) * 2` | `Vector3::new(0.0, 5.0, 0.0) * 2.0` |

An instance is a small value that is `Copy`: copies are the same instance, and `clone()` is Roblox's `Clone`. A class has the members of the classes that it inherits from, and a `&Part` goes where a `&BasePart` or `&Instance` is wanted.

What may be `nil` is an `Option`: `instance.parent()`, `player.character()`, `find_first_child`. Optional arguments are in a second function, such as `kick()` and `kick_with(message)`.

To find something, say what it should be:

```rust
use roblox::*;

fn main() {
    // Waits for it, and panics if it isn't a Folder.
    let doors = workspace().wait_for::<Folder>("Doors");
    // The child, if it's there and is a Part.
    let first: Option<Part> = doors.find::<Part>("Door1");
    println!("{first:?}");

    for door in doors.get_children().iter().filter_map(|child| child.cast::<Part>()) {
        let connection = door.touched().connect(move |hit| println!("{hit} is at {door}"));
        task::delay(60.0, move || connection.disconnect());
    }
}
```

Roblox's datatypes can't be changed in place. Make a new one:

```rust
use roblox::*;

fn lift(part: &BasePart, by: f64) {
    part.set_position(part.position() + Vector3::y_axis() * by);
    part.set_color(part.color().lerp(Color3::from_rgb(255, 200, 40), 0.5));
}
```

State that several handlers change goes in an `Rc<RefCell<_>>`, and each `move` closure gets a clone:

```rust
use roblox::*;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

fn main() {
    let scores: Rc<RefCell<HashMap<i64, u32>>> = Rc::default();
    let players = Players::service();

    let joined = scores.clone();
    players.player_added().connect(move |player| {
        joined.borrow_mut().insert(player.user_id(), 0);
    });
    players.player_removing().connect(move |player| {
        let score = scores.borrow_mut().remove(&player.user_id());
        println!("{player} leaves with {score:?}");
    });
}
```

## Remotes, data stores and attributes

These carry your own types. Say which, and what arrives is checked: a field that is missing, a fraction where an `i32` belongs or an unknown variant never reaches your code.

```rust
use roblox::*;

#[derive(Clone, Debug)]
enum Request {
    Buy { item: String, count: u32 },
    Leave,
}

fn main() {
    let remote = ReplicatedStorage::service().wait_for::<RemoteEvent>("Shop");
    // What isn't a `Request` is dropped, with a warning that names the player.
    remote.on_server_event(move |player, request: Request| match request {
        // The type is right. Whether the player may do this is for you to check.
        Request::Buy { item, count } if count <= 10 => println!("{player} wants {count} of {item}"),
        Request::Buy { .. } => player.kick(),
        Request::Leave => remote.fire_client(&player, "Bye!"),
    });
}
```

| | Send | Receive |
|---|---|---|
| `RemoteEvent`, `UnreliableRemoteEvent` | `fire_server`, `fire_client`, `fire_all_clients` | `on_server_event`, `on_client_event` |
| `RemoteFunction` | `invoke_server`, `invoke_client` | `set_on_server_invoke`, `set_on_client_invoke` |
| `BindableEvent`, `BindableFunction` | `fire`, `invoke` | `on_event`, `set_on_invoke` |
| `DataStore` | `set_async`, `update_async` | `get_async`, `update_async` |
| `MessagingService` | `publish_async` | `subscribe_async` |
| `HttpService` | `json_encode` | `json_decode` |
| Attributes | `set_attribute` | `get_attribute` |

A tuple goes as several arguments, so scripts in Luau can be at the other end. A struct is a table with its fields. An enum is its variant's name if no variant has fields, and otherwise a table with the name in `tag`.

What can fail gives a `Result`, and nothing else has to be caught:

```rust
use roblox::*;

#[derive(Clone, Debug, Default)]
struct Save {
    coins: i64,
    best_time: Option<f64>,
}

fn load(player: &Player) -> Result<Save, String> {
    let store = DataStoreService::service().get_data_store("Saves");
    // `Ok(None)` is a new player. Never save over an `Err`.
    let save = store.get_async::<Save>(&player.user_id().to_string())?;
    Ok(save.unwrap_or_default())
}
```

A saved type can grow: a new field that is an `Option` reads as `None` from older data. Other new fields make older data an `Err`.

What can go where is known when you build:

| | Remotes | Data stores, JSON | Attributes |
|---|---|---|---|
| Numbers, `bool`, text, enums without fields | yes | yes | yes |
| Structs, other enums, `Vec`, tuples, `HashMap` with text keys | yes | yes | no |
| `Vector3`, `CFrame`, `Color3` and the like | yes | no: save the parts | yes |
| Instances | yes | no | no |

`None` inside a list can't be sent, since Luau's lists can't have holes.

## Luau from Rust, and Rust from Luau

**A ModuleScript in Luau** gives a `Variant`, a value of any type. Say what you expect:

```rust
use roblox::*;

fn main() {
    let module = ServerStorage::service().wait_for::<ModuleScript>("Prices");
    let prices = require(&module).to::<Dictionary>().expect("a table");
    let price_of = prices.get::<Function>("price_of").expect("a function");
    // Several arguments are a tuple.
    let price: Result<i32, String> = price_of.call(("hat", 2));
    println!("{price:?}");
}
```

**A ModuleScript in Rust** is a file such as `src/shop.rs`, without `main`. It returns a table with its `pub` functions and constants, which check what they are given:

```rust,module
/// `require(path.to.shop).total({ 5, 3 })` gives 8.
pub fn total(prices: Vec<i32>) -> i32 {
    prices.iter().sum()
}
```

**Luau in Rust**: a function's whole body can be `luau!`, a template with the parameters after `$`. It is for what this library lacks. RattleLuau takes your word for the types.

```rust
use roblox::*;

#[allow(unused_variables)]
fn smooth(x: f64, low: f64, high: f64) -> f64 {
    luau!("math.map($x, $low, $high, 0, 1)")
}

fn main() {
    println!("{}", smooth(3.0, 0.0, 10.0));
}
```

## Rattle's contracts

Files that end in `.rt` can have Rattle's contracts. They are skipped, and the build says how many.

```rust,rattle
pub fn add(a: i32, b: i32) -> i32
    requires { a < 100 && b < 100 }
    ensures { result == a + b }
{
    a + b
}
```

Rattle proves that its native code keeps these. It never sees the Luau, so nothing is proved about that. What is left of the promise is what RattleLuau does for all code: `a + b` still checks for overflow.
