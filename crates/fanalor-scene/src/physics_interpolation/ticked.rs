//! Which entities of a dimension are drawn between ticks.

use fanalor_ecs::{Entity, World};

use super::InterpolatedPose;
use crate::interpolate::Interpolate;
use crate::{CharacterBody2D, CharacterBody3D, RigidBody2D, RigidBody3D, Transform2D, Transform3D};

/// A transform whose entities may be drawn between their last two ticks:
/// generic over both dimensions, as the hierarchy's composition is.
pub(crate) trait Ticked: Interpolate + Copy + PartialEq + 'static {
    /// Whether `entity` carries this transform and is interpolated: a body,
    /// a character, or marked.
    fn is_interpolated(world: &World, entity: Entity) -> bool;

    /// Every interpolated entity of this dimension; one that is both a body
    /// and marked comes twice, which each caller takes as once.
    fn interpolated(world: &World) -> Vec<Entity>;
}

impl Ticked for Transform2D {
    fn is_interpolated(world: &World, entity: Entity) -> bool {
        world.get::<Transform2D>(entity).is_some()
            && (world.get::<RigidBody2D>(entity).is_some()
                || world.get::<CharacterBody2D>(entity).is_some()
                || world.get::<InterpolatedPose>(entity).is_some())
    }

    fn interpolated(world: &World) -> Vec<Entity> {
        let mut out = Vec::new();
        gather::<RigidBody2D, Self>(world, &mut out);
        gather::<CharacterBody2D, Self>(world, &mut out);
        gather::<InterpolatedPose, Self>(world, &mut out);
        out
    }
}

impl Ticked for Transform3D {
    fn is_interpolated(world: &World, entity: Entity) -> bool {
        world.get::<Transform3D>(entity).is_some()
            && (world.get::<RigidBody3D>(entity).is_some()
                || world.get::<CharacterBody3D>(entity).is_some()
                || world.get::<InterpolatedPose>(entity).is_some())
    }

    fn interpolated(world: &World) -> Vec<Entity> {
        let mut out = Vec::new();
        gather::<RigidBody3D, Self>(world, &mut out);
        gather::<CharacterBody3D, Self>(world, &mut out);
        gather::<InterpolatedPose, Self>(world, &mut out);
        out
    }
}

/// Every entity with a `Mark` and a `T` into `out`.
fn gather<Mark: 'static, T: 'static>(world: &World, out: &mut Vec<Entity>) {
    let Some(marked) = world.components::<Mark>() else {
        return;
    };
    out.extend(
        marked
            .iter()
            .map(|(entity, _)| entity)
            .filter(|entity| world.get::<T>(*entity).is_some()),
    );
}
