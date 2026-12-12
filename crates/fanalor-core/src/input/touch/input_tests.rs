//! A finger's owner through `Input`: chosen when actions are derived,
//! read by every touch binding, kept for the finger's life.

use fanalor_render::glam::Vec2;

use crate::input::{drive_action, ActionMap, Binding, Input, TouchDir, TouchPhase, TouchZone};

const SCREEN: Vec2 = Vec2::new(1200.0, 600.0);

/// An on-screen button inside the right half: 900..1140 × 330..540 px.
const BUTTON: TouchZone = TouchZone::Area {
    left: 75,
    top: 55,
    width: 20,
    height: 35,
};

/// A stick on the whole right half, and a button inside it.
fn map() -> ActionMap {
    let mut map = ActionMap::new();
    map.bind("aim", Binding::Touch(TouchZone::RightHalf, TouchDir::Right));
    map.bind("jump", Binding::Touch(BUTTON, TouchDir::Hold));
    map
}

fn input() -> Input {
    let mut input = Input::new();
    input.set_screen(SCREEN);
    input
}

#[test]
fn a_finger_on_the_button_presses_it_and_not_the_half_around_it() {
    let mut input = input();
    input.on_touch(1, TouchPhase::Started, Vec2::new(1000.0, 400.0));
    input.on_touch(1, TouchPhase::Moved, Vec2::new(1100.0, 400.0));
    input.update_actions(&map());
    assert!(input.action("jump").pressed());
    assert_eq!(
        input.action("aim").strength(),
        0.0,
        "slid, but the button's"
    );
    // One beside the button is the half's.
    input.on_touch(2, TouchPhase::Started, Vec2::new(700.0, 400.0));
    input.on_touch(2, TouchPhase::Moved, Vec2::new(800.0, 400.0));
    input.update_actions(&map());
    assert_eq!(input.action("aim").strength(), 1.0);
    assert!(
        input.action("jump").is_held(),
        "the first finger still holds it"
    );
}

#[test]
fn a_finger_keeps_its_owner_through_a_reload_and_a_resize() {
    let mut input = input();
    input.on_touch(1, TouchPhase::Started, Vec2::new(700.0, 400.0));
    input.on_touch(1, TouchPhase::Moved, Vec2::new(800.0, 400.0));
    input.update_actions(&map());
    assert_eq!(input.action("aim").strength(), 1.0);
    input.end_frame();
    // A reloaded map puts a button where it went down: it stays the half's.
    let mut reloaded = map();
    let under = TouchZone::Area {
        left: 50,
        top: 50,
        width: 20,
        height: 50,
    };
    reloaded.bind("jump", Binding::Touch(under, TouchDir::Hold));
    input.update_actions(&reloaded);
    assert_eq!(input.action("aim").strength(), 1.0);
    assert!(!input.action("jump").is_held());
    // Turned to portrait: its start is now in the left half's pixels, but
    // it went down in the right half.
    input.set_screen(Vec2::new(600.0, 1200.0));
    input.on_touch(1, TouchPhase::Moved, Vec2::new(400.0, 800.0));
    input.update_actions(&reloaded);
    assert_eq!(
        input.action("aim").strength(),
        1.0,
        "kept its push and its owner"
    );
}

#[test]
fn a_finger_on_a_screen_of_no_size_waits_for_one() {
    let mut input = Input::new();
    input.on_touch(1, TouchPhase::Started, Vec2::new(1000.0, 400.0));
    input.update_actions(&map());
    assert!(!input.action("jump").is_held(), "no screen, no zones");
    input.set_screen(SCREEN);
    input.update_actions(&map());
    assert!(input.action("jump").is_held(), "given once there is one");
    assert_eq!(input.action("aim").strength(), 0.0);
}

#[test]
fn a_driven_finger_is_its_zone_s_though_a_smaller_one_holds_its_middle() {
    // The right half's middle, (900, 300), is not in the button: drive a
    // stick whose zone's middle is.
    let mut map = ActionMap::new();
    map.bind(
        "aim",
        Binding::Touch(TouchZone::BottomRight, TouchDir::Right),
    );
    let middle = TouchZone::Area {
        left: 70,
        top: 70,
        width: 10,
        height: 10,
    };
    map.bind("jump", Binding::Touch(middle, TouchDir::Hold));
    let mut input = input();
    assert!(drive_action(&mut input, &map, "aim", true));
    input.update_actions(&map);
    assert_eq!(input.action("aim").strength(), 1.0);
    assert!(!input.action("jump").is_held());
}

#[test]
fn an_action_held_through_a_touch_is_one_finger_down_once() {
    let mut map = ActionMap::new();
    map.bind(
        "jump",
        Binding::Touch(TouchZone::BottomRight, TouchDir::Hold),
    );
    let mut input = input();
    let mut held = crate::input::HeldActions::default();
    held.hold("jump", 3);
    for frame in 0..3 {
        held.tick(&mut input, &map);
        input.update_actions(&map);
        assert_eq!(input.touches().len(), 1, "frame {frame}");
        assert_eq!(input.touches()[0].began, frame == 0, "frame {frame}");
        assert!(input.action("jump").is_held());
        input.end_frame();
    }
    held.tick(&mut input, &map);
    input.update_actions(&map);
    assert!(input.action("jump").released());
}

#[test]
fn a_zone_the_map_does_not_bind_sees_every_finger_down_in_it() {
    // "Tap anywhere to start", read raw beside a map with no touch at all,
    // and beside one whose button has the finger.
    let anywhere = Binding::Touch(TouchZone::Anywhere, TouchDir::Hold);
    for map in [ActionMap::new(), map()] {
        let mut input = input();
        input.on_touch(1, TouchPhase::Started, Vec2::new(1000.0, 400.0));
        input.update_actions(&map);
        assert!(input.was_binding_pressed(anywhere));
        assert_eq!(input.binding_value(anywhere), 1.0);
    }
    // Among bound zones the smaller still keeps it from the bigger.
    let mut input = input();
    input.on_touch(1, TouchPhase::Started, Vec2::new(1000.0, 400.0));
    input.on_touch(1, TouchPhase::Moved, Vec2::new(1100.0, 400.0));
    input.update_actions(&map());
    let aim = Binding::Touch(TouchZone::RightHalf, TouchDir::Right);
    assert_eq!(input.binding_value(aim), 0.0);
}

/// Jump on the bottom-right, a stick on the bottom-left, and a look
/// dragged on the bottom-left too.
fn driven_map() -> ActionMap {
    let mut map = ActionMap::new();
    map.bind(
        "jump",
        Binding::Touch(TouchZone::BottomRight, TouchDir::Hold),
    );
    for (action, dir) in [
        ("move_left", TouchDir::Left),
        ("move_right", TouchDir::Right),
        ("move_up", TouchDir::Up),
    ] {
        map.bind(action, Binding::Touch(TouchZone::BottomLeft, dir));
    }
    map.bind(
        "look_right",
        Binding::TouchDrag {
            zone: TouchZone::BottomLeft,
            axis: crate::input::MouseAxis::X,
            direction: crate::input::Direction::Positive,
            scale: 1.0,
        },
    );
    map
}

/// One frame of `held`, its actions derived over a sixtieth of a second.
fn held_frame(input: &mut Input, held: &mut crate::input::HeldActions, map: &ActionMap) {
    input.end_frame();
    held.tick(input, map);
    input.set_frame_seconds(1.0 / 60.0);
    input.update_actions(map);
}

#[test]
fn a_driven_stick_is_full_after_the_screen_grows_mid_hold() {
    let map = driven_map();
    let mut input = input();
    let mut held = crate::input::HeldActions::default();
    held.hold("move_right", 10);
    held_frame(&mut input, &mut held, &map);
    assert_eq!(input.action("move_right").strength(), 1.0);
    input.set_screen(SCREEN * 2.0);
    held_frame(&mut input, &mut held, &map);
    assert_eq!(input.action("move_right").strength(), 1.0, "the new radius");
}

#[test]
fn two_touch_actions_held_at_once_each_have_a_finger() {
    let map = driven_map();
    let mut input = input();
    let mut held = crate::input::HeldActions::default();
    held.hold("jump", 2);
    held.hold("move_left", 4);
    held.hold("move_up", 4);
    held_frame(&mut input, &mut held, &map);
    assert!(input.action("jump").is_held());
    // A diagonal: two ways of one stick, each a finger of its own.
    assert_eq!(input.action("move_left").strength(), 1.0);
    assert_eq!(input.action("move_up").strength(), 1.0);
    held_frame(&mut input, &mut held, &map);
    held_frame(&mut input, &mut held, &map);
    assert!(input.action("jump").released(), "jump let go");
    assert_eq!(input.action("move_left").strength(), 1.0, "the stick kept");
    assert_eq!(input.action("move_up").strength(), 1.0);
}

#[test]
fn a_driven_stick_is_no_drag_as_it_goes_down_or_lifts() {
    let map = driven_map();
    let mut input = input();
    let mut held = crate::input::HeldActions::default();
    held.hold("move_right", 2);
    for frame in 0..4 {
        held_frame(&mut input, &mut held, &map);
        assert_eq!(input.action("look_right").strength(), 0.0, "frame {frame}");
    }
    assert!(!input.action("move_right").is_held(), "let go");
}
