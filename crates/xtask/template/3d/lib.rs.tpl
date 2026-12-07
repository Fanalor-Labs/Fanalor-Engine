//! {{title}}: the game the editor loads and plays, and the binary ships.
//!
//! A game is one value: its components named in `register`, its turns in
//! `update` (input edges, once a frame) and `fixed_update` (motion, once a
//! physics step). It acts on the scene it is given — `scenes/main.ron`,
//! edited in the editor — by asking the world for its components.
//!
//! The scene is 3D: a character the move actions walk where the camera
//! looks, a camera on its shoulder (`CameraFollow3D`) turned by the look
//! actions — the right stick, or the mouse once a click has held the
//! cursor — and crates the character pushes.

#![warn(missing_docs)]

use fanalor_core::physics3d::move_and_slide;
use fanalor_core::{CursorGrab, Game, MouseButton, Tick};
use fanalor_ecs::{Entity, World};
use fanalor_render::glam::{Quat, Vec2, Vec3};
use fanalor_scene::hierarchy::children_of;
use fanalor_scene::{
    CameraFollow3D, CharacterBody3D, ComponentRegistry, MeshInstance3D, SceneId, Transform3D,
};
use serde::{Deserialize, Serialize};

/// The first scene, under the game's asset root.
pub const FIRST_SCENE: &str = "scenes/main.ron";

/// What the move actions walk, at `speed` metres a second, where the
/// camera following it looks. It walks as a `CharacterBody3D` with a
/// convex `Collider3D` beside it.
///
/// State that must live through the editor reloading this code — a score,
/// a health bar — belongs on a component like this one: a scene keeps it,
/// and a reload carries the scene across.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Player {
    /// Metres a second.
    pub speed: f32,
    /// How fast it moves now, falling included: what the last step left.
    /// Never saved.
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
            speed: 4.0,
            velocity: Vec3::ZERO,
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
            if tick.world.get::<CharacterBody3D>(entity).is_none() {
                log::warn!("{entity:?} is a Player with no CharacterBody3D: it cannot walk");
            }
        }
    }

    fn update(&mut self, tick: &mut Tick<'_>) {
        // A click hands the mouse to the look; pausing gives it back.
        if tick.input.was_mouse_button_pressed(MouseButton::Left) {
            tick.window.set_cursor_grab(CursorGrab::Locked);
            tick.window.set_cursor_visible(false);
        }
        if tick.input.action("pause").pressed() {
            tick.window.set_cursor_grab(CursorGrab::None);
            tick.window.set_cursor_visible(true);
        }
        // The capsule never turns: the model under it faces where the
        // camera looks, once a frame, as the camera turns.
        let players: Vec<Entity> = tick.world.query::<Player>().map(|(e, _)| e).collect();
        for player in players {
            let Some(yaw) = rig_following(tick.world, player).map(CameraFollow3D::yaw) else {
                continue;
            };
            for child in children_of(tick.world, player) {
                if tick.world.get::<MeshInstance3D>(child).is_none() {
                    continue;
                }
                if let Some(transform) = tick.world.get_mut::<Transform3D>(child) {
                    transform.rotation = Quat::from_rotation_y(yaw);
                }
            }
        }
    }

    fn fixed_update(&mut self, tick: &mut Tick<'_>) {
        // From `assets/default.input.ron`: rebinding is an edit to that file.
        let stick = Vec2::new(
            tick.input.action_axis("move_left", "move_right"),
            tick.input.action_axis("move_down", "move_up"),
        )
        .clamp_length_max(1.0);
        let players: Vec<(Entity, Player)> =
            tick.world.query::<Player>().map(|(e, p)| (e, *p)).collect();
        for (entity, player) in players {
            // Forward is where the camera looks, levelled; with no camera
            // following it, down -z.
            let (forward, right) = rig_following(tick.world, entity)
                .map_or((Vec3::NEG_Z, Vec3::X), CameraFollow3D::flat_basis);
            let walk = (forward * stick.y + right * stick.x) * player.speed;
            let mut velocity = Vec3::new(walk.x, player.velocity.y, walk.z);
            velocity += tick.gravity_3d * tick.delta;
            if let Some(slide) =
                move_and_slide(tick.world, tick.physics_3d, entity, velocity, tick.delta)
            {
                velocity = slide.velocity;
            }
            if let Some(player) = tick.world.get_mut::<Player>(entity) {
                player.velocity = velocity;
            }
        }
    }
}

/// The camera rig following `player`, if one does.
fn rig_following(world: &World, player: Entity) -> Option<&CameraFollow3D> {
    let id = *world.get::<SceneId>(player)?;
    world
        .query::<CameraFollow3D>()
        .map(|(_, rig)| rig)
        .find(|rig| rig.target == Some(id))
}

fanalor_core::export_game!({{type}});
