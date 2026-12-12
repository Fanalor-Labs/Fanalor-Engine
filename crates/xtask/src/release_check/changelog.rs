//! `CHANGELOG.md` ready for a release: its dated heading under an empty
//! `[Unreleased]`, its links, and a patch release that breaks an API
//! saying so.

use super::finding::{At, Finding, Section};
use super::repo::Repo;
use super::rules::Rules;
use super::version::Version;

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

/// The release the changelog lists before `release`: the next heading
/// below it, or, when it has none yet, the newest older one.
pub fn previous(text: &str, release: &Version) -> Option<Version> {
    let versions: Vec<Version> = headings(text)
        .iter()
        .filter_map(|heading| Version::parse(&heading.name).ok())
        .collect();
    match versions.iter().position(|version| version == release) {
        Some(at) => versions.get(at + 1).cloned(),
        None => versions.into_iter().filter(|v| v < release).max(),
    }
}

/// Whether `date` is `YYYY-MM-DD` with a month and a day that can be.
fn is_date(date: &str) -> bool {
    let parts: Vec<&str> = date.split('-').collect();
    let number = |text: &str, len: usize| {
        (text.len() == len && text.bytes().all(|b| b.is_ascii_digit()))
            .then(|| text.parse::<u32>().ok())
            .flatten()
    };
    match parts.as_slice() {
        [year, month, day] => {
            number(year, 4).is_some()
                && number(month, 2).is_some_and(|m| (1..=12).contains(&m))
                && number(day, 2).is_some_and(|d| (1..=31).contains(&d))
        }
        _ => false,
    }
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
    let dated = heading
        .text
        .strip_prefix(&format!("## [{}]", heading.name))
        .and_then(|rest| rest.strip_prefix(" — "))
        .is_some_and(is_date);
    findings.push(if dated {
        pass(heading.line, format!("`{}`", heading.text))
    } else {
        fail(
            heading.line,
            format!(
                "`{}` is not `## [{release}] — YYYY-MM-DD` (an em dash)",
                heading.text
            ),
        )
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
    findings.extend(breaking(path, &lines, heading.line, end, release, rules));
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

/// A patch release with entries marked Breaking says so in its
/// introduction (and one that says so has them); each sits under Changed.
fn breaking(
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
    let notice = section[..first_subsection]
        .iter()
        .position(|line| {
            rules
                .breaking_notice
                .iter()
                .any(|n| line.contains(n.as_str()))
        })
        .map(|i| heading + i + 1);
    let mut findings = Vec::new();
    let mut entries = Vec::new();
    let mut subsection = "";
    for (i, line) in section.iter().enumerate() {
        if let Some(name) = line.strip_prefix("### ") {
            subsection = name.trim();
        } else if line.starts_with(rules.breaking_marker.as_str()) {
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
    let finding = match (release.is_patch(), entries.is_empty(), notice) {
        (false, true, _) => Finding::pass(Section::Changelog, None, "no entry marked Breaking"),
        (false, false, _) => Finding::pass(
            Section::Changelog,
            None,
            format!("{} Breaking entries (lines {listed}): a minor release may break", entries.len()),
        ),
        (true, true, None) => Finding::pass(
            Section::Changelog,
            None,
            "no entry marked Breaking in this patch release",
        ),
        (true, true, Some(line)) => Finding::fail(
            Section::Changelog,
            at(line),
            "the introduction says this patch release breaks APIs, but no entry is marked Breaking",
        ),
        (true, false, Some(line)) => Finding::pass(
            Section::Changelog,
            at(line),
            format!(
                "the introduction says this patch release breaks APIs ({} Breaking entries, lines {listed})",
                entries.len()
            ),
        ),
        (true, false, None) => Finding::fail(
            Section::Changelog,
            at(heading),
            format!(
                "{} entries marked Breaking (lines {listed}), but the introduction does not say \
                 this patch release breaks APIs (any of: {})",
                entries.len(),
                rules.breaking_notice.join(", ")
            ),
        ),
    };
    findings.push(finding);
    findings
}

#[cfg(test)]
mod tests;
