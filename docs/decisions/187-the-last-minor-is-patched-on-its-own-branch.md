# 187 — The last minor is patched on a branch of its own

Stage 187 of 0.7. From 0.6 a patch keeps the API
([decision 173b](173b-from-0-6-a-patch-keeps-the-api.md)), and releases
were cut from `main` only: the first break of 0.7 there would have ended
0.6's patches, while games on 0.6 report faults every week. The user
decided 0.6 is patched while 0.7 is built.

## What is done

- **`support/0.6`, cut from the newest 0.6 tag** just before the first
  break merges. Fixes are pull requests to it, releases are tagged on it,
  and each tag is merged into `main`. The steps, and how each conflict is
  settled, are docs/RELEASE.md, "A patch while the next minor is built".
- **CI on it is `main`'s.** Pushes of `support/**` run CI; the `semver`
  job runs on pull requests to it. The changelog guard, the physics gate
  and the benchmarks already compared with `github.base_ref`. Pages
  deploys from `main` alone and the Hub's workflow builds the release's
  tag, so both are as they were.
- **`semver.sh` takes the newest tag from HEAD's history** (`git tag
  --merged HEAD`), not from every tag. `main`'s version stays 0.6.6 until
  a release is merged, so once `v0.6.7` was tagged on `support/0.6` every
  pull request to `main` would have been a patch of 0.6.7, red for 0.7's
  breaks until the merge, and the merge's own pull request with them.
- **`cargo xtask changelog release` takes the next of any line**: the
  next patch of a minor already released, or the next minor or major
  after the newest release. An older minor's patch goes in its place in
  `CHANGELOG.md`, and `[Unreleased]` keeps comparing from the newest
  release; `release-check` asks for the same. Refused: a released version
  and, new, one that skips (0.6.8 after 0.6.6, 0.9.0 after 0.7.0), which
  was taken before as long as it was newer.

## Why this shape

- **The fix goes to the support branch first and comes to `main` by a
  merge.** Git then knows what `main` has: the next merge brings only what
  is new, and a fix cannot be forgotten on one side. Godot and Bevy go the
  other way: fixes land on the main branch and a maintainer cherry-picks
  them to the older one. That suits many contributors and several old
  branches; it makes two commits of each fix, and the one who picks has to
  remember. Here one branch lives beside `main`, a game on 0.6 finds the
  fault, and the fix is first needed there.
- **The tag is merged, not the branch's head**: `main` gets what shipped,
  with its fragments already in the release's file, and never a fragment
  that both 0.6.8 and 0.7.0 would list.
- **The guard is not told about `merge/*` branches.** The merge adds a
  release's file and says so in a `Changelog-Edit` trailer, which the
  guard already takes; a name it skipped would also let a wrong conflict
  resolution delete 0.7's fragments unseen.
- **The branch brings its own tools.** GitHub runs the workflows of the
  branch, and `v0.6.6` has CI for `main` only. The first pull request to
  `support/0.6` cherry-picks this stage's commits and the pinned Rust's
  (d174), and nothing else of 0.7. Cutting it from `main` instead would
  ship whatever had landed, and so would merging a topic branch that had
  merged `main`.

## Tried

In a throwaway clone, with this stage merged into both branches and a
breaking change with its fragment on `main`; `semver.sh` with `DRY_RUN=1`:

| | Result |
| --- | --- |
| a fix's pull request to `support/0.6` | compared with its base; not a patch release, the tag not compared |
| `release/0.6.7` to `support/0.6` | compared with its base and with `v0.6.6` |
| `changelog release` 0.6.8, then 0.6.6, after 0.6.6 | refused: the next is 0.6.7; released already |
| `changelog release 0.6.7` on it | writes `changelog/0.x/0.6/0.6.7.md`, its line and links; `check` passes |
| `release-check --version 0.6.7 --offline` | the version, lockfile, changelog and tag items pass; the site's and the docs' fail, not written in the trial |
| a pull request to `main`, `v0.6.7` tagged and not merged | with `v0.6.6`'s script compared with `v0.6.7`; now with its base only |
| `v0.6.7` merged into `main` | no conflict; 0.7's fragment kept; `check` passes; `guard` fails without the trailer and passes with it |
| 0.7.0 released on `main`, 0.6.8 on `support/0.6`, `v0.6.8` merged | conflicts in `CHANGELOG.md`, `Cargo.toml` and `Cargo.lock`, settled as RELEASE.md says: 0.7.0, 0.6.8, 0.6.7 in that order, `[Unreleased]` from 0.7.0, `check` and `guard` pass |
| `changelog release 0.6.9` on that `main` | its line between 0.7.0 and 0.6.8, `[Unreleased]` still from 0.7.0, `check` passes |

## Not yet

- `cargo semver-checks` itself was not run for this stage, only which
  baselines it is given; the first real run is the first pull request to
  `support/0.6`.
- Nothing fails a fragment left on `main` whose entry a 0.6 release
  already has: deleting it is a step of the merge.
- Nothing fails a release left unmerged: `main` does not know of a tag it
  does not hold. The release checklist has a box for it.
- A `release/*` branch sent to the wrong base (0.7.0 to `support/0.6`) is
  caught by a reviewer, not by a check.
- Branch rules on GitHub (required checks, no force-push) are set by hand
  for `support/**`.
