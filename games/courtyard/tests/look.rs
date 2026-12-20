//! Mouse look's cursor (`src/look.rs`) through the headless input: a click
//! holds and hides it, Escape lets it go and shows it, and a click while
//! it is held changes nothing.

use fanalor_core::{CursorGrab, KeyCode, MouseButton};

#[path = "support/session.rs"]
mod session;

#[test]
fn a_click_holds_the_cursor_and_escape_lets_it_go() {
    let mut session = session::open(session::app(), 640, 360);
    session.step(1, session::FRAME);
    assert_eq!(session.window().cursor_grab(), CursorGrab::None);
    assert!(session.window().cursor_visible());

    let click = |session: &mut fanalor_core::Headless| {
        session.input_mut().on_mouse_button(MouseButton::Left, true);
        session.step(1, session::FRAME);
        session
            .input_mut()
            .on_mouse_button(MouseButton::Left, false);
        session.step(1, session::FRAME);
    };
    click(&mut session);
    assert_eq!(session.window().cursor_grab(), CursorGrab::Locked);
    assert!(!session.window().cursor_visible(), "hidden while held");
    click(&mut session);
    assert_eq!(session.window().cursor_grab(), CursorGrab::Locked);

    session.input_mut().on_key(KeyCode::Escape, true, false);
    session.step(1, session::FRAME);
    session.input_mut().on_key(KeyCode::Escape, false, false);
    session.step(1, session::FRAME);
    assert_eq!(session.window().cursor_grab(), CursorGrab::None);
    assert!(session.window().cursor_visible(), "shown again");
}

/// The camera rig's turn, as yaw and pitch.
fn aim(session: &fanalor_core::Headless) -> (f32, f32) {
    let (_, rig) = session
        .world()
        .query::<fanalor_scene::CameraFollow3D>()
        .next()
        .expect("the camera's rig");
    (rig.yaw(), rig.pitch())
}

/// Pushes the mouse right and down for `frames` frames.
fn push_mouse(session: &mut fanalor_core::Headless, frames: u32) {
    for _ in 0..frames {
        session
            .input_mut()
            .on_mouse_motion(fanalor_render::glam::Vec2::new(12.0, 4.0));
        session.step(1, session::FRAME);
    }
}

/// A free cursor aims at what a click lands on — the TV, a button on the
/// door's panel — so the mouse turns the camera only while a click holds
/// the cursor (decision 159's rule, which the template keeps): moved free,
/// before the first click and after Escape, the camera stays where it
/// looks. Found playing the courtyard natively and in Chromium (stage 186):
/// the mouse swung the camera on its way to the panel.
#[test]
fn the_mouse_turns_the_camera_only_while_a_click_holds_the_cursor() {
    let mut session = session::open(session::app(), 640, 360);
    // The rig's first frames take its aim.
    session.step(10, session::FRAME);
    let start = aim(&session);
    push_mouse(&mut session, 20);
    let free = aim(&session);
    assert!(
        (free.0 - start.0).abs() < 1e-4 && (free.1 - start.1).abs() < 1e-4,
        "a free cursor turned the camera from {start:?} to {free:?}"
    );

    session.input_mut().on_mouse_button(MouseButton::Left, true);
    session.step(1, session::FRAME);
    session
        .input_mut()
        .on_mouse_button(MouseButton::Left, false);
    session.step(1, session::FRAME);
    assert_eq!(session.window().cursor_grab(), CursorGrab::Locked);
    let held = aim(&session);
    push_mouse(&mut session, 20);
    let turned = aim(&session);
    // Right and down, as the right stick pushed right and down turns it.
    assert!(
        turned.0 < held.0 - 0.1 && turned.1 < held.1,
        "a held cursor turned the camera from {held:?} to {turned:?}"
    );

    session.input_mut().on_key(KeyCode::Escape, true, false);
    session.step(1, session::FRAME);
    session.input_mut().on_key(KeyCode::Escape, false, false);
    session.step(1, session::FRAME);
    let let_go = aim(&session);
    push_mouse(&mut session, 20);
    let after = aim(&session);
    assert!(
        (after.0 - let_go.0).abs() < 1e-4 && (after.1 - let_go.1).abs() < 1e-4,
        "after Escape the camera turned from {let_go:?} to {after:?}"
    );
}

/// A rig's turn, as yaw and pitch.
fn aim_of(session: &fanalor_core::Headless, rig: fanalor_ecs::Entity) -> (f32, f32) {
    let rig = session
        .world()
        .get::<fanalor_scene::CameraFollow3D>(rig)
        .expect("a rig");
    (rig.yaw(), rig.pitch())
}

/// The mouse turns what the stick turns: a rig with look actions. A
/// second rig the scene points at a prop with none (a security camera, a
/// cut-scene's) keeps its aim while the held mouse turns the player's.
#[test]
fn the_mouse_turns_only_a_rig_that_looks() {
    let mut session = session::open(session::app(), 640, 360);
    let world = session.world_mut();
    let prop = session::named(world, courtyard::door::PANEL);
    let prop_id = *world
        .get::<fanalor_scene::SceneId>(prop)
        .expect("the panel is in the scene");
    let watcher = world.spawn();
    world.insert(
        watcher,
        fanalor_scene::Transform3D::from_translation(fanalor_render::glam::Vec3::new(
            0.0, 3.0, 6.0,
        )),
    );
    world.insert(
        watcher,
        fanalor_scene::CameraFollow3D {
            target: Some(prop_id),
            look: None,
            ..fanalor_scene::CameraFollow3D::default()
        },
    );
    let camera = session::named(session.world(), "Camera");
    session.step(10, session::FRAME);
    session.input_mut().on_mouse_button(MouseButton::Left, true);
    session.step(1, session::FRAME);
    session
        .input_mut()
        .on_mouse_button(MouseButton::Left, false);
    session.step(1, session::FRAME);
    assert_eq!(session.window().cursor_grab(), CursorGrab::Locked);

    let (player_before, watcher_before) = (aim_of(&session, camera), aim_of(&session, watcher));
    push_mouse(&mut session, 20);
    let (player_after, watcher_after) = (aim_of(&session, camera), aim_of(&session, watcher));
    assert!(
        player_after.0 < player_before.0 - 0.1,
        "the player's rig turned from {player_before:?} to {player_after:?}"
    );
    assert!(
        (watcher_after.0 - watcher_before.0).abs() < 1e-4
            && (watcher_after.1 - watcher_before.1).abs() < 1e-4,
        "a rig with no look actions turned from {watcher_before:?} to {watcher_after:?}"
    );
}
