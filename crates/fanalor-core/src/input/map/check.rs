//! What a map is refused for beyond its syntax: checked when it is read,
//! and before it is written.

use std::path::Path;

use super::{ActionMap, Binding, MapError};

impl ActionMap {
    /// Refuses a mouse motion binding whose scale is not finite and above
    /// zero: what [`from_ron`](Self::from_ron) refuses, refused before it
    /// is written too. `path` only names the file in the error.
    pub(crate) fn check_scales(&self, path: &Path) -> Result<(), MapError> {
        for (name, action) in &self.actions {
            for binding in &action.bindings {
                if let Binding::MouseMotion { scale, .. } = *binding {
                    if !(scale.is_finite() && scale > 0.0) {
                        return Err(MapError::BadMotionScale {
                            path: path.to_path_buf(),
                            action: name.clone(),
                            scale,
                        });
                    }
                }
            }
        }
        Ok(())
    }
}
