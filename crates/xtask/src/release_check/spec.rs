//! The release's working spec is deleted once its release ships: the
//! decisions hold what was built.

use super::finding::{At, Finding, Section};
use super::repo::{join, Repo};
use super::version::Version;

/// Whether `name` is a spec of `release`: named `<release>-…` or, for its
/// minor line's spec, `<line>-…` (`0.5.1-debt.md`, `0.5-3d.md`).
pub fn is_spec_of(name: &str, release: &Version) -> bool {
    let Some((version, _)) = name.split_once('-') else {
        return false;
    };
    Version::parse(version).is_ok_and(|version| {
        version == *release || (version.is_line() && version == release.series())
    })
}

/// No spec of `release` is left in `specs`.
pub fn check(repo: &Repo, specs: &str, release: &Version) -> Vec<Finding> {
    let left: Vec<String> = repo
        .files_in(specs)
        .into_iter()
        .filter(|name| is_spec_of(name, release))
        .collect();
    if left.is_empty() {
        return vec![Finding::pass(
            Section::Docs,
            None,
            format!("no {release} spec left in {specs}"),
        )];
    }
    left.iter()
        .map(|name| {
            Finding::fail(
                Section::Docs,
                Some(At::file(&join(specs, name))),
                format!("{release}'s spec is still here: delete it once its decisions hold it"),
            )
        })
        .collect()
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
        let specs = &rules().specs;
        assert!(
            check(&fake.repo(), specs, &v("0.5.1"))[0].pass,
            "0.6's spec stays"
        );
        fake.write("docs/superpowers/specs/0.5.1-debt.md", "x");
        let found = check(&fake.repo(), specs, &v("0.5.1"));
        assert!(!found[0].pass);
        assert_eq!(
            found[0].at,
            Some(At::file("docs/superpowers/specs/0.5.1-debt.md"))
        );
    }
}
