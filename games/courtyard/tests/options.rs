//! The options over the game (`src/menu.rs`): opened by the HUD's button
//! with the mouse and with a finger, by Escape and by a pad's Start, the
//! quality chosen with each of them, the player and its camera standing
//! meanwhile, what was chosen there again the next run, and nothing of them
//! left by a reload of the game's code.

use std::cell::Cell;
use std::path::Path;
use std::rc::Rc;

use courtyard::menu::BUTTON;
use courtyard::{Courtyard, Pilot, Session};
use fanalor_core::input::{PadAxis, PadButton, TouchPhase};
use fanalor_core::{CursorGrab, GraphicsQuality, Headless, KeyCode, MouseButton};
use fanalor_ecs::{Entity, World};
use fanalor_render::glam::{Vec2, Vec3};
use fanalor_scene::ui::Rect;
use fanalor_scene::{CameraFollow3D, Name, Transform3D, UiDropdown, UiHidden, UiLayout};

#[path = "support/netplay.rs"]
mod netplay;
#[path = "support/reload.rs"]
mod reload;
#[path = "support/session.rs"]
mod session;

use session::{named, FRAME};

/// A computer's window, and a phone held sideways in points.
const WINDOW: Vec2 = Vec2::new(1280.0, 720.0);
const PHONE: Vec2 = Vec2::new(960.0, 540.0);
/// The screen's rows, by the prefab's names.
const QUALITY: &str = "Graphics quality";
const BACK: &str = "Back";

/// The courtyard alone on a screen of `size`, its settings kept in `saves`.
fn yard(saves: &Path, size: Vec2) -> Headless {
    let app = session::app().with_save_dir(saves);
    let mut session = session::open(app, size.x as u32, size.y as u32);
    session.step(5, FRAME);
    session
}

fn find(world: &World, name: &str) -> Option<Entity> {
    world
        .query::<Name>()
        .find(|(_, n)| n.as_str() == name)
        .map(|(entity, _)| entity)
}

/// Whether the options are over the game; the HUD's button is then gone.
fn is_open(session: &Headless) -> bool {
    let world = session.world();
    let open = find(world, BACK).is_some();
    let hidden = world.get::<UiHidden>(named(world, BUTTON)).is_some();
    assert_eq!(open, hidden, "the button is there when it does something");
    open
}

fn quality(session: &Headless) -> GraphicsQuality {
    session.graphics().quality()
}

fn rect(session: &Headless, size: Vec2, name: &str) -> Rect {
    let world = session.world();
    UiLayout::from_world(world, size)
        .rect(named(world, name))
        .expect("laid out")
}

fn key(session: &mut Headless, key: KeyCode) {
    for down in [true, false] {
        session.input_mut().on_key(key, down, false);
        session.step(1, FRAME);
    }
}

fn pad(session: &mut Headless, button: PadButton) {
    for down in [true, false] {
        session.input_mut().on_pad_button(0, button, down);
        session.step(1, FRAME);
    }
}

fn click(session: &mut Headless, at: Vec2) {
    session.input_mut().on_cursor_moved(at);
    session.step(1, FRAME);
    for down in [true, false] {
        session.input_mut().on_mouse_button(MouseButton::Left, down);
        session.step(1, FRAME);
    }
}

fn touch(session: &mut Headless, at: Vec2) {
    for phase in [TouchPhase::Started, TouchPhase::Ended] {
        session.input_mut().on_touch(7, phase, at);
        session.step(1, FRAME);
    }
}

/// Opens by the button, picks the quality's `index`th level from its list
/// and presses Back, all by `press` at a place.
fn by_pointing(session: &mut Headless, size: Vec2, index: usize, press: fn(&mut Headless, Vec2)) {
    let at = rect(session, size, BUTTON).center();
    press(session, at);
    assert!(is_open(session));
    let row = rect(session, size, QUALITY);
    press(session, row.center());
    let list = session.ui().open_list().expect("the list is open");
    let screen = Rect::new(Vec2::ZERO, size);
    let lines = session
        .world()
        .get::<UiDropdown>(list)
        .and_then(|list| list.list(row, screen))
        .expect("its lines");
    let line = lines.row(index).center();
    press(session, line);
    let back = rect(session, size, BACK).center();
    press(session, back);
    assert!(!is_open(session));
}

#[test]
fn the_mouse_opens_them_chooses_a_quality_and_the_next_run_keeps_it() {
    let saves = fanalor_testkit::scratch_root();
    let mut session = yard(&saves, WINDOW);
    assert!(!is_open(&session));
    assert_eq!(quality(&session), GraphicsQuality::High, "a computer's");
    by_pointing(&mut session, WINDOW, 0, click);
    assert_eq!(quality(&session), GraphicsQuality::Low);
    assert_eq!(
        session.window().cursor_grab(),
        CursorGrab::None,
        "no click of them held the cursor"
    );
    assert_eq!(quality(&yard(&saves, WINDOW)), GraphicsQuality::Low);
}

#[test]
fn a_finger_opens_them_and_chooses_on_a_phone() {
    let saves = fanalor_testkit::scratch_root();
    let mut session = yard(&saves, PHONE);
    // 48 CSS pixels, a finger's size, where the phone is 390 of them tall
    // (`lobby.rs`), and clear of the tag button and the minimap.
    let button = rect(&session, PHONE, BUTTON);
    let side = (button.max - button.min) * 390.0 / PHONE.y;
    assert!(side.x >= 48.0 && side.y >= 48.0, "{side}");
    assert!(button.max.y <= PHONE.y * 0.55, "{button:?}");
    assert!(button.min.y >= 216.0 && button.max.x <= PHONE.x);
    by_pointing(&mut session, PHONE, 1, touch);
    assert_eq!(quality(&session), GraphicsQuality::Medium);
}

#[test]
fn the_keys_open_choose_and_close_and_a_held_cursor_s_escape_only_lets_go() {
    let saves = fanalor_testkit::scratch_root();
    let mut session = yard(&saves, WINDOW);
    click(&mut session, WINDOW / 2.0);
    assert_eq!(session.window().cursor_grab(), CursorGrab::Locked);
    key(&mut session, KeyCode::Escape);
    assert_eq!(session.window().cursor_grab(), CursorGrab::None);
    assert!(!is_open(&session), "the first lets the cursor go");
    key(&mut session, KeyCode::Escape);
    assert!(is_open(&session), "the next opens them");

    let row = named(session.world(), QUALITY);
    for _ in 0..12 {
        if session.ui().focused() == Some(row) {
            break;
        }
        key(&mut session, KeyCode::ArrowDown);
    }
    assert_eq!(session.ui().focused(), Some(row), "down the page to it");
    key(&mut session, KeyCode::Enter);
    key(&mut session, KeyCode::ArrowUp);
    key(&mut session, KeyCode::Enter);
    assert_eq!(quality(&session), GraphicsQuality::Medium);
    key(&mut session, KeyCode::Escape);
    assert!(!is_open(&session), "Escape is Back");
    session.step(2, FRAME);
    assert!(!is_open(&session), "and does not open them again");
}

#[test]
fn a_pad_opens_chooses_and_closes_and_frees_a_held_cursor() {
    let saves = fanalor_testkit::scratch_root();
    let mut session = yard(&saves, WINDOW);
    click(&mut session, WINDOW / 2.0);
    pad(&mut session, PadButton::Start);
    assert!(is_open(&session));
    assert_eq!(session.window().cursor_grab(), CursorGrab::None);
    let row = named(session.world(), QUALITY);
    for _ in 0..12 {
        if session.ui().focused() == Some(row) {
            break;
        }
        pad(&mut session, PadButton::DPadDown);
    }
    pad(&mut session, PadButton::South);
    pad(&mut session, PadButton::DPadUp);
    pad(&mut session, PadButton::South);
    assert_eq!(quality(&session), GraphicsQuality::Medium);
    pad(&mut session, PadButton::East);
    assert!(!is_open(&session), "East is Back");
}

#[test]
fn the_player_stands_while_they_are_open_and_walks_again_after() {
    let saves = fanalor_testkit::scratch_root();
    let mut session = yard(&saves, WINDOW);
    let at = |session: &Headless| -> Vec3 {
        let world = session.world();
        let player = named(world, "Player");
        world
            .get::<Transform3D>(player)
            .expect("placed")
            .translation
    };
    key(&mut session, KeyCode::Escape);
    assert!(is_open(&session));
    session.step(30, FRAME);
    let stood = at(&session);
    session.input_mut().on_key(KeyCode::KeyW, true, false);
    session.step(60, FRAME);
    assert!(at(&session).distance(stood) < 0.01, "stands");
    session.input_mut().on_key(KeyCode::KeyW, false, false);
    key(&mut session, KeyCode::Escape);
    session.input_mut().on_key(KeyCode::KeyW, true, false);
    session.step(60, FRAME);
    assert!(at(&session).distance(stood) > 1.0, "walks");
}

/// How far the camera turned while the right stick was held over, and then
/// while a finger was dragged across the right half.
fn turned(session: &mut Headless) -> [f32; 2] {
    let yaw = |session: &Headless| {
        let world = session.world();
        let camera = named(world, "Camera");
        world.get::<CameraFollow3D>(camera).expect("a rig").yaw()
    };
    let from = yaw(session);
    let stick = |session: &mut Headless, over| {
        let input = session.input_mut();
        input.on_pad_axis(0, PadAxis::RightStickX, over);
    };
    stick(session, 1.0);
    session.step(20, FRAME);
    stick(session, 0.0);
    session.step(1, FRAME);
    let between = yaw(session);
    // In the right half, above the tag button, and between the options and
    // the button that opens them.
    let mut finger = WINDOW * Vec2::new(0.82, 0.35);
    session.input_mut().on_touch(7, TouchPhase::Started, finger);
    session.step(1, FRAME);
    for _ in 0..10 {
        finger.x -= 12.0;
        session.input_mut().on_touch(7, TouchPhase::Moved, finger);
        session.step(1, FRAME);
    }
    session.input_mut().on_touch(7, TouchPhase::Ended, finger);
    session.step(1, FRAME);
    [between - from, yaw(session) - between].map(f32::abs)
}

#[test]
fn neither_the_right_stick_nor_a_finger_turns_the_camera_under_them() {
    let saves = fanalor_testkit::scratch_root();
    let mut session = yard(&saves, WINDOW);
    let [stick, finger] = turned(&mut session);
    assert!(stick > 0.2 && finger > 0.05, "{stick}, {finger}");
    key(&mut session, KeyCode::Escape);
    assert!(is_open(&session));
    assert_eq!(turned(&mut session), [0.0, 0.0]);
    assert!(is_open(&session));
    key(&mut session, KeyCode::Escape);
    assert!(!is_open(&session));
    let [stick, finger] = turned(&mut session);
    assert!(stick > 0.2 && finger > 0.05, "{stick}, {finger}");
}

/// The editor puts new code in within a play: the world stays, with the
/// screen the old game opened, and the new game knows nothing of it.
#[test]
fn a_reload_with_them_open_leaves_no_screen_behind_and_a_camera_that_turns() {
    let saves = fanalor_testkit::scratch_root();
    let asked = Rc::new(Cell::new(false));
    let app = session::app()
        .with_save_dir(&*saves)
        .with_game(reload::Reloads {
            game: Courtyard::default(),
            asked: asked.clone(),
        });
    let mut session = session::open(app, WINDOW.x as u32, WINDOW.y as u32);
    session.step(5, FRAME);
    key(&mut session, KeyCode::Escape);
    assert!(is_open(&session));
    asked.set(true);
    session.step(2, FRAME);
    assert!(!is_open(&session), "gone with the game that opened it");
    let [stick, finger] = turned(&mut session);
    assert!(stick > 0.2 && finger > 0.05, "{stick}, {finger}");
    key(&mut session, KeyCode::Escape);
    assert!(is_open(&session), "the new game's own");
    let back = rect(&session, WINDOW, BACK).center();
    click(&mut session, back);
    assert!(!is_open(&session), "whose Back does something");
}

#[test]
fn in_a_match_the_player_stands_on_the_server_too() {
    let mut game = netplay::Match::with_screens(WINDOW);
    game.start();
    let player = game.on_server(game.peer(0));
    game.clients[0].press("move_back");
    game.step(30);
    for down in [true, false] {
        let input = game.clients[0].input_mut();
        input.on_key(KeyCode::Escape, down, false);
        game.step(1);
    }
    assert!(is_open(&game.clients[0]));
    // What was held is let go on the server a trip later.
    game.step(60);
    let stood = netplay::at(&game.server, player);
    game.step(60);
    let now = netplay::at(&game.server, player);
    assert!(now.distance(stood) < 0.05, "{stood}, then {now}");
    assert!(!is_open(&game.clients[1]), "on that screen alone");
}

#[test]
fn the_escape_that_backs_out_of_the_lobby_opens_nothing_and_the_next_does() {
    let saves = fanalor_testkit::scratch_root();
    let app = session::app()
        .with_save_dir(&*saves)
        .with_game(Courtyard::new(Session::Menu, Pilot::Keys));
    let mut session = session::open(app, WINDOW.x as u32, WINDOW.y as u32);
    session.step(5, FRAME);
    let covered = |session: &Headless| {
        let world = session.world();
        world.get::<UiHidden>(named(world, BUTTON)).is_some()
    };
    assert!(covered(&session), "the lobby is over the button");
    pad(&mut session, PadButton::Start);
    assert!(find(session.world(), BACK).is_none());
    key(&mut session, KeyCode::Escape);
    assert!(!is_open(&session), "out of the lobby, to the yard");
    assert!(!covered(&session));
    key(&mut session, KeyCode::Escape);
    assert!(is_open(&session));
}
