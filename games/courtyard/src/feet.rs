//! A player's feet on the ground they stand on (stage 176): each frame,
//! once the clips have posed the legs, a ray down from each foot finds the
//! ground under it; the hips are lowered so the lowest planted foot
//! reaches, at most [`MAX_DROP`], and each leg's two-bone IK is aimed at
//! the ground under its foot, weighted by how planted the clip has the
//! foot. Unreal's and Unity's foot-placement samples do the same: lower
//! the pelvis first, so the lower leg can reach, then bend the higher one.
//!
//! A foot asks the hips down for the ground it stands on, and keeps asking
//! for it while the clip lifts it: a lifted foot is weighted out, so one
//! swung over a drop asks for nothing new, and a foot walking along a
//! kerb's lower side holds the hips down through its swing rather than
//! letting them bob up every stride. The hips ease towards what the feet
//! ask, at [`HIPS_RATE`], so a foot landing on a new step does not jerk
//! them.
//!
//! The ground is measured from the model's floor: where its origin stands,
//! a `CharacterBody3D`'s skin above what it stands on. On the flat each
//! ray meets the floor there, and the feet are left as the clip puts them.
//! What counts as ground is [`ground`]'s.
//!
//! The legs are the `TwoBoneIk3D`s on the joints named [`FEET`]; each
//! target is whatever its IK names. A player whose model has none is left
//! as its clips pose it.

mod ground;

use std::collections::HashMap;

use fanalor_core::physics3d::PhysicsWorld3D;
use fanalor_ecs::{Entity, World};
use fanalor_render::glam::Vec3;
use fanalor_scene::hierarchy::{
    descendants, drawn_matrix_3d, drawn_parent_matrix_3d, set_drawn_world_transform_3d,
};
use fanalor_scene::ik3d::two_bone;
use fanalor_scene::{CharacterBody3D, Name, Transform3D, TwoBoneIk3D};

use crate::animate;
use crate::Player;

pub(crate) use ground::Column;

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

/// How fast the hips ease towards the drop the feet ask for, per second:
/// most of the way in a fifth of a second.
pub const HIPS_RATE: f32 = 12.0;

/// What the feet remember from frame to frame: the hips each player's
/// feet lowered, to put back until the clips pose them again; how far
/// each player's hips are lowered; and the ground each foot last asked
/// for, measured from its player's floor.
#[derive(Debug, Default)]
pub struct Feet {
    lowered: HashMap<Entity, Lowered>,
    drops: HashMap<Entity, f32>,
    asked: HashMap<Entity, f32>,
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
    /// Places every player's feet for this frame, `delta` seconds after
    /// the last: after the clips and the pose blend, before IK solves.
    pub fn place(&mut self, world: &mut World, physics: &PhysicsWorld3D, delta: f32) {
        self.put_back(world);
        let players: Vec<(Entity, bool)> = world
            .query::<Player>()
            .map(|(entity, player)| (entity, player.grounded))
            .collect();
        // A player gone, or a foot, forgets what it asked.
        self.drops
            .retain(|player, _| players.iter().any(|(p, _)| p == player));
        self.asked.retain(|foot, _| world.is_alive(*foot));
        for (player, grounded) in players {
            if let Some(lowered) = self.place_one(world, physics, player, grounded, delta) {
                self.lowered.insert(player, lowered);
            }
        }
    }

    /// `player`'s feet placed: the hips it lowered, if it did.
    fn place_one(
        &mut self,
        world: &mut World,
        physics: &PhysicsWorld3D,
        player: Entity,
        grounded: bool,
        delta: f32,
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
        let column = Column::of(world, player);
        let mut wanted = 0.0_f32;
        let mut aims = Vec::with_capacity(legs.len());
        for leg in &legs {
            let lift = leg.foot.y - origin.y;
            let contact = (1.0 - lift / CONTACT).clamp(0.0, 1.0);
            // Each foot's ground, measured from the floor: below it,
            // negative. In the air there is none, and nothing is held.
            let reach = REACH_UP + MAX_DROP + skin + CONTACT;
            let ground = grounded
                .then(|| column.ground(world, physics, leg.foot, floor + REACH_UP, reach))
                .flatten()
                .map(|hit| hit.point.y - floor);
            let held = self.asked.entry(leg.tip).or_insert(0.0);
            if !grounded {
                *held = 0.0;
            } else if let Some(ground) = ground {
                *held += (ground - *held) * contact;
            }
            wanted = wanted.max(-*held);
            aims.push((ground, contact));
        }
        let drop = self.drops.entry(player).or_insert(0.0);
        *drop += (wanted.min(MAX_DROP) - *drop) * ease(delta);
        let drop = *drop;
        let lowered = named(world, &under, HIPS).and_then(|hips| lower(world, hips, drop));
        for (leg, (ground, contact)) in legs.iter().zip(aims) {
            if let Some(ground) = ground {
                let at = leg.foot + Vec3::Y * ground;
                set_drawn_world_transform_3d(world, leg.target, &Transform3D::from_translation(at));
            }
            if let Some(ik) = world.get_mut::<TwoBoneIk3D>(leg.tip) {
                ik.weight = if ground.is_some() { contact } else { 0.0 };
            }
        }
        lowered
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

/// How much of the way to what the feet ask the hips go in `delta`
/// seconds: nearly all of it in a long frame, none in a frame of no
/// length.
fn ease(delta: f32) -> f32 {
    if !delta.is_finite() || delta <= 0.0 {
        return 0.0;
    }
    1.0 - (-HIPS_RATE * delta).exp()
}

/// The entity among `under` called `name`.
pub(crate) fn named(world: &World, under: &[Entity], name: &str) -> Option<Entity> {
    under.iter().copied().find(|&entity| {
        world
            .get::<Name>(entity)
            .is_some_and(|n| n.as_str() == name)
    })
}

#[cfg(test)]
mod tests;
