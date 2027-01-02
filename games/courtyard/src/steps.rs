//! The steps the players take: each `footfall` event of the walk and run
//! clips (`models/character.gltf.import.ron`) read as where a foot came
//! down. The event sounds by itself; a footprint (`footprints.rs`) and the
//! dust of a run (`dust.rs`) are left where it is.
//!
//! Every end plays every player's clips, from the velocity replication
//! brings, so each makes its own steps and nothing of them is sent.

use fanalor_core::physics3d::query3d::RayHit3D;
use fanalor_core::physics3d::PhysicsWorld3D;
use fanalor_ecs::{Entity, World};
use fanalor_render::glam::Vec3;
use fanalor_scene::hierarchy::{descendants, drawn_matrix_3d, parent_of};
use fanalor_scene::keyframes::ClipEventFired;
use fanalor_scene::{BodyType, RigidBody3D};

use crate::feet::{self, Column};
use crate::{animate, Player};

/// The event a foot coming down is, and its argument for each of
/// [`FEET`](feet::FEET).
pub const FOOTFALL: &str = "footfall";
const SIDES: [&str; 2] = ["left", "right"];

/// How far over and under its foot a step looks for the ground, metres.
const REACH: f32 = 0.4;

/// A foot come down on ground a player can stand on.
#[derive(Debug, Clone, Copy)]
pub struct Step {
    /// Whose.
    pub player: Entity,
    /// The ground it met.
    pub ground: RayHit3D,
    /// Which way the player faces.
    pub toward: Vec3,
}

/// The steps in `events`, the frame's `tick.clip_events`: none for a player
/// off the floor, for a foot over nothing, nor on what moves — a crate, which
/// would be pushed out from under what was left on it.
pub fn taken(world: &World, physics: &PhysicsWorld3D, events: &[ClipEventFired]) -> Vec<Step> {
    events
        .iter()
        .filter(|event| event.name == FOOTFALL)
        .filter_map(|event| {
            let player = player_above(world, event.player)?;
            if !world.get::<Player>(player)?.grounded {
                return None;
            }
            let side = SIDES.iter().position(|side| *side == event.arg)?;
            let under = descendants(world, player);
            let foot = feet::named(world, &under, feet::FEET[side])?;
            let foot = Vec3::from(drawn_matrix_3d(world, foot).translation);
            let ground = Column::of(world, player).ground(
                world,
                physics,
                foot,
                foot.y + REACH,
                REACH * 2.0,
            )?;
            if moves(world, ground.body) {
                return None;
            }
            let model = drawn_matrix_3d(world, animate::model_of(world, player)?);
            Some(Step {
                player,
                ground,
                toward: model.transform_vector3(Vec3::NEG_Z),
            })
        })
        .collect()
}

/// Whether `body` is ever anywhere else. Dynamic is not all of it: a
/// client's crates are kinematic, moved by the server (`remote.rs`).
fn moves(world: &World, body: Entity) -> bool {
    world
        .get::<RigidBody3D>(body)
        .is_some_and(|body| body.body_type != BodyType::Static)
}

/// The player `entity` is, or is part of.
fn player_above(world: &World, entity: Entity) -> Option<Entity> {
    let mut at = entity;
    while world.get::<Player>(at).is_none() {
        at = parent_of(world, at)?;
    }
    Some(at)
}
