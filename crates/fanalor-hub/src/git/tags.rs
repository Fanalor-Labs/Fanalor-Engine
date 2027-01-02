//! The release tags in what `git ls-remote` prints.

use fanalor_build::version::Version;

/// The versions in `git ls-remote --tags` output (`<sha>\trefs/tags/<tag>`
/// lines), newest first, each once; tags that are not versions and peeled
/// `^{}` lines are skipped.
pub fn parse_ls_remote(output: &str) -> Vec<Version> {
    let mut versions: Vec<Version> = output
        .lines()
        .filter_map(|line| line.split_whitespace().nth(1))
        .filter_map(|reference| reference.strip_prefix("refs/tags/"))
        .filter(|tag| !tag.ends_with("^{}"))
        .filter_map(Version::parse)
        .collect();
    versions.sort_by(|a, b| b.cmp(a));
    versions.dedup();
    versions
}
