---
name: Release checklist
about: Opened once per release; every box ticked before it is closed
title: "Release X.Y.Z"
labels: release
---

<!--
One issue per release: it is the one screen that tracks it. docs/RELEASE.md
says what each box means and how to do it. Boxes marked (checked) are
verified by `cargo xtask release-check`, which CI runs on the release PR;
tick them when it passes. The rest are by hand.
-->

**Version:** X.Y.Z  ·  **Stages:** A–B  ·  **Release PR:** #  ·  **Branch:** `release/X.Y.Z`

## Before the release PR

- [ ] Every stage of the release merged: a `done` README row each, a decision each (or listed in `docs/release-check.ron`'s `stages_without_decision`), its line in ARCHITECTURE.md's index
- [ ] The dogfood pass (decision `NNN-the-X-Y-Z-stages-played-together.md`, as 162 and 172):
  - [ ] `cargo test --workspace` with `FANALOR_REQUIRE_GPU=1` on lavapipe, none skipped
  - [ ] the editor's bridge suites under Xvfb (`bridge`, `netplay`, `particle_preview`, `game_view`, `authoring`, `prefab_mode`, `prefab_variant`, `view3d`, `gizmo3d`, `place3d`)
  - [ ] the player on every scene in `assets/scenes`
  - [ ] every sample alone: platformer, breakout, dodge, arena, courtyard
  - [ ] arena and courtyard hosted and on their dedicated servers, with bots
  - [ ] the editor driven live on a sample and on both generated games (`new-game`, `--3d`)
  - [ ] the web builds' tests, `cargo xtask guide`, `cargo xtask migrate --check`, `cargo xtask bench`
  - [ ] wasm sizes measured against the last pass
  - [ ] what it found fixed with a test, or under its decision's **Not yet**

## The release PR (`release/X.Y.Z`)

- [ ] The dogfood pass recorded: decision, README row, index line
- [ ] Version bumped in `Cargo.toml`, `cargo update --workspace` (checked)
- [ ] README: status line names X.Y.Z, roadmap paragraph `**Version X.Y.Z …** (stages A–B)`, plans from the next version (checked)
- [ ] Bug report template's example version; SECURITY.md's supported line on a minor (checked)
- [ ] CHANGELOG (checked):
  - [ ] `## [X.Y.Z] — YYYY-MM-DD` under an empty `## [Unreleased]`
  - [ ] an introduction; a patch release with **Breaking** entries says it breaks APIs, each entry under Changed saying what to edit
  - [ ] the tag and compare links
  - [ ] on a minor: "Migrating from" the last one
- [ ] The site, English **and** Spanish:
  - [ ] every footer says `Fanalor Engine X.Y.Z` (checked)
  - [ ] the home page: version, kicker, release button, changelog card (checked); features heading on a minor (checked)
  - [ ] the changelog pages: the release's entry, written by hand, linked to its tag (checked)
  - [ ] the roadmap pages: current release, its stages under "Now", "Next" from the next version (lede and heading checked; words by hand)
  - [ ] on a minor: the share card `og.html` and `assets/og.png` redrawn from it (card checked)
  - [ ] nothing outside the changelog and roadmap names the previous version; both languages have the same pages (checked)
  - [ ] `python3 -I website/check.py website` (checked)
- [ ] `docs/superpowers/STATUS.md` rewritten for after X.Y.Z, or deleted (checked)
- [ ] The release's spec under `docs/superpowers/specs/` deleted (checked)
- [ ] `cargo xtask release-check` passes, locally and in CI; output pasted in the PR

## After the merge (by hand)

- [ ] Tag `vX.Y.Z` on the merge commit, pushed
- [ ] GitHub release `Fanalor X.Y.Z` on the tag: short notes **in Spanish** (a paragraph, then **Novedades**), the changelog linked; a patch that breaks APIs says so
- [ ] The site deployed: fanalor.dev/Fanalor-Engine and `/es/` show X.Y.Z

## After the release

- [ ] The courtyard on a real phone, decision 171's checklist: Android in Chrome and iPhone in Safari, hosted page and local build (walk, look, tag, portrait and a turn mid-touch, no scroll or zoom, sound on the first lift; then joined to a LAN `courtyard-server` at `?join=ws://HOST:7778`)
- [ ] The templates' phone controls (decision 170b) on the same phones
- [ ] Every sample played by a person, natively and on the site: platformer, breakout, dodge, courtyard; arena hosted and joined
- [ ] The editor on a real GPU: a 2D and a 3D project opened, place, move, play, stop, undo, save, reopen
- [ ] What failed filed as issues and noted in STATUS.md
- [ ] Merged branches deleted: `release/X.Y.Z` and the stage branches, remote and local
