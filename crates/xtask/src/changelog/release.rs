//! `cargo xtask changelog release X.Y.Z [--date YYYY-MM-DD]`: the
//! fragments assembled into the release's file, its line and links added
//! to the index, the fragments deleted. Everything is checked before
//! anything is written, so a refusal leaves the tree as it was, and a
//! second run refuses: the file exists, and no fragment is left.

use std::path::Path;

use super::assemble::assemble;
use super::check::check;
use super::date;
use super::fragment;
use super::index;
use super::layout::{self, INDEX};
use super::next;
use super::write;
use crate::version::Version;

/// What a release wrote.
#[derive(Debug, PartialEq, Eq)]
pub struct Released {
    /// The release's file, from the root.
    pub path: String,
    /// The fragments it was made of, deleted.
    pub fragments: Vec<String>,
    /// How many entries it holds.
    pub entries: usize,
}

/// Assembles release `version` of `date` in the repository at `root`.
pub fn release(root: &Path, version: &Version, date: &str) -> Result<Released, String> {
    if Version::release(&version.to_string()).is_err() {
        return Err(format!("{version} is not a release's version, X.Y.Z"));
    }
    if !date::is_date(date) {
        return Err(format!("`{date}` is no YYYY-MM-DD date"));
    }
    let report = check(root);
    if !report.problems.is_empty() {
        let listed: Vec<String> = report.problems.iter().map(ToString::to_string).collect();
        return Err(format!(
            "`cargo xtask changelog check` fails; fix it first:\n  {}",
            listed.join("\n  ")
        ));
    }
    let tree = layout::scan(root)?;
    next::check(version, &tree.releases)?;
    let path = layout::release_path(version);
    if root.join(&path).exists() {
        return Err(format!("{path} exists already"));
    }
    if tree.fragments.is_empty() {
        return Err(format!(
            "no fragment under {}/: nothing to release",
            layout::UNRELEASED
        ));
    }
    let mut fragments = Vec::new();
    for fragment_path in &tree.fragments {
        let text = std::fs::read_to_string(root.join(fragment_path))
            .map_err(|error| format!("cannot read {fragment_path}: {error}"))?;
        let parsed = fragment::parse(fragment_path, &text).map_err(|problems| {
            let listed: Vec<String> = problems.iter().map(ToString::to_string).collect();
            listed.join("\n")
        })?;
        fragments.push((fragment_path.clone(), parsed));
    }
    let entries = fragments
        .iter()
        .flat_map(|(_, f)| &f.sections)
        .map(|s| s.entries.len())
        .sum();
    let index_path = root.join(INDEX);
    let old_index = std::fs::read_to_string(&index_path)
        .map_err(|error| format!("cannot read {INDEX}: {error}"))?;
    let new_index = index::add(&old_index, version, date)?;
    let (_, tag) = index::link(&new_index, &version.to_string())
        .ok_or_else(|| format!("{INDEX}: no link to {version}'s tag was added"))?;
    let text = assemble(version, date, tag, &fragments);

    // Written: the file (never over one), then the index replaced whole,
    // the file and its new folders taken back if the index cannot be;
    // then the fragments deleted.
    let created = write::create_new(&root.join(&path), &text)
        .map_err(|error| format!("cannot write {path}: {error}"))?;
    if let Err(error) = write::replace(&index_path, &new_index) {
        let undone = if created.undo() {
            "taken back"
        } else {
            "left behind: delete it"
        };
        return Err(format!("cannot write {INDEX}: {error}; {path} {undone}"));
    }
    let left: Vec<String> = tree
        .fragments
        .iter()
        .filter(|fragment| std::fs::remove_file(root.join(fragment)).is_err())
        .cloned()
        .collect();
    if !left.is_empty() {
        return Err(format!(
            "{path} and {INDEX} written, but these fragments could not be deleted: {}",
            left.join(", ")
        ));
    }
    Ok(Released {
        path,
        fragments: tree.fragments,
        entries,
    })
}

#[cfg(test)]
mod tests {
    use super::super::fixture::Tree as Fake;
    use super::*;

    fn v(text: &str) -> Version {
        Version::parse(text).expect("a version")
    }

    #[test]
    fn a_release_assembles_lists_and_deletes_the_fragments() {
        let fake = Fake::create();
        let released = release(fake.root(), &v("0.5.2"), "2026-12-20").expect("released");
        assert_eq!(released.path, "changelog/0.x/0.5/0.5.2.md");
        assert_eq!(released.entries, 4);
        assert_eq!(
            fake.read(&released.path),
            "## [0.5.2] — 2026-12-20\n\nTODO: intro\n\n\
             ### Added\n- A small thing.\n- **A feature.** It does a thing,\n  over two lines.\n\n\
             ### Changed\n- **Breaking, `core`:** `a` is `b`.\n\n\
             ### Fixed\n- A fix for\n  a bug.\n  - With a nested point.\n\n\
             [0.5.2]: https://example.com/engine/releases/tag/v0.5.2\n"
        );
        let index = fake.read("CHANGELOG.md");
        assert!(index.contains(
            "## Releases\n\n- [0.5.2](changelog/0.x/0.5/0.5.2.md) — 2026-12-20 · [tag][0.5.2]\n- [0.5.1]"
        ));
        assert!(index.contains(
            "[Unreleased]: https://example.com/engine/compare/v0.5.2...HEAD\n\
             [0.5.2]: https://example.com/engine/releases/tag/v0.5.2\n[0.5.1]"
        ));
        assert!(!fake.exists("changelog/unreleased/a-fix.md"));
        assert!(!fake.exists("changelog/unreleased/b-feature.md"));
        // The check now fails only on the introduction a person writes.
        let problems = check(fake.root()).problems;
        assert_eq!(problems.len(), 1, "{problems:#?}");
        assert!(problems[0].message.contains("TODO: intro"));
    }

    #[test]
    fn a_second_run_refuses_and_changes_nothing() {
        let fake = Fake::create();
        release(fake.root(), &v("0.5.2"), "2026-12-20").expect("released");
        fake.edit("changelog/0.x/0.5/0.5.2.md", "TODO: intro", "It fixes.");
        let index = fake.read("CHANGELOG.md");
        let file = fake.read("changelog/0.x/0.5/0.5.2.md");
        let error = release(fake.root(), &v("0.5.2"), "2026-12-20").expect_err("again");
        assert!(error.contains("0.5.2 is released already"), "{error}");
        let error = release(fake.root(), &v("0.5.3"), "2026-12-21").expect_err("empty");
        assert!(error.contains("no fragment"), "{error}");
        assert_eq!(fake.read("CHANGELOG.md"), index);
        assert_eq!(fake.read("changelog/0.x/0.5/0.5.2.md"), file);
    }

    #[test]
    fn an_old_version_a_bad_date_or_a_failing_check_is_refused() {
        let fake = Fake::create();
        let error = release(fake.root(), &v("0.5.1"), "2026-12-20").expect_err("old");
        assert!(error.contains("0.5.1 is released already"), "{error}");
        let error = release(fake.root(), &v("0.5.0"), "2026-12-20").expect_err("older");
        assert!(error.contains("0.5.0 is released already"), "{error}");
        let error = release(fake.root(), &v("0.5.3"), "2026-12-20").expect_err("skips");
        assert!(error.contains("the next is 0.5.2"), "{error}");
        let error = release(fake.root(), &v("0.6"), "2026-12-20").expect_err("X.Y");
        assert!(error.contains("X.Y.Z"), "{error}");
        let error = release(fake.root(), &v("0.5.2"), "2026-02-30").expect_err("date");
        assert!(error.contains("no YYYY-MM-DD date"), "{error}");
        fake.write("changelog/unreleased/bad.md", "Some prose.\n");
        let error = release(fake.root(), &v("0.5.2"), "2026-12-20").expect_err("check");
        assert!(error.contains("changelog/unreleased/bad.md:1:"), "{error}");
        assert!(
            fake.exists("changelog/unreleased/a-fix.md"),
            "nothing deleted"
        );
        assert!(
            !fake.exists("changelog/0.x/0.5/0.5.2.md"),
            "nothing written"
        );
    }

    #[test]
    fn an_existing_file_is_never_overwritten() {
        let fake = Fake::create();
        fake.write(
            "changelog/0.x/0.6/0.6.0.md",
            "## [0.6.0] — 2027-01-01\n\nMine.\n",
        );
        // Unlisted, the check refuses first; either way it stays.
        assert!(release(fake.root(), &v("0.6.0"), "2027-01-04").is_err());
        assert_eq!(
            fake.read("changelog/0.x/0.6/0.6.0.md"),
            "## [0.6.0] — 2027-01-01\n\nMine.\n"
        );
    }

    #[test]
    fn the_next_patch_of_an_older_minor_keeps_the_index_in_order() {
        let fake = Fake::create();
        let released = release(fake.root(), &v("0.4.1"), "2026-12-20").expect("released");
        assert_eq!(released.path, "changelog/0.x/0.4/0.4.1.md");
        fake.edit(&released.path, "TODO: intro", "It fixes.");
        let report = check(fake.root());
        assert!(report.problems.is_empty(), "{:#?}", report.problems);
        let (listed, _) = index::parse(&fake.read(INDEX));
        let order: Vec<String> = listed.iter().map(|l| l.version.to_string()).collect();
        assert_eq!(order, ["0.5.1", "0.5.0", "0.4.1", "0.4.0"]);
        // And the newest line goes on from where it was.
        fake.write("changelog/unreleased/next.md", "### Fixed\n- It.\n");
        release(fake.root(), &v("0.5.2"), "2026-12-21").expect("released");
    }

    #[test]
    fn a_new_minor_line_gets_its_folder() {
        let fake = Fake::create();
        let released = release(fake.root(), &v("1.0.0"), "2027-02-01").expect("released");
        assert_eq!(released.path, "changelog/1.x/1.0/1.0.0.md");
        assert!(check(fake.root())
            .problems
            .iter()
            .all(|p| p.message.contains("TODO: intro")));
    }
}
