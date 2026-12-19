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
cargo test                                   # the game's tests and its editor's
cargo clippy --workspace --all-targets -- -D warnings   # the tools too, as CI
```

Without `-p`, `cargo build`, `test` and `run` work on the game and its
editor (the root manifest's `default-members`). `--workspace` adds the
tools — `{{package}}-xtask`, `{{package}}-mcp` — which turn on engine
features the editor is built without, so the game's library it leaves
is not the editor's build; the editor rebuilds the game with itself when
it opens it, once. To edit, build the pair, not the workspace.

## Edit

```sh
cargo build                                  # the game and its editor, together
cargo run -p {{package}}-editor -- --game game/build.ron scenes/main.ron
```

Build both in **one** command: the editor loads the game's library only
when they were built together (its stamp names what differs otherwise).
Play runs the game; saving a change to `game/src/` rebuilds it and swaps it
in while it plays. `xvfb-run -a cargo test -p {{package}}-editor --test
play -- --ignored --test-threads=1` checks the editor plays the game, and
rebuilds one the tools built, under a display.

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

1. {{engine_move}}.
2. `cargo xtask migrate` — scenes, prefabs and clips to the new format.
3. `cargo build`, and follow the engine changelog's "Migrating from"
   section for what the compiler stops at.
4. `cargo test`, and play it in the editor.

Not `cargo update`: moving the pin re-locks the engine's crates alone,
while `cargo update` moves every crate to the newest its manifests allow,
past the versions the release was tested with.

The editor's title says which engine it is (`Fanalor Editor {{engine_version}}`).
