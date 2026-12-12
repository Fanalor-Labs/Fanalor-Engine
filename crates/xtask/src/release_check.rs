//! `cargo xtask release-check [--version X.Y.Z]`: everything mechanical a
//! release must have done, each item passed or failed with its file and
//! line, so no release ships half-done. The release checklist issue
//! (`.github/ISSUE_TEMPLATE/release.md`) holds the rest, done by hand;
//! `docs/RELEASE.md` says what each item means.
//!
//! The version defaults to the workspace's. What names the current
//! release, which pages keep history and which stages have no decision
//! are data, in [`rules::RULES_FILE`]: a release edits that, not this.

mod cargo_version;
mod changelog;
mod finding;
mod index;
mod mirror;
mod repo;
mod rules;
mod site_script;
mod spec;
mod spots;
mod stages;
mod stale;
mod status;
mod tag;
mod version;

#[cfg(test)]
mod fixture;

use std::path::Path;

use finding::{Finding, Section};
use repo::Repo;
use rules::{Rules, RULES_FILE};
use version::Version;

/// What the command line asked for.
#[derive(Debug, Default, PartialEq)]
struct Options {
    /// `--version X.Y.Z`; the workspace's when not given.
    version: Option<Version>,
}

impl Options {
    /// Parses `release-check`'s arguments.
    fn parse(mut args: impl Iterator<Item = String>) -> Result<Self, String> {
        let mut options = Self::default();
        while let Some(arg) = args.next() {
            match arg.as_str() {
                "--version" => {
                    let value = args.next().ok_or("`--version` needs a value")?;
                    let version =
                        Version::release(&value).map_err(|error| format!("--version: {error}"))?;
                    options.version = Some(version);
                }
                other => return Err(format!("unknown option `{other}`\n\n{USAGE}")),
            }
        }
        Ok(options)
    }
}

/// The command's usage, for an argument it does not take.
const USAGE: &str = "Usage: cargo xtask release-check [--version X.Y.Z]";

/// Parses the arguments, checks the repository at `workspace` and prints
/// the report; an error when an item failed.
pub fn run(args: impl Iterator<Item = String>, workspace: &Path) -> Result<(), String> {
    let asked = Options::parse(args)?.version;
    let repo = Repo::new(workspace);
    let rules = Rules::read(&repo)?;
    let package = cargo_version::workspace_package(&repo)?;
    let release = asked.unwrap_or_else(|| package.version.clone());
    let changelog = repo.read(&rules.changelog).unwrap_or_default();
    let previous = changelog::previous(&changelog, &release);
    println!(
        "release-check {release} (previous release {}; rules in {RULES_FILE})",
        previous
            .as_ref()
            .map_or("none".to_owned(), Version::to_string)
    );
    let findings = check(
        &repo,
        &rules,
        &release,
        previous.as_ref(),
        &package.repository,
    );
    print!("{}", finding::report(&findings));
    let failed = findings.iter().filter(|f| !f.pass).count();
    if failed == 0 {
        Ok(())
    } else {
        let items = if failed == 1 { "item" } else { "items" };
        Err(format!("{release} is not ready: {failed} {items} failed"))
    }
}

/// Every item, in report order within each section.
fn check(
    repo: &Repo,
    rules: &Rules,
    release: &Version,
    previous: Option<&Version>,
    repository: &str,
) -> Vec<Finding> {
    let mut findings = cargo_version::check(repo, release);
    findings.extend(changelog::check(repo, rules, release, repository));
    for spot in &rules.spots {
        findings.extend(spots::check(repo, spot, release));
    }
    findings.extend(match previous {
        Some(previous) => stale::check(repo, &rules.stale, release, previous),
        None => vec![Finding::pass(
            Section::Website,
            None,
            "no previous release in the changelog to go stale",
        )],
    });
    for mirror in &rules.mirrors {
        findings.extend(mirror::check(repo, mirror));
    }
    if let Some(script) = &rules.site_script {
        findings.extend(site_script::check(repo, script));
    }
    findings.extend(status::check(repo, &rules.status, release));
    findings.extend(spec::check(repo, &rules.specs, release));
    findings.extend(stages::check(repo, rules, release));
    findings.extend(index::check(repo, &rules.index, &rules.decisions));
    findings.extend(tag::check(repo, &rules.tag_prefix, release));
    findings
}

#[cfg(test)]
mod tests {
    use super::fixture::{rules, v, Fake};
    use super::*;

    /// The fake repository is a git repository with no tag, as a release
    /// branch is before its merge.
    fn ready() -> Fake {
        let fake = Fake::create();
        let status = std::process::Command::new("git")
            .args(["init", "--quiet"])
            .current_dir(fake.repo().root())
            .status()
            .expect("git runs");
        assert!(status.success());
        fake
    }

    fn failures(fake: &Fake, release: &str) -> Vec<Finding> {
        let previous = v("0.5.0");
        check(
            &fake.repo(),
            &rules(),
            &v(release),
            Some(&previous),
            "https://example.com/engine",
        )
        .into_iter()
        .filter(|f| !f.pass)
        .collect()
    }

    fn options(args: &[&str]) -> Result<Options, String> {
        Options::parse(args.iter().map(|arg| arg.to_string()))
    }

    #[test]
    fn the_arguments_take_one_release_version() {
        assert_eq!(options(&[]), Ok(Options::default()));
        assert_eq!(
            options(&["--version", "0.5.2"]).expect("parses").version,
            Some(v("0.5.2"))
        );
        let unknown = options(&["--tagged"]).expect_err("unknown");
        assert!(unknown.contains("unknown option `--tagged`"), "{unknown}");
        let missing = options(&["--version"]).expect_err("no value");
        assert!(missing.contains("needs a value"), "{missing}");
        for bad in ["0.5", "release/0.5.1", "05.1.0"] {
            let error = options(&["--version", bad]).expect_err("not X.Y.Z");
            assert!(error.starts_with("--version: "), "{error}");
        }
    }

    #[test]
    fn a_ready_repository_passes_every_item() {
        let fake = ready();
        assert!(
            failures(&fake, "0.5.1").is_empty(),
            "{:#?}",
            failures(&fake, "0.5.1")
        );
    }

    #[test]
    fn a_footer_left_at_the_last_release_is_caught_in_every_language() {
        let fake = ready();
        fake.edit("website/index.html", "Engine 0.5.1 ·", "Engine 0.5 ·");
        fake.edit(
            "website/es/changelog.html",
            "Engine 0.5.1 ·",
            "Engine 0.5 ·",
        );
        let found = failures(&fake, "0.5.1");
        let at: Vec<String> = found
            .iter()
            .map(|f| f.at.clone().expect("a line").to_string())
            .collect();
        assert_eq!(
            at,
            ["website/es/changelog.html:1", "website/index.html:2"],
            "{found:#?}"
        );
    }

    #[test]
    fn the_next_release_unprepared_fails_in_every_section() {
        let fake = ready();
        let found = failures(&fake, "0.5.2");
        for section in [
            Section::Version,
            Section::Changelog,
            Section::Website,
            Section::Docs,
        ] {
            assert!(
                found.iter().any(|f| f.section == section),
                "nothing failed in {section}: {found:#?}"
            );
        }
    }
}
