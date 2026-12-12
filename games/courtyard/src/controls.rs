//! The HUD's controls line, the screen-space text named [`CONTROLS`]: the
//! keys' and the mouse's to begin with, the touch screen's from the first
//! finger on it, and the keys' again from the next key or pad button — the
//! line names what the player last played with (stage 171).
//!
//! Not a mouse button: a mouse alone cannot walk, so a click is no sign
//! the player left the touch screen, and a platform may click for a tap
//! (Windows can promote one to a left button's press, which winit 0.30's
//! Windows backend passes on unasked). Not the mouse's motion either, for
//! the same reason and because a nudged mouse is no choice.

use fanalor_core::{Binding, Input};
use fanalor_ecs::World;
use fanalor_scene::{Name, Text};

/// The HUD text the line is written into.
pub const CONTROLS: &str = "Controls";

/// The keyboard's and the mouse's line, which the scene starts with.
pub const KEYS: &str = "WASD walk   Shift run   E tag   click: mouse look   Esc: let the cursor go";

/// The touch screen's line, as `assets/default.input.ron` binds it: the
/// stick in the bottom-left corner, run at a full push; the look by a
/// finger dragged on the right half; the tag button low in that half.
pub const TOUCH: &str = "Left thumb: walk, push far to run   Drag right: look   Tap low right: tag";

/// The line `input` asks for this frame: [`TOUCH`] if a finger went down
/// in it, else [`KEYS`] if a key, a pad button or a stick past half way
/// did; `None` if nothing did, the line kept. A frame with both is the
/// finger's: the line follows the screen being touched.
pub fn asked(input: &Input) -> Option<&'static str> {
    if input.touches().iter().any(|touch| touch.began) {
        return Some(TOUCH);
    }
    let pads = input.pads();
    let keys = matches!(input.pressed_binding(), Some(Binding::Key(_)))
        || pads.pressed_button().is_some()
        || pads.pushed_axis().is_some();
    keys.then_some(KEYS)
}

/// Writes the line `input` asks for ([`asked`]) into the [`CONTROLS`]
/// text, if the scene has one; a frame that asks for none, or for the
/// line already shown, touches nothing — so the scene's own line stands
/// until the first finger.
pub fn show(world: &mut World, input: &Input) {
    let Some(line) = asked(input) else {
        return;
    };
    let text = world
        .query::<Name>()
        .find(|(_, name)| name.as_str() == CONTROLS)
        .map(|(entity, _)| entity);
    if let Some(text) = text.and_then(|entity| world.get_mut::<Text>(entity)) {
        if text.content != line {
            text.content = line.to_owned();
        }
    }
}

#[cfg(test)]
mod tests {
    use fanalor_core::input::TouchPhase;
    use fanalor_core::{KeyCode, MouseButton, PadAxis, PadButton};
    use fanalor_render::glam::Vec2;

    use super::*;

    fn controls(world: &mut World, content: &str) -> fanalor_ecs::Entity {
        let text = world.spawn();
        world.insert(text, Name::new(CONTROLS));
        world.insert(
            text,
            Text {
                content: content.to_owned(),
                ..Text::default()
            },
        );
        text
    }

    fn line(world: &World, text: fanalor_ecs::Entity) -> &str {
        &world.get::<Text>(text).expect("kept").content
    }

    #[test]
    fn a_finger_asks_for_the_touch_line_and_a_key_or_a_pad_for_the_keys() {
        let mut input = Input::new();
        assert_eq!(asked(&input), None, "nothing happened");

        input.on_touch(1, TouchPhase::Started, Vec2::new(100.0, 400.0));
        assert_eq!(asked(&input), Some(TOUCH));
        input.end_frame();
        // Held, it went down in an earlier frame: no new word.
        input.on_touch(1, TouchPhase::Moved, Vec2::new(120.0, 400.0));
        assert_eq!(asked(&input), None);
        input.on_touch(1, TouchPhase::Ended, Vec2::new(120.0, 400.0));
        input.end_frame();

        input.on_key(KeyCode::KeyW, true, false);
        assert_eq!(asked(&input), Some(KEYS));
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
        assert_eq!(asked(&input), Some(KEYS));
        input.end_frame();
        input.on_pad_axis(0, PadAxis::LeftStickX, 0.9);
        assert_eq!(asked(&input), Some(KEYS), "a stick pushed past half way");
        input.end_frame();

        // A finger and a key in one frame: the finger's.
        input.on_touch(2, TouchPhase::Started, Vec2::new(100.0, 400.0));
        input.on_key(KeyCode::KeyE, true, false);
        assert_eq!(asked(&input), Some(TOUCH));
    }

    #[test]
    fn the_line_follows_what_was_last_played_with_and_is_kept_between() {
        let mut world = World::new();
        let text = controls(&mut world, KEYS);
        let mut input = Input::new();

        show(&mut world, &input);
        assert_eq!(line(&world, text), KEYS, "the scene's line until a finger");

        input.on_touch(1, TouchPhase::Started, Vec2::new(100.0, 400.0));
        show(&mut world, &input);
        assert_eq!(line(&world, text), TOUCH);
        input.end_frame();
        input.on_touch(1, TouchPhase::Ended, Vec2::new(100.0, 400.0));
        show(&mut world, &input);
        input.end_frame();
        show(&mut world, &input);
        assert_eq!(line(&world, text), TOUCH, "kept once the finger lifts");

        input.on_mouse_button(MouseButton::Left, true);
        show(&mut world, &input);
        assert_eq!(line(&world, text), TOUCH, "a click is not a word");
        input.end_frame();

        input.on_key(KeyCode::KeyD, true, false);
        show(&mut world, &input);
        assert_eq!(line(&world, text), KEYS);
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
        assert_eq!(line(&world, other), Text::default().content);
    }
}
