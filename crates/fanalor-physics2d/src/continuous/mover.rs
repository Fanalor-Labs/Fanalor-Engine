//! Which bodies are fast enough to be swept, and how thin and how wide a
//! shape is, which decides it.

use fanalor_ecs::{Entity, World};
use fanalor_render::glam::Vec2;
use fanalor_scene::{Collider2D, CollisionLayers, RigidBody2D, Sensor, Transform2D};

use crate::geometry::Hull;

/// A body is fast once it moves more than this share of its thinnest
/// extent in a step: Box2D's safety factor.
const FAST: f32 = 0.5;

/// A body moving fast enough to be swept, and its move.
pub(super) struct Mover {
    pub(super) entity: Entity,
    pub(super) collider: Collider2D,
    pub(super) start: Transform2D,
    pub(super) translation: Vec2,
    pub(super) rotation: f32,
    pub(super) bullet: bool,
    pub(super) layers: Option<CollisionLayers>,
}

/// `entity` as a mover over `translation` and `rotation`, if it has a solid
/// shape and that move is fast for it.
pub(super) fn mover(
    world: &World,
    entity: Entity,
    translation: Vec2,
    rotation: f32,
) -> Option<Mover> {
    if translation == Vec2::ZERO && rotation == 0.0 {
        return None;
    }
    let collider = world.get::<Collider2D>(entity)?;
    let start = world.get::<Transform2D>(entity)?;
    if world.get::<Sensor>(entity).is_some() || collider.is_degenerate(start) {
        return None;
    }
    let (thinnest, widest) = collider_extents(collider, start);
    let moved = translation.length() + rotation.abs() * widest;
    if !(moved.is_finite() && moved > FAST * thinnest) {
        return None;
    }
    Some(Mover {
        entity,
        collider: *collider,
        start: *start,
        translation,
        rotation,
        bullet: world
            .get::<RigidBody2D>(entity)
            .is_some_and(|body| body.bullet),
        layers: world.get::<CollisionLayers>(entity).copied(),
    })
}

/// [`extents`] about the shape's own origin, without building a hull for the
/// two shapes most bodies are: this runs for every awake body every step.
fn collider_extents(collider: &Collider2D, at: &Transform2D) -> (f32, f32) {
    match collider {
        Collider2D::Box { .. } => {
            let half = collider.world_half_extents(at);
            (half.min_element(), half.length())
        }
        Collider2D::Circle { .. } => {
            let radius = collider.world_radius(at);
            (radius, radius)
        }
        _ => extents(&Hull::of(collider, at), at.translation),
    }
}

/// How thin and how wide a placed shape is about `origin`: the nearest any
/// face comes to its middle, and the furthest any of it reaches from
/// `origin`. Box2D's `b2ComputeShapeExtent`.
pub(super) fn extents(hull: &Hull, origin: Vec2) -> (f32, f32) {
    let vertices = hull.vertices();
    let widest = vertices
        .iter()
        .map(|v| v.distance(origin))
        .fold(0.0, f32::max)
        + hull.radius;
    let thinnest = if vertices.len() < 3 {
        hull.radius
    } else {
        let middle = vertices.iter().copied().sum::<Vec2>() / vertices.len() as f32;
        hull.normals()
            .iter()
            .zip(vertices)
            .map(|(n, v)| n.dot(*v - middle))
            .fold(f32::INFINITY, f32::min)
            + hull.radius
    };
    (thinnest.max(0.0), widest)
}
