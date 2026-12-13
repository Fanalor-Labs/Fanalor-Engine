### Added
- **`cargo xtask conventions`** checks the mechanical rules of
  `docs/CONVENTIONS.md` over every crate and game — no `.unwrap()`
  outside tests, no printing in a library, no version in a member's
  `Cargo.toml`, a package named as its folder, no `mod.rs` but a shared
  test helper's, no module past 400 lines of code, a comment on every
  `#[allow]` (and `cfg_attr` allow, reasonless `#[expect]`), a `//!`
  header on every crate root,
  `#![warn(missing_docs)]` in every library, no function in an engine
  crate's `lib.rs`, no `-rs` affix — printing each violation as
  `path:line: rule: message`. CI runs it on every pull request and
  `cargo xtask release-check` reports it under **Conventions**
  (decision d157).

### Changed
- **The sample platformer is renamed** (a sample, not an engine crate:
  no engine API changes): its package, library and binary are
  `platformer`, not `fanalor-platformer`, as every other game is named
  after its folder: `cargo run -p platformer`,
  `use platformer::…`, and a build manifest naming it writes
  `game: (package: "platformer")`.
- `docs/CONVENTIONS.md` says what the tree does: libraries log and
  binaries, build scripts, examples and tests print; an error a caller
  branches on is an enum, a message only a person reads may be a
  `String`; the four shapes of unit tests; games' folders; the engine's
  shaders compiled in from `fanalor-render`. The release checklist and
  the pull request template ask for the conventions check.
- The hot-reload test's scratch game is `games/scratch-game`, its package
  named as its folder, no longer `games/scratch-game-<pid>`.
