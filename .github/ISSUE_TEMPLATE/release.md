---
name: Release checklist
about: Opened once per release; every box ticked before it is closed
title: "Release X.Y.Z"
---

<!--
One issue per release: it is the one screen that tracks it. docs/RELEASE.md
says what each box means and how to do it. Boxes marked (checked) are
verified by `cargo xtask release-check`, which CI runs on the release PR;
tick them when it passes. The rest are by hand. A patch of the last minor
while the next is built is released on `support/X.Y`: read that for `main`
("A patch while the next minor is built" there).
-->

**Version:** X.Y.Z  ·  **Stages:** A–B (or none)  ·  **Release PR:** #  ·  **Branch:** `release/X.Y.Z`

## Before the release PR

- [ ] Every stage of the release merged (a release with no stages has none): a `done` README row each, a decision each (or listed in `docs/release-check.ron`'s `stages_without_decision`), its line in ARCHITECTURE.md's index
- [ ] The dogfood pass (a release with no stages: a lighter one, `cargo test --workspace`, `node website/test/phone.mjs`, `cargo xtask guide` and the wasm sizes, its results in the PR body, no decision), decision `NNN-the-X-Y-Z-stages-played-together.md` (the version's dots as dashes, as `162-the-0-5-…` and `172-the-0-5-1-…`):
  - [ ] `cargo test --workspace` with `FANALOR_REQUIRE_GPU=1` on lavapipe, none skipped (`LP_NUM_THREADS=1` only on Mesa older than 26.3)
  - [ ] the editor's bridge suites under Xvfb (`bridge`, `netplay`, `particle_preview`, `game_view`, `authoring`, `prefab_mode`, `prefab_variant`, `view3d`, `gizmo3d`, `place3d`)
  - [ ] the player on every scene in `assets/scenes`
  - [ ] every sample alone: platformer, breakout, dodge, arena, courtyard
  - [ ] arena and courtyard hosted and on their dedicated servers, with bots
  - [ ] the editor driven live on a sample and on both generated games (`new-game`, `--3d`)
  - [ ] the web builds' tests, `cargo xtask guide`, `cargo xtask migrate --check`
  - [ ] the benchmarks against the previous release's tag (`RUSTFLAGS="$(cat <this worktree>/crates/fanalor-bench/rustflags.txt)" cargo xtask bench --save` in a worktree of it, so it builds with this release's bench flags, then `--compare` here; docs/RELEASE.md): CI only compares with the merge base
  - [ ] wasm sizes measured against the last pass, recorded in the dogfood decision and in `docs/WEB.md`
  - [ ] what it found fixed with a test, or under its decision's **Not yet**
- [ ] On a minor release, the docs as built (as README rows 87, 110, 131, 163): guide chapters for its stages, ARCHITECTURE.md's overview and crate tables, `3d-overview.md`'s table "as built"

## The release PR (`release/X.Y.Z`)

- [ ] The dogfood pass recorded: decision, README row, index line (a release with no stages: in the PR body)
- [ ] Version bumped in `Cargo.toml`, `cargo update --workspace` (checked; the branch name's version is the one CI checks)
- [ ] `crates/fanalor-build/template/since.txt`: the engine new projects are made for is X.Y.Z or an earlier patch of its minor (checked)
- [ ] README: status line names X.Y.Z, roadmap paragraph `**Version X.Y.Z …** (stages A–B)`, or `(no stages)` for a release with none, plans from the next version (checked)
- [ ] Bug report template's example version; the guide's standalone tag; SECURITY.md's supported line on a minor (checked)
- [ ] Changelog (checked):
  - [ ] `cargo xtask changelog release X.Y.Z` run: the fragments assembled into `changelog/<major>.x/<major>.<minor>/X.Y.Z.md` under `## [X.Y.Z] — YYYY-MM-DD`, its line and the tag and compare links in `CHANGELOG.md`, `changelog/unreleased/` empty
  - [ ] its `TODO: intro` replaced by an introduction; a release semver lets break nothing (a patch, a minor past 1.0) that has **Breaking** entries says it breaks APIs, each entry under Changed saying what to edit
  - [ ] on a minor: "Migrating from" the last one
- [ ] The site, English **and** Spanish:
  - [ ] every footer says `Fanalor Engine X.Y.Z` (checked)
  - [ ] the home page: version, kicker, release button, changelog card (checked); features heading on a minor (checked)
  - [ ] the changelog pages: the release's entry, written by hand, linked to its tag (checked) and to its changelog file ("Full notes" / "Notas completas")
  - [ ] the roadmap pages: current release, its stages under "Now", "Next" from the next version (lede and heading checked; words by hand)
  - [ ] on a minor: the share card `og.html` and `assets/og.png` redrawn from it (card checked)
  - [ ] the home page's changelog and roadmap cards say what this release is (words by hand)
  - [ ] nothing outside the changelog and roadmap names an older version; every language has the same pages (checked)
  - [ ] `python3 -I website/check.py website` (checked)
- [ ] `docs/superpowers/STATUS.md` rewritten for after X.Y.Z, or deleted (checked)
- [ ] The release's spec and plans under `docs/superpowers/specs/` and `plans/` deleted (checked)
- [ ] The conventions: `cargo xtask conventions` clean (checked), and `docs/CONVENTIONS.md` read against what the release added — a new pattern either follows a rule or the rule changed in the same PR
- [ ] `cargo xtask release-check` passes, locally and in CI; output pasted in the PR
- [ ] The PR's whole CI green: clippy and tests on Linux and Windows, the editor's bridge suites, the web job with its wasm size budget, the benchmarks' regression check, the 3D physics gate

## After the merge (by hand)

- [ ] `main`'s CI green on the commit, bench included (a fix that had to follow the merge, as #193 for 0.5.0, makes its merge the commit)
- [ ] Tag `vX.Y.Z` on that commit, pushed
- [ ] A project made on the tag (`cargo xtask new-game … --standalone …` with no `--engine-path`), 2D and 3D, builds, tests and migrates clean
- [ ] GitHub release `Fanalor X.Y.Z` on the tag: short notes **in English**, as from 0.6.2 on (a paragraph, then **What's new**), the release's changelog file linked at the tag; a release that breaks APIs semver says it may not says so
- [ ] Set as the latest release, unless a newer minor is out
- [ ] Fanalor Hub attached to the release by `hub-release.yml`: the Windows `.zip` and the Linux `.tar.gz`, its run green
- [ ] Released on `support/X.Y`: `vX.Y.Z` merged into `main` from `merge/X.Y.Z`, with a merge commit
- [ ] The site deployed: fanalor.dev/Fanalor-Engine and `/es/` show X.Y.Z

## After the release

- [ ] The courtyard on a real phone: all 7 items of decision 171's checklist (`docs/decisions/171-the-courtyard-plays-on-a-phone-its-stick-is-its-speed.md`), on Android in Chrome and iPhone in Safari, hosted page and local build
- [ ] The templates' phone controls (decision 170b) on the same phones
- [ ] Every sample played by a person, natively and on the site: platformer, breakout, dodge, courtyard; arena hosted and joined
- [ ] The editor on a real GPU: a 2D and a 3D project opened, place, move, play, stop, undo, save, reopen
- [ ] What failed filed as issues and noted in STATUS.md
- [ ] Merged branches deleted: `release/X.Y.Z` and the stage branches, remote and local
