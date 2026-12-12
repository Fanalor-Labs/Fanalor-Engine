//! The release is not tagged yet: the tag is made by hand once the release
//! PR is merged, so one already there means the version was not bumped.
//! Read-only: `git tag -l`, the local tags (`git fetch --tags` first).

use std::process::Command;

use super::finding::{Finding, Section};
use super::repo::Repo;
use super::version::Version;

/// Whether `tags` (one per line) holds `<prefix><release>`, in either case
/// of the prefix (0.4.0 was tagged `V0.4.0`).
pub fn tagged<'a>(tags: &'a str, prefix: &str, release: &Version) -> Option<&'a str> {
    let wanted = format!("{prefix}{release}");
    tags.lines()
        .map(str::trim)
        .find(|tag| tag.eq_ignore_ascii_case(&wanted))
}

/// `git tag -l` in the root holds no tag for `release`.
pub fn check(repo: &Repo, prefix: &str, release: &Version) -> Vec<Finding> {
    let output = Command::new("git")
        .args(["tag", "-l"])
        .current_dir(repo.root())
        .output();
    let output = match output {
        Ok(output) if output.status.success() => output,
        Ok(output) => {
            let said = String::from_utf8_lossy(&output.stderr).trim().to_owned();
            return vec![Finding::fail(
                Section::Tag,
                None,
                format!("`git tag -l` failed: {said}"),
            )];
        }
        Err(error) => {
            return vec![Finding::fail(
                Section::Tag,
                None,
                format!("cannot run git: {error}"),
            )]
        }
    };
    let tags = String::from_utf8_lossy(&output.stdout);
    vec![match tagged(&tags, prefix, release) {
        Some(tag) => Finding::fail(
            Section::Tag,
            None,
            format!("{tag} is tagged already: this version shipped, bump it"),
        ),
        None => Finding::pass(
            Section::Tag,
            None,
            format!(
                "{prefix}{release} is not a local tag (`git fetch --tags` to see the remote's)"
            ),
        ),
    }]
}

#[cfg(test)]
mod tests {
    use super::super::fixture::v;
    use super::*;

    #[test]
    fn a_tag_is_found_whatever_the_prefix_s_case() {
        let tags = "V0.4.0\nv0.5.0\nv0-cpp-final\n";
        assert_eq!(tagged(tags, "v", &v("0.4.0")), Some("V0.4.0"));
        assert_eq!(tagged(tags, "v", &v("0.5.0")), Some("v0.5.0"));
        assert_eq!(tagged(tags, "v", &v("0.5.1")), None);
        assert_eq!(tagged("v0.5.10\n", "v", &v("0.5.1")), None);
    }

    #[test]
    fn a_tagged_release_fails_and_an_untagged_one_passes() {
        let scratch = fanalor_testkit::Scratch::new("fanalor-xtask-release-tag");
        let git = |args: &[&str]| {
            let status = Command::new("git")
                .args(["-c", "user.name=test", "-c", "user.email=test@example.com"])
                .args(["-c", "commit.gpgsign=false", "-c", "tag.gpgsign=false"])
                .args(args)
                .current_dir(&*scratch)
                .output()
                .expect("git runs");
            assert!(status.status.success(), "git {args:?}: {status:?}");
        };
        git(&["init", "--quiet"]);
        git(&["commit", "--quiet", "--allow-empty", "-m", "first"]);
        git(&["tag", "v0.5.1"]);
        let repo = Repo::new(&scratch);
        let found = check(&repo, "v", &v("0.5.1"));
        assert!(
            !found[0].pass && found[0].message.starts_with("v0.5.1 is tagged"),
            "{found:#?}"
        );
        assert!(check(&repo, "v", &v("0.5.2"))[0].pass);
    }
}
