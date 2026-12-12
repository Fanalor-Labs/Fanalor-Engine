//! A finger's drag as a look action reads it, on a 1200 × 600 screen.

use std::path::Path;

use fanalor_render::glam::Vec2;

use crate::input::{
    ActionMap, Binding, Direction, Input, MapError, MouseAxis, TouchDir, TouchPhase, TouchZone,
};

const SCREEN: Vec2 = Vec2::new(1200.0, 600.0);
const SIXTIETH: f32 = 1.0 / 60.0;

/// An on-screen jump button inside the look half: 900..1140 × 330..540 px.
const JUMP: TouchZone = TouchZone::Area {
    left: 75,
    top: 55,
    width: 20,
    height: 35,
};

fn drag(axis: MouseAxis, direction: Direction) -> Binding {
    Binding::TouchDrag {
        zone: TouchZone::RightHalf,
        axis,
        direction,
        scale: 1.0,
    }
}

/// Look by dragging the right half, a jump button inside it, and a stick
/// in the bottom-left.
fn map() -> ActionMap {
    let mut map = ActionMap::new();
    map.bind("look_right", drag(MouseAxis::X, Direction::Positive));
    map.bind("look_left", drag(MouseAxis::X, Direction::Negative));
    map.bind("look_up", drag(MouseAxis::Y, Direction::Positive));
    map.bind("look_down", drag(MouseAxis::Y, Direction::Negative));
    map.bind("jump", Binding::Touch(JUMP, TouchDir::Hold));
    map.bind(
        "move_right",
        Binding::Touch(TouchZone::BottomLeft, TouchDir::Right),
    );
    map
}

fn input() -> Input {
    let mut input = Input::new();
    input.set_screen(SCREEN);
    input
}

/// Derives the frame's actions over `seconds`.
fn derive(input: &mut Input, seconds: f32) {
    input.set_frame_seconds(seconds);
    input.update_actions(&map());
}

#[test]
fn a_100_pixel_drag_in_the_right_half_reads_10_on_its_look() {
    // 100 px of a 600 px shorter side is a sixth of the screen; in a
    // sixtieth of a second that is 10 a second; times scale 1, 10.
    let mut input = input();
    input.on_touch(1, TouchPhase::Started, Vec2::new(800.0, 300.0));
    derive(&mut input, SIXTIETH);
    assert_eq!(
        input.action("look_right").strength(),
        0.0,
        "down, not moved"
    );
    input.end_frame();
    input.on_touch(1, TouchPhase::Moved, Vec2::new(900.0, 300.0));
    derive(&mut input, SIXTIETH);
    let look = input.action("look_right");
    assert!((look.strength() - 10.0).abs() < 1e-4, "{}", look.strength());
    assert!(look.pressed(), "past no dead zone");
    assert_eq!(input.action("look_left").strength(), 0.0);
    assert_eq!(input.action("look_up").strength(), 0.0);
    // Held still: no look.
    input.end_frame();
    derive(&mut input, SIXTIETH);
    assert!(input.action("look_right").released());
}

#[test]
fn a_drag_in_the_frame_it_went_down_counts_from_where_it_went_down() {
    let mut input = input();
    input.on_touch(1, TouchPhase::Started, Vec2::new(800.0, 300.0));
    input.on_touch(1, TouchPhase::Moved, Vec2::new(900.0, 300.0));
    derive(&mut input, SIXTIETH);
    assert!((input.action("look_right").strength() - 10.0).abs() < 1e-4);
}

#[test]
fn a_finger_on_the_jump_button_presses_jump_and_looks_nothing() {
    let mut input = input();
    input.on_touch(1, TouchPhase::Started, Vec2::new(1000.0, 400.0));
    derive(&mut input, SIXTIETH);
    assert!(input.action("jump").pressed());
    input.end_frame();
    input.on_touch(1, TouchPhase::Moved, Vec2::new(1100.0, 400.0));
    derive(&mut input, SIXTIETH);
    assert!(input.action("jump").is_held());
    for look in ["look_right", "look_left", "look_up", "look_down"] {
        assert_eq!(input.action(look).strength(), 0.0, "{look}");
    }
}

#[test]
fn the_same_drag_turns_alike_at_60_and_144_hz() {
    // 300 px right in a quarter of a second, cut into frames of 60 Hz and
    // of 144 Hz: the turn summed over the frames is the same, half the
    // screen's shorter side times scale 1.
    let turned = |hertz: u32| {
        let mut input = input();
        let frames = hertz / 4;
        let seconds = 1.0 / hertz as f32;
        input.on_touch(1, TouchPhase::Started, Vec2::new(700.0, 300.0));
        derive(&mut input, seconds);
        (1..=frames)
            .map(|frame| {
                input.end_frame();
                let x = 700.0 + 300.0 * frame as f32 / frames as f32;
                input.on_touch(1, TouchPhase::Moved, Vec2::new(x, 300.0));
                derive(&mut input, seconds);
                input.action_axis("look_left", "look_right") * seconds
            })
            .sum::<f32>()
    };
    let (sixty, fast) = (turned(60), turned(144));
    assert!((sixty - 0.5).abs() < 1e-4, "{sixty}");
    assert!((fast - sixty).abs() < 1e-4, "{fast} against {sixty}");
}

#[test]
fn y_is_read_up_and_a_finger_elsewhere_does_not_look() {
    let mut input = input();
    input.on_touch(1, TouchPhase::Started, Vec2::new(800.0, 300.0));
    input.on_touch(2, TouchPhase::Started, Vec2::new(200.0, 500.0));
    derive(&mut input, SIXTIETH);
    input.end_frame();
    // Up the screen is up; the stick's finger slides far right.
    input.on_touch(1, TouchPhase::Moved, Vec2::new(800.0, 290.0));
    input.on_touch(2, TouchPhase::Moved, Vec2::new(500.0, 500.0));
    derive(&mut input, SIXTIETH);
    assert!((input.action("look_up").strength() - 1.0).abs() < 1e-4);
    assert_eq!(input.action("look_down").strength(), 0.0);
    assert_eq!(
        input.action("look_right").strength(),
        0.0,
        "the stick's finger"
    );
    assert_eq!(input.action("move_right").strength(), 1.0);
}

#[test]
fn two_fingers_in_the_half_read_the_faster_and_a_lift_ends_the_look() {
    let mut input = input();
    input.on_touch(1, TouchPhase::Started, Vec2::new(700.0, 100.0));
    input.on_touch(2, TouchPhase::Started, Vec2::new(800.0, 100.0));
    derive(&mut input, SIXTIETH);
    input.end_frame();
    input.on_touch(1, TouchPhase::Moved, Vec2::new(710.0, 100.0));
    input.on_touch(2, TouchPhase::Moved, Vec2::new(830.0, 100.0));
    // Lifting in the frame: what it moved before still counts.
    input.on_touch(2, TouchPhase::Ended, Vec2::new(830.0, 100.0));
    derive(&mut input, SIXTIETH);
    assert!((input.action("look_right").strength() - 3.0).abs() < 1e-4);
    input.end_frame();
    derive(&mut input, SIXTIETH);
    assert_eq!(input.action("look_right").strength(), 0.0);
}

#[test]
fn a_resize_mid_drag_is_not_a_turn() {
    let mut input = input();
    input.on_touch(1, TouchPhase::Started, Vec2::new(800.0, 300.0));
    derive(&mut input, SIXTIETH);
    input.end_frame();
    // Turned to portrait under a still finger, which the platform then
    // reports at the new screen's pixels.
    input.set_screen(Vec2::new(600.0, 1200.0));
    input.on_touch(1, TouchPhase::Moved, Vec2::new(300.0, 800.0));
    derive(&mut input, SIXTIETH);
    assert_eq!(input.action("look_left").strength(), 0.0);
    assert_eq!(input.action("look_down").strength(), 0.0);
    // Its next move is a drag, on the new screen.
    input.end_frame();
    input.on_touch(1, TouchPhase::Moved, Vec2::new(360.0, 800.0));
    derive(&mut input, SIXTIETH);
    assert!((input.action("look_right").strength() - 6.0).abs() < 1e-4);
}

#[test]
fn no_screen_no_frame_time_or_no_scale_reads_nothing() {
    let mut input = Input::new();
    input.on_touch(1, TouchPhase::Started, Vec2::new(800.0, 300.0));
    input.on_touch(1, TouchPhase::Moved, Vec2::new(900.0, 300.0));
    derive(&mut input, SIXTIETH);
    assert_eq!(input.action("look_right").strength(), 0.0, "no screen");
    input.set_screen(SCREEN);
    derive(&mut input, 0.0);
    assert_eq!(input.action("look_right").strength(), 0.0, "no frame time");
    let bad = Binding::TouchDrag {
        zone: TouchZone::RightHalf,
        axis: MouseAxis::X,
        direction: Direction::Positive,
        scale: f32::NAN,
    };
    input.set_frame_seconds(SIXTIETH);
    assert_eq!(input.binding_value(bad), 0.0);
}

#[test]
fn a_drag_is_a_motion_not_a_control_to_hold_or_press() {
    let look = drag(MouseAxis::X, Direction::Positive);
    assert!(look.is_motion());
    let mut map = map();
    assert!(!crate::input::drive_action(
        &mut input(),
        &map,
        "look_right",
        true
    ));
    // One control whatever its scale.
    let faster = Binding::TouchDrag {
        zone: TouchZone::RightHalf,
        axis: MouseAxis::X,
        direction: Direction::Positive,
        scale: 2.0,
    };
    map.bind("look_right", faster);
    assert_eq!(map.bindings("look_right"), &[faster]);
    assert_ne!(look, faster, "a new sensitivity is a change to save");
}

#[test]
fn a_drag_reads_from_a_file_and_a_bad_scale_is_refused() {
    let text = r#"(version: 1, actions: {
        "look_right": (bindings: [TouchDrag(zone: RightHalf, axis: X, direction: Positive, scale: 1.0)]),
    })"#;
    let map = ActionMap::from_ron(text, Path::new("x")).expect("parses");
    assert_eq!(
        map.bindings("look_right"),
        &[drag(MouseAxis::X, Direction::Positive)]
    );
    let again = ActionMap::from_ron(&map.to_ron().expect("writes"), Path::new("y"));
    assert_eq!(again.expect("reads back"), map);
    for scale in ["0.0", "-1.0", "inf", "NaN"] {
        let text = text.replace("scale: 1.0", &format!("scale: {scale}"));
        let refused = ActionMap::from_ron(&text, Path::new("x"));
        assert!(
            matches!(
                refused,
                Err(MapError::BadMotionScale { ref action, .. }) if action == "look_right"
            ),
            "scale {scale}"
        );
    }
    let off = text.replace(
        "RightHalf",
        "Area(left: 60, top: 0, width: 50, height: 100)",
    );
    assert!(matches!(
        ActionMap::from_ron(&off, Path::new("x")),
        Err(MapError::BadTouchArea { .. })
    ));
}
