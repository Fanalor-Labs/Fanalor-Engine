//! {{title}}: the game the editor loads and plays, and the binary ships.
//!
//! A game is one value: its components named in `register`, its turns in
//! `update` (input edges, once a frame) and `fixed_update` (motion, once a
//! physics step). It acts on the scene it is given — `scenes/main.ron`,
//! edited in the editor — by asking the world for its components.
//!
//! The scene is 3D: a character the move actions walk where the camera
//! looks and the jump action lifts off the floor, a camera on its shoulder
//! (`CameraFollow3D`) turned by the right stick at any time and by the
//! mouse while a click holds the cursor, and crates the character pushes.
//! On a touch screen a thumb slid in the bottom-left walks, a finger
//! dragged on the right half looks, and a button inside it jumps
//! (`assets/default.input.ron`).

#![warn(missing_docs)]

mod start;

use fanalor_core::physics3d::move_and_slide;
use fanalor_core::{CursorGrab, Game, MouseButton, Tick};
use fanalor_ecs::{Entity, World};
use fanalor_render::glam::{Quat, Vec2, Vec3};
use fanalor_scene::camera_rig::Follow3DState;
use fanalor_scene::hierarchy::children_of;
use fanalor_scene::{
    CameraFollow3D, CharacterBody3D, ComponentRegistry, MeshInstance3D, SceneId, Transform3D,
};
use serde::{Deserialize, Serialize};

pub use start::start;

/// The first scene, under the game's asset root.
pub const FIRST_SCENE: &str = "scenes/main.ron";

/// What the move actions walk, at `speed` metres a second, where the
/// camera following it looks, and the jump action lifts off the floor. It
/// walks as a `CharacterBody3D` with a convex `Collider3D` beside it.
///
/// State that must live through the editor reloading this code — a score,
/// a health bar — belongs on a component like this one: a scene keeps it,
/// and a reload carries the scene across.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Player {
    /// Metres a second.
    pub speed: f32,
    /// Metres a second upward a jump starts with: under Earth's gravity,
    /// 4.5 rises about a metre.
    pub jump_speed: f32,
    /// How fast it moves now, falling included: what the last step that
    /// moved it left. Never saved.
    #[serde(skip)]
    pub velocity: Vec3,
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
            speed: 4.0,
            jump_speed: 4.5,
            velocity: Vec3::ZERO,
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
        // A press is an edge, seen in one frame: kept for the next physics
        // step, which a frame drawn faster than the steps may not have.
        if tick.input.action("jump").pressed() {
            for (_, player) in tick.world.query_mut::<Player>() {
                player.jump = true;
            }
        }
        // The right stick turns the camera by itself: its `CameraFollow3D`
        // names the look actions. The mouse turns it here, and only while
        // the cursor is held — held now, and not let go this frame. The
        // mouse's motion reaches the input either way, and a free cursor is
        // pointing at something, not looking.
        let window = &tick.window;
        let held = window.cursor_grab() != CursorGrab::None
            && window.cursor_grab_wanted() != CursorGrab::None;
        let mouse = if held {
            Vec2::new(
                tick.input.action_axis("mouse_look_right", "mouse_look_left"),
                tick.input.action_axis("mouse_look_down", "mouse_look_up"),
            )
        } else {
            Vec2::ZERO
        };
        let players: Vec<Entity> = tick.world.query::<Player>().map(|(e, _)| e).collect();
        for player in players {
            let Some(rig) = rig_following(tick.world, player) else {
                continue;
            };
            if let Some(follow) = tick.world.get_mut::<CameraFollow3D>(rig) {
                turn_by_mouse(follow, mouse, tick.delta);
            }
            // The capsule never turns: the model under it faces where the
            // camera looks, once a frame, as the camera turns.
            let Some(yaw) = tick.world.get::<CameraFollow3D>(rig).map(CameraFollow3D::yaw) else {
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
                .and_then(|rig| tick.world.get::<CameraFollow3D>(rig))
                .map_or((Vec3::NEG_Z, Vec3::X), CameraFollow3D::flat_basis);
            let walk = (forward * stick.y + right * stick.x) * player.speed;
            let mut velocity = Vec3::new(walk.x, player.velocity.y, walk.z);
            velocity += tick.gravity_3d * tick.delta;
            // A jump only off the floor the last step ended on: none in the
            // air, so never a second one.
            let on_floor = tick
                .world
                .get::<CharacterBody3D>(entity)
                .is_some_and(CharacterBody3D::is_on_floor);
            if player.jump && on_floor {
                velocity.y = player.jump_speed;
            }
            let slide = move_and_slide(tick.world, tick.physics_3d, entity, velocity, tick.delta);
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

/// Turns `rig` by the mouse look's `rate` (left and up above zero) for
/// `delta` seconds, at its own look speed — what the inspector tunes for
/// the stick tunes the mouse too. Not before the rig's first frame, which
/// takes its aim from where the camera was put in the editor: turned
/// before it, it would start from looking down -z instead.
fn turn_by_mouse(rig: &mut CameraFollow3D, rate: Vec2, delta: f32) {
    let aimed = rig.state != Follow3DState::default();
    if !aimed || rate == Vec2::ZERO || !rig.look_speed.is_finite() {
        return;
    }
    let turn = rate * rig.look_speed * delta;
    rig.turn(turn.x, turn.y);
}

/// The camera rig following `player`, if one does: the camera whose
/// `CameraFollow3D` targets it, not the first camera in the world.
fn rig_following(world: &World, player: Entity) -> Option<Entity> {
    let id = *world.get::<SceneId>(player)?;
    world
        .query::<CameraFollow3D>()
        .find(|(_, rig)| rig.target == Some(id))
        .map(|(rig, _)| rig)
}

fanalor_core::export_game!({{type}});
