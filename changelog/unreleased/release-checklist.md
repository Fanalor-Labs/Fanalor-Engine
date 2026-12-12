### Added
- **A release checklist, so no release ships half-done.** A *Release
  checklist* issue template (`.github/ISSUE_TEMPLATE/release.md`), opened
  once per release, holds every step as a box — before the release PR,
  the PR, after the merge (the tag, short Spanish notes) and after the
  release (the real phone, every sample, the editor, merged branches);
  `docs/RELEASE.md` says what each means. `cargo xtask release-check
  [--version X.Y.Z]` checks the mechanical ones, each `pass` or `FAIL`
  with its file and line: the workspace version and the lockfile; the
  release's changelog file (its dated heading, an introduction, a
  breaking patch release saying so), its line and links in
  `CHANGELOG.md` and no fragment left; every spot that names the current
  release (every site page's footer in both languages, the home and
  roadmap pages, the README's status, the bug template); no older
  version left on the site but its history pages and the places the
  rules allow (CSS, the home page's cards, a library's version); the same
  pages in every language and `website/check.py`; STATUS.md, the spec
  and plans deleted, each stage row's decision, the decisions' index;
  and no tag on origin yet (`--offline`: the local tags). Its rules are
  data (`docs/release-check.ron`); CI runs it on pull requests from
  `release/*` branches, for the version the branch names.

### Fixed
- Every site page's footer, in English and Spanish, says "Fanalor Engine
  0.5.1", not 0.5 (22 pages).
