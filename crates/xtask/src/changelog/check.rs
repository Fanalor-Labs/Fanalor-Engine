//! `cargo xtask changelog check`: every fragment, every release file and
//! the index, each problem with its file and line.

use std::path::Path;

use super::fragment;
use super::index;
use super::layout::{self, Tree, INDEX};
use super::problem::Problem;
use super::release_file;

/// What the check found.
#[derive(Debug)]
pub struct Report {
    /// The fragments checked.
    pub fragments: usize,
    /// The release files checked.
    pub releases: usize,
    /// Everything wrong; none when the changelog is fine.
    pub problems: Vec<Problem>,
}

/// Checks the changelog of the repository at `root`.
pub fn check(root: &Path) -> Report {
    let tree = match layout::scan(root) {
        Ok(tree) => tree,
        Err(error) => {
            return Report {
                fragments: 0,
                releases: 0,
                problems: vec![Problem::file(layout::DIR, error)],
            }
        }
    };
    let mut problems = tree.strays.clone();
    for path in &tree.fragments {
        problems.extend(fragment::name_problem(path));
        match std::fs::read_to_string(root.join(path)) {
            Ok(text) => {
                if let Err(found) = fragment::parse(path, &text) {
                    problems.extend(found);
                }
            }
            Err(error) => problems.push(Problem::file(path, format!("cannot read it: {error}"))),
        }
    }
    let mut dates = Vec::new();
    for found in &tree.releases {
        match std::fs::read_to_string(root.join(&found.path)) {
            Ok(text) => {
                problems.extend(release_file::check(&found.path, &text, &found.version));
                dates.push(release_file::date(&text).map(str::to_owned));
            }
            Err(error) => {
                problems.push(Problem::file(
                    &found.path,
                    format!("cannot read it: {error}"),
                ));
                dates.push(None);
            }
        }
    }
    match std::fs::read_to_string(root.join(INDEX)) {
        Ok(text) => problems.extend(check_index(&text, &tree, &dates)),
        Err(error) => problems.push(Problem::file(INDEX, format!("cannot read it: {error}"))),
    }
    Report {
        fragments: tree.fragments.len(),
        releases: tree.releases.len(),
        problems,
    }
}

/// The index lists every release file and only those, newest first, each
/// with its file's date and its tag's link; `[Unreleased]` compares from
/// the newest, at the address and tag prefix every tag link uses. `dates` is each release file's heading date, in `tree`'s order.
fn check_index(text: &str, tree: &Tree, dates: &[Option<String>]) -> Vec<Problem> {
    let (listed, mut problems) = index::parse(text);
    // `[Unreleased]`, comparing from the newest release, gives every tag
    // link's address and prefix; with no release yet there is none.
    let origin = tree
        .releases
        .first()
        .map(|newest| index::origin(text, &newest.version));
    for pair in listed.windows(2) {
        if pair[1].version >= pair[0].version {
            problems.push(Problem::at(
                INDEX,
                pair[1].line,
                format!(
                    "{} is listed after {}: newest first, once each",
                    pair[1].version, pair[0].version
                ),
            ));
        }
    }
    for entry in &listed {
        let Some(at) = tree
            .releases
            .iter()
            .position(|f| f.version == entry.version)
        else {
            problems.push(Problem::at(
                INDEX,
                entry.line,
                format!("{} is listed, but {} is no file", entry.version, entry.path),
            ));
            continue;
        };
        if let Some(date) = &dates[at] {
            if date != &entry.date {
                problems.push(Problem::at(
                    INDEX,
                    entry.line,
                    format!(
                        "{} is listed as of {}, but its file's heading says {date}",
                        entry.version, entry.date
                    ),
                ));
            }
        }
        problems.extend(tag_link(text, entry, origin.as_ref()));
    }
    for found in &tree.releases {
        if !listed.iter().any(|entry| entry.version == found.version) {
            problems.push(Problem::file(
                INDEX,
                format!(
                    "{} is not listed: no line links {}",
                    found.version, found.path
                ),
            ));
        }
    }
    if let Some(Err(problem)) = origin {
        problems.push(problem);
    }
    problems
}

/// `entry`'s `[X.Y.Z]: ` link, which is its tag's at `origin`'s address
/// and prefix (when `origin` could be read; its own problem says why not).
fn tag_link(
    text: &str,
    entry: &index::Listed,
    origin: Option<&Result<index::Origin<'_>, Problem>>,
) -> Option<Problem> {
    let version = &entry.version;
    let Some((line, url)) = index::link(text, &version.to_string()) else {
        return Some(Problem::at(
            INDEX,
            entry.line,
            format!("no `[{version}]: ` link to its tag"),
        ));
    };
    let Some(Ok(origin)) = origin else {
        return None;
    };
    (!origin.is_tag(url, version)).then(|| {
        Problem::at(
            INDEX,
            line,
            format!(
                "`[{version}]: {url}` is not its tag at `[Unreleased]`'s address and prefix: `{}`",
                origin.tag(version)
            ),
        )
    })
}

#[cfg(test)]
mod tests {
    use super::super::fixture::Tree as Fake;
    use super::*;

    const INDEX_PATH: &str = "CHANGELOG.md";

    fn said(fake: &Fake) -> Vec<String> {
        check(fake.root())
            .problems
            .iter()
            .map(ToString::to_string)
            .collect()
    }

    #[test]
    fn the_fixture_passes_and_is_counted() {
        let fake = Fake::create();
        let report = check(fake.root());
        assert!(report.problems.is_empty(), "{:#?}", report.problems);
        assert_eq!((report.fragments, report.releases), (2, 3));
    }

    #[test]
    fn a_bad_fragment_is_reported_with_its_line() {
        let fake = Fake::create();
        fake.write(
            "changelog/unreleased/Bad Name.md",
            "## [0.5.2]\n### Added\n- A.\n",
        );
        let found = said(&fake);
        assert_eq!(found.len(), 2, "{found:#?}");
        assert!(found[0].starts_with("changelog/unreleased/Bad Name.md: `Bad Name.md` is not"));
        assert!(found[1].starts_with("changelog/unreleased/Bad Name.md:1: a version heading"));
    }

    #[test]
    fn a_release_file_unlisted_or_listed_without_a_file_fails() {
        let fake = Fake::create();
        fake.write(
            "changelog/0.x/0.3/0.3.0.md",
            "## [0.3.0] — 2026-11-24\n\nIt.\n",
        );
        fake.remove("changelog/0.x/0.5/0.5.0.md");
        let found = said(&fake);
        assert_eq!(found.len(), 2, "{found:#?}");
        assert!(found[0].starts_with("CHANGELOG.md:12: 0.5.0 is listed, but"));
        assert!(found[1].starts_with("CHANGELOG.md: 0.3.0 is not listed"));
    }

    #[test]
    fn the_index_s_order_dates_and_links_follow_the_files() {
        let fake = Fake::create();
        fake.edit("CHANGELOG.md", "— 2026-12-09 ·", "— 2026-12-08 ·");
        fake.edit(
            "CHANGELOG.md",
            "[0.4.0]: https://example.com/engine/releases/tag/V0.4.0\n",
            "",
        );
        fake.edit("CHANGELOG.md", "v0.5.1...HEAD", "v0.5.0...HEAD");
        let found = said(&fake);
        assert_eq!(found.len(), 3, "{found:#?}");
        assert!(
            found[0].contains(":12: 0.5.0 is listed as of 2026-12-08"),
            "{found:#?}"
        );
        assert!(found[1].contains(":13: no `[0.4.0]: ` link"), "{found:#?}");
        assert!(found[2].contains(":15: `[Unreleased]: "), "{found:#?}");

        let fake = Fake::create();
        fake.edit(INDEX_PATH, "releases/tag/v0.5.0", "releases/tag/v0.5.9");
        fake.edit(
            INDEX_PATH,
            "https://example.com/engine/releases/tag/V0.4.0",
            "https://elsewhere.org/engine/releases/tag/v0.4.0",
        );
        let found = said(&fake);
        assert_eq!(found.len(), 2, "{found:#?}");
        assert!(
            found[0].starts_with("CHANGELOG.md:17: `[0.5.0]: https://example.com/engine/releases/tag/v0.5.9` is not its tag")
                && found[0].ends_with("`https://example.com/engine/releases/tag/v0.5.0`"),
            "a wrong tag: {found:#?}"
        );
        assert!(
            found[1].starts_with("CHANGELOG.md:18: `[0.4.0]: https://elsewhere.org/"),
            "a foreign host: {found:#?}"
        );

        let fake = Fake::create();
        let swapped = fake
            .read("CHANGELOG.md")
            .replace(
                "- [0.5.1](changelog/0.x/0.5/0.5.1.md) — 2026-12-12 · [tag][0.5.1]\n- [0.5.0](changelog/0.x/0.5/0.5.0.md) — 2026-12-09 · [tag][0.5.0]",
                "- [0.5.0](changelog/0.x/0.5/0.5.0.md) — 2026-12-09 · [tag][0.5.0]\n- [0.5.1](changelog/0.x/0.5/0.5.1.md) — 2026-12-12 · [tag][0.5.1]",
            );
        fake.write("CHANGELOG.md", &swapped);
        let found = said(&fake);
        assert_eq!(found.len(), 1, "{found:#?}");
        assert!(found[0].contains(":12: 0.5.1 is listed after 0.5.0"));
    }

    #[test]
    fn a_release_file_s_own_problems_and_strays_are_reported() {
        let fake = Fake::create();
        fake.edit(
            "changelog/0.x/0.4/0.4.0.md",
            "0.4 closes gaps.",
            "TODO: intro",
        );
        fake.write("changelog/notes.md", "x\n");
        let found = said(&fake);
        assert_eq!(found.len(), 2, "{found:#?}");
        assert!(found[0].starts_with("changelog/notes.md: "));
        assert!(found[1].starts_with("changelog/0.x/0.4/0.4.0.md:3: the introduction is still"));
    }

    #[test]
    fn no_changelog_folder_is_one_problem() {
        let fake = Fake::create();
        std::fs::remove_dir_all(fake.root().join("changelog")).expect("removed");
        let found = said(&fake);
        assert_eq!(found, ["changelog: no changelog/ folder"]);
    }
}
