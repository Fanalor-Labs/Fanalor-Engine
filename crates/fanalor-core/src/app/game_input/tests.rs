//! The editor's game view as the game's screen, through the loop's own
//! paths: the events egui took, the frame's screen, the controls and the
//! tick. The editor is an app with a UI; egui holding the pointer is every
//! pointer event reported consumed.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use fanalor_ecs::Entity;
use fanalor_render::glam::Vec2;
use fanalor_scene::{Sprite2D, UiButton, UiRect};
use winit::dpi::PhysicalPosition;
use winit::event::{DeviceId, ElementState, MouseButton, WindowEvent};

use crate::app::App;
use crate::input::CURSOR_OUTSIDE;

const FRAME: f32 = 1.0 / 60.0;

/// What egui answers for every pointer event: it holds the pointer.
const HELD_BY_EGUI: bool = true;

fn moved(x: f64, y: f64) -> WindowEvent {
    WindowEvent::CursorMoved {
        device_id: DeviceId::dummy(),
        position: PhysicalPosition::new(x, y),
    }
}

fn button(state: ElementState) -> WindowEvent {
    WindowEvent::MouseInput {
        device_id: DeviceId::dummy(),
        state,
        button: MouseButton::Left,
    }
}

/// The game view at 100..500 × 25..300 points, two pixels a point: a
/// target of 800 × 550 pixels.
fn give_view(app: &mut App) {
    app.game_pointer.give(
        egui::Rect::from_min_max(egui::pos2(100.0, 25.0), egui::pos2(500.0, 300.0)),
        egui::LayerId::background(),
        2.0,
    );
}

/// An editor — an app with a UI — playing, its tick reading the cursor and
/// the screen into `read`.
fn playing(read: Rc<Cell<(Vec2, Vec2)>>) -> App {
    let mut app = App::default()
        .with_ui(|_, _| {})
        .with_simulation()
        .with_update(move |tick| {
            read.set((tick.input.cursor_position(), tick.input.screen()));
        });
    give_view(&mut app);
    app
}

/// One frame: its events, its turn, its input's end.
fn frame(app: &mut App, events: &[WindowEvent]) {
    for event in events {
        app.feed_game_input(event, HELD_BY_EGUI);
    }
    app.advance(FRAME);
    app.input.end_frame();
}

#[test]
fn the_tick_reads_the_cursor_and_the_screen_on_the_view_while_egui_holds_the_pointer() {
    let read = Rc::new(Cell::new((Vec2::ZERO, Vec2::ZERO)));
    let mut app = playing(read.clone());
    // Window pixels (500, 300): points (250, 150), 150 × 125 into the view,
    // 300 × 250 of its pixels.
    frame(&mut app, &[moved(500.0, 300.0)]);
    assert_eq!(
        read.get(),
        (Vec2::new(300.0, 250.0), Vec2::new(800.0, 550.0))
    );

    // A button held on the view: egui keeps the moves, the game has them.
    frame(
        &mut app,
        &[button(ElementState::Pressed), moved(520.0, 340.0)],
    );
    assert_eq!(read.get().0, Vec2::new(320.0, 290.0));
    assert!(app.input.is_mouse_button_down(MouseButton::Left));

    // Off the view on each side: on no point of the screen, negative.
    for (x, y) in [
        (100.0, 300.0),
        (1200.0, 300.0),
        (500.0, 20.0),
        (500.0, 900.0),
    ] {
        frame(&mut app, &[moved(x, y)]);
        let (cursor, _) = read.get();
        assert_eq!(cursor, CURSOR_OUTSIDE, "({x}, {y})");
        assert!(cursor.x < 0.0 && cursor.y < 0.0);
    }
    // Back on, the jump is not movement.
    app.feed_game_input(&moved(500.0, 300.0), HELD_BY_EGUI);
    assert_eq!(app.input.mouse_delta(), Vec2::ZERO);
}

#[test]
fn a_view_that_moves_under_a_still_cursor_places_it_without_moving_it() {
    let read = Rc::new(Cell::new((Vec2::ZERO, Vec2::ZERO)));
    let mut app = playing(read.clone());
    frame(&mut app, &[moved(500.0, 300.0)]);
    // The editor's next frame names the view 10 points further right.
    app.game_pointer.give(
        egui::Rect::from_min_max(egui::pos2(110.0, 25.0), egui::pos2(510.0, 300.0)),
        egui::LayerId::background(),
        2.0,
    );
    app.advance(FRAME);
    assert_eq!(read.get().0, Vec2::new(280.0, 250.0));
    assert_eq!(app.input.mouse_delta(), Vec2::ZERO);
}

#[test]
fn standalone_the_window_is_the_screen_and_its_pixels_the_cursors() {
    let read = Rc::new(Cell::new((Vec2::ZERO, Vec2::ZERO)));
    let reads = read.clone();
    let mut app = App::default().with_simulation().with_update(move |tick| {
        reads.set((tick.input.cursor_position(), tick.input.screen()));
    });
    app.feed_game_input(&moved(500.0, 300.0), false);
    app.advance(FRAME);
    assert_eq!(read.get().0, Vec2::new(500.0, 300.0));
}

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

#[test]
fn a_hud_button_on_the_view_is_clicked_once_by_a_press_and_a_release() {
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
