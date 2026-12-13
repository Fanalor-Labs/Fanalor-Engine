//! Why a server could not start.

use std::fmt;

use fanalor_core::net::SessionError;
use fanalor_scene::SceneError;

/// Why a server could not start.
#[derive(Debug)]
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
