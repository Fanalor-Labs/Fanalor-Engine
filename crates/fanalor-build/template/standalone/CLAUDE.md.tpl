# CLAUDE.md

{{title}}: a game on the Fanalor engine (Rust, `wgpu` + `winit`), the
engine taken as a git dependency pinned in the root `Cargo.toml`
({{engine_pin}}). README.md has the layout and the commands.

## Commands

```sh
cargo run -p {{package}}                                   # play
cargo build -p editor -p {{package}}                       # editor + game, built together
cargo run -p editor -- --game game/build.ron scenes/main.ron
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings      # must be clean
cargo fmt --all
cargo xtask dist [--web]                                   # package into dist/
cargo xtask migrate [--check]                              # scenes, prefabs, clips to the current format
```

The editor and the game have infinite event loops: launch them detached,
read the log, kill them; never in the foreground. Build the editor and the
game in **one** `cargo build`: the editor refuses a library built apart
(its stamp).

## Rules this game keeps from the engine

- No `unwrap()` outside tests; `expect("why this cannot fail")` when the
  invariant is real. Log through `log`, never `println!`.
- Every public item has a doc comment.
- One concept per file; split a module into a folder around ~300 lines.
- No `winit`, `wgpu`, `cpal` or `egui` dependency of its own: the engine's
  re-exports (`fanalor_render::glam`, …) only. A version lives only in the
  root `[workspace.dependencies]`; members use `dep.workspace = true`.
- State that must outlive a hot reload lives in a component: the editor
  swaps the game's library mid-play through the scene's round trip.
- A component's registered name is spelled only by its type's `NAME`
  const.

## The engine

Its documentation is in its repository ({{engine_url}}): `docs/guide/`, the
API docs (`cargo doc --open -p fanalor-core`), the changelog. When the game
needs something the engine lacks, it is added in the engine, released
under a new tag, and this game moves its pin: change {{engine_pin}} on every
`fanalor-*` line of the root `Cargo.toml`, `cargo update`, `cargo xtask
migrate`, build, and follow the changelog's "Migrating from".
