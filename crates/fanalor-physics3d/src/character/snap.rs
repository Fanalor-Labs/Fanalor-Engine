//! Snapping down: a character that stood on a floor reaches down for one.

use fanalor_scene::Transform3D;

use super::slide::Mover;
use super::{Slide3D, TOUCH};

impl Mover<'_> {
    /// Reaches down by `reach` for a floor — or a ledge's edge whose top is
    /// one — and stands on it.
    pub(super) fn snap(&self, at: &mut Transform3D, slide: &mut Slide3D, reach: f32) {
        let Some(mut hit) = self.cast(at, -self.up * reach) else {
            return;
        };
        if hit.depth > TOUCH {
            return;
        }
        let Some(floor) = self.floor_under(&hit) else {
            return;
        };
        hit.normal = floor.normal;
        at.translation -= self.up * hit.distance;
        self.touch(slide, hit);
    }
}
