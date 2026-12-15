//! A player's head turned to the nearest other player within [`RANGE`]
//! (stage 176): its `LookAt3D`'s target put on that player's head each
//! frame and its weight eased in; with no one near, eased out, so the head
//! goes back to where the clip turns it. How far it turns is the
//! `LookAt3D`'s own limit (60° in the shipped prefab).

use fanalor_ecs::{Entity, World};
use fanalor_render::glam::Vec3;
use fanalor_scene::hierarchy::{descendants, drawn_matrix_3d, set_drawn_world_transform_3d};
use fanalor_scene::ik3d::look_at;
use fanalor_scene::{LookAt3D, Name, Transform3D};

use crate::Player;

/// The joint that looks.
pub const HEAD: &str = "Head";

/// How near another player is looked at, metres, between the players'
/// origins.
pub const RANGE: f32 = 4.0;

/// How fast a look eases in and out: the share of the way left closed per
/// second, as an exponential rate.
const EASE_RATE: f32 = 5.0;

/// How high over a player's origin it is looked at when its model has no
/// [`HEAD`], metres: a capsule's eyes.
const EYES: f32 = 0.65;

/// A player's head, if it looks.
struct Looker {
    player: Entity,
    at: Vec3,
    head: Option<Entity>,
}

/// Turns every player's head for this frame of `delta` seconds: after the
/// pose blend, before IK solves.
pub fn look(world: &mut World, delta: f32) {
    let players: Vec<Looker> = world
        .query::<Player>()
        .map(|(player, _)| player)
        .collect::<Vec<_>>()
        .into_iter()
        .map(|player| Looker {
            player,
            at: Vec3::from(drawn_matrix_3d(world, player).translation),
            head: head(world, player),
        })
        .collect();
    let share = 1.0 - (-EASE_RATE * delta.max(0.0)).exp();
    for looker in &players {
        let Some(head) = looker.head else {
            continue;
        };
        let nearest = players
            .iter()
            .filter(|other| other.player != looker.player)
            .map(|other| (other, other.at.distance(looker.at)))
            .filter(|(_, distance)| *distance <= RANGE)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(other, _)| other);
        let target = look_at::aim(world, head).and_then(Result::ok);
        let want = match (nearest, target) {
            (Some(other), Some(target)) => {
                let eyes = other.head.map_or(other.at + Vec3::Y * EYES, |h| {
                    Vec3::from(drawn_matrix_3d(world, h).translation)
                });
                set_drawn_world_transform_3d(world, target, &Transform3D::from_translation(eyes));
                1.0
            }
            _ => 0.0,
        };
        if let Some(look) = world.get_mut::<LookAt3D>(head) {
            look.weight += (want - look.weight) * share;
        }
    }
}

/// `player`'s [`HEAD`], if it has one with a `LookAt3D`.
fn head(world: &World, player: Entity) -> Option<Entity> {
    descendants(world, player).into_iter().find(|&entity| {
        world.get::<LookAt3D>(entity).is_some()
            && world
                .get::<Name>(entity)
                .is_some_and(|n| n.as_str() == HEAD)
    })
}

#[cfg(test)]
mod tests {
    use fanalor_scene::hierarchy::{resolve_parents, set_parent};
    use fanalor_scene::SceneId;

    use super::*;

    fn spawn(world: &mut World, name: &str, parent: Option<Entity>, at: Vec3) -> Entity {
        let e = world.spawn();
        world.insert(e, SceneId::new());
        world.insert(e, Name::new(name));
        world.insert(e, Transform3D::from_translation(at));
        if let Some(parent) = parent {
            set_parent(world, e, parent).expect("a plain reparent");
        }
        e
    }

    /// A player at `at` whose head looks at its child `Look`.
    fn player(world: &mut World, at: Vec3) -> (Entity, Entity, Entity) {
        let player = spawn(world, "Player", None, at);
        world.insert(player, Player::default());
        let head = spawn(world, HEAD, Some(player), Vec3::new(0.0, 0.7, 0.0));
        let target = spawn(world, "Look", Some(player), Vec3::new(0.0, 0.7, -2.0));
        world.insert(
            head,
            LookAt3D {
                target: "Look".to_owned(),
                weight: 0.0,
                ..LookAt3D::default()
            },
        );
        (player, head, target)
    }

    fn weight(world: &World, head: Entity) -> f32 {
        world.get::<LookAt3D>(head).expect("a look").weight
    }

    #[test]
    fn a_head_eases_to_the_nearest_player_within_4_m_and_back() {
        let mut world = World::new();
        let (_, head, target) = player(&mut world, Vec3::ZERO);
        let (near, near_head, _) = player(&mut world, Vec3::new(3.0, 0.0, 0.0));
        let (far, _, _) = player(&mut world, Vec3::new(-3.5, 0.0, 0.0));
        resolve_parents(&mut world);
        for _ in 0..120 {
            look(&mut world, 1.0 / 60.0);
        }
        // Two seconds at rate 5: within e^-10 of looking.
        assert!(weight(&world, head) > 0.9999, "{}", weight(&world, head));
        let at = drawn_matrix_3d(&world, target).translation;
        let eyes = drawn_matrix_3d(&world, near_head).translation;
        assert!((at - eyes).length() < 1e-5, "{at} looks at {eyes}");
        // The near one walks to 4.5 m; the far one is 3.5 m off: looked at.
        world
            .get_mut::<Transform3D>(near)
            .expect("placed")
            .translation
            .x = 4.5;
        look(&mut world, 1.0 / 60.0);
        let at = drawn_matrix_3d(&world, target).translation;
        assert!((at.x + 3.5).abs() < 1e-5, "{at}");
        // Everyone else beyond 4 m: the look lets go.
        world
            .get_mut::<Transform3D>(far)
            .expect("placed")
            .translation
            .x = -5.0;
        for _ in 0..120 {
            look(&mut world, 1.0 / 60.0);
        }
        assert!(weight(&world, head) < 1e-3, "{}", weight(&world, head));
    }
}
