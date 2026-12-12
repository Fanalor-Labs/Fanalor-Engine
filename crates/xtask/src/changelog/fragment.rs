//! A fragment: one pull request's entries, `changelog/unreleased/<topic>.md`,
//! holding only Keep a Changelog's `###` sections and their list entries.

use super::kind::Kind;
use super::problem::Problem;
use super::BREAKING_MARKER;

/// A fragment that parsed: its sections in the order it wrote them.
#[derive(Debug, PartialEq, Eq)]
pub struct Fragment {
    /// Each section once, with at least one entry.
    pub sections: Vec<Section>,
}

/// One `### Kind` section of a fragment.
#[derive(Debug, PartialEq, Eq)]
pub struct Section {
    /// Which section.
    pub kind: Kind,
    /// Its entries, in the fragment's order.
    pub entries: Vec<Entry>,
}

/// One list entry: its `- ` line and the indented lines under it, blank
/// lines inside kept and trailing ones dropped.
pub type Entry = Vec<String>;

/// What is wrong with a fragment's file name (`path`'s last part), if
/// anything: a branch's topic, lowercase letters, digits, `-` and `.`,
/// then `.md`.
pub fn name_problem(path: &str) -> Option<Problem> {
    let name = path.rsplit('/').next().unwrap_or(path);
    let stem = name.strip_suffix(".md").unwrap_or(name);
    let fine = stem
        .chars()
        .next()
        .is_some_and(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
        && stem
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '.');
    (!fine).then(|| {
        Problem::file(
            path,
            format!(
                "`{name}` is not `<topic>.md`, the pull request's branch topic \
                 (lowercase letters, digits, `-`, `.`): `web-phone-layout.md`"
            ),
        )
    })
}

/// Parses fragment `path`'s `text`; every problem when it is not one.
pub fn parse(path: &str, text: &str) -> Result<Fragment, Vec<Problem>> {
    let mut problems = Vec::new();
    let mut sections: Vec<Section> = Vec::new();
    // Under a heading that is no section: its lines are not reported again.
    let mut skipping = false;
    let mut in_entry = false;
    let mut starts = Vec::new();
    for (index, line) in text.lines().enumerate() {
        let number = index + 1;
        let mut problem = |message: String| problems.push(Problem::at(path, number, message));
        if line.trim().is_empty() {
            if in_entry {
                if let Some(entry) = sections.last_mut().and_then(|s| s.entries.last_mut()) {
                    entry.push(String::new());
                }
            }
            continue;
        }
        if line.starts_with('#') {
            in_entry = false;
            let hashes = line.chars().take_while(|&c| c == '#').count();
            let rest = &line[hashes..];
            if hashes == 3 && rest.starts_with(' ') {
                let name = rest.trim();
                match Kind::parse(name) {
                    Some(kind) if sections.iter().any(|s| s.kind == kind) => {
                        skipping = true;
                        problem(format!(
                            "a second `### {name}`: each section once, its entries together"
                        ));
                    }
                    Some(kind) => {
                        skipping = false;
                        starts.push(number);
                        sections.push(Section {
                            kind,
                            entries: Vec::new(),
                        });
                    }
                    None => {
                        skipping = true;
                        problem(format!(
                            "`### {name}` is no section a fragment holds: one of {}",
                            Kind::listed()
                        ));
                    }
                }
            } else if hashes == 2 && rest.trim_start().starts_with('[') {
                skipping = true;
                problem(
                    "a version heading: a fragment belongs to no release yet; \
                     `cargo xtask changelog release` writes the heading"
                        .to_owned(),
                );
            } else {
                skipping = true;
                problem(format!(
                    "a `{}` heading: a fragment holds only `### {}` sections",
                    "#".repeat(hashes),
                    Kind::Added.name()
                ));
            }
            continue;
        }
        if let Some(entry) = line.strip_prefix("- ") {
            in_entry = false;
            if skipping {
                continue;
            }
            let Some(section) = sections.last_mut() else {
                problem(format!(
                    "an entry before any section: start with `### {}` (or another of {})",
                    Kind::Added.name(),
                    Kind::listed()
                ));
                continue;
            };
            if entry.trim().is_empty() {
                problem("an empty entry".to_owned());
                continue;
            }
            if line.starts_with(BREAKING_MARKER) && section.kind != Kind::Changed {
                problem(format!(
                    "a Breaking entry under `### {}`: it belongs under `### {}`",
                    section.kind.name(),
                    Kind::Changed.name()
                ));
            }
            section.entries.push(vec![line.to_owned()]);
            in_entry = true;
            continue;
        }
        if line.starts_with([' ', '\t']) {
            if in_entry {
                if let Some(entry) = sections.last_mut().and_then(|s| s.entries.last_mut()) {
                    entry.push(line.to_owned());
                }
            } else if !skipping {
                problem("an indented line under no entry".to_owned());
            }
            continue;
        }
        in_entry = false;
        if !skipping {
            problem(format!(
                "`{line}` is no list entry: a fragment holds `- ` entries under `###` sections \
                 (a line that goes on is indented)"
            ));
        }
    }
    for (section, line) in sections.iter_mut().zip(&starts) {
        for entry in &mut section.entries {
            while entry.last().is_some_and(|l| l.is_empty()) {
                entry.pop();
            }
        }
        if section.entries.is_empty() {
            problems.push(Problem::at(
                path,
                *line,
                format!("`### {}` has no entry", section.kind.name()),
            ));
        }
    }
    if sections.is_empty() && problems.is_empty() {
        problems.push(Problem::file(
            path,
            format!(
                "no entry: a fragment holds at least one `### {}` (or {}) section with a `- ` entry",
                Kind::Added.name(),
                Kind::listed()
            ),
        ));
    }
    if problems.is_empty() {
        Ok(Fragment { sections })
    } else {
        Err(problems)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PATH: &str = "changelog/unreleased/topic.md";

    fn problems(text: &str) -> Vec<String> {
        match parse(PATH, text) {
            Ok(fragment) => panic!("parsed: {fragment:#?}"),
            Err(problems) => problems.iter().map(ToString::to_string).collect(),
        }
    }

    #[test]
    fn sections_and_their_entries_parse_with_continuations() {
        let text = "### Fixed\n- One\n  goes on.\n\n  A second paragraph.\n- Two.\n\n\
                    ### Changed\n- **Breaking, `core`:** `a` is `b`.\n\n";
        let fragment = parse(PATH, text).expect("a fragment");
        assert_eq!(fragment.sections.len(), 2);
        assert_eq!(fragment.sections[0].kind, Kind::Fixed);
        assert_eq!(
            fragment.sections[0].entries,
            [
                vec!["- One", "  goes on.", "", "  A second paragraph."],
                vec!["- Two."]
            ]
        );
        assert_eq!(fragment.sections[1].entries.len(), 1);
    }

    #[test]
    fn only_keep_a_changelog_sections_once_each() {
        let said = problems("### Breaking\n- A thing.\n\n### Fixed\n- A.\n### Fixed\n- B.\n");
        assert_eq!(said.len(), 2, "{said:#?}");
        assert!(said[0].starts_with(&format!("{PATH}:1: `### Breaking` is no section")));
        assert!(said[1].starts_with(&format!("{PATH}:6: a second `### Fixed`")));
    }

    #[test]
    fn no_version_or_other_headings() {
        let said = problems("## [0.5.2] — 2026-12-20\n\n### Added\n- A.\n## Notes\n# Title\n");
        assert_eq!(said.len(), 3, "{said:#?}");
        assert!(said[0].contains(":1: a version heading"), "{said:#?}");
        assert!(said[1].contains(":5: a `##` heading"), "{said:#?}");
        assert!(said[2].contains(":6: a `#` heading"), "{said:#?}");
    }

    #[test]
    fn at_least_one_entry_and_none_outside_a_section() {
        assert!(problems("")[0].contains("no entry"));
        assert!(problems("\n\n")[0].contains("no entry"));
        let said = problems("- Early.\n### Added\n\n### Fixed\n- A.\n");
        assert_eq!(said.len(), 2, "{said:#?}");
        assert!(said[0].contains(":1: an entry before any section"));
        assert!(said[1].contains(":2: `### Added` has no entry"));
    }

    #[test]
    fn prose_and_stray_indents_are_no_entries() {
        let said = problems("Intro text.\n### Added\n  indented\n- A.\n* B.\n- \n");
        assert_eq!(said.len(), 4, "{said:#?}");
        assert!(said[0].contains(":1: `Intro text.` is no list entry"));
        assert!(said[1].contains(":3: an indented line under no entry"));
        assert!(said[2].contains(":5: `* B.` is no list entry"));
        assert!(said[3].contains(":6: an empty entry"));
    }

    #[test]
    fn a_breaking_entry_belongs_under_changed() {
        let said = problems("### Added\n- **Breaking, `core`:** a thing.\n");
        assert_eq!(said.len(), 1, "{said:#?}");
        assert!(said[0].contains(":2: a Breaking entry under `### Added`"));
    }

    #[test]
    fn a_fragment_is_named_after_a_branch_topic() {
        assert_eq!(
            name_problem("changelog/unreleased/web-phone-layout.md"),
            None
        );
        assert_eq!(name_problem("changelog/unreleased/0.5.1-debt.md"), None);
        for bad in ["Topic.md", "my topic.md", "-x.md", ".md", "topic_x.md"] {
            assert!(
                name_problem(&format!("changelog/unreleased/{bad}")).is_some(),
                "{bad}"
            );
        }
    }
}
