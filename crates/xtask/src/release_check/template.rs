//! The engine a new project is made for
//! (`crates/fanalor-build/template/since.txt`): one this release takes, or
//! `new-game --standalone` and Fanalor Hub refuse their own release.

use super::finding::{At, Finding, Section};
use super::repo::Repo;
use crate::version::Version;

/// The first engine the template is for, `X.Y.Z`.
pub const SINCE: &str = "crates/fanalor-build/template/since.txt";

/// The template is for `release`'s minor, from `release` or a patch before
/// it on.
pub fn check(repo: &Repo, release: &Version) -> Vec<Finding> {
    let at = Some(At::line(SINCE, 1));
    let since = repo
        .read(SINCE)
        .and_then(|text| Version::release(text.trim()));
    vec![match since {
        Ok(since) if since.series() == release.series() && since <= *release => Finding::pass(
            Section::Version,
            at,
            format!("new projects are for {since} and later, {release} among them"),
        ),
        Ok(since) => Finding::fail(
            Section::Version,
            at,
            format!(
                "new projects are for {since} and the later releases of {}, not {release}: \
                 see that the template is what {release} reads, and write {release} here",
                since.series()
            ),
        ),
        Err(error) => Finding::fail(Section::Version, None, error),
    }]
}

#[cfg(test)]
mod tests {
    use super::super::fixture::{v, Fake};
    use super::*;

    #[test]
    fn a_template_for_another_minor_or_a_later_patch_fails_and_a_missing_one_too() {
        let fake = Fake::create();
        for (since, passes) in [
            ("0.5.0", true),
            ("0.5.1", true),
            ("0.5.2", false),
            ("0.4.3", false),
            ("0.6.0", false),
            ("0.5", false),
        ] {
            fake.write(SINCE, &format!("{since}\n"));
            let found = check(&fake.repo(), &v("0.5.1"));
            assert_eq!(found.len(), 1, "{found:#?}");
            assert_eq!(found[0].pass, passes, "{since}: {found:#?}");
        }
        fake.remove(SINCE);
        assert!(!check(&fake.repo(), &v("0.5.1"))[0].pass);
    }
}
