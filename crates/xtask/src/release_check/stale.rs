//! The previous release named where the current one is described: a page
//! left saying "0.5.0" after 0.5.1, or "0.5" after 0.6.0. History pages
//! (changelog, roadmap) are left out by the rules.

use super::finding::{At, Finding, Section};
use super::repo::Repo;
use super::rules::Stale;
use super::version::{tokens, Version};

/// The versions that are stale once `release` follows `previous`: the
/// previous one, and its minor line when the release starts another (after
/// 0.5.1, "0.5" is still the line 0.5.1 belongs to; after 0.6.0 it is not).
pub fn stale_versions(release: &Version, previous: &Version) -> Vec<Version> {
    let mut stale = vec![previous.clone()];
    if previous.series() != release.series() {
        stale.push(previous.series());
    }
    stale
}

/// Every version-shaped token in the rules' files, but the historical
/// ones, that names a stale version: one failure each, or one pass.
pub fn check(repo: &Repo, rules: &Stale, release: &Version, previous: &Version) -> Vec<Finding> {
    let stale = stale_versions(release, previous);
    let mut paths: Vec<String> = rules
        .files
        .iter()
        .flat_map(|pattern| repo.glob(pattern))
        .filter(|path| !rules.historical.contains(path))
        .collect();
    paths.sort();
    paths.dedup();
    let shown: Vec<String> = stale.iter().map(Version::to_string).collect();
    let shown = shown.join(" or ");
    if paths.is_empty() {
        return vec![Finding::fail(
            Section::Website,
            None,
            format!(
                "no page to look for {shown} in ({})",
                rules.files.join(", ")
            ),
        )];
    }
    let mut findings = Vec::new();
    for path in &paths {
        let text = match repo.read(path) {
            Ok(text) => text,
            Err(error) => {
                findings.push(Finding::fail(Section::Website, Some(At::file(path)), error));
                continue;
            }
        };
        for (index, line) in text.lines().enumerate() {
            for (_, token) in tokens(line) {
                let Ok(written) = Version::parse(token) else {
                    continue;
                };
                // "0.5" after 0.5.1 is the line it belongs to, not 0.5.0.
                if written.is_line() && written == release.series() {
                    continue;
                }
                if stale.contains(&written) {
                    findings.push(Finding::fail(
                        Section::Website,
                        Some(At::line(path, index + 1)),
                        format!("names {token}, the previous release, outside a history page"),
                    ));
                }
            }
        }
    }
    if findings.is_empty() {
        findings.push(Finding::pass(
            Section::Website,
            None,
            format!(
                "no {shown} in {} pages but the {} history pages",
                paths.len(),
                rules.historical.len()
            ),
        ));
    }
    findings
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(text: &str) -> Version {
        Version::parse(text).expect("a version")
    }

    fn rules() -> Stale {
        Stale {
            files: vec!["site/*.html".into()],
            historical: vec!["site/changelog.html".into()],
        }
    }

    #[test]
    fn a_patch_keeps_its_minor_line_and_a_minor_does_not() {
        assert_eq!(stale_versions(&v("0.5.1"), &v("0.5.0")), [v("0.5.0")]);
        assert_eq!(
            stale_versions(&v("0.6.0"), &v("0.5.1")),
            [v("0.5.1"), v("0.5")]
        );
    }

    #[test]
    fn the_previous_release_fails_outside_history_and_passes_in_it() {
        let scratch = fanalor_testkit::Scratch::new("fanalor-xtask-release-stale");
        std::fs::create_dir_all(scratch.join("site")).expect("dir");
        std::fs::write(scratch.join("site/changelog.html"), "0.5.0 — 2026").expect("w");
        std::fs::write(scratch.join("site/index.html"), "a\nRelease 0.5.0 is out").expect("w");
        let repo = Repo::new(&scratch);
        let found = check(&repo, &rules(), &v("0.5.1"), &v("0.5.0"));
        assert_eq!(found.len(), 1, "{found:#?}");
        assert!(!found[0].pass);
        assert_eq!(found[0].at, Some(At::line("site/index.html", 2)));

        std::fs::write(
            scratch.join("site/index.html"),
            "Release 0.5.1, in the 0.5 line",
        )
        .expect("w");
        let found = check(&repo, &rules(), &v("0.5.1"), &v("0.5.0"));
        assert!(
            found[0].pass,
            "0.5 is the line 0.5.1 belongs to: {found:#?}"
        );
        let found = check(&repo, &rules(), &v("0.6.0"), &v("0.5.1"));
        assert_eq!(found.len(), 2, "0.5.1 and 0.5 are both stale: {found:#?}");
    }
}
