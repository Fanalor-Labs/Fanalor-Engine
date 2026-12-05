//! Remembering each tick's two ends, and blending between them once a
//! frame.

use fanalor_ecs::{Entity, World};

use super::{TickPoses, Ticked};
use crate::{Transform2D, Transform3D};

/// Before a fixed tick: each interpolated entity's pose now is where its
/// tick starts — before the game's fixed tick moves it, so a move the
/// tick makes is part of the blend.
///
/// Taken afresh every tick rather than carried from the last one's end,
/// so a move made between ticks (the per-frame tick, an editor drag) is
/// where the next blend starts, not a slide from where the step left it.
pub fn begin_tick(world: &mut World) {
    begin::<Transform2D>(world);
    begin::<Transform3D>(world);
}

/// After a fixed tick's steps: each interpolated entity's pose now is
/// where its tick ends. An entity met for the first time starts still,
/// unblended; one no longer interpolated — its body, character or mark
/// taken away — is forgotten.
pub fn end_tick(world: &mut World) {
    end::<Transform2D>(world);
    end::<Transform3D>(world);
}

/// Once a frame, after its steps: each remembered entity's drawn pose,
/// `fraction` (`0..=1`, the time banked towards the next tick over one
/// tick) of the way from its tick's start to its end. A fraction that is
/// not a number draws the end.
pub fn blend(world: &mut World, fraction: f32) {
    let fraction = if fraction.is_finite() {
        fraction.clamp(0.0, 1.0)
    } else {
        1.0
    };
    blend_all::<Transform2D>(world, fraction);
    blend_all::<Transform3D>(world, fraction);
}

/// Forgets every entity's ticks: what is drawn is its transform again.
/// For a world that is not simulating — authoring, paused, between
/// scenes — and for interpolation turned off. Costs a lookup when there
/// is nothing to forget.
pub fn clear(world: &mut World) {
    clear_all::<Transform2D>(world);
    clear_all::<Transform3D>(world);
}

fn begin<T: Ticked>(world: &mut World) {
    for entity in T::interpolated(world) {
        let Some(pose) = world.get::<T>(entity).copied() else {
            continue;
        };
        match world.get_mut::<TickPoses<T>>(entity) {
            Some(poses) => poses.set_previous(pose),
            None => {
                world.insert(entity, TickPoses::at(pose));
            }
        }
    }
}

fn end<T: Ticked>(world: &mut World) {
    for entity in T::interpolated(world) {
        let Some(pose) = world.get::<T>(entity).copied() else {
            continue;
        };
        match world.get_mut::<TickPoses<T>>(entity) {
            Some(poses) => poses.set_current(pose),
            None => {
                world.insert(entity, TickPoses::at(pose));
            }
        }
    }
    let gone: Vec<Entity> = remembered::<T>(world)
        .into_iter()
        .filter(|entity| !T::is_interpolated(world, *entity))
        .collect();
    for entity in gone {
        world.remove::<TickPoses<T>>(entity);
    }
}

fn blend_all<T: Ticked>(world: &mut World, fraction: f32) {
    for (_, poses) in world.query_mut::<TickPoses<T>>() {
        let drawn = poses.previous().interpolate(&poses.current(), fraction);
        poses.set_drawn(drawn);
    }
}

fn clear_all<T: Ticked>(world: &mut World) {
    for entity in remembered::<T>(world) {
        world.remove::<TickPoses<T>>(entity);
    }
}

/// Every entity with ticks of `T` remembered.
fn remembered<T: Ticked>(world: &World) -> Vec<Entity> {
    world
        .components::<TickPoses<T>>()
        .map_or_else(Vec::new, |poses| poses.entities().to_vec())
}
