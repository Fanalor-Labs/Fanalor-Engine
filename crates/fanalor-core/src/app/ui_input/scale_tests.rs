//! The controls on the frame's HUD screen as it changes under them: a
//! scale factor that changes while the game runs, and a screen with no
//! area — a headless 0 × 0 screen.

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
