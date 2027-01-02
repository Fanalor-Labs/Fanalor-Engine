# Conventions

Baseline is [RFC 430](https://rust-lang.github.io/rfcs/0430-finalizing-naming-conventions.html)
and the [Rust API Guidelines](https://rust-lang.github.io/api-guidelines/naming.html).
This file records what those leave open or where we are stricter, and
every rule in it is one the tree follows. Rules marked **(checked)** are
enforced by `cargo xtask conventions`, which CI and `release-check` run
([decision d157](decisions/d157-the-conventions-are-checked-by-cargo-xtask.md));
a reviewer checks the rest. A change that needs a new pattern either
follows a rule here or changes the rule in the same pull request.

## Names

| Item | Case | Example |
| --- | --- | --- |
| Crate / package | `kebab-case` | `fanalor-render` |
| Module / file | `snake_case` | `gpu_context.rs` |
| Type, trait, enum variant | `UpperCamelCase` | `GpuContext`, `LoadOp` |
| Function, method, field, variable | `snake_case` | `request_redraw` |
| Constant, static | `SCREAMING_SNAKE_CASE` | `MAX_FRAMES_IN_FLIGHT` |
| Shader file | `snake_case.wgsl` | `flat_color.wgsl` |

- Acronyms are one word: `GpuContext`, not `GPUContext`; `Uuid`, not `UUID`.
- A package's folder is the same string as the package —
  `crates/fanalor-render/`, `games/platformer/` — so a rename is one
  `git mv` and one `Cargo.toml` line **(checked)**. Cargo imports
  `fanalor-render` as `fanalor_render`; never rename a package to match
  its import.
- No package carries a `-rs` or `rust-` affix **(checked)**.
- **Dimension suffixes.** A type whose twin in the other dimension exists
  (or lands in the same release) carries `2D` / `3D`, uppercase `D`, on
  both sides: `Transform2D`/`Transform3D`. A new 3D component always
  carries `3D` (`MeshInstance3D`); a 2D one without a twin keeps its plain
  name (`Tilemap`); a shared one has none (`AudioSource`). Functions follow
  in `snake_case`: `world_matrix_2d`. A registered component's name is
  spelled only by its type's `NAME` const (`Transform2D::NAME`), never as a
  string literal. The full rules: "Naming" in
  [decisions/3d-overview.md](decisions/3d-overview.md).

## Folders

- The workspace root is a **virtual manifest**: no `src/` at the top level.
- An engine crate is `crates/<name>/`, a game `games/<name>/`; each keeps
  its own `src/`, even for a single file. A game keeps its own `assets/`
  and `build.ron` beside it (the platformer, the oldest, uses the root
  `assets/` and `platformer.build.ron`).
- The root `assets/` is the runtime data the editor, the player and the
  tests load: scenes, textures, fonts, audio, materials and their shaders.
  Never put assets inside a crate's `src/`. The engine's own shaders are
  code, not assets: `crates/fanalor-render/src/shaders/`, compiled in with
  `include_str!`.
- `docs/` holds prose. Code comments explain *why*; docs explain *shape*.

## Modules

- **One concept per file.** If a file needs "and" to describe it, split it.
- An engine crate's `lib.rs` declares its modules, re-exports its public
  surface and says what the crate is; it holds no function **(checked)**.
  A game's `lib.rs` is the exception: it holds the game's `Game` value,
  because a game is one value and its library is where the editor finds
  it.

  ```rust
  //! One-line crate purpose.

  mod context;
  mod renderer;

  pub use context::GpuContext;
  pub use renderer::Renderer;
  ```

- Aim for about 300 lines a module. One whose code — comments, blank lines
  and tests aside — passes 400 lines splits by concept **(checked)**; so
  does one that grows a second concept, whatever its length. Split before
  growing, in a move-only commit.
- A module with children is `foo.rs` beside `foo/`, never `foo/mod.rs`
  **(checked)**. The one `mod.rs` is `tests/<dir>/mod.rs` (or
  `benches/<dir>/mod.rs`): helpers several integration tests (benchmarks)
  share, which cargo would otherwise build as a target of its own.
- Every crate root (`lib.rs`, `main.rs`, `src/bin/*.rs`) opens with a `//!`
  header **(checked)**, as every module does. Every public item has a
  `///` doc comment: each library sets `#![warn(missing_docs)]` (or
  `deny`, `forbid`) **(checked)**, so clippy fails on one missing.

## Dependencies

All third-party versions live in the root `[workspace.dependencies]`. A
member writes `wgpu.workspace = true`, never a version **(checked)**: that
is how a workspace ends up compiling two copies of `wgpu`. A crate that
wraps a third-party API re-exports it (`pub use wgpu;`) so other crates do
not declare it; which crate owns which library is in `CLAUDE.md`'s hard
rules.

## Errors

- An error a caller branches on is an enum of the crate's own, with a
  `Display` that says what failed (`SceneError`, `ServerError`).
- A parse or validation failure only ever shown to a person — a material
  file, an audio layout, the render settings — may be a `String` that
  names what is wrong and where. Nobody matches on an error's text: once a
  caller needs to branch on it, it becomes an enum.
- No `.unwrap()` outside tests **(checked)**; `.expect("why it cannot
  fail")` where the invariant is real. Panicking is for unrecoverable
  startup failures (no GPU adapter), with a message that says what failed.

## Public types a patch may grow

From 0.6.0 a 0.6.x patch keeps the API
([decision 173b](decisions/173b-from-0-6-a-patch-keeps-the-api.md); CI's
`semver` job checks it):

- Every public error enum and error struct of an engine library is
  `#[non_exhaustive]` — an error is anything with an `impl Error` or in
  the `E` of a public `Result<_, E>`, whatever its name — and so is
  every settings, params, config, options or limits struct whose fields
  are all public, sub-settings included, and a step's or frame's output
  a patch is likely to grow (`Overlaps`, `FiredEvents`). A component is
  not — it grows in a minor, and a scene literal is how a game builds it
  — nor is a pass's input that mirrors one (`PostSettings`), nor a
  struct with a private field already (`Tick`).
- Each marked type carries a `compile_fail` doctest that a literal of it
  (a struct) or a `match` naming every variant (an enum) does not
  compile from outside the crate; the doctest must compile once the mark
  is taken away, or it pins nothing.
- A marked struct a game builds has a constructor taking what has no
  sensible default, or `Default`, and `with_…` setters for its public
  fields:
  `WindowConfig::new(title).with_size(1280, 720)`.

## Logging and printing

Library code logs through the `log` crate and never prints **(checked)**:
the program that links it decides where its messages go. Targets come from
the module path, so `RUST_LOG=fanalor_render=debug` just works. Printing is
for:

- a binary's own output — `src/main.rs`, `src/bin/`, and the `cli` module a
  library shares between its binaries' mains (`fanalor_server::cli`):
  `--help` text, a CLI tool's report (`xtask`, `fanalor-bench`);
- build scripts, whose `cargo::` lines are cargo's protocol;
- examples, whose output is the point;
- tests, and the test-support crate `fanalor-testkit` (a package named
  `…-testkit`): libtest captures what a test prints and shows it when the
  test fails.

## Comments and lints

Comment the non-obvious: why a branch exists, why an API is used oddly,
what invariant holds. Do not narrate what the code says.

```rust
// Android and iOS resume more than once; only the first pass builds.
if self.window.is_some() {
    return;
}
```

Clippy is clean under `-D warnings`. A lint that is wrong for one item
gets `#[allow(...)]` on that item with a `//` comment saying why
**(checked)**: on the attribute's line, or a block of `//` lines right
above it (other attributes may sit between). A comment trailing other code
or code commented out does not count; `#[cfg_attr(..., allow(...))]` is an
allow too. `#[expect(..., reason = "...")]` carries its why; an `expect`
without `reason` takes a comment like an allow. Never a crate-wide
`#![allow]` in `lib.rs` or `main.rs` **(checked)**.

## Tests

- **Unit tests** sit beside the code they test, in one of four shapes:
  inline, `#[cfg(test)] mod tests { … }`; moved to `<module>/tests.rs`
  (`#[cfg(test)] mod tests;`) once they outgrow the file; a second set on
  another topic in `<module>/<topic>_tests.rs`; and, when `tests.rs` itself
  outgrows one file, its topics in `<module>/tests/<topic>.rs`, declared
  by `tests.rs` (`mod topic;`). Every module a test file declares is test
  code.
- **Integration tests** are `tests/*.rs` in the crate or game, one file
  per behaviour: a file splits on a second behaviour, not on its length.
  Helpers they share are a `tests/<dir>/` module. One behaviour with many
  cases may keep them in parts, `tests/<test>/<part>.rs`, declared by
  `tests/<test>.rs` with `#[path = "<test>/<part>.rs"]` (a test's root
  finds its modules beside it, not in a folder of its name): still one
  test binary, as `tests/character.rs` in both physics crates.
- Anything needing a GPU skips without an adapter, so CI without one
  passes; `FANALOR_REQUIRE_GPU=1` makes a skip a failure.
- Test code may `unwrap()` and print. Examples and `fanalor-testkit` may
  print (above) but not unwrap: people copy the one and call the other.

## Git

- Branch off `main`: `feature/<topic>`, `fix/<topic>`, `refactor/<topic>`,
  `perf/<topic>`, `docs/<topic>`, `ci/<topic>`; a release is
  `release/X.Y.Z` ([RELEASE.md](RELEASE.md)). Never commit straight to
  `main`.
- `support/X.Y` is the last minor's branch while the next one is built: a
  fix for it branches off it and its pull request goes to it. It is never
  committed to straight either; each release on it is merged into `main`
  from `merge/X.Y.Z` (RELEASE.md, "A patch while the next minor is
  built").
- [Conventional Commits](https://www.conventionalcommits.org/), scope = the
  crate without its `fanalor-` prefix (`render`, `xtask`, a game's name),
  or `docs`, `ci`, `website`:

  ```
  feat(render): add render pipeline and WGSL shader loading
  fix(core): skip redraw while the window is minimised
  ```

- Subject imperative, no trailing period, 50 characters or fewer; a body
  only when the *why* is not obvious from the diff. A split or a move is
  a move-only commit of its own.

## Before a commit, before a pull request

```sh
cargo fmt --all
cargo clippy -p <crate> --all-targets -- -D warnings   # each crate changed
cargo test -p <crate>                                  # each crate changed
cargo xtask conventions
```

Before a pull request, and for a change to a shared surface, clippy runs
on the whole workspace (`--workspace`), as CI does. A user-visible change
adds its changelog fragment, `changelog/unreleased/<topic>.md`
([decision d156](decisions/d156-the-changelog-is-a-file-per-release-and-a.md)),
which `cargo xtask changelog check` checks.

## Performance

The engine's hot paths — the sprite batch, tilemap meshing, physics steps,
UI and text layout, scene parsing, a headless frame — are timed by
`crates/fanalor-bench`, and CI's `bench` job fails a pull request that
makes one slower than its own threshold
([decision d150](decisions/d150-benchmarks-are-an-in-house-harness-compared-base.md),
stage 107). To check a change first, time the base, then the change, on
one machine:

```sh
git switch main
cargo xtask bench --runs 3 --save target/bench/base.json
git switch my-branch
cargo xtask bench --runs 3 --compare target/bench/base.json
```

`--runs 3` keeps each benchmark's best of three runs — a busy machine only
ever adds time — and `--compare` fails when one regressed; `--filter`,
`--threshold` and `--quick` narrow it (`cargo xtask --help`). Reports from
two machines, or from a debug build, are refused rather than compared. A
new hot path gets a benchmark in `crates/fanalor-bench/src/suite/` that
builds its own input in code, so its number moves only when the code it
times does.
