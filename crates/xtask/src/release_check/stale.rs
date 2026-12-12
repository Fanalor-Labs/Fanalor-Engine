//! An older release named where the current one is described: a page left
//! saying "0.5.0" after 0.5.1, or "0.5" after 0.6.0. History pages
//! (changelog, roadmap) and the rules' allowed places (CSS, a card listing
//! past releases, a library's version) are left out.

mod allowed;

use super::finding::{At, Finding, Section};
use super::repo::Repo;
use super::rules::{Allowed, Spot, Stale};
use super::version::{tokens, Version};

/// The versions that are stale once `release` follows every one of
/// `older`: each of them, and each one's minor line when the release is in
/// another (after 0.5.1, "0.5" is still the line 0.5.1 belongs to; after
/// 0.6.0 it is not).
pub fn stale_versions(release: &Version, older: &[Version]) -> Vec<Version> {
    let mut stale: Vec<Version> = Vec::new();
    for version in older.iter().filter(|version| *version < release) {
        let mut add = |version: Version| {
            if !stale.contains(&version) {
                stale.push(version);
            }
        };
        add(version.clone());
        if version.series() != release.series() {
            add(version.series());
        }
    }
    stale
}

/// Every version-shaped token in the rules' files, but the historical
/// pages, the allowed places and the `spots` (which judge their own), that
/// names a stale version: one failure each, or one pass.
pub fn check(
    repo: &Repo,
    rules: &Stale,
    spots: &[Spot],
    release: &Version,
    older: &[Version],
) -> Vec<Finding> {
    let stale = stale_versions(release, older);
    if stale.is_empty() {
        return vec![Finding::pass(
            Section::Website,
            None,
            format!("no release before {release} in the changelog to go stale"),
        )];
    }
    let glob = |patterns: &[String]| -> Vec<String> {
        patterns.iter().flat_map(|p| repo.glob(p)).collect()
    };
    let historical = glob(&rules.historical);
    let mut paths: Vec<String> = glob(&rules.files)
        .into_iter()
        .filter(|path| !historical.contains(path))
        .collect();
    paths.sort();
    paths.dedup();
    let shown: Vec<String> = stale.iter().map(Version::to_string).collect();
    let shown = shown.join(", ");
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
    // A stale footer is the footer spot's to report, once.
    let spots: Vec<Allowed> = spots
        .iter()
        .map(|spot| Allowed::Mention {
            files: spot.files.clone(),
            text: spot.text.clone(),
        })
        .collect();
    let places: Vec<(Vec<String>, &Allowed)> = rules
        .allowed
        .iter()
        .chain(&spots)
        .map(|place| (glob(place.files()), place))
        .collect();
    let mut findings = Vec::new();
    for path in &paths {
        let text = match repo.read(path) {
            Ok(text) => text,
            Err(error) => {
                findings.push(Finding::fail(Section::Website, Some(At::file(path)), error));
                continue;
            }
        };
        let here: Vec<_> = places
            .iter()
            .filter(|(files, _)| files.contains(path))
            .map(|(_, place)| *place)
            .collect();
        let left_alone = allowed::ranges(&text, &here);
        let mut offset = 0;
        for (index, line) in text.split('\n').enumerate() {
            for (at, token) in tokens(line) {
                let at = offset + at;
                if left_alone.iter().any(|range| range.contains(&at)) {
                    continue;
                }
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
                        format!("names {token}, an older release, outside a history page"),
                    ));
                }
            }
            offset += line.len() + 1;
        }
    }
    if findings.is_empty() {
        findings.push(Finding::pass(
            Section::Website,
            None,
            format!(
                "no {shown} in {} pages but the {} history pages and {} allowed places",
                paths.len(),
                historical.len(),
                rules.allowed.len()
            ),
        ));
    }
    findings
}

#[cfg(test)]
mod tests {
    use super::super::fixture::{rules, v, Fake};
    use super::*;

    fn older(versions: &[&str]) -> Vec<Version> {
        versions.iter().map(|text| v(text)).collect()
    }

    fn failures(fake: &Fake, release: &str, before: &[&str]) -> Vec<Finding> {
        let rules = rules();
        check(&fake.repo(), &rules.stale, &[], &v(release), &older(before))
            .into_iter()
            .filter(|f| !f.pass)
            .collect()
    }

    #[test]
    fn every_older_release_is_stale_and_its_line_when_the_release_leaves_it() {
        let before = older(&["0.5.0", "0.4.0", "0.1.0"]);
        assert_eq!(
            stale_versions(&v("0.5.1"), &before),
            // 0.4 is 0.4.0: a line's .0 names it already.
            older(&["0.5.0", "0.4.0", "0.1.0"])
        );
        let before = older(&["0.5.1", "0.5.0"]);
        assert_eq!(
            stale_versions(&v("0.6.0"), &before),
            older(&["0.5.1", "0.5"])
        );
        assert!(stale_versions(&v("0.1.0"), &[]).is_empty());
    }

    #[test]
    fn a_first_release_has_nothing_to_go_stale() {
        let found = check(
            &Fake::create().repo(),
            &rules().stale,
            &[],
            &v("0.1.0"),
            &[],
        );
        assert!(found[0].pass && found[0].message.contains("no release before 0.1.0"));
    }

    #[test]
    fn an_older_release_fails_outside_history_and_passes_in_it() {
        let fake = Fake::create();
        assert!(failures(&fake, "0.5.1", &["0.5.0"]).is_empty());
        fake.edit(
            "website/es/index.html",
            "<p>Engine",
            "<p>Versión 0.5.0</p>\n<p>Engine",
        );
        let found = failures(&fake, "0.5.1", &["0.5.0"]);
        assert_eq!(found.len(), 1, "{found:#?}");
        assert_eq!(found[0].at, Some(At::line("website/es/index.html", 1)));
    }

    #[test]
    fn the_home_card_listing_past_releases_is_left_alone() {
        let fake = Fake::create();
        // The card (index.html:2-4) lists 0.5.1, 0.5 and 0.4 by design, at
        // a patch and at a minor; the footers' 0.5.1 is stale either way,
        // the features heading's 0.5 (line 1) at 0.6.0.
        for (release, flagged) in [
            (
                "0.5.2",
                vec!["website/es/index.html:1", "website/index.html:5"],
            ),
            (
                "0.6.0",
                vec![
                    "website/es/index.html:1",
                    "website/index.html:1",
                    "website/index.html:5",
                    "website/og.html:1",
                ],
            ),
        ] {
            let found = failures(&fake, release, &["0.5.1", "0.5.0", "0.4.0"]);
            let lines: Vec<String> = found
                .iter()
                .map(|f| f.at.clone().expect("a line").to_string())
                .collect();
            assert_eq!(lines, flagged, "{release}: {found:#?}");
        }
    }

    #[test]
    fn css_is_no_release() {
        let fake = Fake::create();
        fake.edit(
            "website/es/index.html",
            "<p>Engine",
            "<style>\n  a { width: 0.6em; }\n</style>\n<p style=\"margin: 0.6em\">x</p>\n<p>Engine",
        );
        let found = failures(&fake, "0.7.0", &["0.6.0"]);
        assert!(found.is_empty(), "{found:#?}");
        fake.edit(
            "website/es/index.html",
            "<p>Engine",
            "<p>0.6 was best</p>\n<p>Engine",
        );
        assert_eq!(failures(&fake, "0.7.0", &["0.6.0"]).len(), 1);
    }

    #[test]
    fn a_library_s_version_is_not_ours() {
        let fake = Fake::create();
        fake.edit(
            "website/es/index.html",
            "<p>Engine",
            "<p>symphonia 0.6, otherlib 0.6</p>\n<p>Engine",
        );
        let found = failures(&fake, "0.7.0", &["0.6.0"]);
        assert_eq!(
            found.len(),
            1,
            "only the library the rules do not name: {found:#?}"
        );
    }

    #[test]
    fn a_spot_s_version_is_the_spot_s_to_report() {
        let fake = Fake::create();
        let rules = rules();
        let found: Vec<Finding> = check(
            &fake.repo(),
            &rules.stale,
            &rules.spots,
            &v("0.5.2"),
            &older(&["0.5.1"]),
        );
        assert!(
            found[0].pass,
            "the footers are the footer spot's: {found:#?}"
        );
    }
}
