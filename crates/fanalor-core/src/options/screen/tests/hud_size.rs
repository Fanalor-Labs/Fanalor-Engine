//! The HUD size row: stepped it is the UI's scale from the next frame,
//! dragged from the pointer's release; Back keeps only what the player
//! chose, and the next run's start puts it back.

use fanalor_scene::{UiLayout, UiSlider};

use super::*;
use crate::options::OPTIONS_FILE;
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
    let text = saves.read_text(OPTIONS_FILE).expect("reads").expect("kept");
    assert!(text.contains("version: 2"), "{text}");
    assert!(text.contains("ui_scale: Some(1.15)"), "{text}");

    // The next run: `Settings::apply_saved` in its first tick puts the
    // HUD size back with the display and volumes, and answers it.
    let mut started = false;
    let app = App::default().with_save_dir(&dir).with_update(move |tick| {
        if !std::mem::replace(&mut started, true) {
            let applied = Settings::apply_saved(tick).expect("kept");
            assert_eq!(applied.ui_scale, Some(1.15));
            assert_eq!(tick.ui.scale(), 1.15, "the HUD size applied");
        }
    });
    let mut next = Headless::new(app).with_screen(DESKTOP);
    next.step(1, FRAME);
    assert_eq!(next.controls().scale(), 1.15);
}

#[test]
fn a_kept_scale_out_of_range_is_refused_and_answered_as_the_one_it_has() {
    let dir = fanalor_testkit::scratch_root();
    crate::Saves::in_dir(&dir)
        .write_text(OPTIONS_FILE, "(version: 2, ui_scale: Some(40.0))")
        .expect("writes");
    let answered = Rc::new(RefCell::new(None));
    let seen = answered.clone();
    let app = App::default().with_save_dir(&dir).with_update(move |tick| {
        *seen.borrow_mut() = Settings::apply_saved(tick).map(|s| s.ui_scale);
    });
    let mut session = Headless::new(app).with_screen(DESKTOP);
    session.step(1, FRAME);
    assert_eq!(session.controls().scale(), 1.0);
    assert_eq!(
        *answered.borrow(),
        Some(Some(1.0)),
        "the scale it has, not 40"
    );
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
    // 1.15 and the label says what the slider shows. Leaving keeps the
    // HUD as authored: the player chose no HUD size.
    let dir = fanalor_testkit::scratch_root();
    let mut h = game_harness(&dir, 2.0);
    assert_eq!(slider_value(&h), 1.15);
    assert_eq!(label(h.session.world(), "HUD size"), "HUD size 115%");
    tap(&mut h.session, KeyCode::Escape);
    assert!(h.screen.borrow().is_none(), "Escape closes the screen");
    assert_eq!(hud_size(&h), 2.0, "the game's scale stands");
    let saves = crate::Saves::in_dir(&dir);
    let kept = Settings::load(&saves).expect("reads").expect("kept");
    assert_eq!(kept.ui_scale, None, "the game's 2.0 is not kept");
}

#[test]
fn a_kept_hud_size_the_player_did_not_touch_is_kept_again_in_one_file() {
    // 0.5's pair: the display in a version 1 options file, the HUD size
    // beside it. Opened and left by Back, the screen writes version 2
    // holding the 1.25 the player chose then, and the second file goes.
    let dir = fanalor_testkit::scratch_root();
    let saves = crate::Saves::in_dir(&dir);
    saves
        .write_text(OPTIONS_FILE, "(version: 1, vsync: false)")
        .expect("writes");
    saves
        .write_text("ui.settings.ron", "(version: 1, scale: 1.25)")
        .expect("writes");
    let mut h = harness(&dir);
    press(&mut h, "Back");
    assert!(h.screen.borrow().is_none(), "Back closes the screen");
    let text = saves.read_text(OPTIONS_FILE).expect("reads").expect("kept");
    assert!(text.contains("version: 2"), "{text}");
    assert!(text.contains("ui_scale: Some(1.25)"), "{text}");
    assert_eq!(saves.read_text("ui.settings.ron").expect("reads"), None);
}

#[test]
fn a_hud_size_kept_alone_is_carried_into_the_one_file() {
    // 0.5 kept the HUD size alone when its options did not write; the
    // screen's next save keeps it in version 2.
    let dir = fanalor_testkit::scratch_root();
    let saves = crate::Saves::in_dir(&dir);
    saves
        .write_text("ui.settings.ron", "(version: 1, scale: 1.25)")
        .expect("writes");
    let mut h = harness(&dir);
    press(&mut h, "Back");
    let text = saves.read_text(OPTIONS_FILE).expect("reads").expect("kept");
    assert!(text.contains("ui_scale: Some(1.25)"), "{text}");
    assert_eq!(saves.read_text("ui.settings.ron").expect("reads"), None);
}

#[test]
fn the_games_1_25_survives_a_volume_only_save_and_a_restart() {
    let dir = fanalor_testkit::scratch_root();
    let mut h = game_harness(&dir, 1.25);
    press(&mut h, "Audio tab");
    let slider = named(h.session.world(), "Volume: music");
    h.session.focus(Some(slider));
    tap(&mut h.session, KeyCode::ArrowLeft);
    tap(&mut h.session, KeyCode::Escape);
    assert!(h.screen.borrow().is_none(), "Escape closes the screen");
    let saves = crate::Saves::in_dir(&dir);
    let text = saves.read_text(OPTIONS_FILE).expect("reads").expect("kept");
    assert!(!text.contains("ui_scale"), "no HUD size chosen: {text}");

    // The next run sets its 1.25 first, then applies what was kept.
    let mut started = false;
    let app = App::default().with_save_dir(&dir).with_update(move |tick| {
        if !std::mem::replace(&mut started, true) {
            tick.ui.set_scale(1.25);
            let applied = Settings::apply_saved(tick).expect("kept");
            assert!((applied.volume("music") - 0.95).abs() < 1e-4);
            assert_eq!(applied.ui_scale, None);
        }
    });
    let mut next = Headless::new(app).with_screen(DESKTOP);
    next.step(2, FRAME);
    assert_eq!(next.controls().scale(), 1.25, "the game's scale stands");
}

/// A game that sets its own scale of `scale`, then opens the screen.
fn game_harness(dir: &std::path::Path, scale: f32) -> Harness {
    let screen: Shared = Rc::new(RefCell::new(None));
    let held = screen.clone();
    let mut opened = false;
    let app = App::default().with_save_dir(dir).with_update(move |tick| {
        let mut slot = held.borrow_mut();
        if !std::mem::replace(&mut opened, true) {
            tick.ui.set_scale(scale);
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
    Harness { session, screen }
}
