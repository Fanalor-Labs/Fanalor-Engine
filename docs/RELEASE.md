# Releasing

How a version ships, so none ships half-done: 0.5.1 went out with every
site footer still saying "Fanalor Engine 0.5". Three parts:

- **The screen**: a *Release checklist* issue
  (`.github/ISSUE_TEMPLATE/release.md`), opened once per release. Its boxes
  are the whole release, by hand and by machine; it stays open until the
  last one is ticked.
- **The process**: this file, what each box means and how to do it.
- **The machine**: `cargo xtask release-check [--version X.Y.Z]`, every
  item that can be checked mechanically, each one `pass` or `FAIL` with
  its file and line. It defaults to the workspace's version. CI runs it on
  every pull request from a `release/*` branch.

The steps below are how 0.5.0 (`6b700bc`) and 0.5.1 (`6935a53`) were
released; the checklist issue is the same list as boxes.

## 1. Before the release PR

- **Every stage merged.** Each stage of the release is a row in the
  README's roadmap marked `done`, with its decision in `docs/decisions/`
  and its line in `docs/ARCHITECTURE.md`'s index. A stage that only fixes
  small things may have no decision; it is then listed in
  `stages_without_decision` in `docs/release-check.ron` (stage 168 is).
- **The dogfood pass**, the release's last stage: everything played
  together, not each stage alone in its tests — decision 162 for 0.5 and
  172 for 0.5.1 (`NNN-the-X-stages-played-together.md`). Under Xvfb on
  lavapipe (`LP_NUM_THREADS=1`) with the logger at `info`:
  - `cargo test --workspace` with `FANALOR_REQUIRE_GPU=1`, so no GPU test
    skips; the editor's bridge suites CI runs (`bridge`, `netplay`,
    `particle_preview`, `game_view`, `authoring`, `prefab_mode`,
    `prefab_variant`, `view3d`, `gizmo3d`, `place3d`);
  - the player on every scene in `assets/scenes`; every sample game alone
    as its own binary (platformer, breakout, dodge, arena, courtyard);
  - the networked ones hosted and on their dedicated servers, with bots;
  - the editor driven live on a sample and on both generated games
    (`cargo xtask new-game`, `--3d`);
  - the web builds CI builds, `cargo xtask guide`,
    `cargo xtask migrate --check` and `cargo xtask bench`;
  - wasm sizes measured against the last pass.

  What it finds is fixed with a test or written under the decision's
  **Not yet** and in `docs/superpowers/STATUS.md`.

## 2. The release PR

From a branch `release/X.Y.Z` off `main`, one commit per concern, as
0.5.1's PR was. Every item marked *(checked)* is one `release-check`
verifies.

- **Record the dogfood pass**: its decision, its README row, its index
  line.
- **Bump the version** *(checked)*: `[workspace.package] version` in the
  root `Cargo.toml`, then `cargo update --workspace` so every workspace
  entry in `Cargo.lock` follows and no dependency moves.
- **The README** *(checked)*: the status line
  (`> **Status: X.Y.Z — …**`) names the release; the roadmap has a
  paragraph `**Version X.Y.Z …** (stages A–B)` and plans from the next
  version on. Every stage in A–B has a `done` row and a decision, but the
  listed exceptions.
- **The other places that name the release** *(checked)*: the bug report
  template's example version (`or X.Y.Z -->`), and on a minor release
  SECURITY.md's supported line (`latest release (X.Y.x)`).
- **The changelog** *(checked)*: `[Unreleased]`'s entries move under
  `## [X.Y.Z] — YYYY-MM-DD` (an em dash, today's date), leaving an empty
  `## [Unreleased]` above it. An introduction says what the release is.
  Before 1.0 only a minor version may break an API: a **patch release with
  entries marked `**Breaking`** says so in its introduction ("This patch
  release breaks APIs", as 0.5.1's does), and each such entry sits under
  `### Changed` and says what to edit. The links at the bottom:
  `[X.Y.Z]: …/releases/tag/vX.Y.Z` and
  `[Unreleased]: …/compare/vX.Y.Z...HEAD`. On a minor release, a
  "Migrating from" section for what users must change.
- **The site, in English and in Spanish** *(checked, but the words)*:
  - every page's footer: `Fanalor Engine X.Y.Z · MIT`;
  - the home page: its structured data's `"version"`, the kicker
    (`Version X.Y.Z` / `Versión X.Y.Z`), the release button, the changelog
    card's first version, and on a minor the features heading
    ("What you get in X.Y");
  - the changelog pages: the release's entry, linked to its tag, and the
    description listing it first;
  - the roadmap pages: the current release in the lede, its stages in
    "Now", "Next" from the next version on;
  - on a minor release, the share card (`website/og.html`, `vX.Y`) and
    `website/assets/og.png` redrawn from it;
  - no page outside the changelog and the roadmap still names the
    previous release, and both languages have the same pages;
  - `python3 -I website/check.py website` passes.

  The words — what the entry and the roadmap say — are written by hand;
  the check only sees that the versions are there.
- **STATUS.md** *(checked)*: `docs/superpowers/STATUS.md` rewritten
  after the release: its title names it (`# After X.Y.Z — where to pick
  up`), what is by hand still (the tag, the phone), what is next and the
  release's **Not yet**s carried. Deleted instead when nothing is open.
- **The spec deleted** *(checked)*: the release's working spec under
  `docs/superpowers/specs/` (`X.Y.Z-….md`, or `X.Y-….md` for a minor),
  once its decisions hold what was built.
- **`cargo xtask release-check` passes**, locally and in the PR's CI.

## 3. After the merge, by hand

- **Tag the merge commit**: `git tag vX.Y.Z <merge commit>` and
  `git push origin vX.Y.Z`. The check fails on a pull request whose
  version is already tagged (it reads `git tag -l`; locally, run
  `git fetch --tags` first).
- **The GitHub release**, by hand on the tag: titled
  `Fanalor X.Y.Z`, notes **in Spanish and short** — a paragraph saying
  what the release is, then **Novedades**, a few bold-led bullets — and a
  link to the changelog's section for the full list. A patch release that
  breaks APIs says so.
- **The site deployed**: the Pages workflow ran on the merge; open
  fanalor.dev/Fanalor-Engine and `/es/` and see the new version in the
  footer and on the home page.

## 4. After the release

- **Real devices**, which CI cannot be:
  - the courtyard on a real phone, decision 171's checklist: an Android
    phone in Chrome and an iPhone in Safari, on the hosted page and on a
    local build — landscape, the left thumb walks (small push slow, full
    push runs), the right half looks, the tag button taps, portrait and a
    turn mid-touch, no page scroll, zoom, selection or long-press menu,
    sound from the first touch's lift; then networked, a
    `courtyard-server` on the LAN and the phone at
    `?join=ws://HOST:7778` beside a desktop player;
  - the templates' phone controls (decision 170b), the same few minutes;
  - every sample played by a person, natively and on the site: the
    platformer, breakout, dodge, the courtyard, the arena hosted and
    joined;
  - the editor on a real GPU: open a 2D and a 3D project, place, move,
    play, stop, undo, save, reopen.

  What fails becomes an issue, and a line in STATUS.md.
- **Delete merged branches**: `release/X.Y.Z` and the release's stage
  branches, on GitHub and locally (`git branch -d`).
- **Close the checklist issue** once every box is ticked.

## The rules file

`docs/release-check.ron` is the data the check reads, so a release edits
it, not the code:

- `spots`: every place that names the current release, as a line of text
  around `{version}` in the files it names. `Release` spots must name the
  release exactly (a footer); `Series` ones its release or its minor line
  (`0.5` for 0.5.1: the share card, whose picture is redrawn once a
  minor, and "What you get in 0.5"); `Listed` ones must list it among
  others (a changelog entry). Every file a spot matches must hold it. A
  new page that names the release gets a spot.
- `stale`: the pages searched for the previous release (and, on a minor,
  its minor line), and `historical`, the pages whose subject is history
  (the changelog and roadmap pages), where it may stay.
- `mirrors`: folders that hold the same pages in two languages.
- `stages_without_decision`: stages done with no decision of their own.
- The changelog's Breaking marker and the words that announce a patch
  release breaking APIs; the files and folders each check reads.

A spot that flags something not really stale is made more precise —
its text narrowed to the real current-release place — rather than
excepted.

## In CI

`.github/workflows/ci.yml`'s `release` job runs `cargo xtask
release-check` on every pull request whose head branch starts with
`release/`, with the full history so the tags are there; other pull
requests skip it. A release PR is not green until every mechanical item
holds; the checklist issue holds the rest.
