//! Finding a step's overlaps: the broad phase's pairs through the narrow
//! phase, with sleeping pairs reused and jointed ones left out — and the
//! solid pairs close enough to touch without overlapping.

use fanalor_ecs::{Entity, World};
use fanalor_render::glam::Vec2;
use fanalor_scene::{Collider2D, Sensor, Transform2D};

use super::Overlaps;
use crate::broad::candidate_pairs_within;
use crate::narrow::{proximity, Contact2D, Proximity};
use crate::one_way::OneWayPasses;
use crate::solver::JointEnds;

/// Every overlap in the world right now, sensors kept apart from the rest.
#[cfg(test)]
pub(crate) fn collide(world: &World) -> Overlaps {
    collide_with(world, |_, _| Reuse::Test, &mut OneWayPasses::default(), 0.0)
}

/// What [`collide_with`] does with a candidate pair.
pub(super) enum Reuse {
    /// Run the narrow phase.
    Test,
    /// Take this contact instead — a sleeping pair's.
    Contact2D(Contact2D),
    /// Near, with the normal this was the last time — a sleeping pair's
    /// whose shapes have not moved.
    Near(Vec2),
    /// Leave it out — two bodies a joint joins.
    Skip,
}

/// A pair in one order, whichever it arrives in.
pub(super) fn ordered(a: Entity, b: Entity) -> (Entity, Entity) {
    if a.index() <= b.index() {
        (a, b)
    } else {
        (b, a)
    }
}

/// The pairs joints keep from colliding: every joint between two bodies
/// that does not ask to collide.
pub(super) fn unjoined(joints: &[JointEnds]) -> crate::hash::FastSet<(Entity, Entity)> {
    joints
        .iter()
        .filter(|joint| !joint.collide_connected)
        .filter_map(|joint| joint.b.map(|b| ordered(joint.a, b)))
        .collect()
}

/// [`collide`], asking `reuse` first about each pair — how sleeping pairs
/// skip the narrow phase, and jointed ones are left out — and with the
/// solid pairs apart by no more than `touching` in [`Overlaps::near`].
pub(super) fn collide_with(
    world: &World,
    reuse: impl Fn(Entity, Entity) -> Reuse,
    passes: &mut OneWayPasses,
    touching: f32,
) -> Overlaps {
    let mut overlaps = Overlaps::default();
    for (a, b) in candidate_pairs_within(world, touching) {
        match reuse(a, b) {
            Reuse::Test => {}
            Reuse::Contact2D(contact) => {
                overlaps.contacts.push(contact);
                continue;
            }
            Reuse::Near(normal) => {
                // Shapes unchanged, so the distance is; a sensor or a
                // one-way collider added since is not, and is asked again.
                if !is_sensor(world, a, b) && passes.would_admit(world, a, b, normal) {
                    overlaps.near.push((a, b, normal));
                }
                continue;
            }
            Reuse::Skip => continue,
        }
        let Some(a_shape) = shape(world, a) else {
            continue;
        };
        let Some(b_shape) = shape(world, b) else {
            continue;
        };
        // Either side being a sensor makes the pair one: a trigger volume must
        // not push the player out, and a player must not be stopped by it.
        let sensor = is_sensor(world, a, b);
        // Apart, but a solid pair this close touches (Box2D v3's speculative
        // points): a body resting a hair above the floor, or stopped at a
        // face by a fast body's speculative contact, has not left it. A
        // sensor touches only what overlaps it.
        let margin = if sensor { 0.0 } else { touching };
        match proximity(a_shape, b_shape, margin) {
            Proximity::Overlap(manifold) => {
                if sensor {
                    overlaps.sensors.push((a, b));
                } else if passes.admits(world, a, b, &manifold) {
                    overlaps.contacts.push(Contact2D::new(a, b, manifold));
                }
            }
            Proximity::Near(normal) => {
                if passes.would_admit(world, a, b, normal) {
                    overlaps.near.push((a, b, normal));
                }
            }
            Proximity::Apart => {}
        }
    }
    passes.end_step();
    overlaps
}

/// Whether either side is a [`Sensor`], which makes the pair a sensor pair.
fn is_sensor(world: &World, a: Entity, b: Entity) -> bool {
    world.get::<Sensor>(a).is_some() || world.get::<Sensor>(b).is_some()
}

/// The shape `entity` collides with, if it has one and sits somewhere.
fn shape(world: &World, entity: Entity) -> Option<(&Collider2D, &Transform2D)> {
    Some((
        world.get::<Collider2D>(entity)?,
        world.get::<Transform2D>(entity)?,
    ))
}
