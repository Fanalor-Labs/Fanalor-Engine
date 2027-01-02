//! Dust at the players' feet: a puff with each step of a run, a cloud
//! where one lands from a fall. Each player carries an emitter that lets
//! nothing go by itself, [`DUST`] in `prefabs/player.prefab.ron`, where its
//! look is; this asks it for bursts.

use std::collections::HashMap;

use fanalor_ecs::{Entity, World};
use fanalor_scene::hierarchy::children_of;
use fanalor_scene::{Name, ParticleEmitter3D};

use crate::animate::{RUN_SPEED, WALK_SPEED};
use crate::steps::Step;
use crate::Player;

/// The player's child that lets the dust go, at its feet.
pub const DUST: &str = "Dust";

/// How fast a player goes, metres a second, when its steps raise dust:
/// nearer a run than a walk.
pub const RAISED_AT: f32 = (WALK_SPEED + RUN_SPEED) / 2.0;
/// What a step of a run raises.
pub const PER_STEP: u32 = 10;

/// How fast a landing must be to raise any, metres a second: a fall of
/// half a metre. Walking down a slope or off a step is slower.
pub const LANDED_AT: f32 = 3.0;
/// What a landing raises for each metre a second of it, and at most.
const PER_SPEED: f32 = 4.0;
const AT_MOST: u32 = 48;

/// How fast each player off the floor falls.
#[derive(Debug, Default)]
pub struct Dust {
    falling: HashMap<Entity, f32>,
}

impl Dust {
    /// This frame's dust: for `steps`, and for whoever has just landed.
    pub fn raise(&mut self, world: &mut World, steps: &[Step]) {
        for step in steps {
            let speed = world
                .get::<Player>(step.player)
                .map_or(0.0, |player| player.ground_velocity().length());
            if speed >= RAISED_AT {
                puff(world, step.player, PER_STEP);
            }
        }
        for (player, speed) in self.landed(world) {
            if speed >= LANDED_AT {
                puff(world, player, ((speed * PER_SPEED) as u32).min(AT_MOST));
            }
        }
    }

    /// Who came down on a floor since the last frame, and how fast.
    fn landed(&mut self, world: &World) -> Vec<(Entity, f32)> {
        self.falling.retain(|&player, _| world.is_alive(player));
        let mut landed = Vec::new();
        for (entity, player) in world.query::<Player>() {
            if !player.grounded {
                self.falling.insert(entity, -player.velocity.y);
            } else if let Some(speed) = self.falling.remove(&entity) {
                landed.push((entity, speed));
            }
        }
        landed
    }
}

/// Lets `count` specks go from `player`'s feet, if it carries dust.
fn puff(world: &mut World, player: Entity, count: u32) {
    let dust = children_of(world, player).into_iter().find(|&child| {
        world
            .get::<Name>(child)
            .is_some_and(|name| name.as_str() == DUST)
    });
    if let Some(emitter) = dust.and_then(|dust| world.get_mut::<ParticleEmitter3D>(dust)) {
        emitter.burst(count);
    }
}

#[cfg(test)]
mod tests {
    use fanalor_render::glam::Vec3;

    use super::*;

    fn at(grounded: bool, fall: f32) -> Player {
        Player {
            grounded,
            velocity: Vec3::new(0.0, -fall, 0.0),
            ..Player::default()
        }
    }

    #[test]
    fn a_landing_is_heard_of_once_as_fast_as_the_fall_was() {
        let mut world = World::new();
        let player = world.spawn();
        world.insert(player, at(true, 0.0));
        let mut dust = Dust::default();
        assert!(dust.landed(&world).is_empty(), "standing");
        for fall in [1.0, 3.0, 5.0] {
            world.insert(player, at(false, fall));
            assert!(dust.landed(&world).is_empty(), "in the air");
        }
        world.insert(player, at(true, 0.2));
        assert_eq!(dust.landed(&world), [(player, 5.0)]);
        assert!(dust.landed(&world).is_empty(), "once");

        world.insert(player, at(false, 5.0));
        dust.landed(&world);
        world.despawn(player);
        dust.landed(&world);
        assert!(dust.falling.is_empty(), "one gone is forgotten");
    }
}
