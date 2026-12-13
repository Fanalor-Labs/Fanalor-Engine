//! The code follows `docs/CONVENTIONS.md`: `cargo xtask conventions`'s
//! check, run here too so a release cannot ship with a violation, each one
//! a failed item at its file and line.

use super::finding::{At, Finding, Section};
use super::repo::Repo;
use crate::conventions;

/// One pass naming what was read, or one failure per violation.
pub fn check(repo: &Repo) -> Vec<Finding> {
    let report = match conventions::check(repo.root()) {
        Ok(report) => report,
        Err(error) => {
            return vec![Finding::fail(
                Section::Conventions,
                None,
                format!("cannot read the members: {error}"),
            )]
        }
    };
    if report.violations.is_empty() {
        return vec![Finding::pass(
            Section::Conventions,
            None,
            format!(
                "{} members, {} Rust files follow docs/CONVENTIONS.md (cargo xtask conventions)",
                report.members, report.files
            ),
        )];
    }
    report
        .violations
        .iter()
        .map(|violation| {
            Finding::fail(
                Section::Conventions,
                Some(At::line(&violation.path, violation.line)),
                format!("{}: {}", violation.rule, violation.message),
            )
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::super::fixture::Fake;
    use super::*;

    #[test]
    fn a_violation_fails_at_its_line_and_a_clean_tree_passes() {
        let fake = Fake::create();
        fake.write("crates/demo/Cargo.toml", "[package]\nname = \"demo\"\n");
        fake.write(
            "crates/demo/src/lib.rs",
            "//! A demo.\n\n#![warn(missing_docs)]\n\nmod parse;\n",
        );
        fake.write("crates/demo/src/parse.rs", "//! Parsing.\n");
        let found = check(&fake.repo());
        assert_eq!(found.len(), 1);
        assert!(found[0].pass, "{found:#?}");

        fake.write(
            "crates/demo/src/parse.rs",
            "//! Parsing.\n\nfn parse(x: Option<u8>) -> u8 {\n    x.unwrap()\n}\n",
        );
        let found = check(&fake.repo());
        assert_eq!(found.len(), 1);
        assert!(!found[0].pass);
        assert_eq!(found[0].section, Section::Conventions);
        assert_eq!(found[0].at, Some(At::line("crates/demo/src/parse.rs", 4)));
        assert!(
            found[0].message.starts_with("unwrap: "),
            "{}",
            found[0].message
        );
    }
}
