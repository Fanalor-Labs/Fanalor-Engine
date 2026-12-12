### Changed
- **The changelog is a file per release and a fragment per pull
  request**, so parallel pull requests no longer conflict in it. Each
  release's notes moved verbatim to
  `changelog/<major>.x/<major>.<minor>/X.Y.Z.md` (0.5.1's is
  `changelog/0.x/0.5/0.5.1.md`); `CHANGELOG.md` is now their index: the
  format line, one line per release with its file and tag, and the
  links. A pull request adds `changelog/unreleased/<topic>.md`, named
  after its branch's topic, holding only Keep a Changelog's `###`
  sections of entries; it never edits another's fragment or a release's
  file. The site's changelog pages link each release's file
  (docs/decisions/d156-the-changelog-is-a-file-per-release-and-a.md).
- **`cargo xtask release-check` reads the split changelog**: the
  release's file (its dated heading, an introduction that is not
  `TODO: intro`, semver's rule on its Breaking entries), its line and
  links in `CHANGELOG.md`, and no fragment left in
  `changelog/unreleased/`. `docs/release-check.ron` no longer has
  `changelog` or `breaking_marker`.

### Added
- **`cargo xtask changelog check`**, run by CI on every pull request:
  every fragment holds only `### Added|Changed|Deprecated|Removed|Fixed|Security`
  sections, each once, with at least one entry, a Breaking entry under
  Changed and no `##` or version heading; every release file its
  heading, date and introduction, in its folder; and `CHANGELOG.md`
  lists every release file and only those, newest first.
- **`cargo xtask changelog release X.Y.Z [--date YYYY-MM-DD]`**
  assembles the fragments into the release's file, section by section
  in Keep a Changelog's order and entries by fragment name, under a
  `TODO: intro` for a person to replace; adds its line and links to
  `CHANGELOG.md`; and deletes the fragments. It refuses, writing
  nothing, a version that is not X.Y.Z or not newer than the last
  release, a file that exists, no fragment, or a changelog the check
  fails on.
- **`cargo xtask changelog guard BASE`**, run by CI on every pull request
  from a branch other than `release/*`: it fails on a fragment modified
  or deleted, or any change under `changelog/` outside `unreleased/`,
  unless a commit's `Changelog-Edit: <path> <why>` trailer allows that
  path.
