//! Why a server could not start.

use std::fmt;

use fanalor_core::net::SessionError;
use fanalor_scene::SceneError;

/// Why a server could not start.
///
/// Non-exhaustive: a 0.6.x patch may add a variant, so a `match` on it outside
/// this crate keeps a `_` arm. One naming every variant does not compile (stage
/// 173b, docs/decisions/173b-from-0-6-a-patch-keeps-the-api.md):
///
/// ```compile_fail
/// use fanalor_server::ServerError as E;
///
/// fn every(error: &E) -> u8 {
///     match error {
///         E::Scene(..) | E::Session(..) => 0,
///     }
/// }
/// ```
#[derive(Debug)]
#[non_exhaustive]
pub enum ServerError {
    /// The scene would not load.
    Scene(SceneError),
    /// The ports would not open.
    Session(SessionError),
}

impl fmt::Display for ServerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Scene(e) => write!(f, "the scene would not load: {e}"),
            Self::Session(e) => write!(f, "could not host: {e}"),
        }
    }
}

impl std::error::Error for ServerError {}
