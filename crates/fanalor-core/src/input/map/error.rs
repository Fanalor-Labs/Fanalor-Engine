//! Why a map could not be read or written.

use std::fmt;
use std::path::PathBuf;

use super::VERSION;
use crate::input::TouchZone;

/// Why a map could not be read or written.
///
/// Non-exhaustive: a 0.6.x patch may add a variant, so a `match` on it outside
/// this crate keeps a `_` arm. One naming every variant does not compile (stage
/// 173b, docs/decisions/173b-from-0-6-a-patch-keeps-the-api.md):
///
/// ```compile_fail
/// use fanalor_core::input::map::MapError as E;
///
/// fn every(error: &E) -> u8 {
///     match error {
///         E::Io { .. }
///         | E::Parse { .. }
///         | E::Serialize(..)
///         | E::UnsupportedVersion { .. }
///         | E::EmptyActionName { .. }
///         | E::Storage(..)
///         | E::BadMotionScale { .. }
///         | E::BadTouchArea { .. } => 0,
///     }
/// }
/// ```
#[derive(Debug)]
#[non_exhaustive]
pub enum MapError {
    /// The file could not be read or written.
    Io {
        /// The file involved.
        path: PathBuf,
        /// The underlying I/O error.
        source: std::io::Error,
    },
    /// The file is not RON for an action map.
    Parse {
        /// The file that did not parse.
        path: PathBuf,
        /// The parser's error, with its position.
        source: Box<ron::error::SpannedError>,
    },
    /// The map could not be written as RON.
    Serialize(ron::Error),
    /// The file's version is not [`VERSION`].
    UnsupportedVersion {
        /// The file involved.
        path: PathBuf,
        /// The version it declares.
        found: u32,
    },
    /// An action has an empty name.
    EmptyActionName {
        /// The file involved.
        path: PathBuf,
    },
    /// The player's own file could not be reached: no folder, a name
    /// refused, a read or write that failed.
    Storage(crate::saves::SaveError),
    /// A motion binding's scale — the mouse's, a finger's drag — is not
    /// finite and above zero: refused
    /// when read, and before it is written, so no file is kept that the
    /// next start would refuse.
    BadMotionScale {
        /// The file involved.
        path: PathBuf,
        /// The action it is bound to.
        action: String,
        /// The scale.
        scale: f32,
    },
    /// A touch binding's zone is not a part of the screen: an `Area`
    /// empty, or reaching past an edge.
    BadTouchArea {
        /// The file involved.
        path: PathBuf,
        /// The action it is bound to.
        action: String,
        /// The zone.
        zone: TouchZone,
    },
}

impl fmt::Display for MapError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io { path, source } => write!(f, "could not access {}: {source}", path.display()),
            Self::Parse { path, source } => {
                write!(f, "could not parse {}: {source}", path.display())
            }
            Self::Serialize(source) => write!(f, "could not write an input map: {source}"),
            Self::UnsupportedVersion { path, found } => write!(
                f,
                "{} is input map version {found}; this build reads {VERSION}",
                path.display()
            ),
            Self::EmptyActionName { path } => {
                write!(f, "{} names an action with an empty name", path.display())
            }
            Self::Storage(source) => write!(f, "the player's controls: {source}"),
            Self::BadMotionScale {
                path,
                action,
                scale,
            } => write!(
                f,
                "{} binds `{action}` to a motion (the mouse's, or a finger's drag) with scale \
                 {scale:?}, which is not a number above zero",
                path.display()
            ),
            Self::BadTouchArea { path, action, zone } => write!(
                f,
                "{} binds `{action}` to the touch zone {zone:?}, which is not a part of the \
                 screen: its width and height must be above 0, left + width and top + height \
                 at most 100",
                path.display()
            ),
        }
    }
}

impl std::error::Error for MapError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io { source, .. } => Some(source),
            Self::Parse { source, .. } => Some(source),
            Self::Serialize(source) => Some(source),
            Self::Storage(source) => Some(source),
            Self::UnsupportedVersion { .. }
            | Self::EmptyActionName { .. }
            | Self::BadMotionScale { .. }
            | Self::BadTouchArea { .. } => None,
        }
    }
}
