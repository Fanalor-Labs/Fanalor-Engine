//! The mark that asks for pointer events on a collider or a body.

use serde::{Deserialize, Serialize};

/// Told when a pointer is over it, presses it and clicks it.
///
/// A mark with no geometry, so shared by both dimensions as
/// [`Sensor`](crate::Sensor) is — though only 3D reads it so far: on a
/// [`Collider3D`](crate::Collider3D), or on a body
/// ([`RigidBody3D`](crate::RigidBody3D),
/// [`CharacterBody3D`](crate::CharacterBody3D)) for every collider of its
/// compound, the mouse's and each finger's ray through the camera under it
/// meeting that collider gives the game `fanalor_core::PointerEvent3D`s
/// (docs/decisions/178-a-click-in-the-world-is-a-ray-through-the-colliders.md).
/// Every solid collider stops the ray, marked or not: a wall in front
/// of a button hides it. On an entity with no 3D collider or body it
/// does nothing, said once in the log.
///
/// Opt-in, as Bevy's picking markers and Godot's `input_ray_pickable`
/// are: a game hears about the few things it asked about, not every
/// wall the cursor crosses.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Pickable;

impl Pickable {
    /// The registered name a scene file stores it under.
    pub const NAME: &'static str = "Pickable";
}
