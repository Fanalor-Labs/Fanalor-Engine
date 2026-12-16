//! Mouse look: the 3D shapes scene seen through a camera turned by the
//! mouse's raw motion or the right stick, one set of look actions for both.
//! A click locks and hides the cursor, Escape lets it go; the window losing
//! the focus lets it go too, and coming back holds it again. In a browser
//! the click is the gesture pointer lock needs, and the page's own Escape
//! lets go behind the game's back — the game reads it back, and the next
//! click locks again. Each change of the cursor is logged.
//!
//! Run it with `cargo run -p fanalor-core --example mouse_look`, or for the
//! web with `cargo xtask dist --web --manifest mouse_look.build.ron`
//! (what `crates/fanalor-player/web/test/pointerlock.mjs` drives).

use fanalor_assets::AssetPath;
use fanalor_core::{
    ActionMap, App, Binding, CursorGrab, Direction, KeyCode, MouseAxis, MouseButton, PadAxis,
    WindowConfig,
};
use fanalor_render::glam::{EulerRot, Quat};
use fanalor_scene::{Camera3D, Transform3D};

/// Radians a second a stick pushed fully turns the camera — and the mouse
/// at the rate its binding's scale makes one stick.
const TURN_SPEED: f32 = 2.5;
/// Stick travel per mouse count per second: 400 counts a second turns at
/// full speed.
const SENSITIVITY: f32 = 0.0025;
/// How far the camera looks up or down, in radians: short of straight.
const PITCH_LIMIT: f32 = 1.45;

fn main() {
    fanalor_core::logging::init(false);
    fanalor_core::when_assets_ready(start);
}

/// Each look direction on the mouse and on the right stick.
fn look_actions() -> ActionMap {
    let mut map = ActionMap::new();
    let looks = [
        (
            "look_right",
            MouseAxis::X,
            PadAxis::RightStickX,
            Direction::Positive,
        ),
        (
            "look_left",
            MouseAxis::X,
            PadAxis::RightStickX,
            Direction::Negative,
        ),
        (
            "look_up",
            MouseAxis::Y,
            PadAxis::RightStickY,
            Direction::Positive,
        ),
        (
            "look_down",
            MouseAxis::Y,
            PadAxis::RightStickY,
            Direction::Negative,
        ),
    ];
    for (action, mouse, stick, direction) in looks {
        map.bind(
            action,
            Binding::MouseMotion {
                axis: mouse,
                direction,
                scale: SENSITIVITY,
            },
        );
        map.bind(action, Binding::PadAxis(stick, direction));
    }
    map
}

fn start() -> Result<(), String> {
    let scene = AssetPath::new("scenes/shapes3d.ron").map_err(|e| e.to_string())?;
    // Yaw and pitch, read from the camera as the scene places it.
    let mut turn: Option<(f32, f32)> = None;
    let mut shown = CursorGrab::None;
    let mut app = App::new(WindowConfig::new("Fanalor — mouse look"))
        .with_actions(look_actions())
        .with_update(move |tick| {
            if tick.input.was_mouse_button_pressed(MouseButton::Left) {
                tick.window.set_cursor_grab(CursorGrab::Locked);
                tick.window.set_cursor_visible(false);
            }
            if tick.input.was_key_pressed(KeyCode::Escape) {
                tick.window.set_cursor_grab(CursorGrab::None);
                tick.window.set_cursor_visible(true);
            }
            let now = tick.window.cursor_grab();
            if now != shown {
                log::info!(
                    "cursor grab: {now:?} (asked for {:?})",
                    tick.window.cursor_grab_wanted()
                );
                shown = now;
            }

            let Some((camera, _)) = tick.world.query::<Camera3D>().next() else {
                return;
            };
            let Some(transform) = tick.world.get_mut::<Transform3D>(camera) else {
                return;
            };
            let (yaw, pitch) = turn.get_or_insert_with(|| {
                let (yaw, pitch, _) = transform.rotation.to_euler(EulerRot::YXZ);
                (yaw, pitch)
            });
            // One line for the mouse and the stick: both are rates.
            *yaw -= tick.input.action_axis("look_left", "look_right") * TURN_SPEED * tick.delta;
            *pitch += tick.input.action_axis("look_down", "look_up") * TURN_SPEED * tick.delta;
            *pitch = pitch.clamp(-PITCH_LIMIT, PITCH_LIMIT);
            transform.rotation = Quat::from_euler(EulerRot::YXZ, *yaw, *pitch, 0.0);
        });
    app.load_scene(&scene);
    app.with_simulation().run();
    Ok(())
}
