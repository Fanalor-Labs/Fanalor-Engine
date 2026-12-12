//! Entries that break an API, against semver: a release that may not
//! break (a patch, or a minor past 1.0) and does says so in its
//! introduction, and one that says so has them; each sits under Changed.

use super::super::finding::{At, Finding, Section};
use super::super::rules::Rules;
use crate::changelog::BREAKING_MARKER;
use crate::version::Version;

/// Words that turn a notice around: "never breaks APIs" is no notice.
const NEGATIONS: [&str; 5] = ["never", "not", "no", "nothing", "doesn't"];

/// The 1-based line of the first notice in `intro` (which starts on line
/// `first`), a notice not preceded by a negation.
fn notice(intro: &[&str], first: usize, notices: &[String]) -> Option<usize> {
    intro.iter().enumerate().find_map(|(i, line)| {
        let found = notices.iter().any(|phrase| {
            line.match_indices(phrase.as_str()).any(|(at, _)| {
                let before = line[..at].split_whitespace().last().unwrap_or("");
                let before = before.trim_matches(|c: char| !c.is_alphanumeric() && c != '\'');
                !NEGATIONS.contains(&before.to_lowercase().as_str())
            })
        });
        found.then_some(first + i)
    })
}

/// The release's section is `lines[heading..end]`, its heading on line
/// `heading`.
pub fn check(
    path: &str,
    lines: &[&str],
    heading: usize,
    end: usize,
    release: &Version,
    rules: &Rules,
) -> Vec<Finding> {
    let at = |line| Some(At::line(path, line));
    let section = &lines[heading..end];
    let first_subsection = section
        .iter()
        .position(|line| line.starts_with("### "))
        .unwrap_or(section.len());
    let notice = notice(
        &section[..first_subsection],
        heading + 1,
        &rules.breaking_notice,
    );
    let mut findings = Vec::new();
    let mut entries = Vec::new();
    let mut subsection = "";
    for (i, line) in section.iter().enumerate() {
        if let Some(name) = line.strip_prefix("### ") {
            subsection = name.trim();
        } else if line.starts_with(BREAKING_MARKER) {
            let line = heading + i + 1;
            entries.push(line);
            if subsection != "Changed" {
                findings.push(Finding::fail(
                    Section::Changelog,
                    at(line),
                    format!("a Breaking entry under `### {subsection}`, not `### Changed`"),
                ));
            }
        }
    }
    let listed: Vec<String> = entries.iter().map(usize::to_string).collect();
    let listed = listed.join(", ");
    let count = entries.len();
    let finding = match (release.may_break(), entries.is_empty(), notice) {
        (_, true, None) => Finding::pass(Section::Changelog, None, "no entry marked Breaking"),
        (true, false, _) => Finding::pass(
            Section::Changelog,
            None,
            format!("{count} Breaking entries (lines {listed}): a {release} release may break"),
        ),
        (_, true, Some(line)) => Finding::fail(
            Section::Changelog,
            at(line),
            "the introduction says this release breaks APIs, but no entry is marked Breaking",
        ),
        (false, false, Some(line)) => Finding::pass(
            Section::Changelog,
            at(line),
            format!(
                "the introduction says this release breaks APIs \
                 ({count} Breaking entries, lines {listed})"
            ),
        ),
        (false, false, None) => Finding::fail(
            Section::Changelog,
            at(heading),
            format!(
                "{count} entries marked Breaking (lines {listed}), but semver lets a {release} \
                 release break nothing and the introduction does not say so (any of: {})",
                rules.breaking_notice.join(", ")
            ),
        ),
    };
    findings.push(finding);
    findings
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_negated_notice_is_no_notice() {
        let notices = ["breaks API".to_owned()];
        let found = |line: &str| notice(&[line], 7, &notices);
        assert_eq!(found("This patch release breaks APIs."), Some(7));
        assert_eq!(found("This release never breaks APIs."), None);
        assert_eq!(found("It does not, no, breaks API"), None);
        assert_eq!(found("Nothing breaks API here; this breaks APIs."), Some(7));
    }
}
