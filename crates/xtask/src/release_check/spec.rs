//! The release's working files — its spec, its plans — are deleted once
//! it ships: the decisions hold what was built.

use super::finding::{At, Finding, Section};
use super::repo::{join, parent, Repo};
use crate::version::Version;

/// Whether `name` is a working file of `release`: named `<release>-…` or,
/// for its minor line's, `<line>-…` (`0.5.1-debt.md`, `0.5-3d.md`).
pub fn is_spec_of(name: &str, release: &Version) -> bool {
    let Some((version, _)) = name.split_once('-') else {
        return false;
    };
    Version::parse(version).is_ok_and(|version| {
        version == *release || (version.is_line() && version == release.series())
    })
}

/// No working file of `release` is left in any of `folders`. A folder
/// that is not there is one emptied (git keeps no empty folder), but its
/// own folder must be, or the rules point nowhere.
pub fn check(repo: &Repo, folders: &[String], release: &Version) -> Vec<Finding> {
    let mut findings = Vec::new();
    for folder in folders {
        if !repo.is_dir(folder) && !repo.is_dir(parent(folder)) {
            findings.push(Finding::fail(
                Section::Docs,
                Some(At::file(folder)),
                format!("neither it nor its folder {} is there", parent(folder)),
            ));
            continue;
        }
        for name in repo
            .files_in(folder)
            .into_iter()
            .filter(|name| is_spec_of(name, release))
        {
            findings.push(Finding::fail(
                Section::Docs,
                Some(At::file(&join(folder, &name))),
                format!(
                    "{release}'s working file is still here: delete it once its decisions hold it"
                ),
            ));
        }
    }
    if findings.is_empty() {
        findings.push(Finding::pass(
            Section::Docs,
            None,
            format!("no {release} spec or plan left in {}", folders.join(", ")),
        ));
    }
    findings
}

#[cfg(test)]
mod tests {
    use super::super::fixture::{rules, v, Fake};
    use super::*;

    #[test]
    fn a_spec_is_named_for_its_release_or_its_minor_line() {
        assert!(is_spec_of("0.5.1-debt.md", &v("0.5.1")));
        assert!(is_spec_of("0.5-3d.md", &v("0.5.1")));
        assert!(is_spec_of("0.5-3d.md", &v("0.5.0")));
        assert!(!is_spec_of("0.6-cleanup.md", &v("0.5.1")));
        assert!(!is_spec_of("0.5.2-more.md", &v("0.5.1")));
        assert!(!is_spec_of("2026-08-05-camera-design.md", &v("0.5.1")));
    }

    #[test]
    fn the_release_s_spec_left_fails_and_the_next_one_s_does_not() {
        let fake = Fake::create();
        let folders = &rules().working;
        assert!(
            check(&fake.repo(), folders, &v("0.5.1"))[0].pass,
            "0.6's spec stays"
        );
        fake.write("docs/superpowers/specs/0.5.1-debt.md", "x");
        let found = check(&fake.repo(), folders, &v("0.5.1"));
        assert!(!found[0].pass);
        assert_eq!(
            found[0].at,
            Some(At::file("docs/superpowers/specs/0.5.1-debt.md"))
        );
    }

    #[test]
    fn a_plan_left_fails_and_a_folder_with_no_parent_fails() {
        let fake = Fake::create();
        let folders = &rules().working;
        fake.write("docs/superpowers/plans/0.5.1-touch.md", "x");
        let found = check(&fake.repo(), folders, &v("0.5.1"));
        assert_eq!(found.len(), 1, "{found:#?}");
        assert_eq!(
            found[0].at,
            Some(At::file("docs/superpowers/plans/0.5.1-touch.md"))
        );
        let nowhere = check(&fake.repo(), &["nowhere/specs".to_owned()], &v("0.5.1"));
        assert!(!nowhere[0].pass && nowhere[0].message.contains("nor its folder"));
    }
}
