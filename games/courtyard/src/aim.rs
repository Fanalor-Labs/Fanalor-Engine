//! The ring on the ground where this player's tag would land: round the
//! feet of whoever it would stun, or where the ray it is meets the ground
//! or a wall, and nowhere when that is out of its reach or the player is
//! stunned. It shrinks with a tag and grows back as the next one readies.
//!
//! A `Decal3D` the scene holds, [`RING`]; this moves it, on this screen
//! alone. The ray is the tag's (`tag.rs`), cast in the world as this screen
//! shows it.

use fanalor_core::physics3d::query3d::ray;
use fanalor_core::physics3d::PhysicsWorld3D;
use fanalor_core::QueryFilter;
use fanalor_ecs::{Entity, World};
use fanalor_render::glam::Vec3;
use fanalor_scene::hierarchy::drawn_matrix_3d;
use fanalor_scene::{Collider3D, ColliderShape3D, Decal3D, DecalMark3D, Name, Transform3D};

use crate::tag::EYE_HEIGHT;
use crate::{Player, TAG_COOLDOWN, TAG_RANGE};

/// The scene's ring.
pub const RING: &str = "Aim Ring";

/// The ring's radius round a player it would stun, and on the ground,
/// metres: wide enough to show on both sides of the player whose back the
/// camera is at.
pub const ROUND_A_PLAYER: f32 = 1.0;
/// See [`ROUND_A_PLAYER`].
pub const ON_THE_GROUND: f32 = 0.75;
/// How wide its line is, metres, and how deep its box.
pub const WIDTH: f32 = 0.06;
const DEPTH: f32 = 0.8;

const MET: [f32; 3] = [1.0, 0.35, 0.05];
const UNMET: [f32; 3] = [0.9, 0.95, 1.0];

/// Where a tag would land.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Aim {
    /// On the ground or on a wall.
    pub at: Vec3,
    /// What it lies on faces this way.
    pub normal: Vec3,
    /// The player it would stun.
    pub target: Option<Entity>,
}

/// Where a tag from `shooter` along `direction` would land, if it meets
/// anything in reach: from its eyes where it is drawn, so the ring moves as
/// smoothly as the player does. Nowhere from one stunned, whose tags are
/// not taken ([`Player::can_tag`]); one still reloading has its ring, small.
pub fn lands(
    world: &World,
    physics: &PhysicsWorld3D,
    shooter: Entity,
    direction: Vec3,
) -> Option<Aim> {
    if world.get::<Player>(shooter)?.stunned > 0.0 {
        return None;
    }
    let from = Vec3::from(drawn_matrix_3d(world, shooter).translation) + Vec3::Y * EYE_HEIGHT;
    let filter = QueryFilter::new()
        .excluding(shooter)
        .looking_at(crate::layers::tag_mask());
    let hit = ray(world, physics, from, direction, TAG_RANGE, filter)?;
    let target = [hit.entity, hit.body]
        .into_iter()
        .find(|&entity| world.get::<Player>(entity).is_some());
    let feet = target.and_then(|target| feet_of(world, target));
    Some(Aim {
        at: feet.unwrap_or(hit.point),
        normal: feet.map_or(hit.normal, |_| Vec3::Y),
        target,
    })
}

/// The ground under `player`, where it is drawn.
fn feet_of(world: &World, player: Entity) -> Option<Vec3> {
    let centre = Vec3::from(drawn_matrix_3d(world, player).translation);
    let down = match world.get::<Collider3D>(player)?.shape {
        ColliderShape3D::Capsule { half_height, .. } => half_height,
        _ => return None,
    };
    Some(centre - Vec3::Y * down)
}

/// Lays the scene's ring where `aim` says for `shooter`, or takes it off.
pub fn show(world: &mut World, shooter: Option<Entity>, aim: Option<Aim>) {
    let Some(ring) = world
        .query::<Name>()
        .find(|(_, name)| name.as_str() == RING)
        .map(|(entity, _)| entity)
    else {
        return;
    };
    let reload = shooter
        .and_then(|shooter| world.get::<Player>(shooter))
        .map_or(0.0, |player| (player.reload / TAG_COOLDOWN).clamp(0.0, 1.0));
    let Some(decal) = world.get_mut::<Decal3D>(ring) else {
        return;
    };
    let Some(aim) = aim else {
        decal.opacity = 0.0;
        return;
    };
    let (radius, color, emission) = match aim.target {
        Some(_) => (ROUND_A_PLAYER, MET, 1.5),
        None => (ON_THE_GROUND, UNMET, 0.5),
    };
    let across = (radius * (1.0 - reload)).max(WIDTH) * 2.0;
    decal.size = Vec3::new(across, DEPTH, across);
    decal.mark = DecalMark3D::Ring { width: WIDTH };
    decal.color = color;
    decal.emission = emission;
    decal.opacity = 0.85;
    let lying = Decal3D::lying(aim.at, aim.normal, Vec3::NEG_Z);
    if let Some(transform) = world.get_mut::<Transform3D>(ring) {
        *transform = lying;
    }
}
