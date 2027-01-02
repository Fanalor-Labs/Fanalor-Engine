# Changelog

All notable changes, newest first. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/); versions follow
[Semantic Versioning](https://semver.org/) — before 1.0, a minor version may
break the API.

## How this works

Each release's notes are a file of their own,
`changelog/<major>.x/<major>.<minor>/X.Y.Z.md`, listed below. A pull
request adds one fragment, `changelog/unreleased/<topic>.md`, named after
its branch's topic: `### Added`, `Changed`, `Deprecated`, `Removed`,
`Fixed` or `Security` sections of list entries, an entry that breaks an
API starting ``- **Breaking, `crate`:**`` under Changed. It never edits
another pull request's fragment or a release's file, so two pull requests
never touch the same file. A release assembles the fragments into its
file, adds its line here and deletes them (`cargo xtask changelog release
X.Y.Z`); `cargo xtask changelog check`, run by CI on every pull request,
checks the fragments, the release files and this list. Merged since the
last release: the fragments in `changelog/unreleased/`, and
[the commits][Unreleased].

## Releases

- [0.7.0](changelog/0.x/0.7/0.7.0.md) — 2027-01-02 · [tag][0.7.0]
- [0.6.6](changelog/0.x/0.6/0.6.6.md) — 2027-01-01 · [tag][0.6.6]
- [0.6.5](changelog/0.x/0.6/0.6.5.md) — 2026-12-29 · [tag][0.6.5]
- [0.6.4](changelog/0.x/0.6/0.6.4.md) — 2026-12-29 · [tag][0.6.4]
- [0.6.3](changelog/0.x/0.6/0.6.3.md) — 2026-12-27 · [tag][0.6.3]
- [0.6.2](changelog/0.x/0.6/0.6.2.md) — 2026-12-24 · [tag][0.6.2]
- [0.6.1](changelog/0.x/0.6/0.6.1.md) — 2026-12-23 · [tag][0.6.1]
- [0.6.0](changelog/0.x/0.6/0.6.0.md) — 2026-12-20 · [tag][0.6.0]
- [0.5.3](changelog/0.x/0.5/0.5.3.md) — 2026-12-14 · [tag][0.5.3]
- [0.5.2](changelog/0.x/0.5/0.5.2.md) — 2026-12-13 · [tag][0.5.2]
- [0.5.1](changelog/0.x/0.5/0.5.1.md) — 2026-12-12 · [tag][0.5.1]
- [0.5.0](changelog/0.x/0.5/0.5.0.md) — 2026-12-09 · [tag][0.5.0]
- [0.4.0](changelog/0.x/0.4/0.4.0.md) — 2026-11-27 · [tag][0.4.0]
- [0.3.0](changelog/0.x/0.3/0.3.0.md) — 2026-11-24 · [tag][0.3.0]
- [0.1.0](changelog/0.x/0.1/0.1.0.md) — 2026-11-24 · [tag][0.1.0]

[Unreleased]: https://github.com/Fanalor-Labs/Fanalor-Engine/compare/v0.7.0...HEAD
[0.7.0]: https://github.com/Fanalor-Labs/Fanalor-Engine/releases/tag/v0.7.0
[0.6.6]: https://github.com/Fanalor-Labs/Fanalor-Engine/releases/tag/v0.6.6
[0.6.5]: https://github.com/Fanalor-Labs/Fanalor-Engine/releases/tag/v0.6.5
[0.6.4]: https://github.com/Fanalor-Labs/Fanalor-Engine/releases/tag/v0.6.4
[0.6.3]: https://github.com/Fanalor-Labs/Fanalor-Engine/releases/tag/v0.6.3
[0.6.2]: https://github.com/Fanalor-Labs/Fanalor-Engine/releases/tag/v0.6.2
[0.6.1]: https://github.com/Fanalor-Labs/Fanalor-Engine/releases/tag/v0.6.1
[0.6.0]: https://github.com/Fanalor-Labs/Fanalor-Engine/releases/tag/v0.6.0
[0.5.3]: https://github.com/Fanalor-Labs/Fanalor-Engine/releases/tag/v0.5.3
[0.5.2]: https://github.com/Fanalor-Labs/Fanalor-Engine/releases/tag/v0.5.2
[0.5.1]: https://github.com/Fanalor-Labs/Fanalor-Engine/releases/tag/v0.5.1
[0.5.0]: https://github.com/Fanalor-Labs/Fanalor-Engine/releases/tag/v0.5.0
[0.4.0]: https://github.com/Fanalor-Labs/Fanalor-Engine/releases/tag/V0.4.0
[0.3.0]: https://github.com/Fanalor-Labs/Fanalor-Engine/releases/tag/v0.3.0
[0.1.0]: https://github.com/Fanalor-Labs/Fanalor-Engine/releases/tag/v0.1.0
