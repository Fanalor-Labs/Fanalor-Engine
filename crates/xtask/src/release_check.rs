//! `cargo xtask release-check [--version X.Y.Z]`: everything mechanical a
//! release must have done, each item passed or failed with its file and
//! line, so no release ships half-done — `cargo xtask conventions` among
//! them. The release checklist issue
//! (`.github/ISSUE_TEMPLATE/release.md`) holds the rest, done by hand;
//! `docs/RELEASE.md` says what each item means.
//!
//! The version defaults to the workspace's. What names the current
//! release, which pages keep history and which stages have no decision
//! are data, in [`rules::RULES_FILE`]: a release edits that, not this.

mod cargo_version;
mod changelog;
mod conventions;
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
mod template;

#[cfg(test)]
mod fixture;

use std::path::Path;

use crate::version::Version;
use finding::{Finding, Section};
use repo::Repo;
use rules::{Rules, RULES_FILE};

/// What the command line asked for.
#[derive(Debug, Default, PartialEq)]
struct Options {
    /// `--version X.Y.Z`; the workspace's when not given.
    version: Option<Version>,
    /// `--offline`: the local tags, not origin's.
    offline: bool,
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
                "--offline" => options.offline = true,
                other => return Err(format!("unknown option `{other}`\n\n{USAGE}")),
            }
        }
        Ok(options)
    }
}

/// The command's usage, for an argument it does not take.
const USAGE: &str = "Usage: cargo xtask release-check [--version X.Y.Z] [--offline]";

/// Parses the arguments, checks the repository at `workspace` and prints
/// the report; an error when an item failed.
pub fn run(args: impl Iterator<Item = String>, workspace: &Path) -> Result<(), String> {
    let options = Options::parse(args)?;
    let asked = options.version;
    let tags = if options.offline {
        tag::Source::Local
    } else {
        tag::Source::Origin
    };
    let repo = Repo::new(workspace);
    let rules = Rules::read(&repo)?;
    let package = cargo_version::workspace_package(&repo)?;
    let release = asked.unwrap_or_else(|| package.version.clone());
    // With no release files to read, the changelog fails its own items;
    // the stale scan says it cannot tell what is stale.
    let older = changelog::older(&repo, &release);
    let previous = match &older {
        Ok(older) => older.first().map_or("none".to_owned(), Version::to_string),
        Err(_) => "unknown".to_owned(),
    };
    println!("release-check {release} (previous release {previous}; rules in {RULES_FILE})");
    let findings = check(&repo, &rules, &release, &older, &package.repository, tags);
    print!("{}", finding::report(&findings));
    let failed = findings.iter().filter(|f| !f.pass).count();
    if failed == 0 {
        Ok(())
    } else {
        let items = if failed == 1 { "item" } else { "items" };
        Err(format!("{release} is not ready: {failed} {items} failed"))
    }
}

/// Every item, in report order within each section. `older` is every
/// release with a changelog file before this one, or why there is none
/// to read.
fn check(
    repo: &Repo,
    rules: &Rules,
    release: &Version,
    older: &Result<Vec<Version>, String>,
    repository: &str,
    tags: tag::Source,
) -> Vec<Finding> {
    let mut findings = cargo_version::check(repo, release);
    findings.extend(template::check(repo, release));
    findings.extend(changelog::check(repo, rules, release, repository));
    for spot in &rules.spots {
        findings.extend(spots::check(repo, spot, release));
    }
    findings.extend(match older {
        Ok(older) => stale::check(repo, &rules.stale, &rules.spots, release, older),
        Err(error) => vec![Finding::fail(
            Section::Website,
            None,
            format!("cannot tell the previous release: {error}"),
        )],
    });
    for mirror in &rules.mirrors {
        findings.extend(mirror::check(repo, mirror));
    }
    if let Some(script) = &rules.site_script {
        findings.extend(site_script::check(repo, script));
    }
    findings.extend(status::check(repo, &rules.status, release));
    findings.extend(spec::check(repo, &rules.working, release));
    findings.extend(stages::check(repo, rules, release));
    findings.extend(index::check(repo, &rules.index, &rules.decisions));
    findings.extend(conventions::check(repo));
    findings.extend(tag::check(repo, &rules.tag_prefix, release, tags));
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
        check(
            &fake.repo(),
            &rules(),
            &v(release),
            &Ok(vec![v("0.5.0")]),
            "https://example.com/engine",
            tag::Source::Local,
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
        assert!(options(&["--offline"]).expect("parses").offline);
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
            ["website/es/changelog.html:1", "website/index.html:5"],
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

    #[test]
    fn no_changelog_folder_fails_the_stale_scan_too() {
        let fake = ready();
        fake.remove_dir("changelog");
        let error = changelog::older(&fake.repo(), &v("0.5.1"));
        assert!(error.is_err());
        let found = check(
            &fake.repo(),
            &rules(),
            &v("0.5.1"),
            &error,
            "https://example.com/engine",
            tag::Source::Local,
        );
        let website: Vec<&Finding> = found
            .iter()
            .filter(|f| !f.pass && f.section == Section::Website)
            .collect();
        assert_eq!(website.len(), 1, "{found:#?}");
        assert!(website[0]
            .message
            .starts_with("cannot tell the previous release: "));
        assert!(found
            .iter()
            .any(|f| !f.pass && f.section == Section::Changelog));
    }
}
