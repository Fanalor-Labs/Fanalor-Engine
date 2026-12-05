//! Named actions and the controls bound to each: Godot's `InputMap`, as a
//! file.

use std::collections::BTreeMap;
use std::fmt;
use std::path::{Path, PathBuf};

use super::binding::Binding;

/// The format version this build reads and writes.
pub const VERSION: u32 = 1;

/// What a game names its actions with, and the controls behind each.
///
/// A `BTreeMap` so a saved map lists its actions in the same order every
/// time, and a rebinding shows up in a diff as the one line it changed.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ActionMap {
    /// The format version; must equal [`VERSION`].
    pub version: u32,
    /// Each action's bindings, by name.
    #[serde(default)]
    pub actions: BTreeMap<String, Action>,
}

/// How far an analog control must move before an action counts as held,
/// when a map does not say: past the drift of a worn stick, short of where a
/// deliberate push starts.
pub const DEFAULT_DEADZONE: f32 = 0.25;

/// The largest dead zone accepted. At `1` nothing could ever exceed it.
pub const MAX_DEADZONE: f32 = 0.95;

/// One action's bindings, any of which drives it, and its dead zone.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Action {
    /// The controls that drive the action; any one does.
    #[serde(default)]
    pub bindings: Vec<Binding>,
    /// Analog travel, `0` to `1`, below which the action is not held. Keys
    /// are all-or-nothing and always clear it.
    #[serde(default = "default_deadzone")]
    pub deadzone: f32,
}

impl Default for Action {
    fn default() -> Self {
        Self {
            bindings: Vec::new(),
            deadzone: DEFAULT_DEADZONE,
        }
    }
}

fn default_deadzone() -> f32 {
    DEFAULT_DEADZONE
}

/// Why a map could not be read or written.
#[derive(Debug)]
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
    /// A mouse motion binding's scale is not finite and above zero.
    BadMotionScale {
        /// The file involved.
        path: PathBuf,
        /// The action it is bound to.
        action: String,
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
            Self::BadMotionScale { path, action } => write!(
                f,
                "{} binds `{action}` to the mouse's motion with a scale that is not a \
                 number above zero",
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
            | Self::BadMotionScale { .. } => None,
        }
    }
}

impl ActionMap {
    /// An empty map at the current [`VERSION`].
    pub fn new() -> Self {
        Self {
            version: VERSION,
            actions: BTreeMap::new(),
        }
    }

    /// Parses a map from RON. `path` only names the source in errors.
    pub fn from_ron(text: &str, path: &Path) -> Result<Self, MapError> {
        let map: Self = ron::from_str(text).map_err(|source| MapError::Parse {
            path: path.to_path_buf(),
            source: Box::new(source),
        })?;
        if map.version != VERSION {
            return Err(MapError::UnsupportedVersion {
                path: path.to_path_buf(),
                found: map.version,
            });
        }
        if map.actions.keys().any(|name| name.trim().is_empty()) {
            return Err(MapError::EmptyActionName {
                path: path.to_path_buf(),
            });
        }
        let bad_scale = |b: &Binding| matches!(b, Binding::MouseMotion { scale, .. } if !(scale.is_finite() && *scale > 0.0));
        if let Some((name, _)) = map
            .actions
            .iter()
            .find(|(_, action)| action.bindings.iter().any(bad_scale))
        {
            return Err(MapError::BadMotionScale {
                path: path.to_path_buf(),
                action: name.clone(),
            });
        }
        Ok(map)
    }

    /// Reads a map from `path`.
    pub fn load(path: &Path) -> Result<Self, MapError> {
        let text = fanalor_assets::fs::read_to_string(path).map_err(|source| MapError::Io {
            path: path.to_path_buf(),
            source,
        })?;
        Self::from_ron(&text, path)
    }

    /// The map as RON, pretty-printed for a diff.
    pub fn to_ron(&self) -> Result<String, MapError> {
        ron::ser::to_string_pretty(self, fanalor_assets::pretty_ron()).map_err(MapError::Serialize)
    }

    /// Writes the map to `path`: a tool writing the project's own map
    /// (the editor's Project Settings, a script). Through the same storage
    /// a player's files go through — a temporary file and a rename, so a
    /// crash mid-write leaves the previous file rather than half of this
    /// one. A player's rebound controls go through
    /// [`save_player`](Self::save_player) instead, which finds their folder
    /// on every platform, the web included.
    pub fn save(&self, path: &Path) -> Result<(), MapError> {
        let text = self.to_ron()?;
        crate::storage::write(path, &text).map_err(|source| MapError::Io {
            path: path.to_path_buf(),
            source,
        })
    }

    /// The bindings of `action`, empty for an action the map does not have.
    pub fn bindings(&self, action: &str) -> &[Binding] {
        self.actions
            .get(action)
            .map_or(&[], |action| action.bindings.as_slice())
    }

    /// `action`'s dead zone, kept within `0..=MAX_DEADZONE` whatever the
    /// file says.
    pub fn deadzone(&self, action: &str) -> f32 {
        let deadzone = self
            .actions
            .get(action)
            .map_or(DEFAULT_DEADZONE, |action| action.deadzone);
        if deadzone.is_finite() {
            deadzone.clamp(0.0, MAX_DEADZONE)
        } else {
            DEFAULT_DEADZONE
        }
    }

    /// Sets `action`'s dead zone, creating the action.
    pub fn set_deadzone(&mut self, action: &str, deadzone: f32) {
        self.actions.entry(action.to_owned()).or_default().deadzone = deadzone;
    }

    /// Whether the map names `action` at all.
    pub fn contains(&self, action: &str) -> bool {
        self.actions.contains_key(action)
    }

    /// Adds `binding` to `action`, creating the action. Binding a control an
    /// action already has does nothing.
    pub fn bind(&mut self, action: &str, binding: Binding) {
        let bindings = &mut self.actions.entry(action.to_owned()).or_default().bindings;
        if !bindings.contains(&binding) {
            bindings.push(binding);
        }
    }

    /// Removes `binding` from `action`. Returns whether it was there.
    pub fn unbind(&mut self, action: &str, binding: Binding) -> bool {
        let Some(action) = self.actions.get_mut(action) else {
            return false;
        };
        let before = action.bindings.len();
        action.bindings.retain(|b| *b != binding);
        action.bindings.len() != before
    }

    /// "Press a key for jump": `action`'s binding at `slot` becomes
    /// `binding`, appended if the slot is past the end — and `binding` is
    /// taken off every other action, so one key never drives two of them by
    /// accident.
    pub fn rebind(&mut self, action: &str, slot: usize, binding: Binding) {
        for (name, other) in &mut self.actions {
            if name != action {
                other.bindings.retain(|b| *b != binding);
            }
        }
        let bindings = &mut self.actions.entry(action.to_owned()).or_default().bindings;
        bindings.retain(|b| *b != binding);
        if slot < bindings.len() {
            bindings[slot] = binding;
        } else {
            bindings.push(binding);
        }
    }

    /// Every action name, in order.
    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.actions.keys().map(String::as_str)
    }
}

#[cfg(test)]
mod tests;
