### Added
- **A game in a repository of its own** (stage 184,
  docs/decisions/184-a-game-in-a-repository-of-its-own.md):
  `cargo xtask new-game <name> --standalone <dir> [--3d]
  [--engine-path <engine>]` writes a workspace of its own — `game/`,
  `<name>-editor` built there from the engine as a library,
  `<name>-xtask` with the engine's game tasks on `game/build.ron`
  (`cargo xtask`), `<name>-mcp` and its `.mcp.json`, a README (build, run, edit, package, upgrade the engine),
  a `CLAUDE.md`, a CI workflow and a `.gitignore`. Every `fanalor-*`
  crate comes from the engine's repository at this release's git tag
  (or from a checkout's path with `--engine-path`); the third-party
  crates, the `dev` and `dist` profiles and the `Cargo.lock` are the
  engine's own. Nothing written names the engine's layout, and the
  generator needs no engine checkout. A name the engine's lock takes,
  itself or as one of its members' (`fanalor` → `fanalor-editor`), is
  refused before anything is written (`new_game::standalone::refuses`). Chapter 3
  of the guide has it, and upgrading the engine.
- **`fanalor-build`**, a library of the game tasks — `dist`,
  `dist --web`, `pack`, `pack-atlas`, `migrate` (`fanalor_build::cli`,
  on a `Workspace`: a root and a build manifest) — and of `new-game`
  (`fanalor_build::new_game`, its standalone workspace
  `new_game::standalone::create`, the engine source an
  `Engine::{Git, Path}`).
- **`fanalor-editor` is a library**: `fanalor_editor::main()` runs the
  editor; its binary is that call.
- **`fanalor_mcp::cli::main()`**: the MCP server's command line, as a
  function a game's own `mcp` package calls.
- The editor's title names the engine's version (`Fanalor Editor
  0.6.0`).
- **The editor bridge's `editor_status` says `game`**: the loaded
  game library's path and the problem that kept one from loading
  (docs/MCP.md).

### Changed
- The editor rebuilds a changed game (d109) with every workspace member
  that depends on `fanalor-editor` (`-p my-game -p my-game-editor`), so a game
  in its own repository is rebuilt with the features it was built with.
- `xtask`'s game tasks moved to `fanalor-build` (stage 184); the
  commands are the same (`cargo xtask dist`, …). The `new-game`
  templates moved to `crates/fanalor-build/template/`.
- `cargo xtask pack-atlas`'s default `--root` is the build manifest's
  asset root (`assets` in the engine, as before); with none, it asks
  for `--root`.
- `cargo xtask migrate` also migrates the asset root beside a game's
  build manifest.
