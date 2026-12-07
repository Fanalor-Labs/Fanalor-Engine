//! Courtyard: a third-person walk around a walled yard — push the crates,
//! open the door on its hinge, pick up the gems, meet Mira by the fountain,
//! and watch the TV play itself. Fanalor's 3D sample.
//!
//! One game value, its tick split as arena's is so stage 161's server can
//! run it: the fixed tick moves the player ([`walk`], from a [`Steer`] read
//! off the keys against the camera) and takes the gems it touches; the
//! frame turns the gems, plays the TV's 2D mini-game, shows the player
//! (`animate.rs`: its model turned, its animator's blend tree told its
//! speed) and writes the HUD. Everything else is the engine's, set up in
//! the scene: the `CharacterBody3D` that pushes crates, the hinged door
//! (`Joint3D`), the `CameraFollow3D` the mouse turns (with an
//! `AudioListener` on it), the minimap camera drawing into a render texture
//! the HUD shows, Mira's `Sprite3D` billboard and her `UiFollow` name tag,
//! the TV's `Camera2D` drawing into the texture its screen shows, the sun's
//! shadows and the sky.
//!
//! `cargo run -p courtyard` plays it; a click holds the cursor for mouse
//! look, Escape lets it go.

#![warn(missing_docs)]

pub mod animate;
mod components;
pub mod footsteps;
pub mod gems;
pub mod hud;
mod look;
mod steer;
pub mod tv;
mod walk;

pub use components::{Gem, Player, TvBall, TvPaddle};
pub use steer::Steer;
pub use walk::walk;

use fanalor_core::{Game, Tick};
use fanalor_ecs::{Entity, World};
use fanalor_render::glam::Vec2;
use fanalor_scene::{CharacterBody3D, ComponentRegistry};

use footsteps::Footsteps;

/// The first scene, under the game's asset root.
pub const FIRST_SCENE: &str = "scenes/main.ron";

/// The game. Made afresh for every play in the editor.
#[derive(Debug, Default)]
pub struct Courtyard {
    footsteps: Footsteps,
}

/// The player the keys walk: the first entity carrying [`Player`].
pub fn player(world: &World) -> Option<Entity> {
    world.query::<Player>().map(|(entity, _)| entity).next()
}

impl Game for Courtyard {
    fn register(&self, registry: &mut ComponentRegistry) {
        registry.register::<Player>(Player::NAME).with_template();
        registry.register::<Gem>(Gem::NAME).with_template();
        registry.register::<TvBall>(TvBall::NAME).with_template();
        registry
            .register::<TvPaddle>(TvPaddle::NAME)
            .with_template();
    }

    fn update(&mut self, tick: &mut Tick<'_>) {
        look::grab_cursor(tick);
        gems::spin(tick.world, tick.delta);
        tv::play(tick.world, tick.delta);
        if let Some(me) = player(tick.world) {
            let velocity = tick
                .world
                .get::<Player>(me)
                .map_or(Vec2::ZERO, |p| Vec2::new(p.velocity.x, p.velocity.z));
            animate::show(tick.world, me, velocity, tick.delta);
        }
        hud::draw(tick.world);
    }

    fn fixed_update(&mut self, tick: &mut Tick<'_>) {
        let Some(me) = player(tick.world) else {
            return;
        };
        let steer = Steer::read(tick.input, tick.world);
        let speed = walk(
            tick.world,
            tick.physics_3d,
            me,
            steer,
            tick.gravity_3d,
            tick.delta,
        );
        gems::collect(tick.world, tick.events_3d);
        let on_floor = tick
            .world
            .get::<CharacterBody3D>(me)
            .is_some_and(|body| body.is_on_floor());
        if self
            .footsteps
            .advance(speed.unwrap_or(0.0), on_floor, tick.delta)
        {
            if let Some(feet) = footsteps::feet_of(tick.world, me) {
                footsteps::play_footstep(tick, feet);
            }
        }
    }
}

fanalor_core::export_game!(Courtyard::default());
