//! A tiny repository's changelog: three releases, two fragments and an
//! index listing the releases. `cargo xtask changelog check` passes on it;
//! each test breaks one thing, or releases it.

use std::path::Path;

use fanalor_testkit::Scratch;

/// The index, as the shipped one is shaped.
pub const INDEX: &str = "\
# Changelog

All notable changes, newest first.

## How this works

A pull request adds a fragment.

## Releases

- [0.5.1](changelog/0.x/0.5/0.5.1.md) — 2026-12-12 · [tag][0.5.1]
- [0.5.0](changelog/0.x/0.5/0.5.0.md) — 2026-12-09 · [tag][0.5.0]
- [0.4.0](changelog/0.x/0.4/0.4.0.md) — 2026-11-27 · [tag][0.4.0]

[Unreleased]: https://example.com/engine/compare/v0.5.1...HEAD
[0.5.1]: https://example.com/engine/releases/tag/v0.5.1
[0.5.0]: https://example.com/engine/releases/tag/v0.5.0
[0.4.0]: https://example.com/engine/releases/tag/V0.4.0
";

const FILES: &[(&str, &str)] = &[
    ("CHANGELOG.md", INDEX),
    (
        "changelog/0.x/0.5/0.5.1.md",
        "## [0.5.1] — 2026-12-12\n\n0.5.1 pays 0.5.0's debt.\n\n### Fixed\n- A fix.\n",
    ),
    (
        "changelog/0.x/0.5/0.5.0.md",
        "## [0.5.0] — 2026-12-09\n\n0.5 adds 3D.\n\n### 3D rendering\n- A pass.\n\n\
         ### Migrating from 0.4\n\n1. Run `migrate`.\n",
    ),
    (
        "changelog/0.x/0.4/0.4.0.md",
        "## [0.4.0] — 2026-11-27\n\n0.4 closes gaps.\n",
    ),
    (
        "changelog/unreleased/b-feature.md",
        "### Added\n- **A feature.** It does a thing,\n  over two lines.\n\n\
         ### Changed\n- **Breaking, `core`:** `a` is `b`.\n",
    ),
    (
        "changelog/unreleased/a-fix.md",
        "### Fixed\n- A fix for\n  a bug.\n  - With a nested point.\n\n### Added\n- A small thing.\n",
    ),
];

/// The fake repository on disk, removed when dropped.
pub struct Tree {
    scratch: Scratch,
}

impl Tree {
    /// Every file written.
    pub fn create() -> Self {
        let tree = Self {
            scratch: Scratch::new("fanalor-xtask-changelog"),
        };
        for (path, text) in FILES {
            tree.write(path, text);
        }
        tree
    }

    /// The repository's root.
    pub fn root(&self) -> &Path {
        &self.scratch
    }

    /// `path`'s text.
    pub fn read(&self, path: &str) -> String {
        std::fs::read_to_string(self.scratch.join(path)).expect("read")
    }

    /// Writes `path` whole, its folders made.
    pub fn write(&self, path: &str, text: &str) {
        let path = self.scratch.join(path);
        std::fs::create_dir_all(path.parent().expect("under the root")).expect("folders");
        std::fs::write(path, text).expect("written");
    }

    /// Replaces `from` with `to` in `path`, which must hold it.
    pub fn edit(&self, path: &str, from: &str, to: &str) {
        let text = self.read(path);
        assert!(text.contains(from), "{path} holds no {from:?}");
        self.write(path, &text.replacen(from, to, 1));
    }

    /// Removes the file `path`.
    pub fn remove(&self, path: &str) {
        std::fs::remove_file(self.scratch.join(path)).expect("removed");
    }

    /// Whether `path` exists.
    pub fn exists(&self, path: &str) -> bool {
        self.scratch.join(path).exists()
    }
}
