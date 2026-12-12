# The changelog is a file per release, and a fragment per pull request

After 0.5.1. `CHANGELOG.md` was one file of 1146 lines that only grew,
and almost every pull request edited the same few lines of it, the top
of `[Unreleased]`: two branches in flight conflicted there every time,
whatever else they touched. The user decided the shape below; this
records it and why it fits.

- **A file per release**, `changelog/<major>.x/<major>.<minor>/X.Y.Z.md`
  (0.5.1's is `changelog/0.x/0.5/0.5.1.md`): exactly that release's
  section, heading `## [X.Y.Z] — YYYY-MM-DD`, its introduction and its
  `###` sections, whatever a release wants them to be (0.5.0's "Migrating
  from 0.4" and subsystems). The split was lossless: the files,
  concatenated newest first with a blank line between, are byte for byte
  the old file's release sections (1087 lines). Each file keeps the
  words it was released with, "the rule at the top of this file"
  included.
- **`CHANGELOG.md` stays at the root as the index**, where GitHub, the
  README and old links expect it: Keep a Changelog's format line and
  SemVer's pre-1.0 rule, a note on how fragments work, one line per
  release newest first (`- [X.Y.Z](changelog/…/X.Y.Z.md) — YYYY-MM-DD ·
  [tag][X.Y.Z]`), and the tag and compare link references. GitHub release
  notes up to 0.5.1 link `blob/vX.Y.Z/CHANGELOG.md#…`; pinned to their
  tag, they still resolve.
- **A fragment per pull request**, `changelog/unreleased/<topic>.md`,
  named after the branch's topic (`fix/web-phone-layout` adds
  `web-phone-layout.md`): only Keep a Changelog's sections (`### Added`,
  `Changed`, `Deprecated`, `Removed`, `Fixed`, `Security`, each once) of
  `- ` entries, a Breaking one under Changed as ``- **Breaking,
  `crate`:**``. No `##` and no version heading: a fragment belongs to no
  release until one assembles it. Two pull requests never touch the same
  file, so they never conflict in the changelog.
- **`cargo xtask changelog check`**, on every pull request (the Linux
  `clippy + tests` job, beside `migrate --check`, where xtask is already
  built): every fragment as above; every release file its heading, a real
  date, an introduction, one release per file, in its folder; nothing
  else under `changelog/`; the index listing every release file and only
  those, newest first, each with its file's date and a tag link, and
  `[Unreleased]` comparing from the newest.
- **`cargo xtask changelog release X.Y.Z [--date YYYY-MM-DD]`** assembles
  a release: the fragments merged section by section in Keep a
  Changelog's order, entries by fragment name and within one as written —
  the same fragments give the same file in any order. It writes the
  heading and a `TODO: intro` line that `check` and `release-check` fail
  on until a person writes the introduction, adds the index line and the
  links (the address and tag prefix taken from the `[Unreleased]` link
  already there), and deletes the fragments. It checks everything before
  writing anything, never writes over a file, takes the file back if the
  index cannot be written, and refuses a version that is not `X.Y.Z` or
  not newer than the last release, an existing file, no fragment and a
  changelog `check` fails on — so running it twice changes nothing.
- **`cargo xtask changelog guard BASE`**, on every pull request from a
  branch other than `release/*`: against `BASE...HEAD`, a fragment
  modified or deleted, or anything outside `unreleased/` changed, fails,
  unless a commit carries a `Changelog-Edit: <path> <why>` trailer for
  that path or its folder. The rule "never edit another's fragment" is
  then CI's, with a written exception when a change makes another
  fragment untrue (this branch reworded release-checklist's).
- **The links are checked exactly**: `[Unreleased]` gives the
  repository's address and tag prefix, and every release's link must be
  its tag there (the prefix's case aside, for `V0.4.0`). A release file
  made by `changelog release` ends with its own `[X.Y.Z]: …` link, so its
  heading renders as one; the split's files are left as they shipped.
- **`release-check`'s changelog items** read the release's file (there,
  dated, introduced, semver's Breaking rule on its entries), its index
  line (the file's date), the tag and compare links, and no fragment left
  under `changelog/unreleased/`; the previous release is the newest
  release file before it. The layout and the Breaking marker are the
  changelog tool's (`crates/xtask/src/changelog/`), so
  `docs/release-check.ron` lost its `changelog` and `breaking_marker`.

## Why this shape

- **Keep a Changelog** (the format since 0.1, d119) is one file with
  `[Unreleased]` on top. It says what a good entry is and in which
  sections, and nothing about many people writing at once; its
  `[Unreleased]` is exactly the conflict. Its sections, order, dated
  headings and link references are kept, in each file.
- **Node.js** keeps a root `CHANGELOG.md` that is only an index (a
  table of every version, linking into its file) and one file per major
  line (`doc/changelogs/CHANGELOG_V22.md`), which bounds how long any one
  file grows: a major line ends. Its root index is what this
  `CHANGELOG.md` became. A file per release rather than per line suits
  releases this size (0.5.0 alone is 624 lines) and makes a release's
  notes a stable link; the `<major>.x/<major>.<minor>/` folders keep any
  one folder short as releases pile up, as Node's per-line files do.
- **towncrier** (Python: Twisted, pip, attrs) and **changesets**
  (JavaScript monorepos) solve the conflict with fragments: a pull
  request adds a small file, a release command assembles and deletes
  them. towncrier names a fragment `<issue>.<type>` and keeps one type a
  file; changesets writes a random name and the bump level in front
  matter. Here a fragment is named after the branch topic, which every
  pull request already has (CLAUDE.md's `feature/<topic>`, `fix/<topic>`),
  and holds Keep a Changelog's own sections, so a pull request writes
  what the release file will say, Breaking entries and all, and the
  assembled file needs no translation. The bump level is not in the
  fragment: the release's version is a person's choice, checked against
  semver by `release-check` from the Breaking entries.
- **Rejected**: generating the changelog from Conventional Commit
  subjects (git-cliff, release-please) — this project's entries are
  paragraphs that say what changed for a user and what to edit, not
  50-character subjects; keeping one file and resolving conflicts by
  hand — the cost that started this; a `merge=union` git attribute on
  `CHANGELOG.md` — it keeps both sides' hunks without a conflict, in an
  order nobody chose, and a reader cannot tell it happened.

## Not yet

- The site's changelog pages and the GitHub release notes are still
  written by hand from the release's file.
- A fragment's words are not checked beyond its shape; a reviewer reads
  them.
- **Backports are refused**: `changelog release` takes only a version
  newer than every release file, so a 0.5.2 after 0.6.0 is written by
  hand (its file, index line and links), and its fragments would have to
  be kept apart from the next minor's. Lift it when a maintained older
  line needs one.
