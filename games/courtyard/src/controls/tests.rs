use fanalor_core::input::TouchPhase;
use fanalor_core::{KeyCode, MouseButton, PadAxis, PadButton};
use fanalor_ecs::Entity;
use fanalor_render::glam::Vec2;

use super::*;

/// A controls line as the scene generator makes it: the keys' words in
/// the keys' place.
fn controls(world: &mut World) -> Entity {
    let text = world.spawn();
    world.insert(text, Name::new(CONTROLS));
    world.insert(
        text,
        Text {
            content: KEYS.to_owned(),
            ..Text::default()
        },
    );
    world.insert(text, Line::Keys.place());
    text
}

/// What `text` shows: its words, its wrap and its place.
fn shown(world: &World, text: Entity) -> (String, Option<f32>, UiRect) {
    let words = world.get::<Text>(text).expect("kept");
    let place = world.get::<UiRect>(text).expect("placed");
    (words.content.clone(), words.max_width, *place)
}

fn line(line: Line) -> (String, Option<f32>, UiRect) {
    (line.text().to_owned(), line.max_width(), line.place())
}

#[test]
fn a_finger_asks_for_the_touch_line_a_key_for_the_keys_and_a_pad_for_its_own() {
    let mut input = Input::new();
    assert_eq!(asked(&input), None, "nothing happened");

    input.on_touch(1, TouchPhase::Started, Vec2::new(100.0, 400.0));
    assert_eq!(asked(&input), Some(Line::Touch));
    input.end_frame();
    // Held, it went down in an earlier frame: no new word.
    input.on_touch(1, TouchPhase::Moved, Vec2::new(120.0, 400.0));
    assert_eq!(asked(&input), None);
    input.on_touch(1, TouchPhase::Ended, Vec2::new(120.0, 400.0));
    input.end_frame();

    input.on_key(KeyCode::KeyW, true, false);
    assert_eq!(asked(&input), Some(Line::Keys));
    input.end_frame();
    // A repeat is no press.
    input.on_key(KeyCode::KeyW, true, true);
    assert_eq!(asked(&input), None);
    input.end_frame();

    // A click and the mouse's motion are not a word.
    input.on_mouse_button(MouseButton::Left, true);
    input.on_mouse_motion(Vec2::new(40.0, 0.0));
    assert_eq!(asked(&input), None);
    input.end_frame();

    input.on_pad_button(0, PadButton::South, true);
    assert_eq!(asked(&input), Some(Line::Pad));
    input.end_frame();
    // Held, no new word; let go, none either.
    assert_eq!(asked(&input), None);
    input.on_pad_button(0, PadButton::South, false);
    assert_eq!(asked(&input), None);
    input.end_frame();
    // A stick under half way is a nudge, not a word.
    input.on_pad_axis(0, PadAxis::LeftStickX, 0.4);
    assert_eq!(asked(&input), None, "a stick at 0.4");
    input.end_frame();
    input.on_pad_axis(0, PadAxis::LeftStickX, 0.9);
    assert_eq!(asked(&input), Some(Line::Pad), "a stick at 0.9");
    input.end_frame();
    input.on_pad_axis(0, PadAxis::LeftStickX, 0.0);
    input.end_frame();
    // The trigger that runs.
    input.on_pad_button(0, PadButton::LeftTrigger, true);
    assert_eq!(asked(&input), Some(Line::Pad));
    input.end_frame();

    // A key and a pad in one frame: the keys'.
    input.on_pad_button(0, PadButton::West, true);
    input.on_key(KeyCode::KeyA, true, false);
    assert_eq!(asked(&input), Some(Line::Keys));
    input.end_frame();

    // A finger with a key and a pad in one frame: the finger's.
    input.on_touch(2, TouchPhase::Started, Vec2::new(100.0, 400.0));
    input.on_key(KeyCode::KeyE, true, false);
    input.on_pad_button(0, PadButton::East, true);
    assert_eq!(asked(&input), Some(Line::Touch));
}

#[test]
fn the_line_follows_what_was_last_played_with_and_is_kept_between() {
    let mut world = World::new();
    let text = controls(&mut world);
    let mut input = Input::new();

    show(&mut world, &input);
    assert_eq!(
        shown(&world, text),
        line(Line::Keys),
        "the scene's line until a finger"
    );

    input.on_touch(1, TouchPhase::Started, Vec2::new(100.0, 400.0));
    show(&mut world, &input);
    assert_eq!(shown(&world, text), line(Line::Touch));
    input.end_frame();
    input.on_touch(1, TouchPhase::Ended, Vec2::new(100.0, 400.0));
    show(&mut world, &input);
    input.end_frame();
    show(&mut world, &input);
    assert_eq!(
        shown(&world, text),
        line(Line::Touch),
        "kept once the finger lifts"
    );

    input.on_mouse_button(MouseButton::Left, true);
    show(&mut world, &input);
    assert_eq!(
        shown(&world, text),
        line(Line::Touch),
        "a click is not a word"
    );
    input.end_frame();

    input.on_key(KeyCode::KeyD, true, false);
    show(&mut world, &input);
    assert_eq!(shown(&world, text), line(Line::Keys), "back where it was");
    input.end_frame();

    // A pad: its line, in the keys' place, kept while the pad is held and
    // after; a finger takes it to the touch line, a pad back, a key home.
    input.on_pad_button(0, PadButton::RightTrigger, true);
    show(&mut world, &input);
    assert_eq!(shown(&world, text), line(Line::Pad));
    input.end_frame();
    for _ in 0..60 {
        show(&mut world, &input);
        input.end_frame();
    }
    assert_eq!(shown(&world, text), line(Line::Pad), "kept 60 frames");
    input.on_touch(3, TouchPhase::Started, Vec2::new(100.0, 400.0));
    show(&mut world, &input);
    assert_eq!(shown(&world, text), line(Line::Touch));
    input.end_frame();
    input.on_pad_axis(0, PadAxis::RightStickY, -0.8);
    show(&mut world, &input);
    assert_eq!(
        shown(&world, text),
        line(Line::Pad),
        "a stick past half way"
    );
    input.end_frame();
    input.on_key(KeyCode::KeyW, true, false);
    show(&mut world, &input);
    assert_eq!(shown(&world, text), line(Line::Keys));
}

#[test]
fn the_pad_line_names_the_pad_s_bindings_in_the_keys_place() {
    // Every control it names is bound to what it says, in the shipped map.
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/default.input.ron");
    let ron = std::fs::read_to_string(&path).expect("the shipped map reads");
    let map = fanalor_core::ActionMap::from_ron(&ron, &path).expect("the shipped map loads");
    let bound = |action: &str, binding: Binding| map.bindings(action).contains(&binding);
    use fanalor_core::Binding::{Pad, PadAxis as Axis};
    use fanalor_core::Direction::{Negative, Positive};
    assert!(PAD.contains("Left stick walk"));
    for (action, axis, way) in [
        ("move_forward", PadAxis::LeftStickY, Positive),
        ("move_back", PadAxis::LeftStickY, Negative),
        ("move_left", PadAxis::LeftStickX, Negative),
        ("move_right", PadAxis::LeftStickX, Positive),
    ] {
        assert!(bound(action, Axis(axis, way)), "{action}");
    }
    assert!(PAD.contains("L trigger run"));
    assert!(bound("run", Pad(PadButton::LeftTrigger)));
    assert!(PAD.contains("Right stick look"));
    for (action, axis, way) in [
        ("look_left", PadAxis::RightStickX, Negative),
        ("look_right", PadAxis::RightStickX, Positive),
        ("look_up", PadAxis::RightStickY, Positive),
        ("look_down", PadAxis::RightStickY, Negative),
    ] {
        assert!(bound(action, Axis(axis, way)), "{action}");
    }
    assert!(PAD.contains("R trigger tag"));
    assert!(bound("tag", Pad(PadButton::RightTrigger)));
    assert!(PAD.contains("Start options"));
    assert!(bound("options", Pad(PadButton::Start)));

    // In the keys' place, never wrapped: the bottom-left is free while
    // the thumbs are on a pad, and a wrapped line there would hang below
    // the screen's foot.
    assert_eq!(Line::Pad.place(), Line::Keys.place());
    assert_eq!(Line::Pad.max_width(), None);
    assert_ne!(Line::Pad.text(), Line::Keys.text());
}

#[test]
fn the_touch_line_is_off_the_thumbs_and_wraps_beside_the_minimap() {
    let touch = Line::Touch.place();
    // Top edge under the gem count (16 + 34 points), foot at the minimap's
    // (16 + 200): nowhere near the bottom corners.
    assert_eq!(touch.anchor_min.y, 0.0);
    assert_eq!(touch.anchor_max.y, 0.0);
    assert!(touch.offset_min.y > 50.0 && touch.offset_max.y <= 216.0);
    // Stretched across, stopping 16 points short of the minimap's left
    // edge (16 + 200 in from the right), so it wraps there.
    assert_eq!((touch.anchor_min.x, touch.anchor_max.x), (0.0, 1.0));
    assert_eq!(touch.offset_max.x, -232.0);
    assert!(Line::Touch.max_width().is_some());
    // The keys' line is the scene's: bottom-left, never wrapped.
    let keys = Line::Keys.place();
    assert_eq!((keys.anchor_min, keys.anchor_max), (Vec2::Y, Vec2::Y));
    assert_eq!(Line::Keys.max_width(), None);
}

#[test]
fn a_scene_with_no_controls_line_is_left_alone() {
    let mut world = World::new();
    let other = world.spawn();
    world.insert(other, Name::new("Gems"));
    world.insert(other, Text::default());
    let mut input = Input::new();
    input.on_touch(1, TouchPhase::Started, Vec2::new(100.0, 400.0));
    show(&mut world, &input);
    assert_eq!(
        world.get::<Text>(other).expect("kept").content,
        Text::default().content
    );
}
