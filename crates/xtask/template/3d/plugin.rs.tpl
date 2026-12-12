//! The game loaded as the editor loads it — from its library, checked by
//! its stamp — and its first scene played headless: the camera turned by
//! the right stick, then a key held, and the character walking where the
//! camera looks; the mouse turning the camera only while a click holds the
//! cursor; a jump, once; and the same by fingers on a phone's screen.

use std::path::Path;

use fanalor_assets::AssetPath;
use fanalor_core::game::built::open_built;
use fanalor_core::game::library::GameLibrary;
use fanalor_core::input::TouchPhase;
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

/// How high above where it stood the character rises from the frame
/// `jump` presses jump, over two seconds; how far from that height it is
/// at their end; and how high it rises again once it has come back down —
/// a press kept for the landing would jump it again. `jump` is pressed
/// again every tenth of a second of the first two thirds of a second, in
/// the air.
fn jumped(
    session: &mut Headless,
    player: Entity,
    jump: impl Fn(&mut Headless),
) -> (f32, f32, f32) {
    let floor = place(session, player).translation.y;
    let (mut rose, mut again, mut down) = (0.0_f32, 0.0_f32, false);
    // The lowest it has been since it came down: what it rises again from.
    let mut low = f32::INFINITY;
    for frame in 0..120 {
        if frame < 40 && frame % 6 == 0 {
            jump(session);
        } else {
            session.step(1, FRAME);
        }
        let height = place(session, player).translation.y - floor;
        if down {
            low = low.min(height);
            again = again.max(height - low);
        } else {
            rose = rose.max(height);
            down = rose > 0.5 && height.abs() < 0.01;
        }
    }
    (rose, place(session, player).translation.y - floor, again)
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

#[test]
fn the_character_jumps_off_the_floor_once() {
    let mut session = played();
    let player = named(&session, "Player");
    session.step(30, FRAME);

    let (rose, landed, again) = jumped(&mut session, player, |session| {
        assert!(session.press("jump"), "the input map binds jump");
        session.step(1, FRAME);
        assert!(session.release("jump"));
    });
    // 4.5 m/s rises a metre under 9.81: a second jump in the air would
    // rise a metre more.
    assert!(rose > 0.8, "a jump rose {rose} m");
    assert!(rose < 1.2, "it jumped again in the air, to {rose} m");
    assert!(landed.abs() < 0.01, "it landed {landed} m from the floor");
    assert!(again < 0.01, "a press in the air jumped on landing, {again} m");
}

#[test]
fn a_phone_walks_looks_and_jumps_too() {
    // A phone held sideways, 1200 × 600.
    let mut session = played().with_screen(Vec2::new(1200.0, 600.0));
    let (player, camera) = (named(&session, "Player"), named(&session, "Camera"));
    session.step(30, FRAME);

    // A finger dragged 10 px a frame across the right half, a sixth of a
    // second, turns the camera right.
    let from = looks(&session, camera);
    let mut finger = Vec2::new(700.0, 200.0);
    session.input_mut().on_touch(1, TouchPhase::Started, finger);
    for _ in 0..10 {
        finger.x += 10.0;
        session.input_mut().on_touch(1, TouchPhase::Moved, finger);
        session.step(1, FRAME);
    }
    session.input_mut().on_touch(1, TouchPhase::Ended, finger);
    session.step(1, FRAME);
    let forward = looks(&session, camera);
    let turned = forward.angle_between(from).to_degrees();
    assert!(turned > 10.0, "the drag turned the camera {turned:.1}°");
    assert!(from.cross(forward).y < 0.0, "a drag right turned it left, to {forward}");

    // A thumb in the bottom-left slid up a whole stick's radius (a twelfth
    // of the screen's height) walks where the camera looks for a second.
    let from = place(&session, player).translation;
    let thumb = Vec2::new(200.0, 500.0);
    session.input_mut().on_touch(2, TouchPhase::Started, thumb);
    let pushed = thumb - Vec2::new(0.0, 50.0);
    session.input_mut().on_touch(2, TouchPhase::Moved, pushed);
    session.step(60, FRAME);
    session.input_mut().on_touch(2, TouchPhase::Ended, pushed);
    session.step(10, FRAME);
    let walked = (place(&session, player).translation - from).with_y(0.0);
    assert!(walked.length() > 2.0, "the thumb walked {walked}");
    let off = walked.angle_between(forward).to_degrees();
    assert!(off < 2.0, "it walked {off:.2}° off where the camera looks");

    // A finger on the jump button, low in the right half, jumps — once —
    // and slid on it, does not look.
    let aim = looks(&session, camera);
    let (rose, landed, again) = jumped(&mut session, player, |session| {
        let button = Vec2::new(1020.0, 435.0);
        session.input_mut().on_touch(3, TouchPhase::Started, button);
        session.step(1, FRAME);
        let slid = button + Vec2::new(30.0, 0.0);
        session.input_mut().on_touch(3, TouchPhase::Moved, slid);
        session.step(1, FRAME);
        session.input_mut().on_touch(3, TouchPhase::Ended, slid);
    });
    assert!(rose > 0.8, "the button's jump rose {rose} m");
    assert!(rose < 1.2, "the button jumped again in the air, to {rose} m");
    assert!(landed.abs() < 0.01, "it landed {landed} m from the floor");
    assert!(again < 0.01, "a tap in the air jumped on landing, {again} m");
    let looked = looks(&session, camera).angle_between(aim).to_degrees();
    assert!(looked < 0.01, "the jump button turned the camera {looked:.2}°");
}
