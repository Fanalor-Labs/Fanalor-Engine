//! The cursor: held by a click so the mouse turns the camera, let go by
//! Escape. The window losing the focus lets it go too, and the engine
//! holds it again when it comes back (stage 151). The mouse turns the
//! camera only while the cursor is held: a free cursor aims at what a
//! click lands on, the TV or the door's panel (decision 159's rule, as
//! the 3D template keeps it; stage 186).

use fanalor_core::{CursorGrab, KeyCode, MouseButton, Tick};
use fanalor_ecs::{Entity, World};
use fanalor_render::glam::Vec2;
use fanalor_scene::camera_rig::{Follow3DState, LookActions};
use fanalor_scene::CameraFollow3D;

/// Holds the cursor on a click and lets it go on Escape. A press the UI
/// took — on a control of the HUD or of a panel in the yard, or one that
/// closed a list or ended typing — holds nothing: the cursor stays where
/// the next click is aimed.
pub fn grab_cursor(tick: &mut Tick<'_>) {
    if tick.input.was_mouse_button_pressed(MouseButton::Left)
        && !tick.ui.took_press()
        && tick.window.cursor_grab() == CursorGrab::None
    {
        tick.window.set_cursor_grab(CursorGrab::Locked);
        tick.window.set_cursor_visible(false);
    }
    if tick.input.was_key_pressed(KeyCode::Escape) {
        tick.window.set_cursor_grab(CursorGrab::None);
        tick.window.set_cursor_visible(true);
    }
}

/// Turns every camera rig by the mouse's look actions, and only while the
/// cursor is held — held now, and not let go this frame. The right stick
/// and a finger turn the rig by themselves (it names `look_*`); the
/// mouse's motion has actions of its own (`mouse_look_*`), which no rig
/// names, so a free cursor's motion turns nothing.
pub fn turn_by_mouse(tick: &mut Tick<'_>) {
    let window = &tick.window;
    let held =
        window.cursor_grab() != CursorGrab::None && window.cursor_grab_wanted() != CursorGrab::None;
    if !held {
        return;
    }
    let rate = Vec2::new(
        tick.input
            .action_axis("mouse_look_right", "mouse_look_left"),
        tick.input.action_axis("mouse_look_down", "mouse_look_up"),
    );
    turn_rigs(tick.world, rate, tick.delta);
}

/// Holds every camera rig where it looks: takes its look actions, by which
/// the right stick and a finger turn it, and answers them for [`let_go`].
pub fn hold(world: &mut World) -> Vec<(Entity, LookActions)> {
    world
        .query_mut::<CameraFollow3D>()
        .filter_map(|(camera, rig)| Some((camera, rig.look.take()?)))
        .collect()
}

/// Gives each camera back the actions [`hold`] took.
pub fn let_go(world: &mut World, held: Vec<(Entity, LookActions)>) {
    for (camera, actions) in held {
        if let Some(rig) = world.get_mut::<CameraFollow3D>(camera) {
            rig.look = Some(actions);
        }
    }
}

/// [`let_go`] with what was taken lost: the scene's own, on every rig that
/// has none.
pub fn let_go_lost(world: &mut World) {
    for (_, rig) in world.query_mut::<CameraFollow3D>() {
        rig.look.get_or_insert_with(|| LookActions {
            left: "look_left".to_owned(),
            right: "look_right".to_owned(),
            down: "look_down".to_owned(),
            up: "look_up".to_owned(),
        });
    }
}

/// Turns each `CameraFollow3D` with look actions — what the stick and a
/// finger turn; not a rig the scene aims at a prop with none — by the
/// mouse look's `rate` (left and up above zero) for `delta` seconds, at
/// the rig's own look speed: what the inspector tunes for the stick tunes
/// the mouse too. Not a rig before its first frame, which takes its aim
/// from where the camera was put: turned before it, it would start from
/// looking down -z.
fn turn_rigs(world: &mut World, rate: Vec2, delta: f32) {
    if rate == Vec2::ZERO || !delta.is_finite() {
        return;
    }
    for (_, rig) in world.query_mut::<CameraFollow3D>() {
        let aimed = rig.state != Follow3DState::default();
        if rig.look.is_some() && aimed && rig.look_speed.is_finite() {
            let turn = rate * rig.look_speed * delta;
            rig.turn(turn.x, turn.y);
        }
    }
}
