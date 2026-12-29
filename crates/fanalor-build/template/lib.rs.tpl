//! {{title}}: the game the editor loads and plays, and the binary ships.
//!
//! A game is one value: its components named in `register`, its turns in
//! `update` (input edges, once a frame) and `fixed_update` (motion, once a
//! physics step). It acts on the scene it is given — `scenes/main.ron`,
//! edited in the editor — by asking the world for its components.
//!
//! The scene is seen from the side: a character the move actions walk
//! left and right on a floor, falling by the world's gravity and jumping
//! off the floor — Godot's `CharacterBody2D` platformer. On a touch screen
//! a thumb slid in the bottom-left walks and a finger in the bottom-right
//! jumps (`assets/default.input.ron`).

#![warn(missing_docs)]

mod start;

use fanalor_core::{move_and_slide, Game, Tick};
use fanalor_ecs::Entity;
use fanalor_render::glam::Vec2;
use fanalor_scene::{CharacterBody2D, ComponentRegistry};
use serde::{Deserialize, Serialize};

pub use start::start;

/// The first scene, under the game's asset root.
pub const FIRST_SCENE: &str = "scenes/main.ron";

/// What the move actions walk, at `speed` world units a second, and the
/// jump action lifts off the floor. It moves as a `CharacterBody2D` with a
/// `Collider2D` beside it.
///
/// State that must live through the editor reloading this code — a score,
/// a health bar — belongs on a component like this one: a scene keeps it,
/// and a reload carries the scene across.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Player {
    /// World units a second, walking.
    pub speed: f32,
    /// World units a second upward a jump starts with: under the default
    /// gravity, at 60 steps a second, 6 rises 1.885 units.
    pub jump_speed: f32,
    /// How fast it moves now, falling included: what the last step that
    /// moved it left. Never saved.
    #[serde(skip)]
    pub velocity: Vec2,
    /// Jump was pressed since the last physics step, which jumps if the
    /// player stood on the floor and forgets the press if not. Never saved.
    #[serde(skip)]
    pub jump: bool,
}

impl Player {
    /// The registered name a scene file stores it under.
    pub const NAME: &'static str = "Player";
}

impl Default for Player {
    fn default() -> Self {
        Self {
            speed: 3.0,
            jump_speed: 6.0,
            velocity: Vec2::ZERO,
            jump: false,
        }
    }
}

/// The game. Made afresh for every play in the editor.
#[derive(Debug, Default)]
pub struct {{type}};

impl Game for {{type}} {
    fn register(&self, registry: &mut ComponentRegistry) {
        registry.register::<Player>(Player::NAME).with_template();
    }

    fn start(&mut self, tick: &mut Tick<'_>) {
        for (entity, _) in tick.world.query::<Player>() {
            if tick.world.get::<CharacterBody2D>(entity).is_none() {
                log::warn!("{entity:?} is a Player with no CharacterBody2D: it cannot walk");
            }
        }
    }

    fn update(&mut self, tick: &mut Tick<'_>) {
        // A press is an edge, seen in one frame: kept for the next physics
        // step, which a frame drawn faster than the steps may not have.
        if tick.input.action("jump").pressed() {
            for (_, player) in tick.world.query_mut::<Player>() {
                player.jump = true;
            }
        }
    }

    fn fixed_update(&mut self, tick: &mut Tick<'_>) {
        // From `assets/default.input.ron`: rebinding is an edit to that file.
        let walk = tick
            .input
            .action_axis("move_left", "move_right")
            .clamp(-1.0, 1.0);
        let players: Vec<(Entity, Player)> =
            tick.world.query::<Player>().map(|(e, p)| (e, *p)).collect();
        for (entity, player) in players {
            // Walking sets the speed across; gravity adds to the speed up
            // and down, which a floor or a ceiling stops.
            let mut velocity = Vec2::new(walk * player.speed, player.velocity.y);
            velocity += tick.gravity * tick.delta;
            // A jump only off the floor the last step ended on: none in the
            // air, so never a second one.
            let on_floor = tick
                .world
                .get::<CharacterBody2D>(entity)
                .is_some_and(CharacterBody2D::is_on_floor);
            if player.jump && on_floor {
                velocity.y = player.jump_speed;
            }
            let slide = move_and_slide(tick.world, entity, velocity, tick.delta);
            if let Some(player) = tick.world.get_mut::<Player>(entity) {
                player.jump = false;
                // Kept only from a move that happened: a character that
                // cannot move (no body, no collider) keeps the velocity it
                // had, rather than falling faster every step without going
                // anywhere.
                if let Some(slide) = slide {
                    player.velocity = slide.velocity;
                }
            }
        }
    }
}

fanalor_core::export_game!({{type}});
