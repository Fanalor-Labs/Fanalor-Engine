### Added
- **A game in a repository of its own** (stage 184,
  docs/decisions/184-a-game-in-a-repository-of-its-own.md):
  `cargo xtask new-game <name> --standalone <dir> [--3d]
  [--engine-path <engine>]` writes a workspace of its own — `game/`,
  `<name>-editor` built there from the engine as a library,
  `<name>-xtask` with the engine's game tasks on `game/build.ron`
  (`cargo xtask`), `<name>-mcp` and its `.mcp.json`, a README (build,
  run, edit, package, upgrade the engine), a `CLAUDE.md`, a CI workflow
  and a `.gitignore`. Every `fanalor-*` crate comes from the engine's
  repository at this release's git tag (or from a checkout's path with
  `--engine-path`, made absolute, `/`-separated on every system); the
  third-party crates, the `dev` and `dist` profiles and the `Cargo.lock`
  are the engine's own. A plain `cargo build`, `test` or `run` there is
  the game and its editor (`default-members`). The Rust it writes is
  formatted as `cargo fmt` would (rustfmt, best effort). Nothing written
  names the engine's layout, and the generator needs no engine checkout.
  A name the engine's lock takes, itself or as one of its members'
  (`fanalor` → `fanalor-editor`), and a folder inside the engine's
  repository are refused before anything is written. Chapter 3 of the
  guide has it, and upgrading the engine.
- **`fanalor-build`**, a library of the game tasks — `dist`,
  `dist --web`, `pack`, `pack-atlas`, `migrate` (`fanalor_build::cli`,
  on a `Workspace`: a root and a build manifest) — and of `new-game`
  (`fanalor_build::new_game`): its standalone workspace
  `new_game::standalone::create`, the engine source an
  `Engine::{Git, Path}`, every check it makes of a name
  (`standalone::refuses`, `Taken::refuses`), the folder check
  (`standalone::outside`), and `standalone::reseed_lock`, which merges a
  release's `Cargo.lock` into a project's after its pin moved.
- **`fanalor-editor` is a library**: `fanalor_editor::main()` runs the
  editor; its binary is that call.
- **`fanalor_mcp::cli::main()`**: the MCP server's command line, as a
  function a game's own `mcp` package calls.
- **`fanalor-core`: `GameBuild::stdout()`**, what cargo wrote to its
  standard output — with `--message-format=json…`, the artifacts it
  built.
- The editor's title names the engine's version (`Fanalor Editor
  0.6.0`).
- **The editor bridge's `editor_status` says `game`**: the loaded
  game library's path, the problem that kept one from loading, and
  whether a build of it runs or is asked for (docs/MCP.md).

### Changed
- The editor rebuilds a changed game (d109) with every workspace member
  that depends on `fanalor-editor` (`-p my-game -p my-game-editor`), so a
  game in its own repository is rebuilt with the features it was built
  with — into the editor's own target folder and profile, read from its
  executable's place, whatever `CARGO_TARGET_DIR` it was started with. A
  library the build wrote anywhere but beside the editor is refused and
  logged; the old code keeps running.
- An editor started with `--game` whose library will not load — its
  stamp refuses it, or it is not built — builds the game with itself
  once, as a change would, and loads it, instead of staying without it.
- The MCP server's `project_build` of no package builds the game and its
  editor in a game's own repository, not the whole workspace.
- A game's name may not start with `fanalor-` (the engine's crates'
  prefix), and its title may not hold a line break, another control
  character, `{{` or `}}`.
- `xtask`'s game tasks moved to `fanalor-build` (stage 184); the
  commands are the same (`cargo xtask dist`, …), and an unknown option's
  error ends with the whole usage. The `new-game` templates moved to
  `crates/fanalor-build/template/`.
- `cargo xtask pack-atlas`'s default `--root` is the build manifest's
  asset root (`assets` in the engine, as before); with none, it asks
  for `--root`.
- `cargo xtask migrate` also migrates the asset root beside a game's
  build manifest.
