//! Where a source is, and how loud and where in the ears it is heard.

use fanalor_audio::spatial;
use fanalor_ecs::{Entity, World};
use fanalor_render::glam::Vec2;
use fanalor_scene::AudioSource;

/// Where `entity` is in world space, composed through its parents.
pub(super) fn position_of(world: &World, entity: Entity) -> Vec2 {
    fanalor_scene::hierarchy::world_matrix_2d(world, entity).transform_point2(Vec2::ZERO)
}

/// The gain and pan a source should be heard at from `listener`.
///
/// With no listener every source plays flat — its own volume, centred —
/// rather than falling silent. A scene where every sound vanished because
/// nobody added a component would be a worse answer than one that plays them
/// all, and it is the same call the missing-camera path already makes.
pub(super) fn mix_for(source: &AudioSource, at: Vec2, listener: Option<Vec2>) -> (f32, f32) {
    let Some(listener) = listener else {
        return (source.volume, 0.0);
    };

    let offset = at - listener;
    let volume = source.volume * spatial::attenuation(offset.length(), source.range);
    (volume, spatial::pan(offset.x, source.range))
}
