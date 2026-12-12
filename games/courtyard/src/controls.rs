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
//!
//! The keys' line sits where the scene puts it, along the bottom-left; the
//! touch screen's goes up under the gem count, out from under the left
//! thumb, and wraps beside the minimap on a narrow screen.

use fanalor_core::{Binding, Input};
use fanalor_ecs::World;
use fanalor_render::glam::Vec2;
use fanalor_scene::{Name, Text, UiRect};

/// The HUD text the line is written into.
pub const CONTROLS: &str = "Controls";

/// The keyboard's and the mouse's line, which the scene starts with.
pub const KEYS: &str = "WASD walk   Shift run   E tag   click: mouse look   Esc: let the cursor go";

/// The touch screen's line, as `assets/default.input.ron` binds it: the
/// stick in the bottom-left corner, run at a full push; the look by a
/// finger dragged on the right half; the tag button low in that half.
pub const TOUCH: &str = "Left thumb: walk, push far to run   Drag right: look   Tap low right: tag";

/// The widest the touch line runs before it wraps, in points: the keys'
/// line's own box, on a screen wide enough.
const TOUCH_WIDTH: f32 = 720.0;

/// Which controls the line names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Line {
    /// The keys and the mouse: [`KEYS`], where the scene puts it.
    Keys,
    /// A touch screen: [`TOUCH`], under the gem count.
    Touch,
}

impl Line {
    /// Its words.
    pub fn text(self) -> &'static str {
        match self {
            Self::Keys => KEYS,
            Self::Touch => TOUCH,
        }
    }

    /// Where it sits. The keys' line along the bottom-left, 16 points in,
    /// as the scene generator places it. The touch line from 16 points in
    /// to 16 short of the minimap (200 points wide, 16 in from the
    /// top-right), from under the gem count (34 points tall, 16 down) to
    /// the minimap's foot — off the bottom corners the thumbs cover.
    pub fn place(self) -> UiRect {
        match self {
            Self::Keys => UiRect::pinned(
                Vec2::new(0.0, 1.0),
                Vec2::new(16.0, -16.0),
                Vec2::new(720.0, 24.0),
            ),
            Self::Touch => UiRect {
                anchor_min: Vec2::ZERO,
                anchor_max: Vec2::new(1.0, 0.0),
                offset_min: Vec2::new(16.0, 58.0),
                offset_max: Vec2::new(-232.0, 216.0),
                slot: 0,
            },
        }
    }

    /// Where it wraps: the keys' line never (the scene's), the touch line
    /// at its box's width, at most [`TOUCH_WIDTH`].
    pub fn max_width(self) -> Option<f32> {
        match self {
            Self::Keys => None,
            Self::Touch => Some(TOUCH_WIDTH),
        }
    }
}

/// The line `input` asks for this frame: [`Line::Touch`] if a finger went
/// down in it, else [`Line::Keys`] if a key, a pad button or a stick past
/// half way did; `None` if nothing did, the line kept. A frame with both
/// is the finger's: the line follows the screen being touched.
pub fn asked(input: &Input) -> Option<Line> {
    if input.touches().iter().any(|touch| touch.began) {
        return Some(Line::Touch);
    }
    let pads = input.pads();
    let keys = matches!(input.pressed_binding(), Some(Binding::Key(_)))
        || pads.pressed_button().is_some()
        || pads.pushed_axis().is_some();
    keys.then_some(Line::Keys)
}

/// Shows the line `input` asks for ([`asked`]) in the [`CONTROLS`] text,
/// if the scene has one: its words, its wrap and, if the text has a
/// `UiRect`, its place. A frame that asks for none, or for the line
/// already shown, touches nothing — so the scene's own line stands until
/// the first finger.
pub fn show(world: &mut World, input: &Input) {
    let Some(line) = asked(input) else {
        return;
    };
    let Some(entity) = world
        .query::<Name>()
        .find(|(_, name)| name.as_str() == CONTROLS)
        .map(|(entity, _)| entity)
    else {
        return;
    };
    let Some(text) = world.get_mut::<Text>(entity) else {
        return;
    };
    if text.content != line.text() {
        text.content = line.text().to_owned();
    }
    if text.max_width != line.max_width() {
        text.max_width = line.max_width();
    }
    if let Some(place) = world.get_mut::<UiRect>(entity) {
        if *place != line.place() {
            *place = line.place();
        }
    }
}

#[cfg(test)]
mod tests;
