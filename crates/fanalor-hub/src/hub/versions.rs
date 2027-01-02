//! The engine versions the Hub offers: the repository's tags, read in the
//! background with `git ls-remote`, or the release the Hub knows of when
//! that fails.

use std::path::Path;
use std::sync::mpsc::{self, Receiver};

use fanalor_build::new_game::standalone;

use crate::git::{self, Version};

/// The engine's repository, as this Hub was built from it.
pub const ENGINE_REPOSITORY: &str = env!("CARGO_PKG_REPOSITORY");

/// The engine version this Hub is from: the tag a new project is pinned to
/// unless another is chosen. Built on the way to a release, that release's.
pub fn own_tag() -> String {
    standalone::release_tag()
}

/// The newest release this Hub knows of without asking: its own, or, built
/// on the way to it, the one before, which the workspace's version is until
/// then. What an upgrade is offered when the tags cannot be read.
pub fn released_tag() -> String {
    format!("v{}", env!("CARGO_PKG_VERSION"))
}

/// Where the list of versions is.
#[derive(Debug, Default)]
pub enum Versions {
    /// Not asked yet.
    #[default]
    NotAsked,
    /// `git ls-remote` is running.
    Loading {
        /// The repository asked.
        url: String,
        /// Its answer, when it comes.
        answer: Receiver<Result<Vec<Version>, String>>,
    },
    /// The repository's release tags, newest first.
    Ready {
        /// The repository asked.
        url: String,
        /// Its versions.
        versions: Vec<Version>,
    },
    /// git could not say: offline, no git, no access.
    Failed {
        /// The repository asked.
        url: String,
        /// git's words.
        error: String,
    },
}

impl Versions {
    /// Starts reading `url`'s tags with `git`, unless they are read or
    /// being read already.
    pub fn fetch(&mut self, git: &Path, url: &str) {
        let asked = match self {
            Self::NotAsked => None,
            Self::Loading { url, .. } | Self::Ready { url, .. } | Self::Failed { url, .. } => {
                Some(url.as_str())
            }
        };
        if asked == Some(url) && !matches!(self, Self::Failed { .. }) {
            return;
        }
        let (send, answer) = mpsc::channel();
        let (git, remote) = (git.to_owned(), url.to_owned());
        let spawned = std::thread::Builder::new()
            .name("hub: engine versions".to_owned())
            .spawn(move || {
                let _ = send.send(git::remote_versions(&git, &remote));
            });
        *self = match spawned {
            Ok(_) => Self::Loading {
                url: url.to_owned(),
                answer,
            },
            Err(e) => Self::Failed {
                url: url.to_owned(),
                error: format!("cannot start a thread: {e}"),
            },
        };
    }

    /// Takes in git's answer once it has come.
    pub fn poll(&mut self) {
        let Self::Loading { url, answer } = self else {
            return;
        };
        let url = url.clone();
        *self = match answer.try_recv() {
            Ok(Ok(versions)) => Self::Ready { url, versions },
            Ok(Err(error)) => Self::Failed { url, error },
            Err(mpsc::TryRecvError::Empty) => return,
            Err(mpsc::TryRecvError::Disconnected) => Self::Failed {
                url,
                error: "git stopped without an answer".to_owned(),
            },
        };
    }

    /// The tags to offer: the repository's, newest first, or — before
    /// they are read, or when they cannot be — `known` alone.
    pub fn offered(&self, known: &str) -> Vec<String> {
        match self {
            Self::Ready { versions, .. } if !versions.is_empty() => {
                versions.iter().map(Version::tag).collect()
            }
            _ => vec![known.to_owned()],
        }
    }

    /// Whether `url`'s tags are read and `tag` is one of them.
    pub fn lists(&self, url: &str, tag: &str) -> bool {
        match self {
            Self::Ready {
                url: read,
                versions,
            } => read == url && versions.iter().any(|version| version.tag() == tag),
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_failed_read_offers_the_hubs_own_1_version() {
        let failed = Versions::Failed {
            url: "https://e".to_owned(),
            error: "offline".to_owned(),
        };
        assert_eq!(failed.offered("v0.6.0"), ["v0.6.0"]);
        assert_eq!(Versions::NotAsked.offered("v0.6.0"), ["v0.6.0"]);
        let ready = Versions::Ready {
            url: "https://e".to_owned(),
            versions: git::parse_ls_remote("a\trefs/tags/v0.6.1\nb\trefs/tags/v0.6.0\n"),
        };
        assert_eq!(ready.offered("v0.6.0"), ["v0.6.1", "v0.6.0"]);
        assert!(ready.lists("https://e", "v0.6.1"));
        assert!(!ready.lists("https://e", "v0.7.0"));
        assert!(!ready.lists("https://another", "v0.6.1"));
        assert!(!failed.lists("https://e", "v0.6.0"));
    }

    #[test]
    fn git_that_cannot_run_fails_within_10_s_and_is_asked_again() {
        let mut versions = Versions::default();
        let no_git = Path::new("/no/such/git");
        versions.fetch(no_git, "https://e");
        let start = std::time::Instant::now();
        while matches!(versions, Versions::Loading { .. }) {
            assert!(start.elapsed() < std::time::Duration::from_secs(10));
            versions.poll();
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert!(matches!(versions, Versions::Failed { .. }));
        versions.fetch(no_git, "https://e");
        assert!(matches!(versions, Versions::Loading { .. }));
    }
}
