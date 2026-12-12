//! The game loaded as the editor loads it — from its library, checked by
//! its stamp — and its first scene played headless: the player walked
//! right by a key and by a thumb, and jumping off the floor, once.

use std::path::Path;

use fanalor_assets::AssetPath;
use fanalor_core::game::built::open_built;
use fanalor_core::game::library::GameLibrary;
use fanalor_core::input::TouchPhase;
use fanalor_core::{App, Headless, WindowConfig};
use fanalor_render::glam::Vec2;
use fanalor_scene::{Name, Transform2D};
use {{crate}}::FIRST_SCENE;

const FRAME: f32 = 1.0 / 60.0;

/// The library cargo built for this run, opened as the editor opens it:
/// of the copies cargo has left (one per feature set it built the game
/// with), the newest this build's stamp accepts.
fn built_library() -> GameLibrary {
    open_built(Path::new(env!("CARGO_BIN_EXE_{{package}}")), "{{package}}")
        .unwrap_or_else(|e| panic!("{e}"))
}

/// The first scene, played as the binary and the editor play it — with
/// `App::new`'s gravity — on a screen 1200 × 600 a finger can touch, and
/// left half a second to land on the floor.
fn played() -> Headless {
    let library = built_library();
    let app = App::new(WindowConfig::default()).with_game(library.new_game());
    let scene = AssetPath::new(FIRST_SCENE).expect("a path");
    let mut session = Headless::open(app, &scene)
        .expect("the first scene loads")
        .with_screen(Vec2::new(1200.0, 600.0));
    session.step(30, FRAME);
    session
}

/// Where the player is.
fn player_at(session: &Headless) -> Vec2 {
    let (player, _) = session
        .world()
        .query::<Name>()
        .find(|(_, name)| name.as_str() == "Player")
        .expect("the scene has a player");
    session
        .world()
        .get::<Transform2D>(player)
        .expect("placed")
        .translation
}

/// How high above where it stood the player rises from the frame `jump`
/// presses jump, over two seconds, and how far from that height it is at
/// their end. `jump` is pressed again every tenth of a second of the
/// first second, in the air.
fn jumped(session: &mut Headless, jump: impl Fn(&mut Headless)) -> (f32, f32) {
    let floor = player_at(session).y;
    let mut peak = floor;
    for frame in 0..120 {
        if frame < 60 && frame % 6 == 0 {
            jump(session);
        } else {
            session.step(1, FRAME);
        }
        peak = peak.max(player_at(session).y);
    }
    (peak - floor, player_at(session).y - floor)
}

#[test]
fn the_editor_can_load_and_play_the_game() {
    let mut session = played();

    let from = player_at(&session);
    assert!(session.press("move_right"), "the input map binds move_right");
    session.step(30, FRAME);
    let walked = player_at(&session) - from;
    assert!(walked.x > 1.0, "the player walked right: {walked}");
}

#[test]
fn the_player_jumps_off_the_floor_once() {
    let mut session = played();

    let (rose, landed) = jumped(&mut session, |session| {
        assert!(session.press("jump"), "the input map binds jump");
        session.step(1, FRAME);
        assert!(session.release("jump"));
    });
    assert!(rose > 1.0, "a jump rose {rose}");
    // 6 units a second rises 1.8 under 9.81: a second jump in the air
    // would rise 1.8 more.
    assert!(rose < 2.0, "it jumped again in the air, to {rose}");
    assert!(landed.abs() < 0.01, "it landed {landed} from the floor");
}

#[test]
fn a_phone_walks_and_jumps_too() {
    let mut session = played();

    // A thumb down in the bottom-left, slid right a whole stick's radius
    // (a twelfth of the screen's height).
    let from = player_at(&session);
    let thumb = Vec2::new(200.0, 500.0);
    let input = session.input_mut();
    input.on_touch(1, TouchPhase::Started, thumb);
    input.on_touch(1, TouchPhase::Moved, thumb + Vec2::new(50.0, 0.0));
    session.step(30, FRAME);
    let walked = player_at(&session) - from;
    assert!(walked.x > 1.0, "the thumb walked the player {walked}");
    let input = session.input_mut();
    input.on_touch(1, TouchPhase::Ended, thumb + Vec2::new(50.0, 0.0));
    session.step(10, FRAME);

    // A finger tapped in the bottom-right jumps.
    let (rose, landed) = jumped(&mut session, |session| {
        let finger = Vec2::new(1000.0, 450.0);
        session.input_mut().on_touch(2, TouchPhase::Started, finger);
        session.step(1, FRAME);
        session.input_mut().on_touch(2, TouchPhase::Ended, finger);
    });
    assert!(rose > 1.0, "a tap rose {rose}");
    assert!(rose < 2.0, "a tap in the air jumped again, to {rose}");
    assert!(landed.abs() < 0.01, "it landed {landed} from the floor");
}
