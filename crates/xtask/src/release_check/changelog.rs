//! The changelog ready for a release: the release's file under
//! `changelog/` (its dated heading, a real introduction, semver's rule on
//! its Breaking entries), its line and links in the index `CHANGELOG.md`,
//! and no fragment left under `changelog/unreleased/`.

mod breaking;
mod listing;
mod notes;

use crate::changelog::layout::{self, UNRELEASED};
use crate::version::Version;

use super::finding::{At, Finding, Section};
use super::repo::Repo;
use super::rules::Rules;

/// Every release with a file under `changelog/` older than `release`,
/// newest first: the first is the previous release.
pub fn older(repo: &Repo, release: &Version) -> Result<Vec<Version>, String> {
    let tree = layout::scan(repo.root())?;
    Ok(tree
        .releases
        .into_iter()
        .map(|found| found.version)
        .filter(|version| version < release)
        .collect())
}

/// Every item of the changelog's part of the check.
pub fn check(repo: &Repo, rules: &Rules, release: &Version, repository: &str) -> Vec<Finding> {
    let (mut findings, date) = notes::check(repo, rules, release);
    // No release files to read fails the notes' items already.
    let newest = layout::scan(repo.root())
        .ok()
        .and_then(|tree| tree.releases.into_iter().next())
        .map(|found| found.version)
        .filter(|newest| newest > release)
        .unwrap_or_else(|| release.clone());
    findings.extend(listing::check(
        repo,
        release,
        &newest,
        date.as_deref(),
        repository,
        &rules.tag_prefix,
    ));
    findings.push(unreleased(repo));
    findings
}

/// `changelog/unreleased/` holds nothing: the release assembled every
/// fragment.
fn unreleased(repo: &Repo) -> Finding {
    let left = repo.files_in(UNRELEASED);
    if left.is_empty() {
        return Finding::pass(
            Section::Changelog,
            None,
            format!("no fragment left under {UNRELEASED}/"),
        );
    }
    let count = if left.len() == 1 {
        "a fragment is".to_owned()
    } else {
        format!("{} fragments are", left.len())
    };
    Finding::fail(
        Section::Changelog,
        Some(At::file(UNRELEASED)),
        format!(
            "{count} left: {} (`cargo xtask changelog release X.Y.Z` assembles them)",
            left.join(", ")
        ),
    )
}

#[cfg(test)]
mod tests;
