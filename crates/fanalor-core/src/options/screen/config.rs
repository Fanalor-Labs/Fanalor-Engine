//! What a game tells the options screen, what can stop it opening, and
//! what a frame of it answers.

use std::fmt;

use fanalor_scene::SceneError;

use crate::options::OPTIONS_PREFAB;

/// What the screen shows, and of what.
///
/// Non-exhaustive: a 0.6.x patch may add a field, so outside this crate it is
/// made from `Default` (or its constructor) and changed field by field or
/// through its `with_…` setters where it has them; a struct literal does not
/// compile (stage 173b, docs/decisions/173b-from-0-6-a-patch-keeps-the-api.md):
///
/// ```compile_fail
/// use fanalor_core::options::OptionsConfig as S;
///
/// fn rebuilt(s: S) -> S {
///     S {
///         prefab: s.prefab,
///         actions: s.actions,
///         buses: s.buses,
///         quality: s.quality,
///     }
/// }
/// ```
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct OptionsConfig {
    /// The prefab, under the asset root: [`OPTIONS_PREFAB`] unless a game
    /// has its own.
    pub prefab: String,
    /// The actions the controls list offers to rebind, each with what the
    /// row calls it. Empty: every action of the map but the `ui_` ones,
    /// named after themselves.
    pub actions: Vec<(String, String)>,
    /// The buses given a volume slider, in order. `None`: every bus.
    pub buses: Option<Vec<String>>,
    /// Whether the graphics quality row is shown. `None`, the default, shows
    /// it once a 3D camera has been in the world in this run
    /// ([`Graphics::draws_3d`](crate::Graphics::draws_3d)): in a 2D game no
    /// level would change anything. `Some(true)` for a 3D game that opens
    /// the screen over a title with no 3D of its own.
    pub quality: Option<bool>,
}

impl Default for OptionsConfig {
    fn default() -> Self {
        Self {
            prefab: OPTIONS_PREFAB.to_owned(),
            actions: Vec::new(),
            buses: None,
            quality: None,
        }
    }
}

impl OptionsConfig {
    /// The default screen, listing `actions` — `(action, shown as)` — to
    /// rebind.
    pub fn with_actions(actions: &[(&str, &str)]) -> Self {
        Self {
            actions: actions
                .iter()
                .map(|(action, title)| ((*action).to_owned(), (*title).to_owned()))
                .collect(),
            ..Self::default()
        }
    }
}

/// Why the screen could not open.
///
/// Non-exhaustive: a 0.6.x patch may add a variant, so a `match` on it outside
/// this crate keeps a `_` arm. One naming every variant does not compile (stage
/// 173b, docs/decisions/173b-from-0-6-a-patch-keeps-the-api.md):
///
/// ```compile_fail
/// use fanalor_core::options::OptionsError as E;
///
/// fn every(error: &E) -> u8 {
///     match error {
///         E::BadPath(..) | E::Spawn(..) | E::Empty(..) => 0,
///     }
/// }
/// ```
#[derive(Debug)]
#[non_exhaustive]
pub enum OptionsError {
    /// The prefab path is not an asset path.
    BadPath(String),
    /// The prefab would not spawn.
    Spawn(SceneError),
    /// The prefab spawned nothing: its file is missing or unreadable (the
    /// store has said why).
    Empty(String),
}

impl fmt::Display for OptionsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BadPath(path) => write!(f, "{path:?} is not an asset path"),
            Self::Spawn(e) => write!(f, "the options screen would not spawn: {e}"),
            Self::Empty(path) => write!(f, "{path} holds no options screen"),
        }
    }
}

impl std::error::Error for OptionsError {}

/// Whether the screen is still open after a frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// Still showing.
    Open,
    /// Closed — by Back or the cancel action — saved and taken away.
    Closed,
}
