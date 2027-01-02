### Added
- `fanalor-build`: `new_game::standalone::{refuses_engine, engines,
  release_tag}`, `Engine::released`, and `version::Version`, a release's tag.
- `cargo xtask release-check` fails a release that new projects are not made
  for.

### Changed
- Fanalor Hub makes new projects for its own minor only: 0.7's for 0.7.0 and
  the 0.7 releases after it. It no longer offers another version for one, and
  refuses one typed with what to use instead; before, it wrote a project that
  version could not open. To start a game on 0.6, use 0.6's Hub; this one
  opens and upgrades the project as before (guide, *A new project*).
- `cargo xtask new-game --standalone` refuses, before writing anything, an
  `--engine-path` to an engine that may not read what it writes, and the form
  without `--engine-path` in a checkout whose release is not out.
