//! The listener component: where the scene is heard from.

use fanalor_ecs::{Entity, World};
use fanalor_render::glam::Vec2;

use crate::hierarchy::world_matrix_2d;

/// The ears. One per scene.
///
/// Unity's `AudioListener`, Godot's `AudioListener2D`, Unreal's listener on
/// the player controller. Every one of them is a component in the world rather
/// than a setting, for the same reason a camera is: it is usually hung off the
/// thing it follows, and following is what a parent already does.
///
/// **Unlike [`Camera2D`], this has no priority.** A scene holds several framings
/// and renders through one, which is a real authoring need; a scene does not
/// hold several sets of ears. Two active listeners is a mistake to make
/// deterministic, not a choice to give a knob to — so ties break on the
/// entity index and the field that exists is the one that turns a listener
/// off.
///
/// [`Camera2D`]: crate::camera::Camera2D
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct AudioListener {
    /// Whether this listener is a candidate at all.
    pub active: bool,
}

impl AudioListener {
    /// The registered name a scene file stores it under.
    pub const NAME: &'static str = "AudioListener";
}

impl Default for AudioListener {
    fn default() -> Self {
        Self { active: true }
    }
}

/// The listener a scene is heard through: the first active one.
///
/// `None` when the scene holds no active listener. That is not an error and
/// not silence: the engine falls back to hearing every source unpositioned —
/// full volume, centred — and says so once. A scene where every sound
/// disappeared because nobody added a component would be a worse answer than
/// one that plays them all flat, and it is the same call
/// [`camera::active`](crate::camera::active) makes when a scene has no camera.
///
/// Ties break on [`Entity::index`], ascending, so the answer does not depend
/// on query order.
pub fn active(world: &World) -> Option<Entity> {
    world
        .query::<AudioListener>()
        .filter(|(_, listener)| listener.active)
        .min_by_key(|(entity, _)| entity.index())
        .map(|(entity, _)| entity)
}

/// Where the scene is heard from: [`active`], then that entity's world
/// position.
///
/// Composed through any parents, so a listener can be hung off the character
/// it follows without a follow system existing — the same way
/// [`camera::view`](crate::camera::view) reads a camera's position. A listener
/// with no [`Transform2D`](crate::transform::Transform2D) is at the origin.
///
/// `None` means no active listener, which the caller answers for: the engine
/// plays every source unpositioned and says so once.
pub fn position(world: &World) -> Option<Vec2> {
    let entity = active(world)?;
    Some(world_matrix_2d(world, entity).transform_point2(Vec2::ZERO))
}

#[cfg(test)]
mod tests;
