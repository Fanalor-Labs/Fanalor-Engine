//! What a map is refused for beyond its syntax: checked when it is read,
//! and before it is written.

use std::path::Path;

use super::{ActionMap, MapError};

impl ActionMap {
    /// Refuses a motion binding — the mouse's, a finger's drag — whose
    /// scale is not finite and above zero, and a touch binding whose zone is not a part of the screen
    /// ([`TouchZone::is_valid`](crate::input::TouchZone::is_valid)): what
    /// [`from_ron`](Self::from_ron) refuses, refused before it is written
    /// too. `path` only names the file in the error.
    pub(crate) fn check_bindings(&self, path: &Path) -> Result<(), MapError> {
        for (name, action) in &self.actions {
            for binding in &action.bindings {
                if let Some(scale) = binding.motion_scale() {
                    if !(scale.is_finite() && scale > 0.0) {
                        return Err(MapError::BadMotionScale {
                            path: path.to_path_buf(),
                            action: name.clone(),
                            scale,
                        });
                    }
                }
                if let Some(zone) = binding.touch_zone().filter(|zone| !zone.is_valid()) {
                    return Err(MapError::BadTouchArea {
                        path: path.to_path_buf(),
                        action: name.clone(),
                        zone,
                    });
                }
            }
        }
        Ok(())
    }
}
