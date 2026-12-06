//! Stepping up: onto a ledge low enough to walk onto.
//!
//! Unity's `stepOffset`, PhysX's step climbing, Godot's floor snapping run
//! the other way: lift by the step height (as far as the room above
//! allows), move across from there, and come back down — kept if it went
//! further than the blocked move and landed on a floor.

use fanalor_render::glam::Vec3;
use fanalor_scene::Transform3D;

use crate::query3d::ShapeHit3D;

use super::slide::Mover;
use super::TOUCH;

/// Where a step leaves the character, and the floor it landed on.
pub(super) struct Step {
    pub at: Transform3D,
    /// The part of the motion the step covered, across.
    pub covered: Vec3,
    pub landing: ShapeHit3D,
}

impl Mover<'_> {
    /// Tries stepping `across` — the motion less its part along `up` — from
    /// `at`, up to `height` high. `None` when there is no room to lift, no
    /// progress from up there, or no floor to come down on.
    pub(super) fn step_up(&self, at: &Transform3D, across: Vec3, height: f32) -> Option<Step> {
        let length = across.length();
        if !(height > 0.0 && height.is_finite()) || length <= TOUCH {
            return None;
        }
        let lift = match self.cast(at, self.up * height) {
            Some(hit) if hit.depth > TOUCH => return None,
            Some(hit) => hit.distance,
            None => height,
        };
        if lift <= TOUCH {
            return None;
        }
        let mut lifted = *at;
        lifted.translation += self.up * lift;

        let direction = across / length;
        let advance = match self.cast(&lifted, across) {
            Some(hit) if hit.depth > TOUCH => return None,
            Some(hit) => hit.distance,
            None => length,
        };
        if advance <= TOUCH {
            return None;
        }
        lifted.translation += direction * advance;

        let mut landing = self.cast(&lifted, -self.up * lift)?;
        if landing.depth > TOUCH {
            return None;
        }
        // On the step's edge, as a rounded collider half over it lands:
        // its top is the floor ([`floor_under`](Mover::floor_under)) — if
        // that top is no higher than a step. A rounded collider lifted by
        // a step reaches over the edge of a ledge twice as tall, and would
        // hang on it.
        let floor = self.floor_under(&landing)?;
        let rise = (floor.point - self.lowest(at)?).dot(self.up);
        if rise > height + TOUCH {
            return None;
        }
        landing.normal = floor.normal;
        lifted.translation -= self.up * landing.distance;
        Some(Step {
            at: lifted,
            covered: direction * advance,
            landing,
        })
    }
}
