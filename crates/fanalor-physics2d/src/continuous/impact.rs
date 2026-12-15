//! Where a fast body's sweep first meets something, and the stop there.

use fanalor_ecs::Entity;
use fanalor_render::glam::Vec2;
use fanalor_scene::CollisionLayers;

use super::mover::{extents, Mover};
use super::target::Target;
use super::toi::{time_of_impact, Motion};
use crate::geometry::Hull;
use crate::hash::FastSet;
use crate::one_way::OneWayPasses;
use crate::solver::SolverBodies;

/// The first of `targets` `mover`'s sweep meets: the share of the move free
/// of it, the normal pushing the mover away, and which.
pub(super) fn first_impact<'t>(
    mover: &Mover,
    targets: impl IntoIterator<Item = &'t Target>,
    passes: &OneWayPasses,
    apart: &FastSet<(Entity, Entity)>,
) -> Option<(f32, Vec2, &'t Target)> {
    let reach = extents(
        &Hull::of(&mover.collider, &mover.start),
        mover.start.translation,
    )
    .1;
    let (from, to) = (
        mover.start.translation,
        mover.start.translation + mover.translation,
    );
    // Wherever it turned on the way, the shape stayed within `reach` of its
    // path.
    let (min, max) = (
        from.min(to) - Vec2::splat(reach),
        from.max(to) + Vec2::splat(reach),
    );

    let mut first: Option<(f32, Vec2, &Target)> = None;
    for target in targets {
        if target.entity == mover.entity
            || target.min.x > max.x
            || target.min.y > max.y
            || target.max.x < min.x
            || target.max.y < min.y
            || !CollisionLayers::interact(mover.layers.as_ref(), target.layers.as_ref())
            || apart.contains(&ordered(mover.entity, target.entity))
        {
            continue;
        }
        // Against something moving, the move relative to it.
        let motion = Motion {
            collider: &mover.collider,
            start: mover.start,
            translation: mover.translation - target.moves,
            rotation: mover.rotation,
        };
        let Some((t, normal)) = time_of_impact(&motion, &target.hull) else {
            continue;
        };
        if first.is_some_and(|(best, _, _)| best <= t) {
            continue;
        }
        // A one-way collider stops only what meets its solid side, and
        // nothing it is already letting through.
        if let Some(one_way) = &target.one_way {
            if passes.is_passing(mover.entity, target.entity) || !one_way.admits(&target.at, normal)
            {
                continue;
            }
        }
        first = Some((t, normal, target));
    }
    first
}

/// Moves the body at `index` back to the first of `targets` its solved move
/// meets, if any, keeping its velocity.
pub(super) fn stop_at_first<'t>(
    bodies: &mut SolverBodies,
    index: usize,
    mover: &Mover,
    targets: impl IntoIterator<Item = &'t Target>,
    passes: &OneWayPasses,
    apart: &FastSet<(Entity, Entity)>,
) {
    let Some((t, _, _)) = first_impact(mover, targets, passes, apart) else {
        return;
    };
    let body = bodies.get_mut(index);
    body.delta_position = mover.translation * t;
    body.delta_rotation = mover.rotation * t;
}

pub(super) fn ordered(a: Entity, b: Entity) -> (Entity, Entity) {
    if a.index() <= b.index() {
        (a, b)
    } else {
        (b, a)
    }
}
