//! The gems: turning where they lie, and taken when the player walks into
//! one.

use fanalor_core::{CollisionEvent3D, Touch};
use fanalor_ecs::{Entity, World};
use fanalor_render::glam::Quat;
use fanalor_scene::hierarchy::despawn_recursive;
use fanalor_scene::Transform3D;

use crate::{Gem, Player};

/// Turns every gem by its `spin` for `delta` seconds, about the world's up.
pub fn spin(world: &mut World, delta: f32) {
    for (entity, gem) in world
        .query::<Gem>()
        .map(|(e, g)| (e, *g))
        .collect::<Vec<_>>()
    {
        if let Some(transform) = world.get_mut::<Transform3D>(entity) {
            let turn = Quat::from_rotation_y(gem.spin * delta);
            if turn.is_finite() {
                transform.rotation = (turn * transform.rotation).normalize();
            }
        }
    }
}

/// Takes every gem a player began touching in `events`: the gem is
/// despawned and counted on that player. Answers how many were taken.
///
/// Only where the match is decided — the server, or a run alone: a gem is
/// the server's to give, and a client's predicted player brushing one is
/// not a pickup. Replication despawns it on every client.
///
/// A gem is a sensor, so its touch is an event and never a push; one
/// taken twice in a frame (two events naming it) counts once, as it is
/// gone after the first.
pub fn collect(world: &mut World, events: &[CollisionEvent3D]) -> u32 {
    let mut taken = 0;
    for event in events.iter().filter(|e| e.touch == Touch::Began) {
        let Some((player, gem)) = pair(world, event.a, event.b) else {
            continue;
        };
        if world.get::<Gem>(gem).is_none() {
            continue;
        }
        despawn_recursive(world, gem);
        if let Some(player) = world.get_mut::<Player>(player) {
            player.gems += 1;
        }
        taken += 1;
        log::info!("courtyard: gem taken");
    }
    taken
}

/// `(player, gem)` if one of `a` and `b` is a player and the other a gem.
fn pair(world: &World, a: Entity, b: Entity) -> Option<(Entity, Entity)> {
    let is = |player: Entity, gem: Entity| {
        world.get::<Player>(player).is_some() && world.get::<Gem>(gem).is_some()
    };
    if is(a, b) {
        Some((a, b))
    } else if is(b, a) {
        Some((b, a))
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn event(a: Entity, b: Entity, touch: Touch) -> CollisionEvent3D {
        CollisionEvent3D {
            a,
            b,
            touch,
            sensor: true,
        }
    }

    #[test]
    fn a_gem_a_player_walks_into_is_taken_once() {
        let mut world = World::new();
        let player = world.spawn();
        world.insert(player, Player::default());
        let gem = world.spawn();
        world.insert(gem, Gem::default());
        let rock = world.spawn();

        let events = [
            event(player, rock, Touch::Began),
            event(gem, player, Touch::Ended),
            event(gem, player, Touch::Began),
            event(player, gem, Touch::Began),
        ];
        assert_eq!(collect(&mut world, &events), 1);
        assert_eq!(world.get::<Player>(player).expect("kept").gems, 1);
        assert!(world.get::<Gem>(gem).is_none(), "gone");
    }

    #[test]
    fn gems_turn_about_up() {
        let mut world = World::new();
        let gem = world.spawn();
        world.insert(gem, Gem { spin: 1.0 });
        world.insert(gem, Transform3D::default());
        spin(&mut world, 0.5);
        let turned = world.get::<Transform3D>(gem).expect("placed").rotation;
        assert!(turned.angle_between(Quat::from_rotation_y(0.5)) < 1e-5);
    }
}
