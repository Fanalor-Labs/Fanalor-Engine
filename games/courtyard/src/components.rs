//! What a courtyard is made of besides the engine's own components: the
//! player, the gems it collects, and the TV's 2D mini-game.
//!
//! [`Player`] is replicated whole: [`walk`](crate::walk) reads every field
//! of it, so a client's prediction moves its player exactly as the server
//! does and a correction carries all the state a replay starts from.

use fanalor_render::glam::{Vec2, Vec3};
use serde::{Deserialize, Serialize};

use crate::animate::{RUN_SPEED, WALK_SPEED};

/// A player's character: a `CharacterBody3D` this game moves relative to
/// its camera, the gems it has picked up, and the state of its tag.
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
    /// Seconds left of a stun: tagged by another player, it stands still
    /// until this runs out ([`STUN_SECONDS`](crate::STUN_SECONDS)).
    pub stunned: f32,
    /// Seconds until it may tag again ([`TAG_COOLDOWN`](crate::TAG_COOLDOWN)).
    /// Counted down by `walk`, on the server and in the client's
    /// prediction alike, so the client knows when the server will take
    /// its next tag.
    pub reload: f32,
    /// Whether its last move ended on a floor, as its `CharacterBody3D`
    /// says: kept here, replicated, because a client holds the bodies of
    /// the players it does not predict and their contact is not sent. Off
    /// the floor its animation stands ([`shown_velocity`](Self::shown_velocity)),
    /// so its clips' footfalls fall silent in a fall.
    pub grounded: bool,
}

impl Player {
    /// The registered name a scene file stores it under.
    pub const NAME: &'static str = "Player";

    /// The velocity it keeps over the ground, world `x` and `z`, metres a
    /// second.
    pub fn ground_velocity(&self) -> Vec2 {
        Vec2::new(self.velocity.x, self.velocity.z)
    }

    /// What its animation shows, and so what its footsteps follow: its
    /// [`ground_velocity`](Self::ground_velocity) on a floor, and none off
    /// one — a walk cycle in the air would step on nothing. The animator
    /// has no airborne state; standing is the one it has.
    pub fn shown_velocity(&self) -> Vec2 {
        if self.grounded {
            self.ground_velocity()
        } else {
            Vec2::ZERO
        }
    }

    /// Whether a tag it fires now is taken: reloaded, and not stunned.
    pub fn can_tag(&self) -> bool {
        self.reload <= 0.0 && self.stunned <= 0.0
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
            stunned: 0.0,
            reload: 0.0,
            grounded: true,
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
    fn a_registry_round_trip_keeps_the_player_s_whole_state() {
        let mut registry = ComponentRegistry::with_defaults();
        registry.register::<Player>(Player::NAME);
        let mut world = World::new();
        let player = world.spawn();
        world.insert(player, SceneId::new());
        let mid_run = Player {
            gems: 3,
            velocity: Vec3::new(1.5, -0.25, -4.0),
            stunned: 0.4,
            reload: 0.75,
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
        assert_eq!((player.stunned, player.reload), (0.0, 0.0));
        assert!(player.can_tag());
        assert_eq!(player.walk_speed, 3.0);
    }
}
