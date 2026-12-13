//! The HUD size row: stepped it is the UI's scale from the next frame,
//! dragged from the pointer's release; Back keeps only what the player
//! chose, and the next run's start puts it back.

use fanalor_scene::{UiLayout, UiSlider};

use super::*;
use crate::options::{UiSettings, UI_OPTIONS_FILE};
use crate::MouseButton;

/// The desktop window every harness opens on.
const DESKTOP: Vec2 = Vec2::new(1280.0, 720.0);

fn hud_size(h: &Harness) -> f32 {
    h.session.controls().scale()
}

fn slider_value(h: &Harness) -> f32 {
    let slider = named(h.session.world(), "HUD size");
    h.session
        .world()
        .get::<UiSlider>(slider)
        .expect("a slider")
        .value
}

/// The rect of the part called `name` on the screen, in pixels, laid out
/// at `scale` pixels a point as the frame is.
fn pixel_rect(h: &Harness, name: &str, scale: f32) -> fanalor_scene::ui::Rect {
    let world = h.session.world();
    let rect = UiLayout::from_world(world, DESKTOP / scale)
        .rect(named(world, name))
        .unwrap_or_else(|| panic!("{name:?} is laid out"));
    fanalor_scene::ui::Rect::new(rect.min * scale, rect.max * scale)
}

#[test]
fn stepping_to_the_top_keeps_the_panel_on_screen_and_back_keeps_it() {
    let dir = fanalor_testkit::scratch_root();
    let mut h = harness(&dir);
    assert_eq!(label(h.session.world(), "HUD size"), "HUD size 100%");
    let slider = named(h.session.world(), "HUD size");
    h.session.focus(Some(slider));
    // A step is 0.05 and applies at once; the slider stops at 1.15.
    tap(&mut h.session, KeyCode::ArrowRight);
    assert!((hud_size(&h) - 1.05).abs() < 1e-6, "{}", hud_size(&h));
    for _ in 0..5 {
        tap(&mut h.session, KeyCode::ArrowRight);
    }
    assert_eq!(hud_size(&h), 1.15, "to a ten-thousandth: exactly 1.15");
    assert_eq!(label(h.session.world(), "HUD size"), "HUD size 115%");

    // At 1.15 the 520 × 620-point panel is 598 × 713 pixels, inside the
    // 1280 × 720 window: Back and the tabs with it.
    let screen = fanalor_scene::ui::Rect::new(Vec2::ZERO, DESKTOP);
    for part in ["Options", "Back", "Display tab", "Controls tab"] {
        let rect = pixel_rect(&h, part, 1.15);
        assert!(
            screen.contains(rect.min) && screen.contains(rect.max - Vec2::splat(0.01)),
            "{part}: {rect:?}"
        );
    }

    press(&mut h, "Back");
    assert!(h.screen.borrow().is_none(), "Back closes the screen");
    let saves = crate::Saves::in_dir(&dir);
    let text = saves
        .read_text(UI_OPTIONS_FILE)
        .expect("reads")
        .expect("kept");
    assert!(text.contains("scale: 1.15"), "{text}");

    // The next run: `Settings::apply_saved` in its first tick puts the
    // HUD size back, though the display and volumes were never kept.
    let removed = saves
        .remove_file(crate::options::OPTIONS_FILE)
        .expect("removes");
    assert!(removed, "Back kept the display and volumes too");
    let mut started = false;
    let app = App::default().with_save_dir(&dir).with_update(move |tick| {
        if !std::mem::replace(&mut started, true) {
            assert!(Settings::apply_saved(tick).is_none(), "no display kept");
            assert_eq!(tick.ui.scale(), 1.15, "the HUD size applied");
        }
    });
    let mut next = Headless::new(app).with_screen(DESKTOP);
    next.step(1, FRAME);
    assert_eq!(next.controls().scale(), 1.15);
}

#[test]
fn a_kept_scale_out_of_range_is_refused_and_answered_as_none() {
    let dir = fanalor_testkit::scratch_root();
    crate::Saves::in_dir(&dir)
        .write_text(UI_OPTIONS_FILE, "(version: 1, scale: 40.0)")
        .expect("writes");
    let answered = Rc::new(RefCell::new(None));
    let seen = answered.clone();
    let app = App::default().with_save_dir(&dir).with_update(move |tick| {
        *seen.borrow_mut() = Some(UiSettings::apply_saved(tick));
    });
    let mut session = Headless::new(app).with_screen(DESKTOP);
    session.step(1, FRAME);
    assert_eq!(session.controls().scale(), 1.0);
    assert_eq!(*answered.borrow(), Some(None), "nothing was applied");
}

#[test]
fn a_held_drag_never_rescales_and_its_release_applies_once() {
    // Every pixel of the track, three frames each, with the button held:
    // the scale stays 1 — the panel does not grow under the pointer, so
    // no pixel can point at two values in turn — while the slider and its
    // label follow the pointer. Let go 90 % along, 0.5 + 0.9 × 0.65 snaps
    // to 1.1, which applies, and holds.
    let scratch = fanalor_testkit::scratch_root();
    let mut h = harness(&scratch);
    let track = pixel_rect(&h, "HUD size", 1.0);
    let y = track.center().y;
    let first = (track.min.x.ceil() as i32) + 1;
    let last = track.max.x.floor() as i32 - 1;
    h.session
        .input_mut()
        .on_cursor_moved(Vec2::new(first as f32, y));
    h.session
        .input_mut()
        .on_mouse_button(MouseButton::Left, true);
    h.session.step(1, FRAME);
    for x in first..=last {
        h.session
            .input_mut()
            .on_cursor_moved(Vec2::new(x as f32, y));
        for _ in 0..3 {
            h.session.step(1, FRAME);
            assert_eq!(hud_size(&h), 1.0, "held at pixel {x}");
        }
        let value = slider_value(&h);
        let words = format!("HUD size {:.0}%", value * 100.0);
        assert_eq!(label(h.session.world(), "HUD size"), words, "pixel {x}");
    }
    let at = track.min.x + 0.9 * track.size().x;
    h.session.input_mut().on_cursor_moved(Vec2::new(at, y));
    h.session.step(1, FRAME);
    assert_eq!(hud_size(&h), 1.0, "still held");
    h.session
        .input_mut()
        .on_mouse_button(MouseButton::Left, false);
    h.session.step(1, FRAME);
    assert_eq!(hud_size(&h), 1.1, "applied on release");
    for _ in 0..10 {
        h.session.step(1, FRAME);
        assert_eq!(hud_size(&h), 1.1, "and holds");
    }
    assert_eq!(label(h.session.world(), "HUD size"), "HUD size 110%");
}

#[test]
fn a_scale_the_game_set_is_shown_within_the_slider_and_not_kept() {
    // The game set 2.0 before opening the screen: the slider stops at its
    // 1.15 and the label says what the slider shows. Leaving keeps
    // nothing: the player chose no HUD size.
    let dir = fanalor_testkit::scratch_root();
    let screen: Shared = Rc::new(RefCell::new(None));
    let held = screen.clone();
    let mut opened = false;
    let app = App::default().with_save_dir(&dir).with_update(move |tick| {
        let mut slot = held.borrow_mut();
        if !std::mem::replace(&mut opened, true) {
            tick.ui.set_scale(2.0);
            let config = OptionsConfig::default();
            *slot = Some(OptionsScreen::open(tick, &config).expect("opens"));
            return;
        }
        if let Some(open) = slot.as_mut() {
            if open.update(tick) == Outcome::Closed {
                *slot = None;
            }
        }
    });
    let mut session = Headless::new(app).with_screen(DESKTOP);
    session.step(2, FRAME);
    let mut h = Harness { session, screen };
    assert_eq!(slider_value(&h), 1.15);
    assert_eq!(label(h.session.world(), "HUD size"), "HUD size 115%");
    tap(&mut h.session, KeyCode::Escape);
    assert!(h.screen.borrow().is_none(), "Escape closes the screen");
    assert_eq!(hud_size(&h), 2.0, "the game's scale stands");
    let saves = crate::Saves::in_dir(&dir);
    assert!(
        UiSettings::load(&saves).expect("reads").is_none(),
        "not kept"
    );
}
