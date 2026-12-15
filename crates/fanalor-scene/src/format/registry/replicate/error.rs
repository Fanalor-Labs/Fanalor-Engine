//! Why a replication call could not be done.

use std::fmt;

/// Why a replication call could not be done.
///
/// Non-exhaustive: a 0.6.x patch may add a variant, so a `match` on it outside
/// this crate keeps a `_` arm. One naming every variant does not compile (stage
/// 173b, docs/decisions/173b-from-0-6-a-patch-keeps-the-api.md):
///
/// ```compile_fail
/// use fanalor_scene::ReplicateError as E;
///
/// fn every(error: &E) -> u8 {
///     match error {
///         E::NotRegistered(..) | E::Codec(..) | E::UnknownHandle => 0,
///     }
/// }
/// ```
#[derive(Debug)]
#[non_exhaustive]
pub enum ReplicateError {
    /// `replicate::<T>()` for a `T` never registered: it has no name to
    /// travel under. Register it first.
    NotRegistered(&'static str),
    /// Bytes that are not a value of the type — a peer on another version,
    /// or junk.
    Codec(postcard::Error),
    /// A handle this registry did not issue.
    UnknownHandle,
}

impl fmt::Display for ReplicateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotRegistered(name) => {
                write!(f, "{name} is not registered, so it cannot be replicated")
            }
            Self::Codec(error) => write!(f, "not a value of the component: {error}"),
            Self::UnknownHandle => write!(f, "a replicated component this registry did not list"),
        }
    }
}

impl std::error::Error for ReplicateError {}

impl From<postcard::Error> for ReplicateError {
    fn from(error: postcard::Error) -> Self {
        Self::Codec(error)
    }
}
