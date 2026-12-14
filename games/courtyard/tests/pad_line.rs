//! The HUD's controls line through the whole game on a 1200 × 600
//! screen, headless: the keys' on the first frame, the pad's from a pad
//! button, in the keys' place and no wider than the keys' line — so it
//! fits wherever that one does — the keys' again from a key.

use courtyard::controls::{Line, CONTROLS, KEYS, PAD};
use fanalor_core::{Headless, KeyCode, PadAxis, PadButton};
use fanalor_scene::{Text, UiRect};

#[path = "support/session.rs"]
mod session;

use session::{named, FRAME};

fn shown(session: &Headless) -> (String, Option<f32>, UiRect) {
    let world = session.world();
    let line = named(world, CONTROLS);
    let text = world.get::<Text>(line).expect("a text");
    let place = world.get::<UiRect>(line).expect("placed");
    (text.content.clone(), text.max_width, *place)
}

fn line(line: Line) -> (String, Option<f32>, UiRect) {
    (line.text().to_owned(), line.max_width(), line.place())
}

/// How wide `words` are set in the controls line's own style, in points.
fn width(session: &Headless, words: &str) -> f32 {
    let world = session.world();
    let text = Text {
        content: words.to_owned(),
        ..world
            .get::<Text>(named(world, CONTROLS))
            .expect("a text")
            .clone()
    };
    let fonts = session.fonts().expect("the texts' faces");
    let bounds = fanalor_scene::text::shape::bounds(&text, fonts).expect("a face");
    bounds.max.x - bounds.min.x
}

#[test]
fn a_pad_shows_its_line_in_the_keys_place_and_a_key_brings_the_keys_back() {
    let mut session = session::open(session::app(), 1200, 600);
    session.step(1, FRAME);
    assert_eq!(shown(&session), line(Line::Keys), "the first frame's");

    let (keys, pad) = (width(&session, KEYS), width(&session, PAD));
    assert!(
        pad <= keys,
        "the pad's line is {pad} points, the keys' {keys}"
    );

    session.input_mut().on_pad_button(0, PadButton::South, true);
    session.step(1, FRAME);
    assert_eq!(shown(&session), line(Line::Pad));
    session
        .input_mut()
        .on_pad_button(0, PadButton::South, false);
    session.step(30, FRAME);
    assert_eq!(shown(&session), line(Line::Pad), "kept");

    session.input_mut().on_key(KeyCode::KeyW, true, false);
    session.step(1, FRAME);
    session.input_mut().on_key(KeyCode::KeyW, false, false);
    assert_eq!(shown(&session), line(Line::Keys));

    // The right stick pushed most of the way, as a look does.
    session
        .input_mut()
        .on_pad_axis(0, PadAxis::RightStickX, 0.8);
    session.step(1, FRAME);
    assert_eq!(shown(&session), line(Line::Pad));
}
