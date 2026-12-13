//! What a fast body may be stopped by: every solid collider, where it is
//! and how far it moves in the step.

use fanalor_ecs::{Entity, World};
use fanalor_render::glam::Vec2;
use fanalor_scene::{
    BodyType, Collider2D, CollisionLayers, OneWay, RigidBody2D, Sensor, Transform2D,
};

use crate::geometry::Hull;

/// Something a fast body may be stopped by.
pub(super) struct Target {
    pub(super) entity: Entity,
    pub(super) collider: Collider2D,
    pub(super) at: Transform2D,
    pub(super) hull: Hull,
    pub(super) min: Vec2,
    pub(super) max: Vec2,
    /// How far it moves in the step, for a bullet's sweep against it.
    pub(super) moves: Vec2,
    pub(super) layers: Option<CollisionLayers>,
    pub(super) one_way: Option<OneWay>,
}

/// Static geometry: a collider with no body, or a static one.
pub(super) fn is_still(body: Option<&RigidBody2D>) -> bool {
    body.is_none_or(|b| b.body_type == BodyType::Static)
}

pub(super) fn still_pose(world: &World, entity: Entity) -> Option<(Transform2D, Vec2)> {
    Some((*world.get::<Transform2D>(entity)?, Vec2::ZERO))
}

/// The colliders a fast body may meet, each where `pose` places it and with
/// how far it moves; `pose` answers `None` for one to leave out. Sensors and
/// shapes with no area are left out too.
pub(super) fn targets(
    world: &World,
    pose: impl Fn(Entity, Option<&RigidBody2D>) -> Option<(Transform2D, Vec2)>,
) -> Vec<Target> {
    let mut found = Vec::new();
    for (entity, collider) in world.query::<Collider2D>() {
        if world.get::<Sensor>(entity).is_some() {
            continue;
        }
        let Some((at, moves)) = pose(entity, world.get::<RigidBody2D>(entity)) else {
            continue;
        };
        if collider.is_degenerate(&at) {
            continue;
        }
        let (min, max) = collider.world_aabb(&at);
        if !(min.is_finite() && max.is_finite()) {
            continue;
        }
        found.push(Target {
            entity,
            collider: *collider,
            at,
            hull: Hull::of(collider, &at),
            min: min.min(min + moves),
            max: max.max(max + moves),
            moves,
            layers: world.get::<CollisionLayers>(entity).copied(),
            one_way: world.get::<OneWay>(entity).copied(),
        });
    }
    found
}
