# {{title}}

A game on the [Fanalor engine]({{engine_url}}), in a repository of its own,
made with `cargo xtask new-game {{package}} --standalone`. The engine is a
dependency like any other, pinned in the root `Cargo.toml` ({{engine_pin}});
this workspace builds the game, the editor that plays it, its build tasks
and its MCP server together.

```
game/      the game: a library the editor loads, a binary that ships
  src/lib.rs          its code
  assets/             its scenes, input map, sprites, sounds
  build.ron           what `cargo xtask dist` packages and the editor opens
  tests/              the game loaded as the editor loads it, played headless
editor/    the engine's editor, built here so it can load the game
xtask/     `cargo xtask`: dist, dist --web, pack, pack-atlas, migrate
mcp/       the MCP server `.mcp.json` names, for an AI client
```

## Build and run

On Linux, the engine needs ALSA and udev's headers
(`sudo apt-get install libasound2-dev libudev-dev pkg-config`).

```sh
cargo run -p {{package}}                     # play it
cargo test --workspace                       # its tests, as CI runs them
cargo clippy --workspace --all-targets -- -D warnings
```

## Edit

```sh
cargo build -p {{package}}-editor -p {{package}}   # the editor and the game, together
cargo run -p {{package}}-editor -- --game game/build.ron scenes/main.ron
```

Build both in **one** command: the editor loads the game's library only
when they were built together (its stamp names what differs otherwise).
Play runs the game; saving a change to `game/src/` rebuilds it and swaps it
in while it plays. `xvfb-run -a cargo test -p {{package}}-editor --test
play -- --ignored` checks the editor plays the game, under a display.

Each member is named after the game (`{{package}}-editor`,
`{{package}}-xtask`, `{{package}}-mcp`), so two games never build a
package of the same name: their builds can share a cache, and one game's
running editor never holds another's executable.

## Package

```sh
cargo xtask dist              # dist/<name>/: the game beside its assets
cargo xtask dist --web        # dist/<name>-web/: for any static server
cargo xtask migrate --check   # every scene, prefab and clip current
```

## An AI in the editor

`.mcp.json` starts the MCP server on the game (`cargo run -q -p
{{package}}-mcp -- --project game`): it reads and edits scenes, runs them
headless and looks at them, builds and tests; with the editor started
with `--bridge`, it drives the editor too. Build it once first
(`cargo build -p {{package}}-mcp`).

## Upgrading the engine

1. In the root `Cargo.toml`, change {{engine_pin}} on every `fanalor-*`
   line to the new release's (`tag = "v0.7.0"`): they move together.
2. `cargo update` — the engine and every crate to the newest its
   manifests allow.
3. `cargo xtask migrate` — scenes, prefabs and clips to the new format.
4. `cargo build --workspace`, and follow the engine changelog's
   "Migrating from" section for what the compiler stops at.
5. `cargo test --workspace`, and play it in the editor.

The editor's title says which engine it is (`Fanalor Editor {{engine_version}}`).
