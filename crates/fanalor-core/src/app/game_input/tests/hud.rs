//! The HUD's controls on the editor's game view: clicked there while the
//! game plays, left alone while it is authored.

use std::cell::RefCell;

use fanalor_ecs::Entity;
use fanalor_scene::{Sprite2D, UiButton, UiRect, UiScaling, UiSlider};

use super::*;

/// A HUD button over 250..350 × 200..300 of the screen — one pixel a
/// point, as the loop lays it out with no window — under the cursor at
/// window pixels (500, 300).
fn hud_button(app: &mut App) -> Entity {
    let button = app.world.spawn();
    app.world.insert(
        button,
        UiRect::pinned(Vec2::ZERO, Vec2::new(250.0, 200.0), Vec2::splat(100.0)),
    );
    app.world.insert(button, Sprite2D::new([1.0; 4]));
    app.world.insert(button, UiButton::default());
    button
}

/// The clicks a tick counted.
type Clicks = Rc<RefCell<usize>>;
/// The control whose clicks it counts, once there is one.
type Counted = Rc<Cell<Option<Entity>>>;

/// An editor playing, its tick counting the clicks on the control set in
/// the second.
fn counting_clicks() -> (App, Clicks, Counted) {
    let clicks = Rc::new(RefCell::new(0));
    let counted = clicks.clone();
    let target = Rc::new(Cell::new(None::<Entity>));
    let wanted = target.clone();
    let mut app = App::default()
        .with_ui(|_, _| {})
        .with_simulation()
        .with_update(move |tick| {
            if wanted.get().is_some_and(|e| tick.ui.clicked(e)) {
                *counted.borrow_mut() += 1;
            }
        });
    give_view(&mut app);
    (app, clicks, target)
}

#[test]
fn a_hud_button_on_the_view_is_clicked_once_by_a_press_and_a_release() {
    let (mut app, clicks, target) = counting_clicks();
    let hud = hud_button(&mut app);
    target.set(Some(hud));

    frame(&mut app, &[moved(500.0, 300.0)]);
    assert!(app.ui_controls.hovered(hud));
    let hovered = UiButton::default().hovered;
    assert_eq!(
        app.world.get::<Sprite2D>(hud).map(|s| s.color),
        Some(hovered)
    );
    frame(&mut app, &[button(ElementState::Pressed)]);
    frame(&mut app, &[button(ElementState::Released)]);
    for _ in 0..5 {
        frame(&mut app, &[]);
    }
    assert_eq!(*clicks.borrow(), 1);
}

#[test]
fn a_click_is_not_read_again_once_the_view_is_gone() {
    let (mut app, clicks, target) = counting_clicks();
    let hud = hud_button(&mut app);
    target.set(Some(hud));
    frame(&mut app, &[moved(500.0, 300.0)]);
    frame(&mut app, &[button(ElementState::Pressed)]);
    frame(&mut app, &[button(ElementState::Released)]);
    assert_eq!(*clicks.borrow(), 1);
    // The next UI frame names no game view — the scene view shown, or the
    // game view hidden — while the game goes on ticking.
    app.game_pointer.forget();
    for _ in 0..5 {
        frame(&mut app, &[]);
    }
    assert_eq!(*clicks.borrow(), 1, "the click was one frame's");
    assert!(!app.ui_controls.clicked(hud));
}

#[test]
fn a_slider_held_into_a_pause_is_let_go_of() {
    let mut app = App::default().with_ui(|_, _| {}).with_simulation();
    give_view(&mut app);
    // 250..350 × 200..300 of the screen, its middle under the cursor.
    let slider = app.world.spawn();
    app.world.insert(
        slider,
        UiRect::pinned(Vec2::ZERO, Vec2::new(250.0, 200.0), Vec2::splat(100.0)),
    );
    app.world.insert(slider, UiSlider::default());
    frame(&mut app, &[moved(500.0, 300.0)]);
    frame(&mut app, &[button(ElementState::Pressed)]);
    let held = app.world.get::<UiSlider>(slider).map(|s| s.value);
    // Paused — no view given — and the button let go of meanwhile.
    app.game_pointer.forget();
    frame(&mut app, &[button(ElementState::Released)]);
    // Resumed, the cursor moved to the slider's far end.
    give_view(&mut app);
    frame(&mut app, &[moved(560.0, 300.0)]);
    frame(&mut app, &[]);
    assert_eq!(app.world.get::<UiSlider>(slider).map(|s| s.value), held);
}

/// A 50-point button at (125, 100) points on the game view, clicked at
/// window pixel `at` with the HUD scaled by `scaling`; whether every
/// frame hovered it and one clicked it.
fn clicked_on_the_view(scaling: UiScaling, at: (f64, f64)) -> bool {
    let mut app = App::default().with_ui(|_, _| {}).with_simulation();
    app.set_ui_scaling(scaling);
    give_view(&mut app);
    let hud = app.world.spawn();
    app.world.insert(
        hud,
        UiRect::pinned(Vec2::ZERO, Vec2::new(125.0, 100.0), Vec2::splat(50.0)),
    );
    app.world.insert(hud, Sprite2D::new([1.0; 4]));
    app.world.insert(hud, UiButton::default());
    let (mut clicked, mut hovered) = (false, true);
    for event in [
        moved(at.0, at.1),
        button(ElementState::Pressed),
        button(ElementState::Released),
    ] {
        app.feed_game_input(&event, HELD_BY_EGUI);
        app.set_game_screen();
        app.input.update_actions(&app.actions);
        app.update_ui_controls_at(FRAME, 2.0);
        clicked |= app.ui_controls.clicked(hud);
        hovered &= app.ui_controls.hovered(hud);
        app.input.end_frame();
    }
    clicked && hovered
}

#[test]
fn on_a_high_density_display_the_hud_is_laid_out_in_points() {
    // Two pixels a point, the window's scale factor as the view's: the
    // 800 × 550 pixel screen is 400 × 275 points, and the cursor at its
    // pixel (300, 250) — window (500, 300) — is at point (150, 125).
    // Unshrunk: the shrinking is below.
    assert!(clicked_on_the_view(UiScaling::OFF, (500.0, 300.0)));
}

#[test]
fn a_small_game_view_shrinks_the_hud_and_a_click_still_lands() {
    // 275 points tall, under the default 540: 2 × 275 / 540 pixels a
    // point, so the button's middle is at screen pixel (152.8, 127.3),
    // window (352.8, 177.3) — and the unshrunk spot misses it.
    let scale: f64 = 2.0 * 275.0 / 540.0;
    let middle = (150.0 * scale + 200.0, 125.0 * scale + 50.0);
    assert!(clicked_on_the_view(UiScaling::default(), middle));
    assert!(!clicked_on_the_view(UiScaling::default(), (500.0, 300.0)));
}

#[test]
fn while_editing_a_hud_button_takes_no_click_and_its_sprite_is_not_written() {
    // Editing: a UI, no game view given, not simulating. Even with egui
    // letting the press through to the input, the HUD is being authored.
    let mut app = App::default().with_ui(|_, _| {});
    let hud = hud_button(&mut app);
    let sprite = app.world.get::<Sprite2D>(hud).cloned();
    let mut clicks = 0;
    for i in 0..10 {
        let events = match i {
            0 => vec![moved(500.0, 300.0)],
            1 => vec![button(ElementState::Pressed)],
            2 => vec![button(ElementState::Released)],
            _ => Vec::new(),
        };
        for event in &events {
            app.feed_game_input(event, false);
        }
        app.advance(FRAME);
        clicks += usize::from(app.ui_controls.clicked(hud));
        app.input.end_frame();
        assert_eq!(app.world.get::<Sprite2D>(hud).cloned(), sprite, "frame {i}");
    }
    assert_eq!(clicks, 0);
    assert!(!app.ui_controls.wrote_face(hud), "drawn at rest instead");
}

#[test]
fn the_screen_in_points_is_the_game_view_s_not_the_window_s() {
    let read = Rc::new(Cell::new((Vec2::ZERO, 0.0)));
    let seen = read.clone();
    let mut app = App::default()
        .with_ui(|_, _| {})
        .with_simulation()
        .with_update(move |tick| seen.set((tick.ui.screen(), tick.ui.pixels_per_point())));
    app.set_ui_scaling(UiScaling::OFF);
    // The editor's viewport, before the game view took it over.
    app.requested_size = (1920, 1080);
    app.advance(FRAME);
    assert_eq!(read.get(), (Vec2::new(1920.0, 1080.0), 1.0));
    // 800 × 550 pixels of it; no window here, so one pixel a point.
    give_view(&mut app);
    app.advance(FRAME);
    assert_eq!(read.get(), (Vec2::new(800.0, 550.0), 1.0));
}
