//! Which version a release may be, after the ones with a file: the next
//! patch of any minor line, the newest or one still supported beside it,
//! or a line of its own right after the newest release
//! (docs/decisions/187-the-last-minor-is-patched-on-its-own-branch.md).

use super::layout::Found;
use crate::version::Version;

/// Refuses `version` unless it is the next of its line after `releases`
/// (newest first, as [`super::layout::scan`] lists them): one that has a
/// file, one that skips a number, and a new line that is not the next
/// minor or major after the newest release.
pub fn check(version: &Version, releases: &[Found]) -> Result<(), String> {
    let newest = releases
        .first()
        .ok_or("no release yet to follow: the first release's file and line are written by hand")?;
    if releases.iter().any(|found| &found.version == version) {
        return Err(format!("{version} is released already"));
    }
    let line = version.series();
    let last = releases.iter().find(|found| found.version.series() == line);
    if let Some(last) = last {
        let next = last.version.next_patch();
        return if *version == next {
            Ok(())
        } else {
            Err(format!(
                "{version} does not follow {}, the last release of {line}: the next is {next}",
                last.version
            ))
        };
    }
    let newest = &newest.version;
    let (minor, major) = (newest.next_minor(), newest.next_major());
    if *version == minor || *version == major {
        return Ok(());
    }
    Err(format!(
        "{version} starts a line that does not follow {newest}, the newest release: \
         the next are {minor} and {major}"
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said(version: &str, releases: &[&str]) -> Result<(), String> {
        let releases: Vec<Found> = releases
            .iter()
            .map(|text| Found {
                version: Version::release(text).expect("a release"),
                path: String::new(),
            })
            .collect();
        check(&Version::release(version).expect("a release"), &releases)
    }

    #[test]
    fn the_next_patch_of_any_line_and_the_next_line_follow() {
        let released = ["1.0.0", "0.7.1", "0.7.0", "0.6.9", "0.6.8"];
        for next in ["1.0.1", "0.7.2", "0.6.10", "1.1.0", "2.0.0"] {
            assert_eq!(said(next, &released), Ok(()), "{next}");
        }
    }

    #[test]
    fn a_released_version_is_refused_wherever_it_is() {
        for old in ["0.7.0", "0.6.6", "0.6.0"] {
            let error = said(old, &["0.7.0", "0.6.6", "0.6.0"]).expect_err(old);
            assert_eq!(error, format!("{old} is released already"));
        }
    }

    #[test]
    fn a_skipped_patch_is_refused_and_told_the_next() {
        let error = said("0.6.8", &["0.7.0", "0.6.6"]).expect_err("skips 0.6.7");
        assert_eq!(
            error,
            "0.6.8 does not follow 0.6.6, the last release of 0.6: the next is 0.6.7"
        );
        // A hole left behind is not filled: the line has gone past it.
        assert!(said("0.6.1", &["0.6.2", "0.6.0"]).is_err());
    }

    #[test]
    fn a_new_line_follows_the_newest_release_and_starts_at_zero() {
        for (bad, why) in [
            ("0.9.0", "skips 0.8"),
            ("0.8.1", "skips 0.8.0"),
            ("0.5.0", "a line never released"),
            ("2.0.0", "skips 1.0.0"),
            ("1.1.0", "skips 1.0.0"),
        ] {
            let error = said(bad, &["0.7.0", "0.6.6"]).expect_err(why);
            assert!(error.ends_with("the next are 0.8.0 and 1.0.0"), "{error}");
        }
        assert!(said("0.1.0", &[]).expect_err("first").contains("by hand"));
    }
}
