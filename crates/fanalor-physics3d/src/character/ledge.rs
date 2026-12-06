//! Standing on a ledge's edge: the floor under a rounded collider's touch.
//!
//! A capsule, a ball or a skin-rounded box that comes down on the edge of a
//! step touches it on its curve, and the cast's normal there leans by how
//! far over the edge it is — a character half over a 30 cm step "lands" on
//! a 60° slope. Unity's CharacterController and PhysX stand on any touch
//! below the capsule's centre; Rapier's autostep advances by a `min_width`
//! until the shape is over the top; Godot leaves the capsule to slide off.
//! Here the surface itself decides: a short ray down just inside the touch
//! finds the face the edge belongs to, and that face's normal is the floor.

use fanalor_render::glam::Vec3;
use fanalor_scene::Transform3D;

use crate::query3d::{ray_among, ShapeHit3D};
use crate::shape;

use super::slide::{across, Mover};

/// A floor found under a touch.
pub(super) struct Floor {
    /// Its normal.
    pub normal: Vec3,
    /// A point on it: the touch, or the face under an edge's touch.
    pub point: Vec3,
}

/// How far above, and how far in from, the touch the ray starts, in
/// metres: past rounding at an edge, short of a face a wall's touch is
/// half a centimetre below the top of.
const PROBE: f32 = 0.005;

impl Mover<'_> {
    /// The floor `hit` is on: its own normal and point when that is a
    /// floor, or else the face under it, when the touch is on an edge whose
    /// top is a floor. `None` for a wall, a slope too steep, a ceiling.
    pub(super) fn floor_under(&self, hit: &ShapeHit3D) -> Option<Floor> {
        if self.is_floor(hit.normal) {
            return Some(Floor {
                normal: hit.normal,
                point: hit.point,
            });
        }
        if hit.normal.dot(self.up) <= 0.0 {
            return None;
        }
        let inward = -across(hit.normal, self.up).try_normalize()?;
        let origin = hit.point + (self.up + inward) * PROBE;
        // Started inside — the touch was on a face, not an edge — the ray
        // hits at no distance, and that is no floor.
        let face = ray_among(self.candidates, origin, -self.up, 2.0 * PROBE)?;
        (face.distance > 0.0 && self.is_floor(face.normal)).then_some(Floor {
            normal: face.normal,
            point: face.point,
        })
    }

    /// The lowest point, along `up`, of the collider at `at`.
    pub(super) fn lowest(&self, at: &Transform3D) -> Option<Vec3> {
        let support = self.shape.as_support_map()?;
        Some(support.support_point_toward(&shape::pose(at, self.offset), -self.up))
    }
}
