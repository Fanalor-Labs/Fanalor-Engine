//! The controls on the frame's HUD screen as it changes under them: a
//! scale factor that changes while the game runs, a UI scale a tick sets,
//! and a screen with no area — a headless 0 × 0 screen.

use fanalor_render::glam::Vec2;
use fanalor_scene::{Sprite2D, UiButton, UiRect};
use winit::event::MouseButton;

use crate::App;

const FRAME: f32 = 1.0 / 60.0;

/// An app on a headless screen `pixels` across, with a 200-point button 16
/// points in from the top left.
fn app_with_button(pixels: Vec2) -> (App, fanalor_ecs::Entity) {
    let mut app = App {
        headless_screen: Some(pixels),
        ..App::default()
    };
    let button = app.world.spawn();
    app.world.insert(
        button,
        UiRect::pinned(Vec2::ZERO, Vec2::splat(16.0), Vec2::splat(200.0)),
    );
    app.world.insert(button, Sprite2D::new([1.0; 4]));
    app.world.insert(button, UiButton::default());
    (app, button)
}

/// Clicks at pixel `at` at `scale_factor`, a frame down and a frame up;
/// whether `button` took it.
fn clicks(app: &mut App, button: fanalor_ecs::Entity, at: Vec2, scale_factor: f32) -> bool {
    let mut clicked = false;
    for pressed in [true, false] {
        app.input.on_cursor_moved(at);
        app.input.on_mouse_button(MouseButton::Left, pressed);
        app.update_ui_controls_at(FRAME, scale_factor);
        clicked |= app.ui_controls.clicked(button);
        app.input.end_frame();
    }
    clicked
}

#[test]
fn a_scale_factor_that_changes_while_it_runs_moves_the_hud_with_it() {
    // 1280 × 720 pixels: at one a point the button is 16..216 pixels in;
    // moved to a display of two a point it is 360 points tall, shrunk to
    // 2 × 360 / 540 pixels a point — 21.3..288 pixels in.
    let (mut app, button) = app_with_button(Vec2::new(1280.0, 720.0));
    let at = Vec2::new(250.0, 100.0);
    assert!(!clicks(&mut app, button, at, 1.0));
    assert!(clicks(&mut app, button, at, 2.0));
    assert!((app.hud.scale() - 2.0 * 360.0 / 540.0).abs() < 1e-5);
    assert!(!clicks(&mut app, button, at, 1.0), "and back");
}

#[test]
fn a_screen_with_no_area_lays_out_nothing_and_breaks_nothing() {
    for pixels in [Vec2::ZERO, Vec2::new(0.0, 720.0), Vec2::new(f32::NAN, 1.0)] {
        let (mut app, button) = app_with_button(pixels);
        assert!(
            !clicks(&mut app, button, Vec2::new(50.0, 50.0), 2.0),
            "{pixels}"
        );
        assert_eq!(app.hud.scale(), 2.0, "{pixels}: the scale factor");
        assert!(
            app.hud.points().is_finite(),
            "{pixels}: {}",
            app.hud.points()
        );
        assert!(!app.ui_controls.hovered(button), "{pixels}");
        // Restored to a size, it takes clicks again.
        app.headless_screen = Some(Vec2::new(1280.0, 720.0));
        assert!(
            clicks(&mut app, button, Vec2::new(50.0, 50.0), 1.0),
            "{pixels}"
        );
    }
}

#[test]
fn a_ui_scale_set_between_frames_is_the_next_frames_layout_and_hit_test() {
    // 1280 × 720 at one pixel a point: the button is 16..216 pixels in. At
    // 1.5 (`tick.ui` is these controls) the next frame is laid out on
    // 853.3 × 480 points, the button 24..324 pixels in. That the frame
    // whose tick sets it keeps the old one is `tests/ui_scaling.rs`'s.
    let (mut app, button) = app_with_button(Vec2::new(1280.0, 720.0));
    let at = Vec2::new(250.0, 100.0);
    assert!(!clicks(&mut app, button, at, 1.0));
    app.ui_controls.set_scale(1.5);
    assert!(clicks(&mut app, button, at, 1.0));
    assert_eq!(app.hud.scale(), 1.5);
    let points = app.hud.points();
    assert!(
        (points - Vec2::new(853.333, 480.0)).abs().max_element() < 1e-2,
        "{points}"
    );
    // The drawn middle, 174 pixels in, lands; 330 is past the far edge.
    assert!(clicks(&mut app, button, Vec2::splat(174.0), 1.0));
    assert!(!clicks(&mut app, button, Vec2::new(330.0, 100.0), 1.0));
    // A refused scale keeps 1.5.
    app.ui_controls.set_scale(f32::NAN);
    assert!(clicks(&mut app, button, at, 1.0));
    assert_eq!(app.hud.scale(), 1.5);
}

#[test]
fn a_resize_recomputes_the_shrink_under_the_games_scale() {
    // At 1.5, a window resized to a phone's 700 × 390 shrinks by
    // 390 / 540 first: 1.0833 pixels a point, 360 points tall — the button
    // 17.3..234 pixels in.
    let (mut app, button) = app_with_button(Vec2::new(1280.0, 720.0));
    app.ui_controls.set_scale(1.5);
    assert!(clicks(&mut app, button, Vec2::new(230.0, 100.0), 1.0));
    app.headless_screen = Some(Vec2::new(700.0, 390.0));
    assert!(clicks(&mut app, button, Vec2::new(230.0, 100.0), 1.0));
    assert!((app.hud.scale() - 1.5 * 390.0 / 540.0).abs() < 1e-5);
    assert!((app.hud.points().y - 360.0).abs() < 1e-3);
    assert!(!clicks(&mut app, button, Vec2::new(240.0, 100.0), 1.0));
}

#[test]
fn a_tick_s_screen_follows_a_resize_a_display_and_a_ui_scale_changed_at_once() {
    // A 1600 × 900 window on a display at 125 %: 1280 × 720 points.
    let (mut app, button) = app_with_button(Vec2::new(1600.0, 900.0));
    app.update_ui_controls_at(FRAME, 1.25);
    assert_eq!(app.ui_controls.screen(), Vec2::new(1280.0, 720.0));
    assert_eq!(app.ui_controls.pixels_per_point(), 1.25);

    // Between two frames: moved to a display at 200 %, made a phone's
    // size, and the HUD size turned up. 2 × 390 / 540 × 1.5 pixels a point.
    app.headless_screen = Some(Vec2::new(1400.0, 780.0));
    app.ui_controls.set_scale(1.5);
    assert_eq!(
        app.ui_controls.screen(),
        Vec2::new(1280.0, 720.0),
        "this frame's until the next"
    );
    let ppp = 1.5 * 2.0 * 390.0 / 540.0;
    // The button's drawn middle, 116 points in, under that scale alone.
    assert!(clicks(&mut app, button, Vec2::splat(116.0 * ppp), 2.0));
    assert!((app.ui_controls.pixels_per_point() - ppp).abs() < 1e-5);
    let expected = Vec2::new(1400.0, 780.0) / ppp;
    let screen = app.ui_controls.screen();
    assert!((screen - expected).abs().max_element() < 1e-2, "{screen}");
    assert_eq!(screen, app.hud.points(), "what the HUD is laid out on");
}
