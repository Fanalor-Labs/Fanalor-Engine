//! The release in the index, `CHANGELOG.md`: its line, linking its file
//! with its file's date, its tag's link and `[Unreleased]` comparing from
//! the newest release: it, or a newer minor's when it patches an older one.

use crate::changelog::index;
use crate::changelog::layout::INDEX;
use crate::version::Version;

use super::super::finding::{At, Finding, Section};
use super::super::repo::Repo;

/// The index's items. `newest` is the newest release, `release` itself
/// but when it patches an older minor; `date` is the release file's, when
/// it has a real one.
pub fn check(
    repo: &Repo,
    release: &Version,
    newest: &Version,
    date: Option<&str>,
    repository: &str,
    prefix: &str,
) -> Vec<Finding> {
    let text = match repo.read(INDEX) {
        Ok(text) => text,
        Err(error) => return vec![Finding::fail(Section::Changelog, None, error)],
    };
    let mut findings = vec![line(&text, release, date)];
    findings.extend(links(&text, release, newest, repository, prefix));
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
/// from the newest.
fn links(
    text: &str,
    release: &Version,
    newest: &Version,
    repository: &str,
    prefix: &str,
) -> Vec<Finding> {
    let wanted = [
        (
            release.to_string(),
            format!("{repository}/releases/tag/{prefix}{release}"),
        ),
        (
            "Unreleased".to_owned(),
            format!("{repository}/compare/{prefix}{newest}...HEAD"),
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
