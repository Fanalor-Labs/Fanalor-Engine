//! The HUD size row: stepped and dragged, it is the UI's scale from the
//! next frame; Back keeps it and the next run's start puts it back.

use fanalor_scene::{UiLayout, UiSlider};

use super::*;
use crate::options::{UiSettings, UI_OPTIONS_FILE};

fn hud_size(h: &Harness) -> f32 {
    h.session.controls().scale()
}

#[test]
fn stepping_the_hud_size_scales_the_ui_and_back_keeps_it_for_the_next_run() {
    let dir = fanalor_testkit::scratch_root();
    let mut h = harness(&dir);
    assert_eq!(label(h.session.world(), "HUD size"), "HUD size 100%");
    let slider = named(h.session.world(), "HUD size");
    h.session.focus(Some(slider));
    // Five steps of 0.05 right: 1.25.
    for _ in 0..5 {
        tap(&mut h.session, KeyCode::ArrowRight);
    }
    assert!((hud_size(&h) - 1.25).abs() < 1e-4, "{}", hud_size(&h));
    assert_eq!(label(h.session.world(), "HUD size"), "HUD size 125%");
    let value = h.session.world().get::<UiSlider>(slider).map(|s| s.value);
    assert!(value.is_some_and(|v| (v - 1.25).abs() < 1e-4), "{value:?}");

    press(&mut h, "Back");
    assert!(h.screen.borrow().is_none(), "Back closes the screen");
    let saves = crate::Saves::in_dir(&dir);
    let kept = UiSettings::load(&saves).expect("reads").expect("kept");
    assert!((kept.scale - 1.25).abs() < 1e-4, "{kept:?}");

    // The next run: `Settings::apply_saved` in its first tick puts the
    // HUD size back, though the display and volumes were never kept.
    let removed = saves
        .remove_file(crate::options::OPTIONS_FILE)
        .expect("removes");
    assert!(removed, "Back kept the display and volumes too");
    let mut started = false;
    let app = App::default().with_save_dir(&dir).with_update(move |tick| {
        if !std::mem::replace(&mut started, true) {
            Settings::apply_saved(tick);
        }
    });
    let mut next = Headless::new(app).with_screen(Vec2::new(1280.0, 720.0));
    next.step(1, FRAME);
    assert!((next.controls().scale() - 1.25).abs() < 1e-4);
}

#[test]
fn a_kept_scale_out_of_range_is_refused_and_the_ui_drawn_as_authored() {
    let dir = fanalor_testkit::scratch_root();
    crate::Saves::in_dir(&dir)
        .write_text(UI_OPTIONS_FILE, "(version: 1, scale: 40.0)")
        .expect("writes");
    let app = App::default()
        .with_save_dir(&dir)
        .with_update(|tick| drop(UiSettings::apply_saved(tick)));
    let mut session = Headless::new(app).with_screen(Vec2::new(1280.0, 720.0));
    session.step(1, FRAME);
    assert_eq!(session.controls().scale(), 1.0);
}

#[test]
fn dragging_the_hud_size_settles_under_a_held_pointer() {
    // Held 80% along the track at one pixel a point: 1.3, which lays the
    // panel out bigger around the middle of the screen, the pointer
    // nearer the track's middle — 1 + 0.3 / 1.3 snaps to 1.25, where
    // 1 + 0.3 / 1.25 = 1.24 snaps to 1.25 again. It settles.
    let scratch = fanalor_testkit::scratch_root();
    let mut h = harness(&scratch);
    let world = h.session.world();
    let slider = named(world, "HUD size");
    let track = UiLayout::from_world(world, Vec2::new(1280.0, 720.0))
        .rect(slider)
        .expect("laid out");
    let at = Vec2::new(track.min.x + 0.8 * track.size().x, track.center().y);
    h.session.input_mut().on_cursor_moved(at);
    h.session
        .input_mut()
        .on_mouse_button(crate::MouseButton::Left, true);
    let mut seen = Vec::new();
    for _ in 0..12 {
        h.session.step(1, FRAME);
        seen.push(hud_size(&h));
    }
    h.session
        .input_mut()
        .on_mouse_button(crate::MouseButton::Left, false);
    h.session.step(1, FRAME);
    let last = seen[seen.len() - 1];
    assert!(
        seen[seen.len() - 4..].iter().all(|&s| s == last),
        "{seen:?}"
    );
    assert!((last - 1.25).abs() < 1e-4, "{seen:?}");
    assert!((hud_size(&h) - last).abs() < 1e-6, "kept on release");
}
