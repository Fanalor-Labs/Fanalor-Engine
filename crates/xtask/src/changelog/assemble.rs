//! A release's file made from its fragments: the heading, an introduction
//! left for a person to write, then each section in Keep a Changelog's
//! order, its entries by fragment name and, within one, as it wrote them.

use super::fragment::Fragment;
use super::kind::Kind;
use super::TODO_INTRO;
use crate::version::Version;

/// The text of release `version`'s file of `date`, from `fragments`
/// (each with its name), in any order: the result is the same. `tag` is
/// the release's tag link, a reference at the end so the heading's
/// `[X.Y.Z]` renders as a link.
pub fn assemble(
    version: &Version,
    date: &str,
    tag: &str,
    fragments: &[(String, Fragment)],
) -> String {
    let mut sorted: Vec<&(String, Fragment)> = fragments.iter().collect();
    sorted.sort_by(|a, b| a.0.cmp(&b.0));
    let mut out = format!("## [{version}] — {date}\n\n{TODO_INTRO}\n");
    for kind in Kind::ALL {
        let entries: Vec<&Vec<String>> = sorted
            .iter()
            .flat_map(|(_, fragment)| &fragment.sections)
            .filter(|section| section.kind == kind)
            .flat_map(|section| &section.entries)
            .collect();
        if entries.is_empty() {
            continue;
        }
        out.push_str(&format!("\n### {}\n", kind.name()));
        for line in entries.into_iter().flatten() {
            out.push_str(line);
            out.push('\n');
        }
    }
    out.push_str(&format!("\n[{version}]: {tag}\n"));
    out
}

#[cfg(test)]
mod tests {
    use super::super::fragment::parse;
    use super::*;

    const TAG: &str = "https://example.com/tag/v0.6.0";

    fn fragment(name: &str, text: &str) -> (String, Fragment) {
        (name.to_owned(), parse(name, text).expect("a fragment"))
    }

    #[test]
    fn sections_merge_in_keep_a_changelog_order_entries_by_fragment_name() {
        let b = fragment(
            "b.md",
            "### Fixed\n- B fix.\n### Added\n- B add,\n  two lines.\n\n  And more.\n",
        );
        let a = fragment(
            "a.md",
            "### Security\n- A sec.\n### Changed\n- **Breaking, `x`:** A.\n### Fixed\n- A fix.\n- A fix 2.\n",
        );
        let v = Version::parse("0.6.0").expect("a version");
        let text = assemble(&v, "2027-01-04", TAG, &[b, a]);
        assert_eq!(
            text,
            "## [0.6.0] — 2027-01-04\n\nTODO: intro\n\n\
             ### Added\n- B add,\n  two lines.\n\n  And more.\n\n\
             ### Changed\n- **Breaking, `x`:** A.\n\n\
             ### Fixed\n- A fix.\n- A fix 2.\n- B fix.\n\n\
             ### Security\n- A sec.\n\n\
             [0.6.0]: https://example.com/tag/v0.6.0\n"
        );
    }

    #[test]
    fn the_order_given_does_not_matter() {
        let one = fragment("one.md", "### Fixed\n- One.\n");
        let two = fragment("two.md", "### Fixed\n- Two.\n");
        let v = Version::parse("0.6.0").expect("a version");
        let forward = assemble(&v, "2027-01-04", TAG, &[one, two]);
        let one = fragment("one.md", "### Fixed\n- One.\n");
        let two = fragment("two.md", "### Fixed\n- Two.\n");
        assert_eq!(forward, assemble(&v, "2027-01-04", TAG, &[two, one]));
    }
}
