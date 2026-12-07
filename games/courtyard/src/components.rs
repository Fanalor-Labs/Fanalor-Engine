//! What a courtyard is made of besides the engine's own components: the
//! player, the gems it collects, and the TV's 2D mini-game.

use fanalor_render::glam::{Vec2, Vec3};
use serde::{Deserialize, Serialize};

/// The character the keys walk: a `CharacterBody3D` this game moves
/// relative to the camera, and the gems it has picked up.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Player {
    /// Metres a second, walking.
    pub walk_speed: f32,
    /// Metres a second, running (the `run` action held).
    pub run_speed: f32,
    /// Metres a second gained or lost each second towards the speed the
    /// keys ask for.
    pub acceleration: f32,
    /// Gems picked up this run. Never saved: a run starts with none.
    #[serde(skip)]
    pub gems: u32,
    /// The velocity kept from tick to tick, metres a second: over the
    /// ground the speed the keys asked for (what the animation shows), and
    /// the fall the last `move_and_slide` left. Never saved.
    #[serde(skip)]
    pub velocity: Vec3,
}

impl Player {
    /// The registered name a scene file stores it under.
    pub const NAME: &'static str = "Player";
}

impl Default for Player {
    fn default() -> Self {
        Self {
            walk_speed: 2.0,
            run_speed: 5.0,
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
