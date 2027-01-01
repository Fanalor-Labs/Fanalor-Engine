//! The edges of a finger's ownership through whole frames: a tap off a
//! text field over a zone, an id reused within a frame, a finger landing
//! on a button's edge and sliding off it in that frame.

use fanalor_ecs::Entity;
use fanalor_render::glam::Vec2;
use fanalor_scene::{Text, UiTextField};

use super::{button, map, Game, ON_LEFT_BUTTON, ON_RIGHT_BUTTON, STICK};
use crate::input::{ActionMap, Binding, TouchDir, TouchPhase, TouchZone};

/// A game of `map` whose player typed in a name field in the right half, in
/// no zone: 1000..1200 × 300..500.
fn typing(map: ActionMap) -> (Game, Entity) {
    let mut game = Game::new(map);
    let field = button(&mut game.app, Vec2::new(1000.0, 300.0));
    game.app.world.remove::<fanalor_scene::UiButton>(field);
    game.app.world.insert(field, UiTextField::default());
    game.app.world.insert(field, Text::new(""));
    let on_field = Vec2::new(1100.0, 400.0);
    game.touch(1, TouchPhase::Started, on_field).frame().end();
    game.touch(1, TouchPhase::Ended, on_field).frame().end();
    assert_eq!(game.app.ui_controls.editing(&game.app.world), Some(field));
    (game, field)
}

/// A chat's closing button, an action on a corner that is only held: one
/// tap presses it and ends the typing, and presses it again where the game
/// gives the field the focus back (issue #292).
#[test]
fn a_tap_off_a_field_on_a_button_s_zone_presses_it_and_ends_the_typing() {
    let corner = TouchZone::Area {
        left: 80,
        top: 80,
        width: 20,
        height: 20,
    };
    let mut map = map();
    map.bind("close", Binding::Touch(corner, TouchDir::Hold));
    let (mut game, field) = typing(map);
    let on_close = Vec2::new(1200.0, 700.0);
    for finger in [2, 3] {
        game.touch(finger, TouchPhase::Started, on_close).frame();
        assert!(game.app.input.action("close").pressed(), "{finger}");
        game.end();
        assert_eq!(game.app.ui_controls.editing(&game.app.world), None);
        game.touch(finger, TouchPhase::Ended, on_close)
            .frame()
            .end();
        game.app.ui_controls.focus(Some(field));
    }
    assert_eq!(game.clicks, [0, 0]);
    // Held on, it leaves the UI to the next finger.
    game.touch(5, TouchPhase::Started, on_close).frame().end();
    game.touch(6, TouchPhase::Started, ON_RIGHT_BUTTON)
        .frame()
        .end();
    game.touch(6, TouchPhase::Ended, ON_RIGHT_BUTTON)
        .frame()
        .end();
    assert!(game.app.input.action("close").is_held());
    assert_eq!(game.clicks, [0, 1]);
    game.touch(5, TouchPhase::Ended, on_close).frame().end();
    game.app.ui_controls.focus(Some(field));
    // On the field itself it is the field's alone.
    let on_field = Vec2::new(1100.0, 400.0);
    game.touch(4, TouchPhase::Started, on_field).frame();
    assert!(!game.app.input.action("close").pressed());
}

#[test]
fn a_tap_off_a_field_being_typed_in_ends_the_typing_over_the_stick() {
    let (mut game, _) = typing(map());
    // A tap on the background in the stick's half, slid a radius and more.
    game.touch(2, TouchPhase::Started, STICK).frame().end();
    assert_eq!(game.app.ui_controls.editing(&game.app.world), None);
    game.touch(2, TouchPhase::Moved, STICK - Vec2::new(80.0, 0.0))
        .frame()
        .end();
    assert_eq!(game.steer(), 0.0, "a player typing is not steering");
    game.touch(2, TouchPhase::Ended, STICK).frame().end();
    // Typing over, the next finger there is the stick's again.
    game.touch(3, TouchPhase::Started, STICK).frame().end();
    game.touch(3, TouchPhase::Moved, STICK - Vec2::new(80.0, 0.0))
        .frame()
        .end();
    assert_eq!(game.steer(), 1.0);
    assert_eq!(game.clicks, [0, 0]);
}

#[test]
fn an_id_reused_within_a_frame_is_a_tap_and_a_thumb() {
    let mut game = Game::new(map());
    // Android reuses id 0: a tap on the button lifted, then a thumb on the
    // stick, all in one frame.
    game.touch(0, TouchPhase::Started, ON_LEFT_BUTTON)
        .touch(0, TouchPhase::Ended, ON_LEFT_BUTTON)
        .touch(0, TouchPhase::Started, STICK)
        .frame()
        .end();
    assert_eq!(game.clicks, [1, 0], "the tap");
    game.touch(0, TouchPhase::Moved, STICK - Vec2::new(80.0, 0.0))
        .frame()
        .end();
    assert_eq!(game.steer(), 1.0, "the thumb");
    game.touch(0, TouchPhase::Moved, ON_LEFT_BUTTON)
        .frame()
        .end();
    game.touch(0, TouchPhase::Ended, ON_LEFT_BUTTON)
        .frame()
        .end();
    assert_eq!(game.clicks, [1, 0], "the thumb presses nothing");
}

#[test]
fn a_finger_on_a_buttons_edge_slid_off_in_its_first_frame_presses_it() {
    let mut game = Game::new(map());
    // The left button is 16..216 px; down at 210 and at 240 by the end of
    // the frame, over the stick's half.
    let edge = Vec2::new(210.0, 100.0);
    game.touch(1, TouchPhase::Started, edge)
        .touch(1, TouchPhase::Moved, Vec2::new(240.0, 100.0))
        .frame();
    assert!(
        game.app.ui_controls.held(game.left),
        "pressed where it went down"
    );
    game.end();
    game.touch(1, TouchPhase::Moved, ON_LEFT_BUTTON)
        .frame()
        .end();
    game.touch(1, TouchPhase::Ended, ON_LEFT_BUTTON)
        .frame()
        .end();
    assert_eq!(game.clicks, [1, 0]);
    assert_eq!(game.steer(), 0.0, "the button's, not the stick's");
}
