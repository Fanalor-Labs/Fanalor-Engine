//! A HUD on a small screen (d155): laid out as if the screen's shorter
//! side were the project's reference, and clicked where it is drawn —
//! through the engine's own controls, on a headless screen of a phone's
//! size and of a desktop window's.

use fanalor_core::{App, Headless, MouseButton};
use fanalor_ecs::Entity;
use fanalor_render::glam::Vec2;
use fanalor_scene::{Sprite2D, UiButton, UiRect, UiScaling};

const FRAME: f32 = 1.0 / 60.0;

/// A phone's letterboxed game screen, in CSS pixels.
const PHONE: Vec2 = Vec2::new(360.0, 203.0);
/// The default window.
const DESKTOP: Vec2 = Vec2::new(1280.0, 720.0);

/// A screen of `size` with a 200-point button 16 points in from the top
/// left: the courtyard's minimap's size.
fn screen(size: Vec2, scaling: Option<UiScaling>) -> (Headless, Entity) {
    let mut app = App::default();
    if let Some(scaling) = scaling {
        app.set_ui_scaling(scaling);
    }
    let mut session = Headless::new(app).with_screen(size);
    let world = session.world_mut();
    let button = world.spawn();
    world.insert(
        button,
        UiRect::pinned(Vec2::ZERO, Vec2::splat(16.0), Vec2::splat(200.0)),
    );
    world.insert(button, Sprite2D::new([1.0; 4]));
    world.insert(button, UiButton::default());
    session.step(1, FRAME);
    (session, button)
}

/// Clicks at `(x, y)` pixels; whether `button` took the click.
fn clicks(session: &mut Headless, button: Entity, x: f32, y: f32) -> bool {
    session.input_mut().on_cursor_moved(Vec2::new(x, y));
    session.input_mut().on_mouse_button(MouseButton::Left, true);
    session.step(1, FRAME);
    let mut clicked = session.controls().clicked(button);
    session
        .input_mut()
        .on_mouse_button(MouseButton::Left, false);
    session.step(1, FRAME);
    clicked |= session.controls().clicked(button);
    clicked
}

#[test]
fn a_desktop_window_lays_the_hud_out_a_pixel_a_point() {
    let (mut session, button) = screen(DESKTOP, None);
    // 16..216 pixels: its far corner in, a pixel past it out.
    assert!(clicks(&mut session, button, 215.0, 215.0));
    assert!(!clicks(&mut session, button, 217.0, 100.0));
}

#[test]
fn a_phone_lays_the_hud_out_on_540_points_and_a_click_lands_where_it_is_drawn() {
    let ppp = UiScaling::default().pixels_per_point(PHONE, 1.0);
    assert!((ppp - 203.0 / 540.0).abs() < 1e-6, "{ppp}");
    let (mut session, button) = screen(PHONE, None);
    // The button is 6.0..81.2 pixels each way: 75 of the screen's 203
    // tall, not the whole height.
    let (near, far) = (16.0 * ppp, 216.0 * ppp);
    assert!(clicks(&mut session, button, far - 1.0, far - 1.0));
    assert!(clicks(&mut session, button, near + 1.0, near + 1.0));
    // Where the unscaled button would have been, and the scaled one is not.
    assert!(!clicks(&mut session, button, far + 1.0, 50.0));
    assert!(!clicks(&mut session, button, 150.0, 150.0));
}

#[test]
fn scaling_off_keeps_a_pixel_a_point_on_a_phone() {
    let (mut session, button) = screen(PHONE, Some(UiScaling::OFF));
    assert!(clicks(&mut session, button, 150.0, 150.0));
}
