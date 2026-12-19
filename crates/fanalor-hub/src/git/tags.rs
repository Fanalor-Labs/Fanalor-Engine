//! Release tags: `vMAJOR.MINOR.PATCH`, with an optional pre-release.

use std::cmp::Ordering;
use std::fmt;

/// A released engine version, read from its tag.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Version {
    /// `0` in `v0.6.1`.
    pub major: u64,
    /// `6` in `v0.6.1`.
    pub minor: u64,
    /// `1` in `v0.6.1`.
    pub patch: u64,
    /// `rc.1` in `v0.7.0-rc.1`.
    pub pre: Option<String>,
}

impl Version {
    /// `tag` as a version: `v` and three numbers, an optional `-pre`.
    /// `None` for any other tag.
    pub fn parse(tag: &str) -> Option<Self> {
        let rest = tag.strip_prefix('v')?;
        let (numbers, pre) = match rest.split_once('-') {
            Some((numbers, pre)) if !pre.is_empty() => (numbers, Some(pre.to_owned())),
            Some(_) => return None,
            None => (rest, None),
        };
        let mut parts = numbers.split('.').map(|n| {
            (!n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
                .then(|| n.parse::<u64>().ok())
                .flatten()
        });
        let (major, minor, patch) = (parts.next()??, parts.next()??, parts.next()??);
        if parts.next().is_some() {
            return None;
        }
        Some(Self {
            major,
            minor,
            patch,
            pre,
        })
    }

    /// The tag it was read from.
    pub fn tag(&self) -> String {
        self.to_string()
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "v{}.{}.{}", self.major, self.minor, self.patch)?;
        match &self.pre {
            Some(pre) => write!(f, "-{pre}"),
            None => Ok(()),
        }
    }
}

impl Ord for Version {
    /// Semver's order: by the numbers, and a pre-release before its
    /// release.
    fn cmp(&self, other: &Self) -> Ordering {
        (self.major, self.minor, self.patch)
            .cmp(&(other.major, other.minor, other.patch))
            .then_with(|| match (&self.pre, &other.pre) {
                (None, None) => Ordering::Equal,
                (None, Some(_)) => Ordering::Greater,
                (Some(_), None) => Ordering::Less,
                (Some(a), Some(b)) => pre_release_order(a, b),
            })
    }
}

/// Semver's order of two pre-releases: identifier by identifier, numbers
/// as numbers (`rc.2` before `rc.10`) and before words, and a shorter one
/// first when all it has agrees.
fn pre_release_order(a: &str, b: &str) -> Ordering {
    let number = |id: &str| {
        (!id.is_empty() && id.bytes().all(|b| b.is_ascii_digit()))
            .then(|| id.parse::<u64>().ok())
            .flatten()
    };
    let mut a = a.split('.');
    let mut b = b.split('.');
    loop {
        let order = match (a.next(), b.next()) {
            (None, None) => return Ordering::Equal,
            (None, Some(_)) => Ordering::Less,
            (Some(_), None) => Ordering::Greater,
            (Some(x), Some(y)) => match (number(x), number(y)) {
                (Some(x), Some(y)) => x.cmp(&y),
                (Some(_), None) => Ordering::Less,
                (None, Some(_)) => Ordering::Greater,
                (None, None) => x.cmp(y),
            },
        };
        if order != Ordering::Equal {
            return order;
        }
    }
}

impl PartialOrd for Version {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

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
