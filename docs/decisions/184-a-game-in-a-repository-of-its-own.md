# A game in a repository of its own (stage 184)

A game was a crate in the engine's workspace (d110): `games/*` is a member
glob, and the editor that loads a game's library had to be built in the
same workspace, or every engine type has another `TypeId` and the stamp
(d108) refuses the library. Cargo hashes a path dependency by its path from
the workspace's root, so an editor built in the engine's repository and a
game built in another are never one build. A game of its own — its own
repository, private, taking the engine by a released version and moving to
the next when it needs what the next adds — needs the editor built where
the game is.

**What the others do.** Fyrox's project manager writes a workspace of its
own: the game, an `editor` package whose `main` calls the engine's editor
as a library, an `executor`, all depending on `fyrox` by version; the
editor is compiled in the game's workspace, beside the game it loads.
Unity's projects pin packages in `Packages/manifest.json`, by version or
by a git URL with `#tag`; the editor is a prebuilt program that compiles
the scripts itself. Godot is the same prebuilt shape: one editor binary,
the game is data and scripts it loads. Unreal names its engine in the
`.uproject`; a source-built engine compiles the editor with the game's
module. Bevy has no editor: a game depends on `bevy` by version like any
crate.

**Chosen: Fyrox's shape.** A prebuilt editor (Godot's, Unity's) loads
code it compiles itself; ours loads a Rust `cdylib` built with the same
compiler, the same features and the same paths as the editor, so the
editor is built in the game's workspace, from the engine as a library.

- **`cargo xtask new-game <name> --standalone <dir> [--3d]
  [--engine-path <engine>]`** writes a workspace of its own
  (`fanalor_build::new_game::standalone::create`, a library function a
  project manager calls too — stage 185):
  - `game/` — the game d110 writes, byte for byte but for its paths
    (`game/build.ron` for `games/<name>/build.ron`) and its README;
  - `editor/` — the package `<name>-editor`, `fanalor_editor::main()`,
    and `tests/play.rs`, which builds
    the editor with the game, opens it on `game/build.ron` with its bridge,
    plays, walks the player by the game's own code and stops;
  - `xtask/` — `<name>-xtask`, the engine's game tasks on this workspace
    (`fanalor_build::cli::main`, its manifest `game/build.ron`), and
    `.cargo/config.toml`'s `xtask` alias;
  - `mcp/` — `<name>-mcp`, `fanalor_mcp::cli::main()`, and the
    `.mcp.json` that starts
    it on the game;
  - the root `Cargo.toml`, its `Cargo.lock`, `.gitignore`, a README
    (build, run, edit, package, upgrade the engine), a `CLAUDE.md` and a
    CI workflow (fmt, clippy, tests, `migrate --check`).
- **The engine by a git tag**, the release's: every `fanalor-*` line is
  `{ git = "<the engine's repository>", tag = "v<version>" }`, the
  version and URL this build of the engine was made from
  (`CARGO_PKG_VERSION`, `CARGO_PKG_REPOSITORY`). Upgrading is moving the
  tag on every line and `cargo xtask migrate` — not `cargo update`, which
  moves every crate past the versions the release was tested with (moving
  the tag re-locks the engine's crates alone). With `--engine-path` the
  lines are `path = "<engine>/crates/<crate>"`, each checked to be there:
  for working on the engine and the game at once, and for CI, which tests
  the template against the checkout it is in. The path is made absolute
  by name (`std::path::absolute`), never `canonicalize`d — on Windows that
  gives `\\?\D:\…`, which cargo does not read back — and written with `/`
  and any verbatim prefix taken off (`D:/Games/…`). A relative
  `Engine::Path` handed to `create` is made absolute there. The engine's
  repository is public, so a private game's CI fetches it with no key;
  `.cargo/config.toml` fetches git with the machine's own git all the
  same, for a fork that is not.
- **Third-party versions are the engine's.** `[workspace.dependencies]`
  takes each crate the template names (`log`, `serde`, `ron`, …) from the
  engine's root manifest, value and features as they are — so a crate the
  game and the engine share is one version — and refuses one the engine
  does not give. **`Cargo.lock` is the engine's**, written beside the
  manifest: the game starts on the versions the release was tested with
  (`wgpu-types` 30.0.0, not 30.0.2 resolved fresh); the `fanalor-*`
  crates re-resolve to the git tag on the first build. For a path, the
  checkout's own lock; for a tag other than this release's, none (logged:
  this library carries one release's lock). **`standalone::reseed_lock(dir,
  &Engine)`** merges the release's lock into a project's after its pin
  moved — every package the engine's lock names taken as the engine's,
  every other the game's lock has (its own crates, a dependency it added)
  kept — refusing a manifest not pinned to that engine, or a tag whose
  lock it does not carry. Stage 185's upgrade calls it.
- **The profiles are the engine's**, copied: `dev` (the engine's crates
  optimised, as wgpu at opt-level 0 is unplayable) and `dist` (what `dist`
  ships). A dependency's profiles do not apply to the workspace that
  builds it.
- **Nothing generated reads the engine's repository.** The manifest, the
  lock and the starting assets are compiled into `fanalor-build`
  (`include_str!`, `include_bytes!`), so the generator works from an
  installed binary with no checkout; no written file names a path into
  the engine (`../..`, `crates/`, `games/`).
- **The members are named after the game**: `my-game-editor`,
  `my-game-xtask`, `my-game-mcp` (folders `editor/`, `xtask/`, `mcp/`;
  `cargo xtask` is the alias's). Cargo keys a member's build files by its
  name and its path in the workspace, so with fixed names two projects
  sharing one build directory (`build.build-dir`, stage 185's Hub) would
  rebuild each other's `editor` back and forth, and on Windows a running
  editor's hard-linked executable keeps another project's `editor` from
  being linked. Fyrox's fixed `editor` package has both problems.
- **Names.** A standalone game's name is refused where it, or one of its
  members' (`fanalor` → `fanalor-editor`), is any package in the engine's
  `Cargo.lock` (`wgpu`, `serde`) or a `fanalor-*` crate, as well as d110's
  always-refused names; `editor`, `xtask`, `mcp` and the in-workspace
  game's sample names (`platformer`) are free. Any game's name starting
  with `fanalor-` is refused (the engine's crates' prefix, and the next
  release may add it), in the engine's workspace too; a title with a line
  break, another control character, `{{` or `}}` is refused (a window's
  title, a line of the README, and the placeholders' braces).
  `standalone::refuses(names, dimension)` is every check `create` makes
  of a name, for a project manager to ask before it asks for a folder;
  `Taken::refuses` is public with it.
- **Where it goes.** `create` refuses a folder inside an engine path's
  checkout, and `cargo xtask new-game --standalone` one inside the
  engine's repository whichever engine it takes (`standalone::outside`):
  under `games/*` it would be a member of the engine's workspace.
- **Formatted as written.** `create` runs rustfmt on the Rust it writes,
  for the workspace's edition — not `cargo fmt`, which loads the
  workspace and would fetch the engine's tag — so a long name
  (`the-incredibly-long-named-adventure-of-sky`) passes the game's CI
  `cargo fmt --check` with no step between; rustfmt missing or failing is
  logged, the files written either way.
- **The editor is a library** (`fanalor_editor::main`); its binary is that
  call. Its title names the engine's version (`Fanalor Editor 0.5.3`), so
  a game's editor says which release it is. When it rebuilds a changed
  game (d109) it builds it with each member that depends on
  `fanalor-editor` — `--lib -p my-game -p my-game-editor` — so the features
  resolve as `cargo build -p my-game-editor -p my-game` resolved them, and
  the engine is not rebuilt under another feature set; `--lib` builds no
  executable, so the running editor's is never relinked (#244). That build goes
  into the editor's own target folder — `--target-dir` from its
  executable's place, `<target>/<profile>/<exe>`, and the profile from the
  folder's name — whatever `CARGO_TARGET_DIR` it was started with, and it
  is read back with cargo's JSON messages: a library the build wrote
  anywhere but beside the editor, where it is loaded from, is refused and
  logged, the old code kept running. The bridge's `editor_status` says
  `game: { loaded, problem, building }`.
- **The pair, not the workspace.** The tools (`<name>-xtask`,
  `<name>-mcp`) turn on engine features the editor is built without
  (serde's `rc`, uuid's `v4`, mio's `net`, …), so after `cargo build
  --workspace` the game's library is not the editor's build and its stamp
  refuses it. So: the root manifest's `default-members = ["game",
  "editor"]` makes a plain `cargo build`, `test` and `run` the pair; the
  README, CLAUDE.md and the guide never build the workspace before
  playing; the MCP server's `project_build` of no package builds the game
  and its launcher in a workspace that has one; and an editor whose
  `--game` library will not load at start-up — refused, or not built —
  builds the pair once as its hot reload does (logged), and loads that.
- **The game tasks are a library, `fanalor-build`**: `dist`,
  `dist --web`, `pack`, `pack-atlas`, `migrate` and the generator,
  on a `Workspace` (a root and a build manifest). The engine's
  `xtask` calls them on its own root as before; a game's `xtask` on
  `game/build.ron`. `migrate` finds the asset roots beside the manifest
  and the engine's `games/*`; `pack-atlas`'s default root is the
  manifest's asset root. The MCP server's command line is
  `fanalor_mcp::cli::main`, so a game's `mcp` package is one call.
- **The in-workspace game is unchanged**: `cargo xtask new-game <name>`
  writes what it wrote, file for file (the 2D digests pinned since d110
  pass untouched; the two templates edited name `{{game_dir}}`, filled
  with the `games/<name>` they named before).

**Acceptance.** Three were checked by breaking what they guard and
seeing them fail: the tag written without its `v` (the git-form test),
the game's `xtask` finding its root at `../..` (the layout test), and a
dev-dependency on the editor counted as a launcher (the rebuild test).

- `crates/fanalor-build/src/new_game/standalone/tests.rs`:
  - `a_standalone_game_is_a_workspace_with_every_file_filled_in` — the
    13 workspace files, the root manifest and lock, the game's files and
    its copied assets, each written with no `{{` left; the lock the
    engine's byte for byte; `.mcp.json`'s server `my-game-mcp` on
    `--project game`; each member's package `my-game-<member>`, the alias
    on `my-game-xtask`, the README's and CLAUDE.md's commands on
    `my-game-editor` and never `-p editor`; the
    2D `play.rs` walking `move_right` on `Transform2D`, the 3D one
    `move_up` on `Transform3D`;
  - `the_game_is_the_in_workspace_game_but_for_its_paths` — of the
    game's files only `README.md`, `build.ron` and `src/main.rs` differ
    from d110's, the latter two only by `games/my-game/` → `game/`;
  - `no_file_it_writes_reads_the_engine_s_repository` — no written file
    holds `../..`, `crates/`, `games/` or `fanalor-player/`;
  - `it_packages_and_migrates_as_it_is` — `dist` plans `game/build.ron`
    as written (`My Game`, `--package my-game`, `game/assets`);
    `migrate`'s survey finds its scene and two prefabs current;
  - `a_name_the_workspace_takes_is_refused_before_anything_is_written` —
    `fanalor` (its editor `fanalor-editor`), `fanalor-core`, `wgpu`,
    `serde` and `deps` refused, the folder never made; `platformer`,
    `editor`, `xtask` and `mcp` allowed.
- `crates/fanalor-build/src/new_game/standalone/manifest/tests.rs`
  (the git form checked with no network: the written manifest parsed):
  - `the_git_form_names_this_release_s_tag_on_every_engine_crate` — all
    9 engine crates `{ git = <repository>, tag = "v<version>" }`, the
    members `game`, `editor`, `xtask`, `mcp`;
  - `third_party_crates_and_profiles_are_the_engine_s_own` — `log`,
    `serde`, `serde_json` as the engine's manifest gives them, the `dev`
    and `dist` profiles' values, no `bench` profile, no empty table
    header, none of the engine's paths;
  - `the_path_form_names_each_crate_in_the_checkout_and_refuses_one_that_is_not`;
  - `a_crate_the_engine_does_not_give_is_refused`.
- `crates/fanalor-build/src/new_game/engine_assets.rs`,
  `every_asset_is_the_engine_s_as_it_is_on_disk`: the 8 embedded starting
  assets equal the engine's files.
- `crates/fanalor-build/src/cli/workspace.rs` and
  `cli/migrate/tests.rs`: a named manifest's asset root;
  `a_game_repository_s_assets_are_found_beside_its_manifest`;
  `the_engine_s_assets_and_its_games_are_all_found`.
  - `a_long_name_is_written_as_cargo_fmt_leaves_it` — the 2D and 3D game
    of `the-incredibly-long-named-adventure-of-sky`, `rustfmt --check`
    clean;
  - `an_engine_path_is_made_absolute_and_a_game_inside_it_refused` — a
    relative `../..` written as the absolute checkout, no `..` left; a
    folder in its `games/` refused, nothing written.
- `standalone/folder.rs`: `a_windows_path_is_written_with_slashes_and_no_verbatim_prefix`
  (`\\?\D:\Games\…` → `D:/Games/…`, `\\?\UNC\…` → `//…`),
  `a_relative_path_is_made_absolute_by_name`,
  `a_game_inside_the_engine_s_repository_is_refused`.
- `standalone/lock/tests.rs`:
  `the_engine_s_versions_win_and_the_game_s_own_packages_stay`
  (`wgpu-types` 30.0.2 back to 30.0.0, the game's `rand` kept, the old
  tag's `fanalor-core` gone), `a_project_is_reseeded_from_the_release_it_is_pinned_to_and_refused_otherwise`,
  `a_checkout_s_lock_is_its_own`.
- `new_game/tests/names.rs`: `a_title_a_template_cannot_hold_is_refused`,
  `the_engine_s_prefix_is_no_game_s`. `cli.rs`:
  `an_unknown_option_ends_with_the_caller_s_whole_usage`.
- `crates/fanalor-editor/src/game/source.rs`,
  `in_a_game_s_own_repository_the_game_is_built_with_its_editor_launcher`:
  `build --package my-game --package my-game-editor`, a dev-dependency
  (`my-game-mcp`'s) left out, `--target-dir` the editor's, the JSON
  messages asked for. `game/target.rs`:
  `the_editor_s_target_folder_and_profile_are_where_its_executable_is`,
  `the_library_is_read_from_cargo_s_artifact_messages`; `game/reload.rs`:
  `a_library_built_anywhere_but_beside_the_editor_is_refused`.
  `document.rs`: the title `Untitled — Fanalor Editor <version>`.
- `fanalor-mcp`'s `tools/project/pair.rs`:
  `a_game_s_own_repository_builds_the_game_and_its_editor`,
  `the_engine_s_workspace_has_no_launcher_and_builds_whole`.
- The generated `editor/tests/play.rs`'s second test,
  `the_editor_rebuilds_a_game_the_tools_built`: `cargo build --workspace`,
  then the editor alone; the editor opens the game, its stamp refuses
  the library, it builds the pair and loads it (within 15 minutes, its
  log naming the rebuild).
- **CI, `standalone`** (`ci.yml`): a 2D and a 3D game generated with
  `--engine-path .`, each `fmt --check`, build, test, clippy `-D warnings`
  and `migrate --check` clean in its own workspace; the 2D one packaged by
  `cargo xtask dist` (its executable and `assets/scenes/main.ron` in
  `dist/`); the 3D one's `editor/tests/play.rs` under Xvfb on lavapipe,
  one test at a time — loaded, played, walked more than 0.5 m, stopped
  back within 1e-4; and the workspace's build rebuilt by the editor and
  loaded.
- Run by hand for this stage: the CI job's two steps, as written (the 3D
  play test passed in 5 s); and a 2D game on the git form, its URL and tag
  pointed at a `file://` copy of the engine tagged, `cargo check
  --workspace --all-targets` clean from the fetched tag, its lock keeping
  the engine's `wgpu-types` 30.0.0.

**Where the spec was off.**

- *"No runtime reading of the engine's repository layout"*: the lookups
  the spec named (the editor's demo checker, the MCP server's run) read
  the engine's layout only in their tests; nothing at run time did. The
  generator's own reads (manifest, lock, assets) are the ones made
  compile-time.
- *`version` among the game tasks*: only `changelog` and `release-check`
  use it — engine tasks; it stays in `xtask`.
- *A `rust-toolchain.toml` to copy*: the engine has none; the game's CI
  takes stable, as the engine's does.
- *The tag*: `v0.5.3` exists, but predates `fanalor-build` and the
  editor library; a standalone game builds from the first release with
  this stage, `v0.6.0`. Until it is tagged, `--engine-path` is the way,
  and the guide uses it.

## Not yet

- **Two commands to edit**: `cargo build`, then `cargo run -p
  my-game-editor -- --game game/build.ron …`. A `cargo xtask edit` doing
  both is the project manager's (185).
- **Upgrading is nine lines by hand** (and `migrate`); the manager's
  "update the engine" is 185, with `reseed_lock`.
- **No check of the published tag**: CI builds a standalone game by path.
  That the plain form builds from `v0.6.0` once it is pushed is a
  post-tag check stage 186's release adds.
- **No Windows or web job** for a standalone game; the in-workspace
  game's web job stands in for the template.
- **The generator refuses where it could rename**: a game named after any
  crate in the engine's lock is refused, though most would only shadow a
  dependency nobody names.
- **`cargo test --workspace` and `clippy --workspace`** (the game's CI)
  still build the tools' features; only playing needs the pair, and the
  editor rebuilds once if it finds the workspace's library.
- **A Windows editor rebuilding the pair** used to relink its own
  executable whenever cargo found it stale, which Windows refuses while it
  runs; the rebuild builds libraries only since 0.6.1 (`--lib`, #244).
