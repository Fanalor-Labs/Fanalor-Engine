# The conventions are checked by `cargo xtask conventions`

After 0.5.2. The user asked for `docs/CONVENTIONS.md` read against the
whole tree: is every rule followed, is the file correct and simple, and
what keeps it true. This records what the audit found, which side moved
for each mismatch and why, and the check that now runs on every pull
request and every release.

## What was audited

Every rule of the old file, against all 27 members under `crates/` and
`games/` (2,100 Rust files) and their manifests: casing, acronyms, the
folder and package names, the folder rules, `lib.rs`, module size,
`mod.rs`, dependencies, errors, `unwrap`, logging, comments, `#[allow]`,
tests, git and the pre-commit steps. Already followed, and now said once:
casing and acronyms, shader names, no version in a member's manifest, no
`.unwrap()` outside tests, no `-rs` affix.

## Each mismatch, and which side moved

| Rule | Found | Moved |
| --- | --- | --- |
| A comment on every `#[allow]` | 47 allows without one: GPU passes' and solver steps' `too_many_arguments`, re-exported deprecated 0.4 aliases, test helpers several binaries share in part | **Code**: a `//` why on each (comments only) |
| Every crate root has a `//!` header | `fanalor-editor`'s `main.rs` had none | **Code** |
| Each library sets `#![warn(missing_docs)]` (`CLAUDE.md`) | `fanalor-jobs` did not; its items were all documented already | **Code**: the attribute added |
| `lib.rs` holds no logic | `fanalor-server` (18 functions), `fanalor-replication` (the `Replication` enum's methods), `fanalor-testkit` (9) | **Code**, move-only: each concept to its own file, every public path re-exported. The rule now says *engine* crates: a game's `lib.rs` holds its `Game` value on purpose — a game is one value, and its library is where the editor finds it |
| Split around 300 lines | "roughly 300" checked nothing; by total length ~30 modules sat at 300–360 and `fanalor-bridge/src/protocol.rs` at 458 | **Doc**: aim at 300; a module whose *code* — comments, blank lines and tests aside — passes 400 must split. `protocol.rs` is one serde enum of the bridge's 50 commands, 245 lines of code and the rest their docs; splitting it would change its wire format and every match on it. `fanalor-physics2d/src/continuous.rs` (402 lines, under 400 of code) stays whole: a move-only split of it made CI's `lag/record/100-entities` benchmark 15 % slower on the runners' CPU twice (not on another Xeon), a code-layout effect in the crate's release build, so it was undone |
| Directory and package are one string | `games/platformer` was the package `fanalor-platformer`, the project's old prefix; every other game is named as its folder | **Code**: the package, library and binary are `platformer`. Nothing depended on the prefix: the web build renames the wasm `game_bg.wasm`, no save or asset path uses the package, and decision 169 only cited the mismatch as a case its folder check missed. Released changelogs and decisions keep the old name as history |
| "Never `println!`" | Printing in every CLI (`xtask`, `fanalor-bench`, the player's, the server's and the MCP server's usage), build scripts and examples — all right — and in two libraries: `fanalor_server::cli` (the `main` the server binaries share) and `fanalor-testkit`'s kept-folder message | **Doc**: libraries log; a binary's own output (`main.rs`, `src/bin/`, a library's `cli` module), build scripts, examples and tests print, and `fanalor-testkit` is test code (a test has no logger; libtest shows what a failed test printed) |
| "Library crates return `Result` with their own error enum" | 36 public library functions return `Result<_, String>`: parse and validation messages (material and clip files, audio layout, render settings, sorting layers, bridge) | **Doc**: an error a caller branches on is an enum; a message only a person reads may be a `String` naming what and where. No caller matches on an error's text (searched: every `Err(e) if …` guard tests an `io::ErrorKind`) |
| "Unit tests live in `#[cfg(test)] mod tests`" | That shape in 560 files, `<module>/tests.rs` 162, `<module>/<topic>_tests.rs` 32, and 55 `<module>/tests/<topic>.rs` (16 folders) declared by a `tests.rs`; `tests/<dir>/mod.rs` in 6 crates; 3 integration tests split into `tests/<test>/<part>.rs` through `#[path]` | **Doc**: the four shapes, `tests/<dir>/mod.rs` as the one `mod.rs` (cargo builds any other file in `tests/` as a test), and the `#[path]` parts of one test |
| Folders | No word on `games/`; "shaders" listed as root-`assets/` data, but the engine's shaders are `include_str!`'d from `crates/fanalor-render/src/shaders/` and `assets/shaders/` held only a `.gitkeep` | **Doc** for both; the empty folder removed |
| "Before every commit: `cargo test --workspace`" | Contradicted `CLAUDE.md` (tests scoped to what changed; workspace clippy before a PR); no word on the changelog fragment | **Doc**: aligned with `CLAUDE.md`, the fragment (d156) and the new check |
| Branch names | `perf/`, `ci/` and `release/X.Y.Z` in use, unlisted | **Doc** |

`CLAUDE.md` keeps its hard-rule summary, now pointing at
`CONVENTIONS.md` for the full rules; its "never `println!`" says
"libraries". `CONVENTIONS.md` came out shorter, one statement per rule,
each marked **(checked)** when the machine checks it.

## The check

`cargo xtask conventions` walks every member under `crates/` and
`games/` (not `target/`, `node_modules/` or `new-game`'s template) and
prints each violation as `path:line: rule: message`, failing if there is
one. Eleven rules, one file each under `crates/xtask/src/conventions/rules/`:
`unwrap`, `print`, `pinned-version`, `package-name`, `crate-affix`,
`mod-rs`, `module-size`, `allow-comment`, `crate-doc`, `missing-docs`,
`lib-logic`. It
runs in CI's Linux job beside `changelog check` (even when clippy failed)
and as `release-check`'s **Conventions** section, one failed item per
violation, so a release cannot ship with one.

**How it reads code.** Each file is lexed line by line with comments and
the inside of string and character literals blanked, so a message saying
`.unwrap()` or a doc comment's `println!` is not code. A `#[cfg(test)]`
item is test code from its attribute to the item's end: its closing brace
or semicolon, or the comma after a field, a variant or a match arm.
Each file is placed in its target by following `mod name;` from the
library's and each binary's root, so a module declared under
`#[cfg(test)]` or by a test file is a test file and a binary's modules
are the binary's. The tree is clean with no allowlist; the `print` rule
leans on two names the file states as conventions — the `cli` module of a
library's root is binary code, and a `…-testkit` package prints as tests
do (it may not unwrap).

**Why in-house, as the changelog check is.** Clippy has
`print_stdout`, `unwrap_used` and `mod_module_files`, but per crate,
with no idea that `main.rs` may print and `lib.rs` may not in the same
crate, or which modules only tests compile, and it knows nothing of
manifests, folder names or `#[allow]` comments; `cargo-deny` and
`cargo-machete` check other things. Each rule here is a page of code over
a reader that knows this workspace's layout, and it adds no dependency:
`toml_edit`, which reads manifests here already, parses `Cargo.toml`.

**Rejected**: a full Rust parser (`syn`) — a new dependency for the
dozen token shapes these rules look at; an allowlist file — every rule
that would have needed one was a rule or code to fix; counting a
module's total lines — it would split the bridge's documented protocol
enum and reward deleting doc comments.

## The checklists

`CLAUDE.md`'s commands and "Before calling work done", the pull request
template and the release checklist issue each gained the step, and
`docs/RELEASE.md` says it: `cargo xtask conventions` clean, and
`CONVENTIONS.md` read against what the release added — a new pattern
either follows a rule or the rule changes in the same pull request.

**Pinned by**: `crates/xtask/src/conventions/` — each rule's tests on
small in-memory members (a violation caught at its line, the allowed
cases left alone), the lexer's literals and comments, `#[cfg(test)]`
spans, the module tree's targets, the walk over a scratch workspace, and
`the_workspace_follows_its_conventions` over this repository;
`crates/xtask/src/release_check/conventions.rs` — a clean tree passes, an
`unwrap` fails at its line.

## Not yet

- The rules a reviewer still checks: one concept per file, names, the
  dimension suffixes, the error shape, comments that explain why.
- `print` and `unwrap` read code line by line, not as syntax: a macro
  that expands to a print, or `unwrap` reached through a helper, is not
  seen.
- Integration test files over 400 lines (several in `tests/`) are left to
  the "one behaviour per file" rule, which no machine checks.
