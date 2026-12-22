# Crystal Mine

Players click rocks until they break, sell the gems, and buy better pickaxes. Their progress is saved.

```sh
rattleluau watch     # in this folder
rojo serve           # in another terminal
cargo test --lib     # tests the rules, without Roblox; after the first build
```

To try saving in Studio, publish the place and turn on *Enable Studio Access to API Services* in the game's security settings.

| | |
|---|---|
| [`src/shared/lib.rs`](src/shared/lib.rs) | The rules, their tests, and what the server and the clients tell each other |
| [`src/server/main.server.rs`](src/server/main.server.rs) | Joining, leaving, the shop and the autosave |
| [`src/server/saves.rs`](src/server/saves.rs) | The players' profiles, and the data store |
| [`src/server/rocks.rs`](src/server/rocks.rs) | The rocks |
| [`src/client/main.client.rs`](src/client/main.client.rs) | The buttons |
