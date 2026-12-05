//! The mark of an entity drawn between its last two fixed ticks.

use serde::{Deserialize, Serialize};

/// Marks an entity, 2D or 3D, the game moves in its fixed tick and wants
/// drawn at the pose blended between its last two ticks, as bodies and
/// characters are, when the project's `physics_interpolation` is on
/// (`default.render.ron`; see [`crate::physics_interpolation`]).
///
/// Bodies (`RigidBody2D`, `RigidBody3D`) and characters
/// (`CharacterBody2D`, `CharacterBody3D`) need no mark: they are interpolated whenever the
/// setting is. The mark is for what the fixed tick moves by hand — a
/// platform, a projectile without a body — or a child the tick moves
/// relative to its parent. Godot's `physics_interpolation_mode` on a node,
/// as an opt-in: an entity moved in the per-frame tick is drawn where it
/// is, and marking it would only lag it. Shared by both dimensions, as
/// `Sensor` is: the pose it blends is the entity's own transform, of
/// either kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct InterpolatedPose;

impl InterpolatedPose {
    /// The name the registry stores it under.
    pub const NAME: &'static str = "InterpolatedPose";
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_reads_and_writes_as_a_unit() {
        let text = ron::to_string(&InterpolatedPose).expect("writes");
        assert_eq!(text, "()");
        assert_eq!(
            ron::from_str::<InterpolatedPose>(&text).expect("reads"),
            InterpolatedPose
        );
    }
}
