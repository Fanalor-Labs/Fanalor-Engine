//! The release in the index, `CHANGELOG.md`: its line, linking its file
//! with its file's date, its tag's link and `[Unreleased]` comparing from
//! it.

use crate::changelog::index;
use crate::changelog::layout::INDEX;
use crate::version::Version;

use super::super::finding::{At, Finding, Section};
use super::super::repo::Repo;

/// The index's items. `date` is the release file's, when it has a real
/// one.
pub fn check(
    repo: &Repo,
    release: &Version,
    date: Option<&str>,
    repository: &str,
    prefix: &str,
) -> Vec<Finding> {
    let text = match repo.read(INDEX) {
        Ok(text) => text,
        Err(error) => return vec![Finding::fail(Section::Changelog, None, error)],
    };
    let mut findings = vec![line(&text, release, date)];
    findings.extend(links(&text, release, repository, prefix));
    findings
}

/// The release's line, its date the file's.
fn line(text: &str, release: &Version, date: Option<&str>) -> Finding {
    let wanted = index::line(release, date.unwrap_or("YYYY-MM-DD"));
    let (listed, _) = index::parse(text);
    match listed.iter().find(|entry| &entry.version == release) {
        Some(entry) if Some(entry.date.as_str()) == date => Finding::pass(
            Section::Changelog,
            Some(At::line(INDEX, entry.line)),
            format!("`{wanted}`"),
        ),
        Some(entry) => Finding::fail(
            Section::Changelog,
            Some(At::line(INDEX, entry.line)),
            format!(
                "lists {release} as of {}, not its file's date: `{wanted}`",
                entry.date
            ),
        ),
        None => Finding::fail(
            Section::Changelog,
            Some(At::file(INDEX)),
            format!("no `{wanted}`"),
        ),
    }
}

/// The reference links: the release's tag, and `[Unreleased]` comparing
/// from it.
fn links(text: &str, release: &Version, repository: &str, prefix: &str) -> Vec<Finding> {
    let tag = format!("{prefix}{release}");
    let wanted = [
        (
            release.to_string(),
            format!("{repository}/releases/tag/{tag}"),
        ),
        (
            "Unreleased".to_owned(),
            format!("{repository}/compare/{tag}...HEAD"),
        ),
    ];
    wanted
        .into_iter()
        .map(|(key, url)| {
            let link = format!("[{key}]: {url}");
            match index::link(text, &key) {
                Some((line, found)) if found == url => Finding::pass(
                    Section::Changelog,
                    Some(At::line(INDEX, line)),
                    format!("`{link}`"),
                ),
                Some((line, found)) => Finding::fail(
                    Section::Changelog,
                    Some(At::line(INDEX, line)),
                    format!("`[{key}]: {found}` is not `{link}`"),
                ),
                None => Finding::fail(
                    Section::Changelog,
                    Some(At::file(INDEX)),
                    format!("no `{link}`"),
                ),
            }
        })
        .collect()
}
