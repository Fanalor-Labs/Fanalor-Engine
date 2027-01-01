//! `cargo xtask changelog check|release`: the changelog is one file per
//! release under `changelog/<major>.x/<major>.<minor>/X.Y.Z.md`, listed by
//! the index `CHANGELOG.md`, and one fragment per pull request under
//! `changelog/unreleased/<topic>.md`, so two pull requests never edit the
//! same file (docs/decisions/d156-the-changelog-is-a-file-per-release-and-a.md).
//!
//! `check` validates the fragments, the release files and the index; CI
//! runs it on every pull request. `release` assembles the fragments into
//! the next release's file. `guard` fails a pull request that edits
//! anything under `changelog/` but its own new fragments.

pub mod date;
pub mod layout;
pub mod release_file;

mod assemble;
mod check;
mod fragment;
mod guard;
pub mod index;
mod kind;
mod next;
mod problem;
mod release;
mod today;
mod write;

#[cfg(test)]
mod fixture;

use std::path::Path;

use crate::version::Version;

/// How an entry that breaks an API starts: ``- **Breaking, `crate`:**``.
pub const BREAKING_MARKER: &str = "- **Breaking";

/// The introduction `release` writes, which `check` and `release-check`
/// fail on until a person writes the real one.
pub const TODO_INTRO: &str = "TODO: intro";

/// The command's usage, for an argument it does not take.
const USAGE: &str = "\
Usage: cargo xtask changelog check
       cargo xtask changelog release X.Y.Z [--date YYYY-MM-DD]
       cargo xtask changelog guard BASE";

/// Runs `changelog`'s subcommand on the repository at `workspace`.
pub fn run(mut args: impl Iterator<Item = String>, workspace: &Path) -> Result<(), String> {
    match args.next().as_deref() {
        Some("check") => {
            if let Some(extra) = args.next() {
                return Err(format!(
                    "`check` takes no argument, not `{extra}`\n\n{USAGE}"
                ));
            }
            run_check(workspace)
        }
        Some("release") => {
            let (version, date) = release_options(args)?;
            let released = release::release(workspace, &version, &date)?;
            println!(
                "wrote {} ({} entries from {} fragments), its line and links in {}",
                released.path,
                released.entries,
                released.fragments.len(),
                layout::INDEX
            );
            for fragment in &released.fragments {
                println!("deleted {fragment}");
            }
            println!(
                "next: replace `{TODO_INTRO}` in {} with what the release is",
                released.path
            );
            Ok(())
        }
        Some("guard") => match (args.next(), args.next()) {
            (Some(base), None) => guard::run(workspace, &base),
            _ => Err(format!(
                "`guard` takes one base, e.g. origin/main\n\n{USAGE}"
            )),
        },
        Some(other) => Err(format!("unknown subcommand `{other}`\n\n{USAGE}")),
        None => Err(USAGE.to_owned()),
    }
}

fn run_check(workspace: &Path) -> Result<(), String> {
    let report = check::check(workspace);
    for problem in &report.problems {
        println!("{problem}");
    }
    let summary = format!(
        "{} fragments, {} release files",
        report.fragments, report.releases
    );
    match report.problems.len() {
        0 => {
            println!("changelog check: {summary}, all fine");
            Ok(())
        }
        1 => Err(format!("changelog check: {summary}, 1 problem")),
        n => Err(format!("changelog check: {summary}, {n} problems")),
    }
}

/// `release`'s version and date (today's, UTC, when not given).
fn release_options(mut args: impl Iterator<Item = String>) -> Result<(Version, String), String> {
    let mut version = None;
    let mut date = None;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--date" => {
                let value = args.next().ok_or("`--date` needs a value")?;
                if !date::is_date(&value) {
                    return Err(format!("--date: `{value}` is no YYYY-MM-DD date"));
                }
                date = Some(value);
            }
            other if other.starts_with("--") => {
                return Err(format!("unknown option `{other}`\n\n{USAGE}"))
            }
            other if version.is_none() => {
                version = Some(Version::release(other)?);
            }
            other => return Err(format!("one version only, not `{other}` too")),
        }
    }
    let version = version.ok_or(format!("`release` needs a version\n\n{USAGE}"))?;
    let date = match date {
        Some(date) => date,
        None => today::today()?,
    };
    Ok((version, date))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn options(args: &[&str]) -> Result<(Version, String), String> {
        release_options(args.iter().map(|arg| arg.to_string()))
    }

    #[test]
    fn release_takes_one_x_y_z_and_maybe_a_date() {
        let (version, date) = options(&["0.5.2", "--date", "2026-12-20"]).expect("parses");
        assert_eq!(version.to_string(), "0.5.2");
        assert_eq!(date, "2026-12-20");
        let (_, today) = options(&["0.5.2"]).expect("parses");
        assert!(date::is_date(&today));
        for bad in [
            &["0.5"][..],
            &["v0.5.2"],
            &["0.5.2", "0.5.3"],
            &["0.5.2", "--date"],
            &["0.5.2", "--date", "20-12-2026"],
            &["0.5.2", "--yes"],
            &[],
        ] {
            assert!(options(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn the_shipped_changelog_passes_check() {
        // The repository's own tree: its release files, its index and
        // whatever fragments are waiting.
        let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
        let report = check::check(Path::new(root));
        assert!(report.problems.is_empty(), "{:#?}", report.problems);
        assert!(report.releases >= 5);
    }
}
