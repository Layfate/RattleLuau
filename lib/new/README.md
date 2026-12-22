# {name}

A Roblox game in Rust, compiled to Luau by RattleLuau.

1. `rattleluau watch` compiles `src` to `out` after each change.
2. `rojo serve` sends `out` to Roblox Studio. Connect with Rojo's plugin there, then press Play.

- `src/server` holds scripts for the server, named `something.server.rs`.
- `src/client` holds scripts for each player's device, named `something.client.rs`.
- `src/shared` holds what both use: `use shared::Message;`.
