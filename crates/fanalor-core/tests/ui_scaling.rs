//! A HUD on a small screen (d155): laid out as if the screen's shorter
//! side were the project's reference, down to its floor, and clicked where
//! it is drawn — through the engine's own controls, on a headless screen
//! of a phone's size and of a desktop window's, one that changes size
//! while it runs, and against the edge of a button in a screenshot. And a
//! HUD size a game's tick sets while it runs (d159), clicked and drawn the
//! same.

use std::cell::Cell;
use std::rc::Rc;

use fanalor_core::{App, Headless, MouseButton, Screenshot, ScreenshotError};
use fanalor_ecs::Entity;
use fanalor_render::glam::Vec2;
use fanalor_scene::{Sprite2D, UiButton, UiRect, UiScaling};

const FRAME: f32 = 1.0 / 60.0;

/// A phone's letterboxed game screen, in CSS pixels.
const PHONE: Vec2 = Vec2::new(360.0, 203.0);
/// A phone's landscape game screen, in CSS pixels.
const LANDSCAPE: Vec2 = Vec2::new(700.0, 390.0);
/// Set to `1`, a machine with no GPU adapter fails the screenshot test
/// instead of skipping it.
const REQUIRE_GPU: &str = "FANALOR_REQUIRE_GPU";
/// The default window.
const DESKTOP: Vec2 = Vec2::new(1280.0, 720.0);

/// A screen of `size` with a 200-point button 16 points in from the top
/// left: the courtyard's minimap's size.
fn screen(size: Vec2, scaling: Option<UiScaling>) -> (Headless, Entity) {
    let mut app = App::default();
    if let Some(scaling) = scaling {
        app.set_ui_scaling(scaling);
    }
    with_button(Headless::new(app).with_screen(size))
}

/// What a game's tick sets the UI's scale to on its next turn, as a "HUD
/// size" option would.
type HudSize = Rc<Cell<Option<f32>>>;

/// [`screen`], run by a game whose tick sets the scale `HudSize` asks for.
fn screen_with_hud_size(size: Vec2) -> (Headless, Entity, HudSize) {
    let wanted: HudSize = Rc::default();
    let asked = wanted.clone();
    let app = App::default().with_update(move |tick| {
        if let Some(scale) = asked.take() {
            tick.ui.set_scale(scale);
        }
    });
    let (session, button) = with_button(Headless::new(app).with_screen(size));
    (session, button, wanted)
}

/// The 200-point button spawned on `session`'s screen, a frame stepped.
fn with_button(mut session: Headless) -> (Headless, Entity) {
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
fn a_landscape_phone_lays_the_hud_out_on_540_points_and_a_click_lands_where_it_is_drawn() {
    let ppp = UiScaling::default().pixels_per_point(LANDSCAPE, 1.0);
    assert!((ppp - 390.0 / 540.0).abs() < 1e-6, "{ppp}");
    let (mut session, button) = screen(LANDSCAPE, None);
    // The button is 11.6..156.0 pixels each way, not 16..216.
    let (near, far) = (16.0 * ppp, 216.0 * ppp);
    assert!(clicks(&mut session, button, far - 1.0, far - 1.0));
    assert!(clicks(&mut session, button, near + 1.0, near + 1.0));
    // Where the unscaled button would have been, and the scaled one is not.
    assert!(!clicks(&mut session, button, far + 1.0, 50.0));
}

#[test]
fn a_letterboxed_phone_stops_at_the_floor_and_a_click_lands_where_it_is_drawn() {
    // 203 / 540 would be 0.38, where 14-point text is 5 pixels: it stops
    // at half.
    let ppp = UiScaling::default().pixels_per_point(PHONE, 1.0);
    assert_eq!(ppp, UiScaling::DEFAULT_MIN);
    let (mut session, button) = screen(PHONE, None);
    // The button is 8..108 pixels each way.
    assert!(clicks(&mut session, button, 107.0, 107.0));
    assert!(clicks(&mut session, button, 9.0, 9.0));
    assert!(!clicks(&mut session, button, 110.0, 50.0));
    assert!(!clicks(&mut session, button, 150.0, 150.0));
}

#[test]
fn a_screen_that_changes_size_while_it_runs_takes_the_new_scale() {
    let (session, button) = screen(DESKTOP, None);
    let mut session = session.with_screen(LANDSCAPE);
    session.step(1, FRAME);
    // 200 pixels in was on the button at a pixel a point; at 0.72 it is
    // past its far edge, 156 pixels in.
    assert!(!clicks(&mut session, button, 200.0, 100.0));
    assert!(clicks(&mut session, button, 150.0, 100.0));
    let mut session = session.with_screen(DESKTOP);
    session.step(1, FRAME);
    assert!(clicks(&mut session, button, 200.0, 100.0));
}

/// The first and last columns of the screenshot's row `y` brighter than
/// half way from its corner's colour to the row's brightest: a button's
/// drawn left and right edges, whatever face the theme gives it.
fn lit_span(shot: &Screenshot, y: u32) -> Option<(u32, u32)> {
    let red = |x: u32, y: u32| i32::from(shot.pixel(x, y).expect("on the image")[0]);
    let corner = red(shot.width - 1, shot.height - 1);
    let brightest = (0..shot.width).map(|x| red(x, y)).max()?;
    if brightest - corner < 16 {
        return None;
    }
    let lit = |x: u32| red(x, y) * 2 > corner + brightest;
    let first = (0..shot.width).find(|&x| lit(x))?;
    let last = (0..shot.width).rev().find(|&x| lit(x))?;
    Some((first, last))
}

#[test]
fn a_click_just_inside_a_drawn_edge_lands_and_just_outside_it_does_not() {
    // At 0.72 a point, so the button's edges fall inside pixels: 11.6 and
    // 156.0 pixels in. The pixels drawn are the ones whose middles the
    // button covers, so a click on the first and last lit pixels' middles
    // is inside it and one on the dark pixels' beside them is not —
    // wherever the scale put the edges, if draw and hit test share it.
    let (mut session, button) = screen(LANDSCAPE, None);
    let shot = match session.screenshot(LANDSCAPE.x as u32, LANDSCAPE.y as u32) {
        Ok(shot) => shot,
        Err(ScreenshotError::NoDevice) if std::env::var_os(REQUIRE_GPU).is_none() => {
            eprintln!("no GPU adapter; skipping");
            return;
        }
        Err(e) => panic!("{e}"),
    };
    let row = 80;
    let (first, last) = lit_span(&shot, row).expect("the button is drawn on its middle row");
    assert!(first > 0 && last + 1 < shot.width, "{first}..{last}");
    let y = row as f32 + 0.5;
    for (x, inside) in [
        (first as f32 + 0.5, true),
        (first as f32 - 0.5, false),
        (last as f32 + 0.5, true),
        (last as f32 + 1.5, false),
    ] {
        assert_eq!(
            clicks(&mut session, button, x, y),
            inside,
            "a click at pixel {x} with the button drawn on {first}..={last}"
        );
    }
}

#[test]
fn scaling_off_keeps_a_pixel_a_point_on_a_phone() {
    let (mut session, button) = screen(PHONE, Some(UiScaling::OFF));
    assert!(clicks(&mut session, button, 150.0, 150.0));
}

#[test]
fn a_hud_size_a_tick_sets_moves_the_drawn_middle_and_the_hit_test_together() {
    // 1280 × 720 is not shrunk: the button is 16..216 pixels in, its
    // middle at 116. A tick setting 1.5 lays the next frame out on
    // 853.3 × 480 points: 24..324, the middle at 174. At 0.75, 1706.7 × 960
    // points: 12..162, the middle at 87.
    let (mut session, button, hud_size) = screen_with_hud_size(DESKTOP);
    assert!(clicks(&mut session, button, 116.0, 116.0));
    assert!(!clicks(&mut session, button, 250.0, 100.0));

    hud_size.set(Some(1.5));
    session.step(1, FRAME);
    assert_eq!(session.controls().scale(), 1.5);
    assert!(clicks(&mut session, button, 174.0, 174.0));
    assert!(clicks(&mut session, button, 250.0, 100.0));
    assert!(!clicks(&mut session, button, 330.0, 100.0));

    hud_size.set(Some(0.75));
    session.step(1, FRAME);
    assert!(clicks(&mut session, button, 87.0, 87.0));
    assert!(!clicks(&mut session, button, 170.0, 100.0));
}

#[test]
fn a_hud_size_out_of_range_is_refused_and_the_last_one_holds() {
    let (mut session, button, hud_size) = screen_with_hud_size(DESKTOP);
    hud_size.set(Some(1.5));
    session.step(1, FRAME);
    for refused in [0.0, -1.0, 0.1, 5.0, f32::NAN, f32::INFINITY] {
        assert!(fanalor_scene::UiControls::check_scale(refused).is_err());
        hud_size.set(Some(refused));
        session.step(1, FRAME);
        assert_eq!(session.controls().scale(), 1.5, "{refused}");
        assert!(clicks(&mut session, button, 250.0, 100.0), "{refused}");
    }
}

#[test]
fn a_hud_size_on_a_phone_multiplies_the_shrink_and_a_resize_takes_both() {
    // 700 × 390 shrinks to 390 / 540 of a pixel a point; at 1.25 that is
    // 0.9028, the button 14.4..195 pixels in.
    let (mut session, button, hud_size) = screen_with_hud_size(LANDSCAPE);
    hud_size.set(Some(1.25));
    session.step(1, FRAME);
    let ppp = 1.25 * UiScaling::default().pixels_per_point(LANDSCAPE, 1.0);
    assert!((ppp - 1.25 * 390.0 / 540.0).abs() < 1e-6);
    assert!(clicks(&mut session, button, 216.0 * ppp - 1.0, 100.0));
    assert!(!clicks(&mut session, button, 216.0 * ppp + 1.0, 100.0));
    // Resized to the desktop window: not shrunk, 1.25 a point, 20..270.
    let mut session = session.with_screen(DESKTOP);
    session.step(1, FRAME);
    assert!(clicks(&mut session, button, 265.0, 100.0));
    assert!(!clicks(&mut session, button, 275.0, 100.0));
}

#[test]
fn a_screenshot_after_a_hud_size_change_draws_the_button_where_it_is_clicked() {
    // At 1.5 the edges fall at 24 and 324 pixels; the first and last lit
    // pixels of a row are inside the button's hit test, the dark ones
    // beside them are not.
    let (mut session, button, hud_size) = screen_with_hud_size(DESKTOP);
    hud_size.set(Some(1.5));
    // The frame whose tick sets it, then the first laid out at it.
    session.step(2, FRAME);
    let shot = match session.screenshot(DESKTOP.x as u32, DESKTOP.y as u32) {
        Ok(shot) => shot,
        Err(ScreenshotError::NoDevice) if std::env::var_os(REQUIRE_GPU).is_none() => {
            eprintln!("no GPU adapter; skipping");
            return;
        }
        Err(e) => panic!("{e}"),
    };
    let row = 174;
    let (first, last) = lit_span(&shot, row).expect("the button is drawn on its middle row");
    assert!(
        (23..=25).contains(&first) && (322..=324).contains(&last),
        "{first}..={last}"
    );
    let y = row as f32 + 0.5;
    for (x, inside) in [
        (first as f32 + 0.5, true),
        (first as f32 - 0.5, false),
        (last as f32 + 0.5, true),
        (last as f32 + 1.5, false),
    ] {
        assert_eq!(
            clicks(&mut session, button, x, y),
            inside,
            "a click at pixel {x} with the button drawn on {first}..={last}"
        );
    }
}

#[test]
fn the_frame_whose_tick_sets_a_hud_size_draws_and_hit_tests_at_the_old_one() {
    // d159's order: the frame's HUD screen is made before its tick runs.
    // A click let go of in the frame whose tick sets 1.5 is hit-tested at
    // 1: 20 pixels in is on the 16..216 button, not on the 24..324 one. A
    // shot of that frame draws it at 16; one of the next frame at 24.
    let (mut session, button, hud_size) = screen_with_hud_size(DESKTOP);
    session.input_mut().on_cursor_moved(Vec2::new(20.0, 100.0));
    session.input_mut().on_mouse_button(MouseButton::Left, true);
    session.step(1, FRAME);
    hud_size.set(Some(1.5));
    session
        .input_mut()
        .on_mouse_button(MouseButton::Left, false);
    session.step(1, FRAME);
    assert_eq!(session.controls().scale(), 1.5, "set this frame");
    assert!(
        session.controls().clicked(button),
        "hit-tested at the old scale"
    );
    let first_lit = |session: &mut Headless| -> Option<u32> {
        match session.screenshot(DESKTOP.x as u32, DESKTOP.y as u32) {
            Ok(shot) => Some(lit_span(&shot, 100).expect("the button is drawn").0),
            Err(ScreenshotError::NoDevice) if std::env::var_os(REQUIRE_GPU).is_none() => None,
            Err(e) => panic!("{e}"),
        }
    };
    let Some(this_frame) = first_lit(&mut session) else {
        eprintln!("no GPU adapter; skipping the shots");
        return;
    };
    assert!((15..=17).contains(&this_frame), "{this_frame}: drawn at 1");
    session.step(1, FRAME);
    let next = first_lit(&mut session).expect("a GPU a moment ago");
    assert!((23..=25).contains(&next), "{next}: drawn at 1.5");
    assert!(!clicks(&mut session, button, 20.0, 100.0), "and hit-tested");
}
