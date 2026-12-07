//! What a courtyard is made of besides the engine's own components: the
//! player, the gems it collects, and the TV's 2D mini-game.

use fanalor_render::glam::{Vec2, Vec3};
use serde::{Deserialize, Serialize};

use crate::animate::{RUN_SPEED, WALK_SPEED};

/// The character the keys walk: a `CharacterBody3D` this game moves
/// relative to the camera, and the gems it has picked up.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Player {
    /// Metres a second, walking: by default the speed the character's
    /// walk is drawn at.
    pub walk_speed: f32,
    /// Metres a second, running (the `run` action held): by default the
    /// speed its run is drawn at.
    pub run_speed: f32,
    /// Metres a second gained or lost each second towards the speed the
    /// keys ask for.
    pub acceleration: f32,
    /// Gems picked up so far. Saved with the rest, as platformer's
    /// `CoinCounter` is: a game library swapped mid-play (d109) writes the
    /// world out through the registry and reads it back, and stage 161
    /// replicates the component, so state left out of the file would be
    /// lost on both. A scene authored with none leaves it at zero.
    pub gems: u32,
    /// The velocity kept from tick to tick, metres a second: over the
    /// ground the speed the keys asked for (what the animation shows), and
    /// the fall the last `move_and_slide` left. Saved for the same reason
    /// as `gems`; a scene starts it at rest.
    pub velocity: Vec3,
}

impl Player {
    /// The registered name a scene file stores it under.
    pub const NAME: &'static str = "Player";

    /// The velocity it keeps over the ground, world `x` and `z`, metres a
    /// second: what its animation shows and its footsteps follow.
    pub fn ground_velocity(&self) -> Vec2 {
        Vec2::new(self.velocity.x, self.velocity.z)
    }
}

impl Default for Player {
    fn default() -> Self {
        Self {
            walk_speed: WALK_SPEED,
            run_speed: RUN_SPEED,
            acceleration: 14.0,
            gems: 0,
            velocity: Vec3::ZERO,
        }
    }
}

/// A gem to pick up: a sensor the player walks into, turning on the spot.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Gem {
    /// Radians a second it turns about the world's up.
    pub spin: f32,
}

impl Gem {
    /// The registered name a scene file stores it under.
    pub const NAME: &'static str = "Gem";
}

impl Default for Gem {
    fn default() -> Self {
        Self { spin: 1.5 }
    }
}

/// The TV's ball: a 2D sprite bouncing inside the court, drawn by the TV's
/// `Camera2D` into the render texture the screen in the yard shows.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TvBall {
    /// World units a second.
    pub velocity: Vec2,
    /// Where the court's middle is.
    pub centre: Vec2,
    /// Half the court: the ball bounces off its edges.
    pub half: Vec2,
}

impl TvBall {
    /// The registered name a scene file stores it under.
    pub const NAME: &'static str = "TvBall";
}

impl Default for TvBall {
    fn default() -> Self {
        Self {
            velocity: Vec2::new(3.0, 2.2),
            centre: Vec2::ZERO,
            half: Vec2::new(4.0, 2.25),
        }
    }
}

/// A TV paddle: follows the ball up and down at its own edge of the court.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TvPaddle {
    /// World units a second at most.
    pub speed: f32,
}

impl TvPaddle {
    /// The registered name a scene file stores it under.
    pub const NAME: &'static str = "TvPaddle";
}

impl Default for TvPaddle {
    fn default() -> Self {
        Self { speed: 2.5 }
    }
}

#[cfg(test)]
mod tests {
    use fanalor_ecs::World;
    use fanalor_scene::format::{from_scene_file, to_scene_file};
    use fanalor_scene::{ComponentRegistry, SceneId};

    use super::*;

    #[test]
    fn a_registry_round_trip_keeps_the_player_s_gems_and_velocity() {
        let mut registry = ComponentRegistry::with_defaults();
        registry.register::<Player>(Player::NAME);
        let mut world = World::new();
        let player = world.spawn();
        world.insert(player, SceneId::new());
        let mid_run = Player {
            gems: 3,
            velocity: Vec3::new(1.5, -0.25, -4.0),
            ..Player::default()
        };
        world.insert(player, mid_run);

        let file = to_scene_file(&world, &registry).expect("saves");
        let mut read = World::new();
        from_scene_file(&file, &registry, &mut read).expect("loads");
        let back: Vec<Player> = read.query::<Player>().map(|(_, p)| *p).collect();
        assert_eq!(back, vec![mid_run]);
    }

    #[test]
    fn a_player_written_without_its_state_starts_with_none() {
        let mut registry = ComponentRegistry::with_defaults();
        registry.register::<Player>(Player::NAME);
        let text = format!(
            r#"(version: {}, entities: [(id: "{}", components: {{"{}": (walk_speed: 3.0)}})])"#,
            fanalor_scene::format::VERSION,
            SceneId::new().0,
            Player::NAME,
        );
        let file = fanalor_scene::format::parse(&text).expect("parses");
        let mut world = World::new();
        from_scene_file(&file, &registry, &mut world).expect("loads");
        let (_, player) = world.query::<Player>().next().expect("a player");
        assert_eq!((player.gems, player.velocity), (0, Vec3::ZERO));
        assert_eq!(player.walk_speed, 3.0);
    }
}
