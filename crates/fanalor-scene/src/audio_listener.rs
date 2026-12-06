//! The listener component: where the scene is heard from.

mod ears3d;

use fanalor_ecs::{Entity, World};
use fanalor_render::glam::Vec2;

use crate::hierarchy::{placed_in, world_matrix_2d, Dimension};

pub use ears3d::{ears_3d, Ears3D};

/// The ears. One per dimension a scene is heard in: a 2D one hears the
/// 2D sources, a 3D one the 3D sources ([`heard_in`]).
///
/// Unity's `AudioListener`, Godot's `AudioListener2D`, Unreal's listener on
/// the player controller. Every one of them is a component in the world rather
/// than a setting, for the same reason a camera is: it is usually hung off the
/// thing it follows, and following is what a parent already does.
///
/// **Unlike [`Camera2D`], this has no priority.** A scene holds several framings
/// and renders through one, which is a real authoring need; a scene does not
/// hold several sets of ears in one dimension. Two active listeners of one
/// dimension is a mistake to make deterministic, not a choice to give a
/// knob to — so ties break on the entity index and the field that exists
/// is the one that turns a listener off. A scene with both dimensions in it
/// (a 3D world under a 2D overlay) may hold one of each: the two hear
/// different sources, so there is nothing to choose between.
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

/// The first active listener, of either dimension.
///
/// `None` when the scene holds no active listener. That is not an error and
/// not silence: the engine falls back to hearing every source unpositioned —
/// full volume, centred — and says so once. A scene where every sound
/// disappeared because nobody added a component would be a worse answer than
/// one that plays them all flat, and it is the same call
/// [`camera::active`](crate::camera::active) makes when a scene has no camera.
///
/// Ties break on [`Entity::index`], ascending, so the answer does not depend
/// on query order. What hears a source is [`active_in`] its dimension.
pub fn active(world: &World) -> Option<Entity> {
    first_active(world, |_| true)
}

/// The dimension the listener or the [`AudioSource`] on `entity` is heard
/// in: the one it is placed in ([`placed_in`] — its own transform, else
/// its chain's), and 2D, at the origin, for one with no transform at or
/// above it — which is how a listener and a source with none have always
/// been heard. The same rule for both ends, so a transformless source and
/// a transformless listener hear each other.
///
/// [`AudioSource`]: crate::audio_source::AudioSource
pub fn heard_in(world: &World, entity: Entity) -> Dimension {
    placed_in(world, entity).unwrap_or(Dimension::D2)
}

/// The listener `dimension`'s sources are heard through: the first active
/// one that [`heard_in`] that dimension, ties broken as [`active`] breaks
/// them.
///
/// A source never borrows the other dimension's ears: a 2D source with
/// only a 3D listener in the scene (or the reverse) is heard unpositioned.
/// Distances and directions in the plane and in the world are not the same
/// measure, so mixing one against the other would be a number with no
/// meaning.
pub fn active_in(world: &World, dimension: Dimension) -> Option<Entity> {
    first_active(world, |entity| heard_in(world, entity) == dimension)
}

/// The active listener of least index that `wanted` keeps.
fn first_active(world: &World, wanted: impl Fn(Entity) -> bool) -> Option<Entity> {
    world
        .query::<AudioListener>()
        .filter(|(entity, listener)| listener.active && wanted(*entity))
        .min_by_key(|(entity, _)| entity.index())
        .map(|(entity, _)| entity)
}

/// Where 2D sources are heard from: the 2D listener ([`active_in`]), then
/// that entity's world position.
///
/// Composed through any parents, so a listener can be hung off the character
/// it follows without a follow system existing — the same way
/// [`camera::view`](crate::camera::view) reads a camera's position. A listener
/// with no transform at all is at the origin. The ticked pose, not the drawn
/// one: ears ride where the game put them (stage 150).
///
/// `None` means no active 2D listener, which the caller answers for: the
/// engine plays every 2D source unpositioned and says so once. A 3D
/// listener's frame is [`ears_3d`].
pub fn position(world: &World) -> Option<Vec2> {
    let entity = active_in(world, Dimension::D2)?;
    Some(world_matrix_2d(world, entity).transform_point2(Vec2::ZERO))
}

#[cfg(test)]
mod tests;
