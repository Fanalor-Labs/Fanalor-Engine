//! A player's feet on the ground they stand on (stage 176): each frame,
//! once the clips have posed the legs, a ray down from each foot finds the
//! ground under it; the hips are lowered by the lower foot's drop, at most
//! [`MAX_DROP`], and each leg's two-bone IK is aimed at the ground under its
//! foot, weighted by how planted the clip has the foot. Unreal's and
//! Unity's foot-placement samples do the same: lower the pelvis first, so
//! the lower leg can reach, then bend the higher one.
//!
//! The ground is measured from the model's floor: where its origin stands,
//! a `CharacterBody3D`'s skin above what it stands on. On the flat each
//! ray meets the floor there, and the feet are left as the clip puts them.
//!
//! The legs are the `TwoBoneIk3D`s on the joints named [`FEET`]; each
//! target is whatever its IK names. A player whose model has none is left
//! as its clips pose it.

use std::collections::HashMap;

use fanalor_core::physics3d::query3d::ray;
use fanalor_core::physics3d::PhysicsWorld3D;
use fanalor_core::QueryFilter;
use fanalor_ecs::{Entity, World};
use fanalor_render::glam::Vec3;
use fanalor_scene::hierarchy::{
    descendants, drawn_matrix_3d, drawn_parent_matrix_3d, set_drawn_world_transform_3d,
};
use fanalor_scene::ik3d::two_bone;
use fanalor_scene::{CharacterBody3D, Name, Transform3D, TwoBoneIk3D};

use crate::animate;
use crate::Player;

/// The joints the legs end at, each a `TwoBoneIk3D`'s tip
/// (`models/character.gltf`'s soles).
pub const FEET: [&str; 2] = ["FootL", "FootR"];

/// The joint lowered so the lower foot reaches down.
pub const HIPS: &str = "Hips";

/// The most the hips are lowered, metres: a foot over a deeper drop hangs
/// short of it.
pub const MAX_DROP: f32 = 0.35;

/// How far above the model's floor each foot's ray starts, metres: above a
/// step the character climbs (its `step_height`), so a foot on one is
/// raised onto it.
const REACH_UP: f32 = 0.5;

/// How high the clip lifts a foot, metres, before its IK lets go of it
/// altogether: planted, a foot is wholly on the ground; at this height,
/// wholly the clip's.
const CONTACT: f32 = 0.1;

/// What this run's feet changed, to put back: the hips each player's feet
/// lowered, kept until the clips pose them again.
#[derive(Debug, Default)]
pub struct Feet {
    lowered: HashMap<Entity, Lowered>,
}

/// Hips lowered: from where to where, in their parent's space.
#[derive(Debug, Clone, Copy)]
struct Lowered {
    hips: Entity,
    before: Vec3,
    after: Vec3,
}

/// A leg: its tip, its target, and where the clip put its foot.
struct Leg {
    tip: Entity,
    target: Entity,
    foot: Vec3,
}

impl Feet {
    /// Places every player's feet for this frame: after the clips and the
    /// pose blend, before IK solves.
    pub fn place(&mut self, world: &mut World, physics: &PhysicsWorld3D) {
        self.put_back(world);
        let players: Vec<(Entity, bool)> = world
            .query::<Player>()
            .map(|(entity, player)| (entity, player.grounded))
            .collect();
        for (player, grounded) in players {
            if let Some(lowered) = place_one(world, physics, player, grounded) {
                self.lowered.insert(player, lowered);
            }
        }
    }

    /// Hips lowered last frame and not posed since are put back where the
    /// clip had them, so a held pose is not lowered again and again.
    fn put_back(&mut self, world: &mut World) {
        for (_, lowered) in self.lowered.drain() {
            if let Some(transform) = world.get_mut::<Transform3D>(lowered.hips) {
                if transform.translation == lowered.after {
                    transform.translation = lowered.before;
                }
            }
        }
    }
}

/// `player`'s feet placed: the hips it lowered, if it did.
fn place_one(
    world: &mut World,
    physics: &PhysicsWorld3D,
    player: Entity,
    grounded: bool,
) -> Option<Lowered> {
    let model = animate::model_of(world, player)?;
    let under = descendants(world, player);
    let legs = legs(world, &under);
    if legs.is_empty() {
        return None;
    }
    let origin = Vec3::from(drawn_matrix_3d(world, model).translation);
    let skin = world.get::<CharacterBody3D>(player).map_or(0.0, |b| b.skin);
    let floor = origin.y - skin;
    // Each foot's ground, measured from the floor: below it, negative.
    let filter = QueryFilter::new().excluding(player);
    let grounds: Vec<Option<f32>> = legs
        .iter()
        .map(|leg| {
            let from = Vec3::new(leg.foot.x, floor + REACH_UP, leg.foot.z);
            let reach = REACH_UP + MAX_DROP + skin + CONTACT;
            let hit = grounded.then(|| ray(world, physics, from, Vec3::NEG_Y, reach, filter));
            hit.flatten().map(|hit| hit.point.y - floor)
        })
        .collect();
    let drop = grounds
        .iter()
        .flatten()
        .fold(0.0_f32, |most, &ground| most.max(-ground))
        .min(MAX_DROP);
    let lowered = named(world, &under, HIPS).and_then(|hips| lower(world, hips, drop));
    for (leg, ground) in legs.iter().zip(grounds) {
        let lift = leg.foot.y - origin.y;
        let weight = ground.map_or(0.0, |_| (1.0 - lift / CONTACT).clamp(0.0, 1.0));
        if let Some(ground) = ground {
            let at = leg.foot + Vec3::Y * ground;
            set_drawn_world_transform_3d(world, leg.target, &Transform3D::from_translation(at));
        }
        if let Some(ik) = world.get_mut::<TwoBoneIk3D>(leg.tip) {
            ik.weight = weight;
        }
    }
    lowered
}

/// The legs among `under`: each [`FEET`] joint whose IK can solve.
fn legs(world: &World, under: &[Entity]) -> Vec<Leg> {
    FEET.iter()
        .filter_map(|&name| named(world, under, name))
        .filter_map(|tip| {
            let limb = two_bone::limb(world, tip)?.ok()?;
            let foot = Vec3::from(drawn_matrix_3d(world, tip).translation);
            Some(Leg {
                tip,
                target: limb.target,
                foot,
            })
        })
        .collect()
}

/// `hips` lowered `drop` metres in the world, written in their parent's
/// space; what was written.
fn lower(world: &mut World, hips: Entity, drop: f32) -> Option<Lowered> {
    if drop <= 0.0 {
        return None;
    }
    let down = drawn_parent_matrix_3d(world, hips)
        .inverse()
        .transform_vector3(Vec3::NEG_Y * drop);
    let transform = world.get_mut::<Transform3D>(hips)?;
    let before = transform.translation;
    let after = before + down;
    if !after.is_finite() {
        return None;
    }
    transform.translation = after;
    Some(Lowered {
        hips,
        before,
        after,
    })
}

/// The entity among `under` called `name`.
fn named(world: &World, under: &[Entity], name: &str) -> Option<Entity> {
    under.iter().copied().find(|&entity| {
        world
            .get::<Name>(entity)
            .is_some_and(|n| n.as_str() == name)
    })
}
