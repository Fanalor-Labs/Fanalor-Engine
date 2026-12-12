//! The courtyard on a phone held sideways, 1200 × 600, headless: a thumb
//! slid in the bottom-left corner walks — a full push runs, half a push
//! is half a walk's way to a run — a finger dragged on the right half
//! turns the camera, and a finger on the tag button low in that half tags
//! and does not turn it; the HUD's controls line names the touch screen
//! from the first finger, and the keys again from the next key. The map
//! itself, read alone, gives each of those its number. (A client's thumb
//! walking its player on the server is in `netplay.rs`.)

use std::path::Path;

use courtyard::controls::{Line, CONTROLS, TOUCH};
use courtyard::Player;
use fanalor_core::input::TouchPhase;
use fanalor_core::{ActionMap, Headless, Input, KeyCode};
use fanalor_ecs::Entity;
use fanalor_render::glam::{Vec2, Vec3};
use fanalor_scene::{Text, Transform3D, UiRect};

#[path = "support/session.rs"]
mod session;

use session::{named, FRAME};

/// A phone held sideways.
const SCREEN: Vec2 = Vec2::new(1200.0, 600.0);
/// The stick's radius there: a twelfth of the shorter side.
const RADIUS: f32 = 50.0;
/// Where a thumb goes down on the stick, in the bottom-left quarter.
const THUMB: Vec2 = Vec2::new(200.0, 500.0);
/// The middle of the tag button, `Area(left: 75, top: 55, width: 20,
/// height: 35)`: 900..1140 × 330..540 pixels.
const BUTTON: Vec2 = Vec2::new(1020.0, 435.0);

/// The courtyard alone on [`SCREEN`], settled on its feet.
fn phone() -> Headless {
    let mut session = session::open(session::app(), SCREEN.x as u32, SCREEN.y as u32);
    session.step(30, FRAME);
    session
}

fn place(session: &Headless, entity: Entity) -> Vec3 {
    session
        .world()
        .get::<Transform3D>(entity)
        .expect("placed")
        .translation
}

/// Where `camera` looks.
fn looks(session: &Headless, camera: Entity) -> Vec3 {
    session
        .world()
        .get::<Transform3D>(camera)
        .expect("placed")
        .rotation
        * Vec3::NEG_Z
}

fn player(session: &Headless) -> Player {
    *session
        .world()
        .get::<Player>(named(session.world(), "Player"))
        .expect("the player")
}

/// The controls line's words and place.
fn controls_line(session: &Headless) -> (String, UiRect) {
    let world = session.world();
    let line = named(world, CONTROLS);
    let text = world
        .get::<Text>(line)
        .expect("the controls line is a text");
    let place = world
        .get::<UiRect>(line)
        .expect("the controls line is placed");
    (text.content.clone(), *place)
}

fn shown(line: Line) -> (String, UiRect) {
    (line.text().to_owned(), line.place())
}

/// A thumb `id` down on the stick and slid by `slide`, held `frames`
/// frames, then lifted and 30 frames run: how far the player went over
/// the ground, and its speed over the ground on the last held frame.
fn thumb(session: &mut Headless, id: u64, slide: Vec2, frames: u32) -> (Vec3, f32) {
    let player = named(session.world(), "Player");
    let from = place(session, player);
    session.input_mut().on_touch(id, TouchPhase::Started, THUMB);
    session
        .input_mut()
        .on_touch(id, TouchPhase::Moved, THUMB + slide);
    session.step(frames, FRAME);
    let walked = (place(session, player) - from).with_y(0.0);
    let speed = self::player(session).ground_velocity().length();
    session
        .input_mut()
        .on_touch(id, TouchPhase::Ended, THUMB + slide);
    session.step(30, FRAME);
    (walked, speed)
}

/// `assets/default.input.ron`.
fn map() -> ActionMap {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/default.input.ron");
    let text = std::fs::read_to_string(&path).expect("the map reads");
    ActionMap::from_ron(&text, &path).expect("the map loads")
}

/// An input on [`SCREEN`] at 60 frames a second, a finger down at
/// `at` and moved by `by` in its first frame, read through [`map`].
fn finger(map: &ActionMap, at: Vec2, by: Vec2) -> Input {
    let mut input = Input::new();
    input.set_screen(SCREEN);
    input.set_frame_seconds(FRAME);
    input.on_touch(1, TouchPhase::Started, at);
    input.on_touch(1, TouchPhase::Moved, at + by);
    input.update_actions(map);
    input
}

fn yaw_pitch(input: &Input) -> (f32, f32) {
    (
        input.action_axis("look_left", "look_right"),
        input.action_axis("look_down", "look_up"),
    )
}

#[test]
fn the_map_looks_by_a_drag_tags_by_a_button_in_it_and_runs_by_the_stick() {
    let map = map();
    // A +100 px drag on the right half, above the button, in a 1/60 s
    // frame: a sixth of the 600 px side, 10 a second at scale 1.0. No tag.
    let input = finger(&map, Vec2::new(700.0, 200.0), Vec2::new(100.0, 0.0));
    let (yaw, pitch) = yaw_pitch(&input);
    assert!((yaw - 10.0).abs() < 1e-4, "{yaw}");
    assert_eq!(pitch, 0.0);
    assert!(!input.action("tag").is_held());

    // A finger on the button, slid 100 px on it: tag pressed, no look.
    let input = finger(&map, BUTTON, Vec2::new(100.0, -100.0));
    assert!(input.action("tag").pressed());
    assert_eq!(yaw_pitch(&input), (0.0, 0.0));
    // Beside it, low in the right half: a look (60 px up, 6.0), no tag.
    let input = finger(&map, Vec2::new(700.0, 500.0), Vec2::new(0.0, -60.0));
    assert!(!input.action("tag").is_held());
    let (yaw, pitch) = yaw_pitch(&input);
    assert_eq!(yaw, 0.0);
    assert!((pitch - 6.0).abs() < 1e-4, "{pitch}");

    // The stick: run is held from where walking starts, the dead zone's
    // quarter of the radius, each way — so the speed rises from nothing.
    let walk = |input: &Input| {
        Vec2::new(
            input.action_axis("move_left", "move_right"),
            input.action_axis("move_back", "move_forward"),
        )
    };
    for way in [Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y] {
        let still = finger(&map, THUMB, way * RADIUS * 0.25);
        assert_eq!(walk(&still), Vec2::ZERO, "{way}");
        assert!(!still.action("run").is_held(), "{way}");
        let moving = finger(&map, THUMB, way * RADIUS * 0.26);
        assert!(walk(&moving).length() > 0.0, "{way}");
        assert!(moving.action("run").is_held(), "{way}");
        let full = finger(&map, THUMB, way * RADIUS);
        assert_eq!(walk(&full).length(), 1.0, "{way}");
        assert!(full.action("run").is_held(), "{way}");
    }
    // Nothing else on the screen runs: the button, the look half.
    assert!(!finger(&map, BUTTON, Vec2::ZERO).action("run").is_held());
    let look = finger(&map, Vec2::new(700.0, 200.0), Vec2::new(100.0, 0.0));
    assert!(!look.action("run").is_held());
}

#[test]
fn a_thumb_on_the_stick_walks_more_than_2_m_in_60_frames() {
    let mut session = phone();
    let camera = named(session.world(), "Camera");
    // Right of where the camera looks, over the ground: the yard's south
    // side is clear that way.
    let forward = looks(&session, camera).with_y(0.0).normalize();
    let right = forward.cross(Vec3::Y);

    let (walked, speed) = thumb(&mut session, 1, Vec2::new(RADIUS, 0.0), 60);
    eprintln!(
        "a full push right: {:.2} m in 60 frames, {speed:.2} m/s",
        walked.length()
    );
    assert!(walked.length() > 2.0, "the thumb walked {walked}");
    let off = walked.angle_between(right).to_degrees();
    assert!(off < 2.0, "it walked {off:.2}° off the camera's right");
    // A full push runs: the walk alone tops out at 2 m/s, under 2 m in a
    // second from a stand.
    let run = player(&session).run_speed;
    assert!((speed - run).abs() < 0.05, "a full push ran at {speed} m/s");

    // Half a push, past the quarter the dead zone takes: a third of the
    // way to a run, 1.67 m/s — the push is the speed.
    let (_, half) = thumb(&mut session, 2, Vec2::new(-RADIUS * 0.5, 0.0), 60);
    eprintln!("half a push: {half:.3} m/s");
    assert!(
        (half - run / 3.0).abs() < 0.05,
        "half a push went {half} m/s"
    );
}

#[test]
fn a_drag_on_the_right_half_looks_and_the_tag_button_tags_without_looking() {
    let mut session = phone();
    let camera = named(session.world(), "Camera");

    // A finger dragged 10 px a frame across the right half, above the
    // button, for a sixth of a second: a rate of 1.0, the stick pushed
    // fully, at the camera's 2.5 rad/s.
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
    let turned_to = looks(&session, camera);
    let turned = turned_to.angle_between(from).to_degrees();
    eprintln!("a drag turned the camera {turned:.1}°");
    assert!(turned > 10.0, "the drag turned the camera {turned:.1}°");
    assert!(
        from.cross(turned_to).y < 0.0,
        "a drag right turned it left, to {turned_to}"
    );
    assert_eq!(player(&session).reload, 0.0, "the drag tagged");

    // A finger on the button, slid on it: the tag goes off — its reload
    // starts — and the camera does not turn.
    session.step(30, FRAME);
    let aim = looks(&session, camera);
    session.input_mut().on_touch(2, TouchPhase::Started, BUTTON);
    session.step(1, FRAME);
    let slid = BUTTON + Vec2::new(30.0, -20.0);
    session.input_mut().on_touch(2, TouchPhase::Moved, slid);
    session.step(1, FRAME);
    session.input_mut().on_touch(2, TouchPhase::Ended, slid);
    session.step(1, FRAME);
    let reload = player(&session).reload;
    eprintln!("the button tagged: {reload:.3} s to reload");
    assert!(
        reload > courtyard::TAG_COOLDOWN - 0.1,
        "the button did not tag: {reload} s to reload"
    );
    session.step(10, FRAME);
    let looked = looks(&session, camera).angle_between(aim).to_degrees();
    eprintln!("the button turned the camera {looked:.4}°");
    assert!(
        looked < 0.01,
        "the tag button turned the camera {looked:.3}°"
    );

    // Beside the button, still low in the right half: a look, no tag.
    session.step(120, FRAME);
    assert_eq!(player(&session).reload, 0.0, "reloaded");
    let aim = looks(&session, camera);
    let beside = Vec2::new(700.0, 500.0);
    session.input_mut().on_touch(3, TouchPhase::Started, beside);
    session.step(1, FRAME);
    session
        .input_mut()
        .on_touch(3, TouchPhase::Moved, beside - Vec2::new(0.0, 30.0));
    session.step(1, FRAME);
    session
        .input_mut()
        .on_touch(3, TouchPhase::Ended, beside - Vec2::new(0.0, 30.0));
    session.step(10, FRAME);
    let looked = looks(&session, camera).angle_between(aim).to_degrees();
    eprintln!("a drag beside the button turned the camera {looked:.2}°");
    assert!(looked > 1.0, "a drag beside the button turned {looked:.3}°");
    assert_eq!(player(&session).reload, 0.0, "beside the button tagged");
}

#[test]
fn the_controls_line_names_the_touch_screen_from_the_first_finger() {
    let mut session = phone();
    assert_eq!(
        controls_line(&session),
        shown(Line::Keys),
        "the keys' line, where the scene put it, to begin with"
    );

    // A tap anywhere — here on nothing the map binds, top-left.
    let tap = Vec2::new(100.0, 100.0);
    session.input_mut().on_touch(1, TouchPhase::Started, tap);
    session.step(1, FRAME);
    let (words, place) = controls_line(&session);
    assert_eq!(words, TOUCH);
    assert_eq!(place, Line::Touch.place());
    // On this screen, a point a pixel, the line is above the stick's
    // quarter (from 300 down) and the tag button (from 330 down).
    assert!(
        place.anchor_max.y == 0.0 && place.offset_max.y < 300.0,
        "{place:?}"
    );
    session.input_mut().on_touch(1, TouchPhase::Ended, tap);
    session.step(60, FRAME);
    assert_eq!(
        controls_line(&session),
        shown(Line::Touch),
        "kept after the finger lifts"
    );

    session.input_mut().on_key(KeyCode::KeyW, true, false);
    session.step(1, FRAME);
    session.input_mut().on_key(KeyCode::KeyW, false, false);
    session.step(1, FRAME);
    assert_eq!(
        controls_line(&session),
        shown(Line::Keys),
        "a key brings the keys' line back where it was"
    );
}
