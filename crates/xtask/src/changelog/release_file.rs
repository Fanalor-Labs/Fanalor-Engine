//! A release's file, `changelog/<major>.x/<major>.<minor>/X.Y.Z.md`: its
//! heading `## [X.Y.Z] — YYYY-MM-DD` on the first line, an introduction,
//! then its `###` sections (any a release wants: "Migrating from 0.4",
//! "3D rendering", Keep a Changelog's).

use super::date;
use super::problem::Problem;
use super::TODO_INTRO;
use crate::version::Version;

/// The first line's version and what follows its brackets, when it is a
/// `## [...]` heading.
pub fn heading(text: &str) -> Option<(&str, &str)> {
    let first = text.lines().next()?;
    let rest = first.strip_prefix("## [")?;
    rest.split_once(']')
}

/// The heading's date, when the heading is `## [X] — YYYY-MM-DD` with a
/// real date.
pub fn date(text: &str) -> Option<&str> {
    let (_, tail) = heading(text)?;
    date::problem(tail)
        .is_none()
        .then(|| tail.trim_start_matches(" — "))
}

/// The introduction: the lines after the heading, up to the first `###`
/// section, as (1-based line, text).
pub fn intro(text: &str) -> Vec<(usize, &str)> {
    text.lines()
        .enumerate()
        .skip(1)
        .take_while(|(_, line)| !line.starts_with("### "))
        .map(|(index, line)| (index + 1, line))
        .collect()
}

/// What is wrong with the introduction, and the line to report it on:
/// none written, or still the `TODO: intro` that `changelog release` left.
pub fn intro_problem(text: &str) -> Option<(usize, String)> {
    let intro = intro(text);
    if let Some((line, _)) = intro.iter().find(|(_, l)| l.contains(TODO_INTRO)) {
        return Some((
            *line,
            format!("the introduction is still `{TODO_INTRO}`: say what the release is"),
        ));
    }
    if intro.iter().all(|(_, l)| l.trim().is_empty()) {
        return Some((
            1,
            "no introduction under the heading: say what the release is".to_owned(),
        ));
    }
    None
}

/// Every problem with release `version`'s file at `path`.
pub fn check(path: &str, text: &str, version: &Version) -> Vec<Problem> {
    let mut problems = Vec::new();
    let wanted = format!("## [{version}] — YYYY-MM-DD");
    match heading(text) {
        None => problems.push(Problem::at(
            path,
            1,
            format!("the first line is not `{wanted}`"),
        )),
        Some((name, tail)) => {
            if name != version.to_string() {
                problems.push(Problem::at(
                    path,
                    1,
                    format!("the heading names [{name}], but the file is {version}'s"),
                ));
            }
            if let Some(problem) = date::problem(tail) {
                problems.push(Problem::at(
                    path,
                    1,
                    format!("the heading is not `{wanted}`: {problem}"),
                ));
            }
        }
    }
    if let Some((line, message)) = intro_problem(text) {
        problems.push(Problem::at(path, line, message));
    }
    let mut fenced = false;
    for (index, line) in text.lines().enumerate().skip(1) {
        if line.trim_start().starts_with("```") {
            fenced = !fenced;
        }
        let hashes = line.chars().take_while(|&c| c == '#').count();
        if !fenced && (hashes == 1 || hashes == 2) && line[hashes..].starts_with(' ') {
            problems.push(Problem::at(
                path,
                index + 1,
                "a `#` or `##` heading past the first line: a file holds one release, \
                 its sections `###`",
            ));
        }
    }
    problems
}

#[cfg(test)]
mod tests {
    use super::*;

    const PATH: &str = "changelog/0.x/0.5/0.5.1.md";

    fn said(text: &str) -> Vec<String> {
        let v = Version::parse("0.5.1").expect("a version");
        check(PATH, text, &v)
            .iter()
            .map(ToString::to_string)
            .collect()
    }

    #[test]
    fn a_heading_an_intro_and_any_sections_pass() {
        let text = "## [0.5.1] — 2026-12-12\n\nIt pays.\n\n### Migrating\n\n1. Do.\n\n```\n# a shell comment\n```\n";
        assert!(said(text).is_empty(), "{:#?}", said(text));
        assert_eq!(date(text), Some("2026-12-12"));
        assert_eq!(intro(text)[1], (3, "It pays."));
    }

    #[test]
    fn the_heading_names_the_file_s_version_with_a_real_date() {
        let found = said("## [0.5.2] — 2026-12-12\n\nIt.\n");
        assert_eq!(found.len(), 1, "{found:#?}");
        assert!(found[0].contains(":1: the heading names [0.5.2]"));
        let found = said("## [0.5.1] - 2026-12-12\n\nIt.\n");
        assert!(found[0].contains("em dash"), "{found:#?}");
        assert!(said("# 0.5.1\n\nIt.\n")[0].contains("the first line is not"));
        assert_eq!(date("## [0.5.1] — 2026-02-30\n"), None);
    }

    #[test]
    fn a_todo_or_missing_intro_fails_at_its_line() {
        let found = said("## [0.5.1] — 2026-12-12\n\nTODO: intro\n\n### Fixed\n- A.\n");
        assert_eq!(found.len(), 1, "{found:#?}");
        assert!(found[0].starts_with(&format!("{PATH}:3: the introduction is still")));
        let found = said("## [0.5.1] — 2026-12-12\n\n### Fixed\n- A.\n");
        assert!(found[0].contains("no introduction"), "{found:#?}");
    }

    #[test]
    fn one_release_per_file() {
        let found = said("## [0.5.1] — 2026-12-12\n\nIt.\n\n## [0.5.0] — 2026-12-09\n");
        assert_eq!(found.len(), 1, "{found:#?}");
        assert!(found[0].contains(":5: a `#` or `##` heading"));
    }
}
