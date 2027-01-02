# Releasing

How a version ships, so none ships half-done: 0.5.1 went out with every
site footer still saying "Fanalor Engine 0.5". Three parts:

- **The screen**: a *Release checklist* issue
  (`.github/ISSUE_TEMPLATE/release.md`), opened once per release. Its boxes
  are the whole release, by hand and by machine; it stays open until the
  last one is ticked.
- **The process**: this file, what each box means and how to do it.
- **The machine**: `cargo xtask release-check [--version X.Y.Z]
  [--offline]`, every item that can be checked mechanically, each one
  `pass` or `FAIL` with its file and line. It defaults to the workspace's
  version. CI runs it on every pull request from a `release/*` branch.

The steps below are how 0.5.0 and 0.5.1 were released; the checklist
issue is the same list as boxes. 0.5.1's release PR merged as
`6935a53`, and `v0.5.1` is that commit. 0.5.0's release PR merged as
`6b700bc` (#192), but `v0.5.0` is `a917719`, the merge of #193 (the
bench job's crash under lavapipe) after it: the tag goes on the commit
whose CI on `main` is green, bench included, which is not always the
release PR's merge.

These steps release from `main`. A patch of the last minor, once `main`
holds work it may not ship, takes the same steps on the minor's own
branch: ["A patch while the next minor is built"](#a-patch-while-the-next-minor-is-built).

## 1. Before the release PR

- **Every stage merged.** Each stage of the release is a row in the
  README's roadmap marked `done`, with its decision in `docs/decisions/`
  and its line in `docs/ARCHITECTURE.md`'s index. A stage that only fixes
  small things may have no decision; it is then listed in
  `stages_without_decision` in `docs/release-check.ron` (stage 168 is).
  A release with no stages of its own, a patch of fixes merged as pull
  requests (0.5.2), has none to merge.
- **The dogfood pass**, the release's last stage: everything played
  together, not each stage alone in its tests. Its decision is
  `NNN-the-X-Y-Z-stages-played-together.md`, the version's dots as
  dashes: `162-the-0-5-stages-played-together.md` for 0.5,
  `172-the-0-5-1-stages-played-together.md` for 0.5.1. Under Xvfb on
  lavapipe with the logger at `info` (`LP_NUM_THREADS=1` only on a Mesa
  older than 26.3, decision 164):
  - `cargo test --workspace` with `FANALOR_REQUIRE_GPU=1`, so no GPU test
    skips; the editor's bridge suites CI runs (`bridge`, `netplay`,
    `particle_preview`, `game_view`, `authoring`, `prefab_mode`,
    `prefab_variant`, `view3d`, `gizmo3d`, `place3d`);
  - the player on every scene in `assets/scenes`; every sample game alone
    as its own binary (platformer, breakout, dodge, arena, courtyard);
  - the networked ones hosted and on their dedicated servers, with bots;
  - the editor driven live on a sample and on both generated games
    (`cargo xtask new-game`, `--3d`);
  - the web builds CI builds, `cargo xtask guide` and
    `cargo xtask migrate --check`;
  - **the benchmarks against the previous release**, not only the merge
    base CI compares with: the previous tag's suite in a worktree
    (`git worktree add ../prev vX.Y.Z` and, there,
    `cargo xtask bench --save ../prev.json`), then
    `cargo xtask bench --compare ../prev.json` on the release branch. A
    tag's own `cargo xtask bench` builds as that tag did: 0.6.0's dogfood
    compares v0.5.3 built `--release` with 0.6.0 built with the `bench`
    profile (thin LTO, one codegen unit; decision 173b), so it measures
    the profile with the code and says so; from 0.6.0 on both sides use
    the profile. The bench flags (`crates/fanalor-bench/rustflags.txt`,
    every function on 64 bytes; decision d160) are not a profile setting,
    and a tag before them builds without: give the tag's run the release
    branch's flags, so both sides build alike —
    `RUSTFLAGS="$(cat <release worktree>/crates/fanalor-bench/rustflags.txt)" cargo xtask bench --save ../prev.json`.
    A tag's xtask passes `RUSTFLAGS` on to cargo (0.6.1's sets nothing of
    its own); one with the file adds the same flags again, which rustc
    takes;
  - **wasm sizes** measured against the last pass, and recorded in two
    places: the dogfood decision and `docs/WEB.md`'s "Compress" paragraph
    (where 162's and 172's numbers are).

  What it finds is fixed with a test or written under the decision's
  **Not yet** and in `docs/superpowers/STATUS.md`.
- **A release with no stages** has no dogfood stage and no decision of
  its own; its pass is lighter, as 0.5.2's was: `cargo test --workspace`
  with `FANALOR_REQUIRE_GPU=1`, the site's phone test
  (`node website/test/phone.mjs`) and `cargo xtask guide`, the wasm
  sizes in `docs/WEB.md` when they can be built, and the results in the
  release PR's body.
- **On a minor release, the docs as built**, as the release stages did
  (README rows 87, 110, 131 and 163): the guide's chapters for the
  release's stages (`docs/guide/`), `docs/ARCHITECTURE.md`'s overview and
  crate tables, and `docs/decisions/3d-overview.md`'s stage table "as
  built".

## 2. The release PR

From a branch `release/X.Y.Z` off `main`, one commit per concern, as
0.5.1's PR was. Every item marked *(checked)* is one `release-check`
verifies.

- **Record the dogfood pass**: its decision, its README row, its index
  line.
- **Bump the version** *(checked)*: `[workspace.package] version` in the
  root `Cargo.toml`, then `cargo update --workspace` so every member's
  entry in `Cargo.lock` follows and no dependency moves.
- **The engine new projects are made for** *(checked)*:
  `crates/fanalor-build/template/since.txt` names X.Y.Z or an earlier patch
  of its minor, or `new-game --standalone` and Fanalor Hub refuse their own
  release. A change to the template writes there the release it ships in, so
  on a new minor it is X.Y.0
  ([decision 195a](decisions/195a-a-new-project-is-made-for-the-engines-that-read-it.md)).
- **The README** *(checked)*: the status line
  (`> **Status: X.Y.Z — …**`) names the release; the roadmap has a
  paragraph `**Version X.Y.Z …** (stages A–B)` and plans from the next
  version on. Every stage in A–B has a `done` row and a decision, but the
  listed exceptions. A release with no stages declares `(no stages)` in
  place of the range (`**Version 0.5.2 fixes what a phone found** (no
  stages)`); the check then has no rows to see, and fails a paragraph
  that names both or neither.
- **The other places that name the release** *(checked)*: the bug report
  template's example version (`or X.Y.Z -->`), the guide's examples of
  a standalone game's engine tag (`tag = "vX.Y.Z"` in
  `docs/guide/03-first-game.md`, the Hub's list in `00-hub.md`), which
  the template and the Hub take from the workspace's version, and on a
  minor release SECURITY.md's supported line (`latest release (X.Y.x)`).
- **The changelog** *(checked)*: `cargo xtask changelog release X.Y.Z`
  (`--date YYYY-MM-DD`, default today in UTC) assembles every fragment
  under `changelog/unreleased/` into the release's file,
  `changelog/<major>.x/<major>.<minor>/X.Y.Z.md` (0.5.1's is
  `changelog/0.x/0.5/0.5.1.md`): the heading `## [X.Y.Z] — YYYY-MM-DD`,
  then each Keep a Changelog section in order, entries by fragment name.
  It adds the release's line to `CHANGELOG.md`'s list, the
  `[X.Y.Z]: …/releases/tag/vX.Y.Z` link (in the index, and at the end of
  the release's file so its heading is a link), `[Unreleased]` comparing
  from the newest release, and deletes the fragments. X.Y.Z is the next
  patch of a minor already released (the newest, or an older one, whose
  line then goes in its place in the list) or the next minor or major
  after the newest release; it refuses, writing nothing, any other
  version (one released, one that skips), a file that exists, no
  fragment, or a changelog `check` fails on. A fragment merged
  to `main` while the release PR is open fails its "no fragment left"
  item: freeze `main` while the release PR is open, or merge `main` into
  the release branch and fold the new fragments in by hand (`changelog
  release` refuses a file that exists). Then, by hand, in that file: the `TODO: intro` line becomes an
  introduction that says what the release is (the check fails until it
  does); entries may be regrouped or reworded, as 0.5.0's were into
  subsystems. Breaking an API follows semver: a new major may, and before
  1.0 a new minor; a patch, or a minor past 1.0, may not. A release that
  may not and has entries marked `**Breaking` says so in its introduction
  ("This patch release breaks APIs", as 0.5.1's does), and each such
  entry sits under `### Changed` and says what to edit. On a minor
  release, a "Migrating from" section for what users must change.
  From 0.6.0 a patch keeps the API by machine too: CI's `semver` job
  compares a patch's release PR with the newest tag of its minor (below,
  "In CI"); a patch is not released red.
- **The site, in English and in Spanish** *(checked, but the words)*:
  - every page's footer: `Fanalor Engine X.Y.Z · MIT`;
  - the home page: its structured data's `"version"`, the kicker
    (`Version X.Y.Z` / `Versión X.Y.Z`), the release button, the changelog
    card's first version, and on a minor the features heading
    ("What you get in X.Y"); the changelog and roadmap cards' words;
  - the changelog pages: the release's entry, linked to its tag, its
    paragraph ending with a link to its changelog file on `main` ("Full
    notes" / "Notas completas"), and the description listing it first;
  - the roadmap pages: the current release in the lede, its stages in
    "Now", "Next" from the next version on;
  - on a minor release, the share card (`website/og.html`, `vX.Y`) and
    `website/assets/og.png` redrawn from it;
  - no page outside the changelog and the roadmap still names an older
    release, and every language has the same pages;
  - `python3 -I website/check.py website` passes.

  The words — what the entry, the cards and the roadmap say — are written
  by hand; the check only sees that the versions are there.
- **STATUS.md** *(checked)*: `docs/superpowers/STATUS.md` rewritten
  after the release: its title names it (`# After X.Y.Z — where to pick
  up`), what is by hand still (the tag, the phone), what is next and the
  release's **Not yet**s carried. Deleted instead when nothing is open.
- **The spec and plans deleted** *(checked)*: the release's working files
  under `docs/superpowers/specs/` and `plans/` (`X.Y.Z-….md`, or
  `X.Y-….md` for a minor), once its decisions hold what was built.
- **The conventions** *(checked, but the reading)*: `cargo xtask
  conventions` is clean (release-check runs it, under **Conventions**),
  and, by hand, `docs/CONVENTIONS.md` read against what the release
  added: a new pattern either follows a rule or the rule changed in the
  same pull request, so the file keeps saying what the tree does
  (decision d157).
- **`cargo xtask release-check` passes**, locally and in the PR's CI.
- **The PR's whole CI is green**, not only the release check: clippy and
  tests on Linux and Windows, the editor's bridge suites, the web job
  with its wasm size budget, the benchmarks' regression check and the 3D
  physics gate.

## 3. After the merge, by hand

- **`main`'s CI is green on the commit**, bench included; if a fix had to
  follow the merge (as #193 did for 0.5.0), its merge is the commit.
- **Tag that commit**: `git tag vX.Y.Z <commit>` and
  `git push origin vX.Y.Z`. The check reads origin's tags
  (`git ls-remote --tags origin`) and fails on a version already tagged
  there; `--offline` reads the local ones instead.
- **A new project on the tag**: in a checkout of it, `cargo xtask new-game
  tag-trial --standalone ../tag-trial` with no `--engine-path`, and `--3d`
  beside it; each builds, passes `cargo test --workspace` and `cargo xtask
  migrate --check`. CI builds them by path only.
- **The GitHub release**, by hand on the tag, set as the latest release
  (the site's buttons open `releases/latest`) unless a newer minor is
  out: titled
  `Fanalor X.Y.Z`, notes **short and in English** (from 0.6.2 on;
  0.5.1's to 0.6.1's were in Spanish, 0.5.0's in English) — a paragraph
  saying what the release is, then **What's new**, a few bold-led
  bullets — and a link to the release's
  changelog file for the full list, pinned to the tag
  (`…/blob/vX.Y.Z/changelog/<major>.x/<major>.<minor>/X.Y.Z.md`; notes
  up to 0.5.1 link `blob/vX.Y.Z/CHANGELOG.md#…`, which the tag keeps). A
  release that breaks APIs where semver says it may not says so.
- **Fanalor Hub attached**: publishing the release runs
  `.github/workflows/hub-release.yml`, which builds `fanalor-hub` with the
  `dist` profile on Windows and Linux and attaches
  `fanalor-hub-vX.Y.Z-windows-x86_64.zip` and
  `fanalor-hub-vX.Y.Z-linux-x86_64.tar.gz` (stage 185). See both on the
  release once it is green; a failed run is run again from its page, the
  upload replaces what is there. Before a release, the workflow run by
  hand (`workflow_dispatch`) builds the same archives without attaching
  them: a dry run.
- **The site deployed**: the Pages workflow ran on the merge; open
  fanalor.dev/Fanalor-Engine and `/es/` and see the new version in the
  footer and on the home page.

## 4. After the release

- **Real devices**, which CI cannot be:
  - the courtyard on a real phone: **all 7 items of decision 171's
    checklist**
    (`docs/decisions/171-the-courtyard-plays-on-a-phone-its-stick-is-its-speed.md`),
    on an Android phone in Chrome and an iPhone in Safari, on the hosted
    page and on a local build;
  - the templates' phone controls (decision 170b), on the same phones;
  - every sample played by a person, natively and on the site: the
    platformer, breakout, dodge, the courtyard, the arena hosted and
    joined;
  - the editor on a real GPU: open a 2D and a 3D project, place, move,
    play, stop, undo, save, reopen.

  What fails becomes an issue, and a line in STATUS.md.
- **Delete merged branches**: `release/X.Y.Z` and the release's stage
  branches, on GitHub and locally (`git branch -d`).
- **Close the checklist issue** once every box is ticked.

## A patch while the next minor is built

From 0.6 a patch keeps the API, so once a break of 0.7 is on `main` no
0.6.7 can be cut there. It is cut from `support/0.6`
([decision 187](decisions/187-the-last-minor-is-patched-on-its-own-branch.md));
0.6 and 0.7 stand below for any minor and the next.

**Cut the branch** just before the next minor's first break merges:

- Off the newest tag of the minor, not off `main`:
  `git push origin "v0.6.6^{commit}:refs/heads/support/0.6"`.
- CI runs the workflows, `.github/scripts/` and `crates/xtask/` **of the
  branch**. What `main`'s have gained since the tag and the branch needs
  comes as its first pull request, by cherry-picking the commits that
  added it (`git cherry-pick -x`). Merge a topic branch only when `git log
  v0.6.6..TOPIC` lists its own commits and nothing else: one that merged
  `main` before its pull request, as most do, brings `main`'s work too, and
  the `semver` job sees a break of the API, not a feature.

**Fix on it.** A fix for games on 0.6 is a pull request to `support/0.6`,
from a `fix/<topic>` branch off it, with its test and its fragment. It
reaches `main` by the merge below only: never the same fix on both by
hand. Every CI job compares with the pull request's own base, and the
`semver` job fails a break. A fix already on `main` is cherry-picked as
the tools are above, with its fragment.

**Release on it**: sections 1 to 4 above with `support/0.6` for `main`.
`release/0.6.7` branches off it, its pull request goes to it, `v0.6.7`
tags its commit once the push's CI on `support/0.6` is green. Two
differences: the site deploys from `main`, so it shows 0.6.7 after the
merge below; and with 0.7.0 out, the GitHub release is not set as the
latest.

**Merge the release into `main`**, at once, and always before the release
PR of 0.7.0. Merge the tag, so what the branch holds unreleased stays
there; the newest tag brings the ones before it:

```sh
git switch -c merge/0.6.7 origin/main
git merge --no-ff --no-commit v0.6.7
```

Then, **conflicts or none**: delete from `changelog/unreleased/` every
fragment whose entry is in 0.6.7's file. Git says nothing of one that was
on `main` first and cherry-picked, and 0.7.0 would list it again.

| Conflict | Settled by |
| --- | --- |
| `Cargo.toml`'s `version` | the newer: 0.6.7 until 0.7.0 is released, then `main`'s |
| `Cargo.lock` | `main`'s (`git checkout --ours Cargo.lock`), then `cargo update --workspace`; a dependency the patch moved only there is moved again (`cargo update -p NAME --precise VERSION`) |
| `CHANGELOG.md` | both sides' lines and links, newest first; `[Unreleased]` compares from the newest of them all |
| `changelog/unreleased/` | `main`'s fragments, less those deleted above |
| README, the site, the guide's tag, the bug template | 0.6.7's words until 0.7.0 is released; then `main`'s, with 0.6.7's paragraph and its entry on the changelog pages added |
| `crates/fanalor-build/template/since.txt` and `PINNED`, its digest (`standalone/made_for/tests.rs`) | `main`'s, both: each branch's are of its own template. Where the merge changes `main`'s template too, the release it ships in from `main` and the digest the test then gives |
| `docs/superpowers/STATUS.md` | `main`'s, with what the patch found still open |
| Code | the fix in the shape `main` has now, its test kept; where 0.7 took away what it fixed, `main`'s, the merge's message saying so |

Files the patch wrote in an older format are brought to `main`'s by
`cargo xtask migrate`. `cargo xtask changelog check` and the tests of what
conflicted pass before the merge is committed. Its message ends with the
trailers the changelog guard asks for, one for the minor's folder and one
for each fragment deleted:

```
Changelog-Edit: changelog/0.x/0.6/ 0.6.7 was released on support/0.6
Changelog-Edit: changelog/unreleased/some-fix.md it is in 0.6.7
```

The pull request is merged **with a merge commit**, never squashed or
rebased: the next merge, and the `semver` job, tell what `main` holds by
the tag in its history.

**It ends** when 0.7.0 is released and 0.6's last tag is merged:
SECURITY.md supports the latest minor only. Delete the branch; the tags
keep its commits. To support a minor for longer, say so there first.

## The rules file

`docs/release-check.ron` is the data the check reads, so a release edits
it, not the code. Paths may hold `*` in any part: `website/*/*.html` is
every language's pages.

- `spots`: every place that names the current release, as a line of text
  around `{version}` in the files it names, with words before it.
  `Release` spots must name the release exactly (a footer); `Series` ones
  the release or its minor line in two numbers (`0.5` for 0.5.1: the
  share card, whose picture is redrawn once a minor, and "What you get in
  0.5"); `Listed` ones must list it among others (a changelog entry).
  Every file a spot matches must hold it. A new page that names the
  release gets a spot.
- `stale`: the pages searched for every older release in the changelog
  (and its minor line, once the release is in another); `historical`,
  the pages whose subject is history (the changelog and roadmap pages);
  and `allowed`, the places in the other pages whose version-shaped
  numbers are not the release's — a `Passage` from one text to the next
  (a `<style>` block, a `style="…"` attribute, the home page's changelog
  and roadmap cards, which list past releases by design) or a `Mention`
  around `{version}` as a spot's (a library's version, `symphonia
  {version}`). A spot's own versions are the spot's to report.
- `mirrors`: folders that hold the same pages in two languages.
- `working`: the folders of the working files (specs, plans).
- `stages_without_decision`: stages done with no decision of their own.
- The words that announce a release breaking APIs ("never breaks APIs"
  is no notice); the files and folders each check reads. The changelog's
  layout and its Breaking marker (`- **Breaking`) are the changelog
  tool's (`crates/xtask/src/changelog/`), not data here.

A rule that flags something not really stale is made more precise — a
spot's text narrowed to the real current-release place, an allowed place
named for what it is — rather than a page excepted whole.

## In CI

CI runs on every pull request, whatever its base, and on pushes of `main`
and of `support/**`.

`cargo xtask changelog check` runs on every pull request, in the Linux
`clippy + tests` job beside `migrate --check`: each fragment under
`changelog/unreleased/` holds only Keep a Changelog sections of entries,
each release file its heading, date and introduction, and
`CHANGELOG.md` lists every release file and only those. On a pull
request whose branch is not `release/*`, `cargo xtask changelog guard
origin/<base>` beside it fails if a fragment was modified or deleted or
anything else under `changelog/` changed, unless one of the pull
request's commits carries a `Changelog-Edit: <path> <why>` trailer for
that path or its folder.

`.github/workflows/ci.yml`'s `release` job runs
`cargo xtask release-check --version "${GITHUB_HEAD_REF#release/}"` on
every pull request whose head branch starts with `release/`: the version
is the one the branch names, so a branch whose workspace was not bumped
fails, and so does a branch name that is not `release/X.Y.Z`. Other pull
requests skip it. A release PR is not green until every mechanical item
holds; the checklist issue holds the rest.

`.github/workflows/ci.yml`'s `semver` job (stage 173b,
[decision 173b](decisions/173b-from-0-6-a-patch-keeps-the-api.md),
`.github/scripts/semver.sh`) runs `cargo semver-checks --release-type
patch` on pull requests to `main` and to `support/X.Y` once the
workspace's version is 0.6.0 or later; before that it says so and passes.
Every pull request is compared with its own base, so it answers for
exactly its change. A patch's release PR (a `release/*` branch, or a
version other than the newest tag's) is also compared with the newest tag
of its minor in its history, so
everything merged since that release is checked at once; with no such
tag it says so. The sample games, and any crate the baseline does not
have yet, are left out by name. Adding a field to a marked type or a
variant to a marked enum passes; removing or renaming anything fails.
Work for the next minor that breaks the API on purpose expects the job
red on its own pull request: its body says so and names what broke, and
its `**Breaking**` changelog entry says what to edit. The pull requests
after it compare with a base that already has the break, so the job is
green again for them; the minor's release PR has no tag of its minor to
compare with until it is tagged.
