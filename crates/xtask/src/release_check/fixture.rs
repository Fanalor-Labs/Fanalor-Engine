//! A tiny repository ready to release 0.5.1 after 0.5.0, and its rules:
//! each check's tests pass on it, then break one thing and see it fail.

use fanalor_testkit::Scratch;

use super::repo::Repo;
use super::rules::Rules;
use crate::version::Version;

/// The fake repository's rules, in the shipped file's format.
const RULES: &str = r#"(
    tag_prefix: "v",
    breaking_notice: ["breaks API"],
    spots: [
        (section: Website, name: "footer", files: ["website/*.html", "website/*/*.html"],
         except: ["website/og.html"], text: "Engine {version} · MIT", names: Release),
        (section: Website, name: "features heading", files: ["website/index.html"],
         text: "What you get in {version}</h2>", names: Series),
        (section: Website, name: "changelog entry", files: ["website/changelog.html"],
         text: "tag/v{version}\">", names: Listed),
        (section: Docs, name: "README status line", files: ["README.md"],
         text: "> **Status: {version} ", names: Release),
    ],
    stale: (
        files: ["website/*.html", "website/*/*.html"],
        historical: ["website/changelog.html", "website/*/changelog.html"],
        allowed: [
            Passage(files: ["website/*.html", "website/*/*.html"], from: "<style", to: "</style>"),
            Passage(files: ["website/*.html", "website/*/*.html"], from: " style=\"", to: "\""),
            Passage(files: ["website/index.html"], from: "<a href=\"changelog.html\">", to: "</a>"),
            Mention(files: ["website/*/index.html"], text: "symphonia {version}"),
        ],
    ),
    mirrors: [(original: "website", translation: "website/es", extension: ".html",
               except: ["og.html"])],
    site_script: None,
    readme: "README.md",
    status: "docs/superpowers/STATUS.md",
    working: ["docs/superpowers/specs", "docs/superpowers/plans"],
    decisions: "docs/decisions",
    index: "docs/ARCHITECTURE.md",
    stages_without_decision: ["165"],
)"#;

/// The index: one line per release, the links.
const CHANGELOG: &str = "\
# Changelog

## Releases

- [0.5.1](changelog/0.x/0.5/0.5.1.md) — 2026-12-12 · [tag][0.5.1]
- [0.5.0](changelog/0.x/0.5/0.5.0.md) — 2026-12-09 · [tag][0.5.0]

[Unreleased]: https://example.com/engine/compare/v0.5.1...HEAD
[0.5.1]: https://example.com/engine/releases/tag/v0.5.1
[0.5.0]: https://example.com/engine/releases/tag/v0.5.0
";

/// The release's file.
const NOTES: &str = "\
## [0.5.1] — 2026-12-12

0.5.1 pays 0.5.0's debt. This patch release breaks APIs, each one below.

### Added
- A thing.

### Changed
- **Breaking, `core`:** `a` is `b`.
";

const README: &str = "\
# Engine

> **Status: 0.5.1 — 3D beside 2D.** It draws.

## Roadmap

**Version 0.5 is 3D** (stages 160–163).

**Version 0.5.1 pays 0.5's debt** (stages 164–166), with no new
subsystem.

| Stage | What | Status |
| --- | --- | --- |
| 163 | Version 0.5 | done |
| 164 | A readback that fails | done |
| 165 | Small fixes | done |
| 166a | Mesh colliders | done |
| 166b | And their images | done |
";

const FILES: &[(&str, &str)] = &[
    (
        "Cargo.toml",
        "[workspace]\nmembers = [\"crates/*\"]\n\n[workspace.package]\nversion = \"0.5.1\"\n\
         repository = \"https://example.com/engine\"\n",
    ),
    (
        "Cargo.lock",
        "version = 4\n\n[[package]]\nname = \"core\"\nversion = \"0.5.1\"\n",
    ),
    ("crates/core/Cargo.toml", "[package]\nname = \"core\"\n"),
    ("crates/fanalor-build/template/since.txt", "0.5.0\n"),
    ("CHANGELOG.md", CHANGELOG),
    ("changelog/0.x/0.5/0.5.1.md", NOTES),
    (
        "changelog/0.x/0.5/0.5.0.md",
        "## [0.5.0] — 2026-12-09\n\n0.5 adds 3D.\n",
    ),
    ("README.md", README),
    (
        "website/index.html",
        "<h2>What you get in 0.5</h2>\n<a href=\"changelog.html\">\n\
         <p>What 0.5.1, 0.5, 0.4 shipped</p>\n</a>\n<p>Engine 0.5.1 · MIT</p>\n",
    ),
    (
        "website/changelog.html",
        "<a href=\"tag/v0.5.1\">0.5.1</a>\n<a href=\"tag/v0.5.0\">0.5.0</a>\n\
         <p>Engine 0.5.1 · MIT</p>\n",
    ),
    ("website/og.html", "<div>v0.5 · MIT</div>\n"),
    ("website/es/index.html", "<p>Engine 0.5.1 · MIT</p>\n"),
    ("website/es/changelog.html", "<p>Engine 0.5.1 · MIT</p>\n"),
    (
        "docs/superpowers/STATUS.md",
        "# After 0.5.1 — where to pick up\n\nNext: 0.6.\n",
    ),
    ("docs/superpowers/specs/0.6-cleanup.md", "# 0.6\n"),
    ("docs/decisions/164-a-readback-fails.md", "# 164\n"),
    ("docs/decisions/166a-mesh-colliders.md", "# 166a\n"),
    ("docs/decisions/166b-their-images.md", "# 166b\n"),
    (
        "docs/ARCHITECTURE.md",
        "# Architecture\n\n## Index\n\n\
         - [Readback](decisions/164-a-readback-fails.md)\n\
         - [Colliders](decisions/166a-mesh-colliders.md)\n\
         - [Images](decisions/166b-their-images.md)\n",
    ),
];

/// The fake repository on disk, removed when dropped.
pub struct Fake {
    scratch: Scratch,
}

impl Fake {
    /// Every file written, every check passing for 0.5.1.
    pub fn create() -> Self {
        let fake = Self {
            scratch: Scratch::new("fanalor-xtask-release"),
        };
        for (path, text) in FILES {
            fake.write(path, text);
        }
        fake
    }

    /// The repository to check.
    pub fn repo(&self) -> Repo {
        Repo::new(&self.scratch)
    }

    /// Writes `path` whole, its folders made.
    pub fn write(&self, path: &str, text: &str) {
        let path = self.scratch.join(path);
        std::fs::create_dir_all(path.parent().expect("under the root")).expect("folders");
        std::fs::write(path, text).expect("written");
    }

    /// Replaces `from` with `to` in `path`, which must hold it.
    pub fn edit(&self, path: &str, from: &str, to: &str) {
        let text = std::fs::read_to_string(self.scratch.join(path)).expect("read");
        assert!(text.contains(from), "{path} holds no {from:?}");
        self.write(path, &text.replacen(from, to, 1));
    }

    /// Removes `path`.
    pub fn remove(&self, path: &str) {
        std::fs::remove_file(self.scratch.join(path)).expect("removed");
    }

    /// Removes folder `path` and everything in it.
    pub fn remove_dir(&self, path: &str) {
        std::fs::remove_dir_all(self.scratch.join(path)).expect("removed");
    }
}

/// The fake repository's rules.
pub fn rules() -> Rules {
    Rules::parse(RULES).expect("the fixture's rules parse")
}

/// A version written in a test.
pub fn v(text: &str) -> Version {
    Version::parse(text).expect("a version")
}
