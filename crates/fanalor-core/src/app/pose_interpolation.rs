//! Fixed-step pose interpolation's part of the loop: whether it is on,
//! each tick's two ends remembered around the steps, and the frame's blend
//! after them (`fanalor_scene::physics_interpolation`).

use std::path::Path;

use fanalor_scene::physics_interpolation;

use super::draw::render_settings::{read_physics_interpolation, DEFAULT_RENDER_SETTINGS};
use super::App;

impl App {
    /// Turns fixed-step pose interpolation on or off: bodies, characters
    /// and `InterpolatedPose` entities, 2D and 3D, drawn between their last
    /// two ticks. A project sets it with `physics_interpolation` in
    /// `default.render.ron`, read when the window opens and again when the
    /// file changes: a file that names the field wins, with a warning when
    /// it differs from what this set; one that does not leaves this.
    pub fn set_physics_interpolation(&mut self, on: bool) {
        self.physics_interpolation = on;
        self.physics_interpolation_from_code = Some(on);
    }

    /// Whether fixed-step pose interpolation is on.
    pub fn physics_interpolation(&self) -> bool {
        self.physics_interpolation
    }

    /// Reads `physics_interpolation` from the render settings under `root`:
    /// the file's when it names the field — said when that replaces a
    /// choice made in code — else the code's, else off.
    pub(super) fn load_physics_interpolation(&mut self, root: &Path) {
        let named = read_physics_interpolation(root);
        let code = self.physics_interpolation_from_code;
        if let (Some(file), Some(code)) = (named, code) {
            if file != code {
                log::warn!(
                    "{DEFAULT_RENDER_SETTINGS} sets physics_interpolation: {file}, replacing \
                     the {code} set from code"
                );
            }
        }
        self.physics_interpolation = named.or(code).unwrap_or(false);
    }

    /// Reads it again if `path` is the render settings file; whether it
    /// was. The file's other settings are the 3D frame's, which reads them
    /// too, so the caller goes on to hand it over.
    pub(super) fn reload_physics_interpolation(
        &mut self,
        path: &fanalor_assets::AssetPath,
        root: &Path,
    ) -> bool {
        if path.as_str() != DEFAULT_RENDER_SETTINGS {
            return false;
        }
        self.load_physics_interpolation(root);
        true
    }

    /// Whether this frame's ticks are remembered and its poses blended: on,
    /// and the world simulating — not authoring, paused or half way
    /// through a scene change, where what is drawn is what is there.
    pub(super) fn interpolates_poses(&self) -> bool {
        self.physics_interpolation && self.simulation.is_running() && !self.is_changing_scene()
    }

    /// After the frame's steps: every interpolated entity's drawn pose, by
    /// how far the frame is into the next tick — or, when this frame does
    /// not interpolate, every remembered tick forgotten, so what is drawn
    /// is the transform.
    pub(super) fn blend_poses(&mut self) {
        if self.interpolates_poses() {
            physics_interpolation::blend(&mut self.world, self.physics_world.fraction());
        } else {
            physics_interpolation::clear(&mut self.world);
        }
    }
}

#[cfg(test)]
mod character_tests;
#[cfg(test)]
mod setting_tests;
#[cfg(test)]
mod tests;
