//! 3D joints (stage 153): a door stops at its hinge's limit, a motor turns
//! its wheel at its speed, a ball-joint chain hangs and settles, a slider
//! stops at both ends, a rope holds its length, a joint breaks once past
//! its force, and an entity despawned between steps joins nothing — each
//! with its tolerance. Beside them: a fixed joint holds a plank out level,
//! a ball's cone and twist hold, joined bodies pass through each other
//! unless asked, a hanging pendulum sleeps while a driven wheel does not,
//! and a sleeper wakes when the joint holding it goes.

mod common;

use common::*;
use fanalor_ecs::Entity;
use fanalor_render::glam::{Quat, Vec3};
use fanalor_scene::{
    AngleLimit, Collider3D, Joint3D, JointKind3D, LinearMotor, Motor, SceneId, TranslationLimit,
};

/// `entity`'s identity, for a joint to name it.
fn id(scene: &Scene, entity: Entity) -> SceneId {
    *scene.world.get::<SceneId>(entity).expect("an identity")
}

/// `q`'s turn about the unit `axis`, in degrees.
fn twist_degrees(q: Quat, axis: Vec3) -> f32 {
    let along = Vec3::new(q.x, q.y, q.z).dot(axis);
    (2.0 * along.atan2(q.w)).to_degrees()
}

/// Where `anchor` on `entity` is in the world.
fn anchor_of(scene: &Scene, entity: Entity, anchor: Vec3) -> Vec3 {
    Joint3D::anchor_in_world(&scene.transform(entity), anchor)
}

#[path = "joints/breaking.rs"]
mod breaking;
#[path = "joints/chain.rs"]
mod chain;
#[path = "joints/collisions.rs"]
mod collisions;
#[path = "joints/despawn.rs"]
mod despawn;
#[path = "joints/hinge.rs"]
mod hinge;
#[path = "joints/holds.rs"]
mod holds;
#[path = "joints/loads.rs"]
mod loads;
#[path = "joints/rope.rs"]
mod rope;
#[path = "joints/sleeping.rs"]
mod sleeping;
#[path = "joints/slider.rs"]
mod slider;
#[path = "joints/warnings.rs"]
mod warnings;
