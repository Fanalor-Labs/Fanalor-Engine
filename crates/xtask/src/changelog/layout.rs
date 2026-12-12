//! Where the changelog's files live, and finding them: the index at the
//! root, one file per release under `changelog/<major>.x/<major>.<minor>/`,
//! the fragments under `changelog/unreleased/`.

use std::path::Path;

use super::problem::Problem;
use crate::version::Version;

/// The index: the format line, one line per release, the links.
pub const INDEX: &str = "CHANGELOG.md";
/// The folder of the release files and the fragments.
pub const DIR: &str = "changelog";
/// The folder of the fragments, one per pull request.
pub const UNRELEASED: &str = "changelog/unreleased";

/// A release's file, from the root: `changelog/0.x/0.5/0.5.1.md`.
pub fn release_path(version: &Version) -> String {
    format!(
        "{DIR}/{}.x/{}/{version}.md",
        version.major(),
        version.series()
    )
}

/// A release file found under [`DIR`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    /// The release its name says, `0.5.1` for `0.5.1.md`.
    pub version: Version,
    /// From the root: `changelog/0.x/0.5/0.5.1.md`.
    pub path: String,
}

/// What is under [`DIR`].
#[derive(Debug, Default)]
pub struct Tree {
    /// Every release file, newest first.
    pub releases: Vec<Found>,
    /// Every fragment's path from the root, sorted.
    pub fragments: Vec<String>,
    /// Files and folders that are neither, each saying where it belongs.
    pub strays: Vec<Problem>,
}

/// Everything under `root`'s [`DIR`]; an error when it is not a folder.
/// [`UNRELEASED`] missing is no fragment: a release deletes the last one,
/// and git keeps no empty folder.
pub fn scan(root: &Path) -> Result<Tree, String> {
    let mut tree = Tree::default();
    let top = entries(root, DIR).ok_or_else(|| format!("no {DIR}/ folder"))?;
    let unreleased = UNRELEASED.rsplit('/').next().unwrap_or_default();
    for (name, is_dir) in top {
        let path = format!("{DIR}/{name}");
        if is_dir && name == unreleased {
            scan_fragments(root, &mut tree);
        } else if let Some(major) = name.strip_suffix(".x").filter(|_| is_dir) {
            scan_major(root, &path, major, &mut tree);
        } else {
            tree.strays.push(Problem::file(
                &path,
                format!(
                    "not a release's folder (`{DIR}/<major>.x/`) nor {UNRELEASED}/: \
                     a fragment goes in {UNRELEASED}/"
                ),
            ));
        }
    }
    tree.releases.sort_by(|a, b| b.version.cmp(&a.version));
    Ok(tree)
}

fn scan_fragments(root: &Path, tree: &mut Tree) {
    for (name, is_dir) in entries(root, UNRELEASED).unwrap_or_default() {
        let path = format!("{UNRELEASED}/{name}");
        if !is_dir && name.ends_with(".md") {
            tree.fragments.push(path);
        } else {
            tree.strays.push(Problem::file(
                &path,
                "not a fragment: the folder holds only `<topic>.md` files",
            ));
        }
    }
}

fn scan_major(root: &Path, dir: &str, major: &str, tree: &mut Tree) {
    for (name, is_dir) in entries(root, dir).unwrap_or_default() {
        let path = format!("{dir}/{name}");
        let line = Version::parse(&name)
            .ok()
            .filter(|_| name.split('.').count() == 2);
        match line {
            Some(line) if is_dir && line.major().to_string() == major => {
                scan_minor(root, &path, &line, tree);
            }
            _ => tree.strays.push(Problem::file(
                &path,
                format!("not a minor line's folder: `{dir}/{major}.<minor>/`"),
            )),
        }
    }
}

fn scan_minor(root: &Path, dir: &str, line: &Version, tree: &mut Tree) {
    for (name, is_dir) in entries(root, dir).unwrap_or_default() {
        let path = format!("{dir}/{name}");
        let version = name
            .strip_suffix(".md")
            .and_then(|stem| Version::release(stem).ok());
        match version {
            Some(version) if !is_dir && release_path(&version) == path => {
                tree.releases.push(Found { version, path });
            }
            Some(version) if !is_dir => tree.strays.push(Problem::file(
                &path,
                format!(
                    "{version}'s file belongs at {}, not under {line}/",
                    release_path(&version)
                ),
            )),
            _ => tree.strays.push(Problem::file(
                &path,
                format!("not a release's file: `{dir}/{line}.<patch>.md`"),
            )),
        }
    }
}

/// The names in folder `dir` under `root`, sorted, each with whether it
/// is a folder; `None` when `dir` is not a folder.
fn entries(root: &Path, dir: &str) -> Option<Vec<(String, bool)>> {
    let read = std::fs::read_dir(root.join(dir)).ok()?;
    let mut found: Vec<(String, bool)> = read
        .flatten()
        .map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            let is_dir = entry.file_type().is_ok_and(|kind| kind.is_dir());
            (name, is_dir)
        })
        .collect();
    found.sort();
    Some(found)
}

#[cfg(test)]
mod tests {
    use super::super::fixture::Tree as Fake;
    use super::*;

    fn v(text: &str) -> Version {
        Version::parse(text).expect("a version")
    }

    #[test]
    fn a_release_s_file_is_under_its_major_and_its_minor_line() {
        assert_eq!(release_path(&v("0.5.1")), "changelog/0.x/0.5/0.5.1.md");
        assert_eq!(release_path(&v("1.10.0")), "changelog/1.x/1.10/1.10.0.md");
    }

    #[test]
    fn the_tree_lists_releases_newest_first_and_fragments_sorted() {
        let fake = Fake::create();
        let tree = scan(fake.root()).expect("a tree");
        let versions: Vec<String> = tree
            .releases
            .iter()
            .map(|f| f.version.to_string())
            .collect();
        assert_eq!(versions, ["0.5.1", "0.5.0", "0.4.0"]);
        assert_eq!(
            tree.fragments,
            [
                "changelog/unreleased/a-fix.md",
                "changelog/unreleased/b-feature.md"
            ]
        );
        assert!(tree.strays.is_empty(), "{:#?}", tree.strays);
    }

    #[test]
    fn no_unreleased_folder_is_no_fragment_and_no_changelog_folder_an_error() {
        let fake = Fake::create();
        fake.remove("changelog/unreleased/a-fix.md");
        fake.remove("changelog/unreleased/b-feature.md");
        std::fs::remove_dir(fake.root().join(UNRELEASED)).expect("removed");
        assert!(scan(fake.root()).expect("a tree").fragments.is_empty());
        std::fs::remove_dir_all(fake.root().join(DIR)).expect("removed");
        assert!(scan(fake.root()).is_err());
    }

    #[test]
    fn a_file_out_of_place_says_where_it_belongs() {
        let fake = Fake::create();
        fake.write("changelog/0.x/0.4/0.5.2.md", "## [0.5.2] — 2026-12-20\n");
        fake.write("changelog/0.x/0.5/notes.md", "x\n");
        fake.write("changelog/0.x/1.0/1.0.0.md", "x\n");
        fake.write("changelog/0.5.3.md", "x\n");
        fake.write("changelog/unreleased/.gitkeep", "");
        fake.write("changelog/unreleased/topic.txt", "x\n");
        let tree = scan(fake.root()).expect("a tree");
        let said: Vec<String> = tree.strays.iter().map(ToString::to_string).collect();
        assert_eq!(said.len(), 6, "{said:#?}");
        assert!(said
            .iter()
            .any(|s| s.starts_with("changelog/0.x/0.4/0.5.2.md: ")
                && s.contains("belongs at changelog/0.x/0.5/0.5.2.md")));
        assert!(said.iter().any(|s| s.starts_with("changelog/0.x/1.0: ")));
        assert!(said.iter().any(|s| s.starts_with("changelog/0.5.3.md: ")));
        assert!(said
            .iter()
            .any(|s| s.starts_with("changelog/unreleased/.gitkeep: ")));
        assert_eq!(tree.releases.len(), 3, "the strays are no releases");
    }
}
