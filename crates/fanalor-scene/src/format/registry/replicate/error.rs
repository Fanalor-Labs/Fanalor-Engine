//! Why a replication call could not be done.

use std::fmt;

/// Why a replication call could not be done.
#[derive(Debug)]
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
