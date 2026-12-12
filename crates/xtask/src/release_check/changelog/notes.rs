//! The release's own file, `changelog/<major>.x/<major>.<minor>/X.Y.Z.md`:
//! there, headed `## [X.Y.Z] — YYYY-MM-DD`, introduced by a person (not
//! the `TODO: intro` the release command leaves), and its Breaking entries
//! as semver allows.

use crate::changelog::layout::release_path;
use crate::changelog::{date, release_file};
use crate::version::Version;

use super::super::finding::{At, Finding, Section};
use super::super::repo::Repo;
use super::super::rules::Rules;
use super::breaking;

/// The file's items, and its heading's date when the heading has a real
/// one, for the index line to match.
pub fn check(repo: &Repo, rules: &Rules, release: &Version) -> (Vec<Finding>, Option<String>) {
    let path = release_path(release);
    if !repo.is_file(&path) {
        let finding = Finding::fail(
            Section::Changelog,
            Some(At::file(&path)),
            format!(
                "no {path}: `cargo xtask changelog release {release}` assembles it from \
                 the fragments"
            ),
        );
        return (vec![finding], None);
    }
    let text = match repo.read(&path) {
        Ok(text) => text,
        // There, but unreadable or not UTF-8: the error says which.
        Err(error) => {
            let finding = Finding::fail(Section::Changelog, Some(At::file(&path)), error);
            return (vec![finding], None);
        }
    };
    let at = |line| Some(At::line(&path, line));
    let mut findings = Vec::new();
    let first = text.lines().next().unwrap_or_default();
    findings.push(match release_file::heading(&text) {
        Some((name, tail)) if name == release.to_string() => match date::problem(tail) {
            None => Finding::pass(Section::Changelog, at(1), format!("`{first}`")),
            Some(problem) => Finding::fail(
                Section::Changelog,
                at(1),
                format!("`{first}` is not `## [{release}] — YYYY-MM-DD`: {problem}"),
            ),
        },
        _ => Finding::fail(
            Section::Changelog,
            at(1),
            format!("`{first}` is not `## [{release}] — YYYY-MM-DD`"),
        ),
    });
    findings.push(match release_file::intro_problem(&text) {
        None => Finding::pass(
            Section::Changelog,
            None,
            "an introduction under the heading",
        ),
        Some((line, problem)) => Finding::fail(Section::Changelog, at(line), problem),
    });
    let lines: Vec<&str> = text.lines().collect();
    findings.extend(breaking::check(&path, &lines, release, rules));
    let date = release_file::date(&text).map(str::to_owned);
    (findings, date)
}
