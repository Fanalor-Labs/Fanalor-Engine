//! The release is not tagged yet: the tag is made by hand once the release
//! PR is merged, so one already there means the version shipped and was
//! not bumped. Read-only: the remote's tags (`git ls-remote --tags
//! origin`), or with `--offline` the local ones (`git tag -l`).

use std::process::Command;

use super::finding::{Finding, Section};
use super::repo::Repo;
use crate::version::Version;

/// Where the tags are read from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    /// `origin`'s, where a release is tagged: unreachable is a failure.
    Origin,
    /// This clone's, with `--offline`: as fresh as its last fetch.
    Local,
}

/// The tag names in `git ls-remote --tags` output (`<sha>\trefs/tags/NAME`,
/// and `NAME^{}` for an annotated tag's commit), or in `git tag -l`'s.
pub fn names(listing: &str) -> Vec<&str> {
    let mut names: Vec<&str> = listing
        .lines()
        .map(|line| {
            let name = line.rsplit('\t').next().unwrap_or(line).trim();
            let name = name.strip_prefix("refs/tags/").unwrap_or(name);
            name.strip_suffix("^{}").unwrap_or(name)
        })
        .filter(|name| !name.is_empty())
        .collect();
    names.dedup();
    names
}

/// The tag among `tags` that is `<prefix><release>`, in either case of the
/// prefix (0.4.0 was tagged `V0.4.0`).
pub fn tagged<'a>(tags: &[&'a str], prefix: &str, release: &Version) -> Option<&'a str> {
    let wanted = format!("{prefix}{release}");
    tags.iter()
        .copied()
        .find(|tag| tag.eq_ignore_ascii_case(&wanted))
}

/// No tag for `release` in `source`.
pub fn check(repo: &Repo, prefix: &str, release: &Version, source: Source) -> Vec<Finding> {
    let (args, shown): (&[&str], _) = match source {
        Source::Origin => (&["ls-remote", "--tags", "origin"], "origin's tags"),
        Source::Local => (&["tag", "-l"], "the local tags"),
    };
    let command = format!("git {}", args.join(" "));
    let output = Command::new("git")
        .args(args)
        .current_dir(repo.root())
        // A remote asking for a password fails instead of waiting.
        .env("GIT_TERMINAL_PROMPT", "0")
        .output();
    let fail = |message: String| vec![Finding::fail(Section::Tag, None, message)];
    let hint = match source {
        Source::Origin => " (--offline reads the local tags instead)",
        Source::Local => "",
    };
    let output = match output {
        Ok(output) if output.status.success() => output,
        Ok(output) => {
            let said = String::from_utf8_lossy(&output.stderr).trim().to_owned();
            return fail(format!(
                "cannot read {shown}: `{command}` failed: {said}{hint}"
            ));
        }
        Err(error) => return fail(format!("cannot run git: {error}")),
    };
    let listing = String::from_utf8_lossy(&output.stdout);
    let tags = names(&listing);
    vec![match tagged(&tags, prefix, release) {
        Some(tag) => Finding::fail(
            Section::Tag,
            None,
            format!("{tag} is in {shown} already: this version shipped, bump it"),
        ),
        None => Finding::pass(
            Section::Tag,
            None,
            format!("{prefix}{release} is not in {shown} (`{command}`)"),
        ),
    }]
}

#[cfg(test)]
mod tests {
    use super::super::fixture::v;
    use super::*;

    fn git(dir: &std::path::Path, args: &[&str]) {
        let output = Command::new("git")
            .args(["-c", "user.name=test", "-c", "user.email=test@example.com"])
            .args(["-c", "commit.gpgsign=false", "-c", "tag.gpgsign=false"])
            .args(args)
            .current_dir(dir)
            .output()
            .expect("git runs");
        assert!(output.status.success(), "git {args:?}: {output:?}");
    }

    #[test]
    fn names_are_read_from_either_listing() {
        let remote = "abc\trefs/tags/V0.4.0\nabd\trefs/tags/v0.5.0\nabe\trefs/tags/v0.5.0^{}\n";
        assert_eq!(names(remote), ["V0.4.0", "v0.5.0"]);
        assert_eq!(names("v0.1.0\nv0-cpp-final\n"), ["v0.1.0", "v0-cpp-final"]);
    }

    #[test]
    fn a_tag_is_found_whatever_the_prefix_s_case() {
        let tags = ["V0.4.0", "v0.5.0", "v0-cpp-final"];
        assert_eq!(tagged(&tags, "v", &v("0.4.0")), Some("V0.4.0"));
        assert_eq!(tagged(&tags, "v", &v("0.5.0")), Some("v0.5.0"));
        assert_eq!(tagged(&tags, "v", &v("0.5.1")), None);
        assert_eq!(tagged(&["v0.5.10"], "v", &v("0.5.1")), None);
    }

    #[test]
    fn origin_s_tag_fails_and_the_local_one_only_offline() {
        let scratch = fanalor_testkit::Scratch::new("fanalor-xtask-release-tag");
        let (origin, clone) = (scratch.join("origin.git"), scratch.join("clone"));
        std::fs::create_dir_all(&origin).expect("dir");
        std::fs::create_dir_all(&clone).expect("dir");
        git(&origin, &["init", "--quiet", "--bare"]);
        git(&clone, &["init", "--quiet"]);
        git(
            &clone,
            &["commit", "--quiet", "--allow-empty", "-m", "first"],
        );
        git(
            &clone,
            &["remote", "add", "origin", &origin.to_string_lossy()],
        );
        let repo = Repo::new(&clone);
        let first = |release: &str, source| check(&repo, "v", &v(release), source).remove(0);

        git(&clone, &["tag", "v0.5.1"]);
        assert!(first("0.5.1", Source::Origin).pass, "not pushed yet");
        let local = first("0.5.1", Source::Local);
        assert!(
            !local.pass && local.message.contains("the local tags"),
            "{local:#?}"
        );

        git(&clone, &["push", "--quiet", "origin", "v0.5.1"]);
        let pushed = first("0.5.1", Source::Origin);
        assert!(!pushed.pass && pushed.message.starts_with("v0.5.1 is in origin's tags"));
        assert!(first("0.5.2", Source::Origin).pass);
    }

    #[test]
    fn no_origin_and_no_repository_fail_clearly() {
        let scratch = fanalor_testkit::Scratch::new("fanalor-xtask-release-tag");
        let inside = Command::new("git")
            .args(["rev-parse", "--git-dir"])
            .current_dir(&*scratch)
            .output()
            .is_ok_and(|output| output.status.success());
        assert!(
            !inside,
            "the scratch folder must not be inside a repository"
        );
        let repo = Repo::new(&scratch);
        for source in [Source::Origin, Source::Local] {
            let found = check(&repo, "v", &v("0.5.1"), source);
            assert!(
                !found[0].pass && found[0].message.starts_with("cannot read"),
                "{found:#?}"
            );
        }
        git(&scratch, &["init", "--quiet"]);
        let found = check(&repo, "v", &v("0.5.1"), Source::Origin);
        assert!(!found[0].pass, "no origin: {found:#?}");
        assert!(found[0].message.contains("--offline"), "{found:#?}");
        assert!(check(&repo, "v", &v("0.5.1"), Source::Local)[0].pass);
    }
}
