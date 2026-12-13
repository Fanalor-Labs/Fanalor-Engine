//! `cargo xtask conventions`: the mechanical half of `docs/CONVENTIONS.md`,
//! checked over every member under `crates/` and `games/`, each broken
//! rule printed `path:line: rule: message`. CI runs it on every pull
//! request and `release-check` before a release, so a convention the code
//! stops following fails there instead of drifting
//! (docs/decisions/d157-the-conventions-are-checked-by-cargo-xtask.md).
//!
//! In-house, as the changelog check is: the rules read this workspace's
//! own layout (which target a file builds into, what `#[cfg(test)]`
//! covers), which no general linter knows, and each is a page of code.

mod krate;
mod manifest;
mod modules;
mod rules;
mod source;
mod test_code;
mod tree;
mod violation;

use std::path::Path;

pub use violation::Violation;

/// What the check found.
#[derive(Debug)]
pub struct Report {
    /// Every broken rule, sorted by file and line.
    pub violations: Vec<Violation>,
    /// How many members were read.
    pub members: usize,
    /// How many Rust files were read.
    pub files: usize,
}

/// The command's usage, for an argument it does not take.
const USAGE: &str = "Usage: cargo xtask conventions";

/// Checks the repository at `workspace` and prints every violation; an
/// error when there is one.
pub fn run(mut args: impl Iterator<Item = String>, workspace: &Path) -> Result<(), String> {
    if let Some(extra) = args.next() {
        return Err(format!("unknown argument `{extra}`\n\n{USAGE}"));
    }
    let report = check(workspace)?;
    for violation in &report.violations {
        println!("{violation}");
    }
    let summary = format!(
        "conventions: {} members, {} Rust files",
        report.members, report.files
    );
    match report.violations.len() {
        0 => {
            println!("{summary}, all follow docs/CONVENTIONS.md");
            Ok(())
        }
        1 => Err(format!("{summary}, 1 violation")),
        n => Err(format!("{summary}, {n} violations")),
    }
}

/// Every rule over every member of the repository at `workspace`.
pub fn check(workspace: &Path) -> Result<Report, String> {
    let members = tree::members(workspace)?;
    let mut violations: Vec<Violation> = members
        .iter()
        .flat_map(|member| rules::RULES.iter().flat_map(move |(_, rule)| rule(member)))
        .collect();
    violations.sort();
    Ok(Report {
        violations,
        members: members.len(),
        files: members.iter().map(|member| member.files.len()).sum(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_rules_have_distinct_names() {
        let mut names: Vec<&str> = rules::RULES.iter().map(|(name, _)| *name).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), rules::RULES.len());
    }

    #[test]
    fn the_workspace_follows_its_conventions() {
        // The repository's own tree, as CI checks it.
        let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
        let report = check(Path::new(root)).expect("the workspace reads");
        let listed: Vec<String> = report.violations.iter().map(Violation::to_string).collect();
        assert!(listed.is_empty(), "{listed:#?}");
        assert!(report.members >= 20, "{}", report.members);
    }

    #[test]
    fn a_test_files_own_modules_are_test_code() {
        // `src/a/tests.rs` is test code by its name; the topics it declares
        // are test code too, for every rule.
        let long = "fn t() { let _ = Some(1).unwrap(); println!(); }\n".repeat(450);
        let member = krate::fixture::krate(
            "crates/a",
            "a",
            &[
                ("src/lib.rs", "//! A.\n\n#![warn(missing_docs)]\n\nmod a;\n"),
                ("src/a.rs", "#[cfg(test)]\nmod tests;\n"),
                ("src/a/tests.rs", "mod topic;\n"),
                ("src/a/tests/topic.rs", &long),
            ],
        );
        let found: Vec<String> = rules::RULES
            .iter()
            .flat_map(|(_, rule)| rule(&member))
            .map(|violation| violation.to_string())
            .collect();
        assert!(found.is_empty(), "{found:#?}");
    }

    #[test]
    fn an_extra_argument_is_refused() {
        let error = run(["--fix".to_owned()].into_iter(), Path::new(".")).expect_err("refused");
        assert!(error.contains("unknown argument `--fix`"), "{error}");
    }
}
