//! Named actions and the controls bound to each: Godot's `InputMap`, as a
//! file.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use super::binding::{Binding, TouchDir, TouchZone};

mod check;
mod error;

pub use error::MapError;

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
        map.check_bindings(path)?;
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
    ///
    /// A map [`from_ron`](Self::from_ron) would refuse — a motion scale
    /// not above zero, a touch area off the screen — is refused here, and
    /// nothing is written.
    pub fn save(&self, path: &Path) -> Result<(), MapError> {
        self.check_bindings(path)?;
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
    /// action already has replaces it — a mouse axis with a new scale —
    /// rather than adding it twice.
    pub fn bind(&mut self, action: &str, binding: Binding) {
        let bindings = &mut self.actions.entry(action.to_owned()).or_default().bindings;
        match bindings.iter_mut().find(|b| b.same_control(&binding)) {
            Some(there) => *there = binding,
            None => bindings.push(binding),
        }
    }

    /// Removes `binding`'s control from `action`, whatever its scale.
    /// Returns whether it was there.
    pub fn unbind(&mut self, action: &str, binding: Binding) -> bool {
        let Some(action) = self.actions.get_mut(action) else {
            return false;
        };
        let before = action.bindings.len();
        action.bindings.retain(|b| !b.same_control(&binding));
        action.bindings.len() != before
    }

    /// "Press a key for jump": `action`'s binding at `slot` becomes
    /// `binding`, appended if the slot is past the end — and `binding` is
    /// taken off every other action, so one key never drives two of them by
    /// accident. A mouse axis is one control whatever its scale.
    pub fn rebind(&mut self, action: &str, slot: usize, binding: Binding) {
        for (name, other) in &mut self.actions {
            if name != action {
                other.bindings.retain(|b| !b.same_control(&binding));
            }
        }
        let bindings = &mut self.actions.entry(action.to_owned()).or_default().bindings;
        bindings.retain(|b| !b.same_control(&binding));
        if slot < bindings.len() {
            bindings[slot] = binding;
        } else {
            bindings.push(binding);
        }
    }

    /// Every zone a touch binding of the map listens to, repeats and all:
    /// what a finger going down is given to the smallest of.
    pub fn touch_zones(&self) -> impl Iterator<Item = TouchZone> + Clone + '_ {
        self.actions
            .values()
            .flat_map(|action| action.bindings.iter().filter_map(Binding::touch_zone))
    }

    /// The zones that are on-screen buttons, each once: a rectangle of the
    /// map's own ([`TouchZone::Area`]) that is only held. A half or a
    /// quarter of the screen is no button a player sees, and a zone also
    /// slid in is a stick or a look.
    pub(super) fn button_zones(&self) -> BTreeSet<TouchZone> {
        let touched = |held: bool| {
            self.actions
                .values()
                .flat_map(|action| &action.bindings)
                .filter(move |b| matches!(b, Binding::Touch(_, TouchDir::Hold)) == held)
                .filter_map(Binding::touch_zone)
        };
        let mut buttons: BTreeSet<_> = touched(true)
            .filter(|zone| matches!(zone, TouchZone::Area { .. }))
            .collect();
        for zone in touched(false) {
            buttons.remove(&zone);
        }
        buttons
    }

    /// Every action name, in order.
    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.actions.keys().map(String::as_str)
    }
}

#[cfg(test)]
mod tests;
