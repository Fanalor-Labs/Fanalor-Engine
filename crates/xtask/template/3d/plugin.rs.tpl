//! The game loaded as the editor loads it — from its library, checked by
//! its stamp — and its first scene played headless: the camera turned by
//! the right stick, then a key held, and the character walking where the
//! camera looks; the mouse turning the camera only while a click holds the
//! cursor.

use std::path::Path;

use fanalor_assets::AssetPath;
use fanalor_core::game::built::open_built;
use fanalor_core::game::library::GameLibrary;
use fanalor_core::{App, CursorGrab, Headless, MouseButton, WindowConfig};
use fanalor_ecs::Entity;
use fanalor_render::glam::{Vec2, Vec3};
use fanalor_scene::{AudioListener, Name, Transform3D};
use {{crate}}::FIRST_SCENE;

const FRAME: f32 = 1.0 / 60.0;

/// The library cargo built for this run, opened as the editor opens it:
/// of the copies cargo has left (one per feature set it built the game
/// with), the newest this build's stamp accepts.
fn built_library() -> GameLibrary {
    open_built(Path::new(env!("CARGO_BIN_EXE_{{package}}")), "{{package}}")
        .unwrap_or_else(|e| panic!("{e}"))
}

/// The first scene, played as the binary and the editor play it: with
/// `App::new`'s gravity.
fn played() -> Headless {
    let library = built_library();
    let app = App::new(WindowConfig::default()).with_game(library.new_game());
    let scene = AssetPath::new(FIRST_SCENE).expect("a path");
    Headless::open(app, &scene).expect("the first scene loads")
}

fn named(session: &Headless, name: &str) -> Entity {
    session
        .world()
        .query::<Name>()
        .find(|(_, named)| named.as_str() == name)
        .map(|(entity, _)| entity)
        .unwrap_or_else(|| panic!("the scene has a {name}"))
}

fn place(session: &Headless, entity: Entity) -> Transform3D {
    *session.world().get::<Transform3D>(entity).expect("placed")
}

/// `v` along the ground: its y dropped, normalised.
fn level(v: Vec3) -> Vec3 {
    Vec3::new(v.x, 0.0, v.z).normalize_or_zero()
}

/// Where `camera` looks, along the ground.
fn looks(session: &Headless, camera: Entity) -> Vec3 {
    level(place(session, camera).rotation * Vec3::NEG_Z)
}

/// How far `frames` frames of the mouse moving right turn `camera`, in
/// degrees.
fn turned_by_mouse(session: &mut Headless, camera: Entity, frames: u32) -> f32 {
    let from = looks(session, camera);
    for _ in 0..frames {
        session.input_mut().on_mouse_motion(Vec2::new(5.0, 0.0));
        session.step(1, FRAME);
    }
    looks(session, camera).angle_between(from).to_degrees()
}

/// How far `frames` frames of the right stick held right turn `camera`,
/// in degrees.
fn turned_by_stick(session: &mut Headless, camera: Entity, frames: u32) -> f32 {
    let from = looks(session, camera);
    assert!(
        session.press("look_right"),
        "the input map binds look_right"
    );
    session.step(frames, FRAME);
    assert!(session.release("look_right"));
    session.step(5, FRAME);
    looks(session, camera).angle_between(from).to_degrees()
}

/// Presses then lets go of the left mouse button, a frame each.
fn click(session: &mut Headless) {
    session.input_mut().on_mouse_button(MouseButton::Left, true);
    session.step(1, FRAME);
    session.input_mut().on_mouse_button(MouseButton::Left, false);
    session.step(1, FRAME);
}

#[test]
fn the_editor_can_load_and_play_the_game() {
    let mut session = played();
    let (player, camera) = (named(&session, "Player"), named(&session, "Camera"));
    let ears = session.world().get::<AudioListener>(camera);
    assert!(
        ears.is_some_and(|ears| ears.active),
        "3D sound is heard at the camera"
    );
    session.step(30, FRAME);

    // A sixth of a second of the right stick turns the camera right.
    let turned = turned_by_stick(&mut session, camera, 10);
    let forward = looks(&session, camera);
    assert!(turned > 10.0, "the camera turned {turned:.1}°, to {forward}");

    // A second of W walks the character where the camera looks.
    let from = place(&session, player).translation;
    assert!(session.press("move_up"), "the input map binds move_up");
    session.step(60, FRAME);
    let walked = (place(&session, player).translation - from).with_y(0.0);
    assert!(walked.length() > 2.0, "the character walked {walked}");
    let off = walked.angle_between(forward).to_degrees();
    assert!(off < 2.0, "it walked {off:.2}° off where the camera looks");
}

#[test]
fn the_mouse_looks_only_while_a_click_holds_the_cursor() {
    let mut session = played();
    let camera = named(&session, "Camera");
    session.step(30, FRAME);

    // Free, the cursor points: its motion reaches the input, and the camera
    // stays where it is. The stick turns it all the same.
    assert_eq!(session.window().cursor_grab(), CursorGrab::None);
    let free = turned_by_mouse(&mut session, camera, 10);
    assert!(free < 0.01, "the free mouse turned the camera {free:.2}°");
    let stick = turned_by_stick(&mut session, camera, 10);
    assert!(stick > 10.0, "the stick turned it {stick:.1}° while free");

    // A click holds the cursor, and the same motion turns the camera; the
    // stick still does.
    click(&mut session);
    assert_ne!(
        session.window().cursor_grab(),
        CursorGrab::None,
        "a click holds the cursor"
    );
    let held = turned_by_mouse(&mut session, camera, 10);
    assert!(held > 10.0, "the held mouse turned the camera {held:.1}°");
    let stick = turned_by_stick(&mut session, camera, 10);
    assert!(stick > 10.0, "the stick turned it {stick:.1}° while held");

    // Pausing lets go of it, and the mouse points again.
    assert!(session.press("pause"), "the input map binds pause");
    session.step(1, FRAME);
    assert!(session.release("pause"));
    session.step(1, FRAME);
    assert_eq!(session.window().cursor_grab(), CursorGrab::None);
    let free = turned_by_mouse(&mut session, camera, 10);
    assert!(free < 0.01, "the mouse let go of turned the camera {free:.2}°");
}
