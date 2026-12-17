//! A tagged player falls as a ragdoll for its stun and stands again when
//! it ends (stage 177b): its model's `Ragdoll3D` switched with its
//! [`Player::stunned`], on every end that draws it but the server, and
//! knocked backwards the frame its parts appear.
//!
//! The fall is cosmetic (docs/decisions/177b-a-ragdoll-is-made-from-its-skin-in-the-3d-view.md):
//! its parts look at the level and at ragdolls alone ([`crate::layers`]),
//! a character's move never meets one, and the server never switches one
//! on — so the capsule the match moves, and a client's prediction of it,
//! are the same whether a ragdoll fell on a screen or not. Each client
//! sees the stun its replication brings, and falls its own way: a ragdoll
//! is not replicated (Not yet).
//!
//! Switched in the game's late turn, after the steps: a predicting
//! client's own player holds its server's older stun between a snapshot
//! landing and the replay that follows it in the steps, and only after
//! them is the stun the one this screen predicts. The engine spawns and
//! releases parts after the next frame's tick, so the frame after the stun
//! ends, the clips pose the player again.

use fanalor_ecs::{Entity, World};
use fanalor_render::glam::Vec3;
use fanalor_scene::hierarchy::{descendants, world_matrix_3d};
use fanalor_scene::{Ragdoll3D, RagdollPart3D, RigidBody3D};

use crate::Player;

/// How fast a felled player's parts start turning backwards about its
/// feet, radians a second: a part a metre up starts at this many metres a
/// second. A ragdoll let go standing only buckles — its legs bend no
/// further than their 45° cones — so a tag knocks it over.
pub const KNOCK: f32 = 4.0;

/// The ragdolls switched on and not knocked yet, knocked once their parts
/// are there.
#[derive(Debug, Default)]
pub struct Falls {
    fresh: Vec<Entity>,
}

impl Falls {
    /// Knocks the ragdolls switched on and not knocked yet whose parts
    /// have appeared, then switches each player's ragdoll on while it is
    /// stunned and off once it is not. One still on with no parts — the
    /// world was paused the frame after it was switched, so the engine
    /// spawned none — waits for them; one switched off is dropped.
    pub fn turn(&mut self, world: &mut World) {
        self.fresh.retain(|&owner| {
            knock(world, owner) == 0
                && world
                    .get::<Ragdoll3D>(owner)
                    .is_some_and(|ragdoll| ragdoll.active)
        });
        self.fresh.extend(fall(world));
    }
}

/// Switches each player's ragdoll on while it is stunned and off once it
/// is not. Answers the ragdolls it switched on.
pub fn fall(world: &mut World) -> Vec<Entity> {
    let players: Vec<(Entity, bool)> = world
        .query::<Player>()
        .map(|(entity, player)| (entity, player.stunned > 0.0))
        .collect();
    let mut on = Vec::new();
    for (player, stunned) in players {
        for part in descendants(world, player) {
            if let Some(ragdoll) = world.get_mut::<Ragdoll3D>(part) {
                if ragdoll.active != stunned {
                    ragdoll.active = stunned;
                    if stunned {
                        on.push(part);
                    }
                }
            }
        }
    }
    on
}

/// Sets `owner`'s parts turning backwards about its feet at [`KNOCK`]:
/// each part's speed away from where the model faces (its +Z, glTF's
/// front) grows with its height over the model's root. Answers how many
/// parts it knocked: none when it has none (not spawned yet, switched off
/// again, or despawned).
pub fn knock(world: &mut World, owner: Entity) -> usize {
    if !world.is_alive(owner) {
        return 0;
    }
    let model = world_matrix_3d(world, owner);
    let facing = model
        .transform_vector3(Vec3::Z)
        .with_y(0.0)
        .normalize_or_zero();
    let feet = model.translation.y;
    let parts: Vec<Entity> = world
        .query::<RagdollPart3D>()
        .filter(|(_, part)| part.owner == owner)
        .map(|(entity, _)| entity)
        .collect();
    let mut knocked = 0;
    for part in parts {
        let height = world_matrix_3d(world, part).translation.y - feet;
        if let Some(body) = world.get_mut::<RigidBody3D>(part) {
            body.velocity -= facing * KNOCK * height.max(0.0);
            knocked += 1;
        }
    }
    knocked
}

#[cfg(test)]
mod tests {
    use fanalor_render::glam::Quat;
    use fanalor_scene::hierarchy::set_parent;
    use fanalor_scene::{SceneId, Transform3D};

    use super::*;

    #[test]
    fn a_stunned_player_s_ragdoll_is_on_and_off_again_after() {
        let mut world = World::new();
        let player = world.spawn();
        world.insert(player, Player::default());
        world.insert(player, SceneId::new());
        let model = world.spawn();
        world.insert(model, Ragdoll3D::default());
        set_parent(&mut world, model, player).expect("a plain reparent");
        let loose = world.spawn();
        world.insert(loose, Ragdoll3D::default());

        assert!(fall(&mut world).is_empty(), "standing: nothing to switch");
        world.get_mut::<Player>(player).expect("a player").stunned = 0.5;
        assert_eq!(fall(&mut world), [model]);
        assert!(fall(&mut world).is_empty(), "already on");
        assert!(world.get::<Ragdoll3D>(model).expect("a ragdoll").active);
        let loose = world.get::<Ragdoll3D>(loose).expect("a ragdoll");
        assert!(!loose.active, "no player's");
        world.get_mut::<Player>(player).expect("a player").stunned = 0.0;
        assert!(fall(&mut world).is_empty());
        assert!(!world.get::<Ragdoll3D>(model).expect("a ragdoll").active);
    }

    /// A part of `owner`'s at height `y`, still.
    fn part(world: &mut World, y: f32, owner: Entity) -> Entity {
        let entity = world.spawn();
        world.insert(
            entity,
            Transform3D::from_translation(Vec3::new(0.0, y, 0.0)),
        );
        world.insert(entity, RigidBody3D::default());
        world.insert(
            entity,
            RagdollPart3D {
                owner,
                joint: owner,
                offset: Vec3::ZERO,
                rotation: Quat::IDENTITY,
                local: Transform3D::default(),
            },
        );
        entity
    }

    #[test]
    fn a_knock_turns_the_parts_backwards_faster_the_higher_they_are() {
        let mut world = World::new();
        let owner = world.spawn();
        // Facing −X: a quarter turn about Y takes its +Z there.
        world.insert(
            owner,
            Transform3D {
                rotation: Quat::from_rotation_y(-std::f32::consts::FRAC_PI_2),
                ..Transform3D::default()
            },
        );
        let (chest, shin) = (part(&mut world, 1.2, owner), part(&mut world, 0.3, owner));
        let stranger = world.spawn();
        let other = part(&mut world, 1.0, stranger);

        assert_eq!(knock(&mut world, owner), 2, "its two parts");

        let speed = |e: Entity| world.get::<RigidBody3D>(e).expect("a body").velocity;
        assert!(
            speed(chest).distance(Vec3::new(4.8, 0.0, 0.0)) < 1e-5,
            "{}",
            speed(chest)
        );
        assert!(
            speed(shin).distance(Vec3::new(1.2, 0.0, 0.0)) < 1e-5,
            "{}",
            speed(shin)
        );
        assert_eq!(speed(other), Vec3::ZERO, "another's part");
        world.despawn(owner);
        assert_eq!(knock(&mut world, owner), 0, "despawned: nothing");
    }

    #[test]
    fn falls_knock_a_ragdoll_the_turn_after_it_is_switched_on() {
        let mut world = World::new();
        let player = world.spawn();
        world.insert(player, Player::default());
        world.insert(player, SceneId::new());
        world.get_mut::<Player>(player).expect("a player").stunned = 0.5;
        let model = world.spawn();
        world.insert(model, Ragdoll3D::default());
        set_parent(&mut world, model, player).expect("a plain reparent");
        let chest = part(&mut world, 1.0, model);
        let mut falls = Falls::default();

        falls.turn(&mut world);
        assert_eq!(falls.fresh, [model]);
        let speed = |world: &World| world.get::<RigidBody3D>(chest).expect("a body").velocity;
        assert_eq!(speed(&world), Vec3::ZERO, "its parts come next frame");
        falls.turn(&mut world);
        assert!(falls.fresh.is_empty());
        assert!(
            speed(&world).length() > 3.9,
            "knocked once its parts are there"
        );
        falls.turn(&mut world);
        assert!(speed(&world).length() < 4.1, "and only once");
    }

    #[test]
    fn a_knock_waits_for_parts_a_paused_frame_did_not_spawn_and_not_for_a_ragdoll_off() {
        let mut world = World::new();
        let player = world.spawn();
        world.insert(player, Player::default());
        world.insert(player, SceneId::new());
        world.get_mut::<Player>(player).expect("a player").stunned = 0.5;
        let model = world.spawn();
        world.insert(model, Ragdoll3D::default());
        set_parent(&mut world, model, player).expect("a plain reparent");
        let mut falls = Falls::default();

        falls.turn(&mut world);
        falls.turn(&mut world);
        assert_eq!(falls.fresh, [model], "on, no parts yet: still owed");
        let chest = part(&mut world, 1.0, model);
        falls.turn(&mut world);
        assert!(falls.fresh.is_empty());
        let speed = world.get::<RigidBody3D>(chest).expect("a body").velocity;
        assert!(speed.length() > 3.9, "knocked once they came: {speed}");

        // Switched on, then off before any part came: nothing owed.
        world.despawn(chest);
        world.get_mut::<Player>(player).expect("a player").stunned = 0.0;
        falls.turn(&mut world);
        world.get_mut::<Player>(player).expect("a player").stunned = 0.5;
        falls.turn(&mut world);
        assert_eq!(falls.fresh, [model]);
        world.get_mut::<Player>(player).expect("a player").stunned = 0.0;
        falls.turn(&mut world);
        falls.turn(&mut world);
        assert!(falls.fresh.is_empty(), "off: dropped");
    }
}
