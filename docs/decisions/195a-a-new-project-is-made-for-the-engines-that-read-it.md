# 195a — A new project is made for the engines that read it

The first part of stage 195 of 0.7. The Hub offered every release of the
engine and wrote its own template for all of them
([decision 185](185-the-project-manager.md)'s Not yet): 0.7's would have
pinned a version 4 scene to 0.6, which refuses it, and `new-game
--standalone` did so until `v0.7.0` is out. It was wrong inside 0.6 too: the
template calls `android_main!`, new in 0.6.5, so 0.6.6's Hub asked for
`v0.6.0` to `v0.6.4` writes a project that does not compile.

## What is done

- **`crates/fanalor-build/template/since.txt` names the first engine the
  template is for**: the release it last changed in, `0.7.0` now. A new
  project is made for that one and the later patches of its minor, which
  keep the API ([decision 173b](173b-from-0-6-a-patch-keeps-the-api.md));
  any other engine is refused before anything is written, with what to use
  instead: that version's own Hub, or `cargo xtask new-game` in a checkout of
  it (`standalone::refuses_engine`).
- **A newer minor is refused as an older one is**: 0.7's Hub knows nothing
  of 0.8.
- **A checkout (`--engine-path`, the Hub's Advanced) is judged by its own
  files**: the later of its workspace's version and its `since.txt`, so
  `main` on its way to 0.7.0, still 0.6.6 by its version, is 0.7.0, and a
  checkout of `v0.6.6` is refused.
- **A build on the way to a release is that release's.** `Engine::release`
  and the Hub's own version are `v0.7.0` on `main` today. With no tag to pin
  to, `new-game --standalone` asks for `--engine-path`
  (`Engine::released`), and the Hub refuses its own tag until the engine's
  repository lists it. The lock such a build carries is no longer taken for
  0.6.6's in an upgrade: that one's is read from its tag.
- **A pre-release** takes its own tag and later ones: `0.7.0-rc.2` makes
  projects for `rc.2`, `rc.3` and `v0.7.0`. The release refuses its
  pre-releases, which may lack what it uses. A fork's `v0.7.1-studio.2` is a
  pre-release of 0.7.1 and read as one; a tag that names no version is
  refused, and its engine taken by a checkout.
- **The New project form** lists only the versions it can make a project
  for, says why there are others, and refuses a typed one under the fields,
  Create off. Opening and upgrading ask nothing of this: every version is
  offered there, as before.
- No network is asked: the rule reads the tag's name. Offline, the Hub's own
  version is offered as before; a Hub built before its release offers a new
  project none and an upgrade the release before.

**What keeps it true.** A test pins `since.txt` beside a digest of all a
project is made of: the templates, the copied assets, and the root manifest
as written, so the engine's edition, its `dev` and `dist` profiles and the
versions of the three crates a game names (`log`, `serde`, `serde_json`) are
in it, and a bump of any other is not. A change to any of it fails until the
pin is written again. Another fails when the workspace's
version leaves the template's minor behind, and `cargo xtask release-check`
fails a release its template is not for. After the tag, a project is made
with no `--engine-path` and built: the release checklist has the box.

## Why this shape

- **The tag's own template, fetched**: the files are data, but where each
  goes, the placeholders and the list of copied assets are code of that tag.
  Running that code means compiling its `xtask`, with the engine's crates
  under it, for each new project on another version, and no project at all
  offline. The tags of 0.6 cannot be given a manifest to read instead.
- **A frozen template per older minor**: some thirty files and their assets
  kept for an engine whose support ends when the next one is released
  ([decision 187](187-the-last-minor-is-patched-on-its-own-branch.md)),
  checked by nothing but another build of that engine in CI.
- **Refusing** costs one file and a comparison. Most start a game with the
  newest Hub on the newest release and never see it. Who stays on 0.6 starts
  the project in 0.6's Hub, which is attached to its release, runs beside
  the new one and keeps the same list. Unity Hub shows the same limit from
  the other side: a template belongs to an editor version and is offered for
  that one.

## Not yet

- **0.6.6's Hub and older** still offer every version, 0.7.0 when it is
  out included, and write 0.6's template for it. Only a 0.6.7 with this
  change would stop it; its `since.txt` would say `0.6.5`.
- The digest does not say whether an engine reads a change: whoever writes
  `since.txt` does. A release left as it is for a change that needs a newer
  patch is caught only by building on the older tag.
- Between a release's version bump and its tag, minutes or hours, a build of
  `main` takes itself for released and pins a project to a tag not out yet.
- Another tag of the same minor still gets no `Cargo.lock`
  (185's Not yet).
