//! `CHANGELOG.md` ready for a release: its dated heading under an empty
//! `[Unreleased]`, its links, and a patch release that breaks an API
//! saying so.

mod breaking;

use crate::changelog::date;

use super::finding::{At, Finding, Section};
use super::repo::Repo;
use super::rules::Rules;
use crate::version::Version;

/// A `## [...]` heading: `Unreleased`, or a release's.
#[derive(Debug)]
pub struct Heading {
    /// What the brackets hold.
    pub name: String,
    /// The whole line.
    pub text: String,
    /// 1-based.
    pub line: usize,
}

/// Every `## [...]` heading, in order.
pub fn headings(text: &str) -> Vec<Heading> {
    text.lines()
        .enumerate()
        .filter_map(|(index, line)| {
            let rest = line.strip_prefix("## [")?;
            let (name, _) = rest.split_once(']')?;
            Some(Heading {
                name: name.to_owned(),
                text: line.to_owned(),
                line: index + 1,
            })
        })
        .collect()
}

/// Every release the changelog lists that is older than `release`, newest
/// first: the first is the previous release.
pub fn older(text: &str, release: &Version) -> Vec<Version> {
    let mut versions: Vec<Version> = headings(text)
        .iter()
        .filter_map(|heading| Version::parse(&heading.name).ok())
        .filter(|version| version < release)
        .collect();
    versions.sort_by(|a, b| b.cmp(a));
    versions.dedup();
    versions
}

/// Every item of the changelog's part of the check.
pub fn check(repo: &Repo, rules: &Rules, release: &Version, repository: &str) -> Vec<Finding> {
    let path = rules.changelog.as_str();
    let text = match repo.read(path) {
        Ok(text) => text,
        Err(error) => return vec![Finding::fail(Section::Changelog, None, error)],
    };
    let lines: Vec<&str> = text.lines().collect();
    let all = headings(&text);
    let fail = |line, message: String| {
        Finding::fail(Section::Changelog, Some(At::line(path, line)), message)
    };
    let pass = |line, message: String| {
        Finding::pass(Section::Changelog, Some(At::line(path, line)), message)
    };
    let mut findings = Vec::new();

    let Some(at) = all
        .iter()
        .position(|h| Version::parse(&h.name).ok().as_ref() == Some(release))
    else {
        findings.push(Finding::fail(
            Section::Changelog,
            Some(At::file(path)),
            format!("no `## [{release}] — YYYY-MM-DD` heading"),
        ));
        findings.extend(links(path, &lines, release, repository, &rules.tag_prefix));
        return findings;
    };
    let heading = &all[at];
    let tail = heading
        .text
        .strip_prefix(&format!("## [{}]", heading.name))
        .unwrap_or_default();
    findings.push(match date::problem(tail) {
        None => pass(heading.line, format!("`{}`", heading.text)),
        Some(problem) => fail(
            heading.line,
            format!(
                "`{}` is not `## [{release}] — YYYY-MM-DD`: {problem}",
                heading.text
            ),
        ),
    });

    // [Unreleased] right above it, holding nothing.
    findings.push(match at.checked_sub(1).map(|above| &all[above]) {
        Some(above) if above.name == "Unreleased" => {
            let content = (above.line..heading.line - 1).find(|&i| !lines[i].trim().is_empty());
            match content {
                None => pass(above.line, "an empty [Unreleased] above it".into()),
                Some(i) => fail(
                    i + 1,
                    format!("[Unreleased] is not empty: move its entries under [{release}]"),
                ),
            }
        }
        _ => fail(
            heading.line,
            format!("no `## [Unreleased]` right above [{release}]"),
        ),
    });

    findings.extend(links(path, &lines, release, repository, &rules.tag_prefix));
    let end = all.get(at + 1).map_or(lines.len(), |next| next.line - 1);
    findings.extend(breaking::check(
        path,
        &lines,
        heading.line,
        end,
        release,
        rules,
    ));
    findings
}

/// The reference links: the release's tag, and `[Unreleased]` comparing
/// from it.
fn links(
    path: &str,
    lines: &[&str],
    release: &Version,
    repository: &str,
    prefix: &str,
) -> Vec<Finding> {
    let tag = format!("{prefix}{release}");
    let wanted = [
        (
            format!("[{release}]:"),
            format!("[{release}]: {repository}/releases/tag/{tag}"),
        ),
        (
            "[Unreleased]:".to_owned(),
            format!("[Unreleased]: {repository}/compare/{tag}...HEAD"),
        ),
    ];
    wanted
        .into_iter()
        .map(
            |(key, link)| match lines.iter().position(|line| line.starts_with(&key)) {
                Some(i) if lines[i].trim_end() == link => Finding::pass(
                    Section::Changelog,
                    Some(At::line(path, i + 1)),
                    format!("`{link}`"),
                ),
                Some(i) => Finding::fail(
                    Section::Changelog,
                    Some(At::line(path, i + 1)),
                    format!("`{}` is not `{link}`", lines[i].trim_end()),
                ),
                None => Finding::fail(
                    Section::Changelog,
                    Some(At::file(path)),
                    format!("no `{link}`"),
                ),
            },
        )
        .collect()
}

#[cfg(test)]
mod tests;
