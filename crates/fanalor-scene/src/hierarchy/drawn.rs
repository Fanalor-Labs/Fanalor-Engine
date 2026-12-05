//! Single lookups of where an entity is drawn: through the poses blended
//! between ticks ([`crate::physics_interpolation`]), the twins of
//! [`super::world_matrix_2d`] and [`super::world_matrix_3d`] for what
//! places a view or a light.

use fanalor_ecs::{Entity, World};
use fanalor_render::glam::{Affine3A, Mat3};

use super::compose::{set_world_under, Local};
use super::walk::ancestors;
use crate::physics_interpolation::TickPoses;
use crate::transform::Transform2D;
use crate::transform3d::Transform3D;

/// `entity`'s local transform as a frame draws it: blended between its
/// last two ticks while its transform is still the one the last step
/// left, its transform otherwise; `None` without one.
pub(crate) fn drawn_local<T: Local>(world: &World, entity: Entity) -> Option<T> {
    let transform = world.get::<T>(entity)?;
    Some(
        world
            .get::<TickPoses<T>>(entity)
            .and_then(|poses| poses.drawn_over(transform))
            .unwrap_or(*transform),
    )
}

/// Where `entity` is drawn in world space: every ancestor's drawn local,
/// composed, then its own.
fn drawn_matrix<T: Local>(world: &World, entity: Entity) -> T::Matrix {
    drawn_parent_matrix::<T>(world, entity)
        * drawn_local::<T>(world, entity).map_or(T::IDENTITY, |local| local.local())
}

/// The frame `entity` is drawn in: every ancestor's drawn local, composed.
fn drawn_parent_matrix<T: Local>(world: &World, entity: Entity) -> T::Matrix {
    ancestors(world, entity)
        .iter()
        .rev()
        .fold(T::IDENTITY, |above, link| {
            above * drawn_local::<T>(world, *link).map_or(T::IDENTITY, |local| local.local())
        })
}

/// The frame `entity` is drawn in, in 2D: its ancestors blended between
/// their ticks. What a follower under an interpolated parent places itself
/// against, so it is drawn where it put itself.
pub fn drawn_parent_matrix_2d(world: &World, entity: Entity) -> Mat3 {
    drawn_parent_matrix::<Transform2D>(world, entity)
}

/// The frame `entity` is drawn in, in 3D; see [`drawn_parent_matrix_2d`].
pub fn drawn_parent_matrix_3d(world: &World, entity: Entity) -> Affine3A {
    drawn_parent_matrix::<Transform3D>(world, entity)
}

/// Puts `entity` at `target` in 3D world space **as drawn**: its local
/// transform written against its ancestors' drawn poses, so a camera
/// placed every frame under an interpolated body is drawn where it was put
/// rather than a tick's blend away. Whether it was written; an entity with
/// no `Transform3D`, or under a collapsed parent, is left alone.
pub fn set_drawn_world_transform_3d(
    world: &mut World,
    entity: Entity,
    target: &Transform3D,
) -> bool {
    let parent = drawn_parent_matrix_3d(world, entity);
    set_world_under(world, entity, parent, target)
}

/// Where `entity` is drawn in 2D world space; [`super::world_matrix_2d`]
/// when nothing above or at it is blended.
pub fn drawn_matrix_2d(world: &World, entity: Entity) -> Mat3 {
    drawn_matrix::<Transform2D>(world, entity)
}

/// Where `entity` is drawn in 3D world space; [`super::world_matrix_3d`]
/// when nothing above or at it is blended.
pub fn drawn_matrix_3d(world: &World, entity: Entity) -> Affine3A {
    drawn_matrix::<Transform3D>(world, entity)
}
