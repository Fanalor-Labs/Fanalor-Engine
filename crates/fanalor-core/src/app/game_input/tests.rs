//! The editor's game view as the game's screen, through the loop's own
//! paths: the events egui took, the frame's screen, the controls and the
//! tick. The editor is an app with a UI; egui holding the pointer is every
//! pointer event reported consumed.

use std::cell::Cell;
use std::rc::Rc;

use fanalor_render::glam::Vec2;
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
fn a_view_appearing_under_a_resting_cursor_counts_only_the_real_move() {
    let mut app = App::default().with_ui(|_, _| {}).with_simulation();
    // Editing: egui lets the move through, and the game has no screen.
    app.feed_game_input(&moved(500.0, 300.0), false);
    app.advance(FRAME);
    assert_eq!(app.input.cursor_position(), CURSOR_OUTSIDE);
    app.input.end_frame();
    // Play shows the game view under the resting cursor; its first move is
    // 20 window pixels, 10 points: 20 of the screen's pixels.
    give_view(&mut app);
    app.feed_game_input(&moved(520.0, 300.0), HELD_BY_EGUI);
    app.advance(FRAME);
    assert_eq!(app.input.cursor_position(), Vec2::new(320.0, 250.0));
    assert_eq!(app.input.mouse_delta(), Vec2::new(20.0, 0.0));
}

#[test]
fn the_scene_view_while_playing_gives_the_cursor_no_point() {
    let read = Rc::new(Cell::new((Vec2::ZERO, Vec2::ZERO)));
    let mut app = playing(read.clone());
    frame(&mut app, &[moved(500.0, 300.0)]);
    assert_eq!(read.get().0, Vec2::new(300.0, 250.0));
    // The next UI frame shows the scene view: no game view named.
    app.game_pointer.forget();
    app.feed_game_input(&moved(700.0, 300.0), false);
    app.advance(FRAME);
    assert_eq!(read.get().0, CURSOR_OUTSIDE, "not the window's pixels");
    assert_eq!(app.input.mouse_delta(), Vec2::ZERO);
    app.input.end_frame();
    // Back on the game view, a move is only its own.
    give_view(&mut app);
    app.feed_game_input(&moved(720.0, 300.0), HELD_BY_EGUI);
    app.advance(FRAME);
    assert_eq!(read.get().0, Vec2::new(520.0, 250.0));
    assert_eq!(app.input.mouse_delta(), Vec2::new(20.0, 0.0));
}

#[test]
fn the_game_view_lasts_until_the_update_after_its_ui_frame() {
    let read = Rc::new(Cell::new((Vec2::ZERO, Vec2::ZERO)));
    let mut app = playing(read.clone());
    app.update();
    assert_eq!(read.get().1, Vec2::new(800.0, 550.0), "read by that update");
    assert!(
        app.game_pointer.area().is_none(),
        "a frame whose UI is not drawn names no view: no stale screen"
    );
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

mod hud;

#[test]
fn a_window_resize_is_not_the_game_view_s_screen() {
    let read = Rc::new(Cell::new((Vec2::ZERO, Vec2::ZERO)));
    let mut app = playing(read.clone());
    frame(&mut app, &[]);
    give_view(&mut app);
    let resized = WindowEvent::Resized(winit::dpi::PhysicalSize::new(1600, 900));
    app.feed_game_input(&resized, false);
    assert_eq!(
        app.input.screen(),
        Vec2::new(800.0, 550.0),
        "still the view"
    );
    // Standalone the window is the screen, at once.
    let mut alone = App::default();
    alone.feed_game_input(&resized, false);
    assert_eq!(alone.input.screen(), Vec2::new(1600.0, 900.0));
}

/// In Play, a key is the game's while no text box of the editor has the
/// keyboard — egui lets it pass — and egui's alone while one has: what
/// Ctrl+V goes by, as typed text does. (winit makes no key event outside its
/// backends; a commit takes the same gate.)
#[test]
fn a_field_of_the_playing_game_is_typed_in_only_while_egui_has_no_keyboard() {
    let mut app = App::default().with_ui(|_, _| {}).with_simulation();
    give_view(&mut app);
    let commit = WindowEvent::Ime(winit::event::Ime::Commit("p".to_owned()));
    app.feed_game_input(&commit, true);
    assert!(app.input.typing().text().is_empty(), "the editor's box's");
    app.feed_game_input(&commit, false);
    assert_eq!(app.input.typing().text().typed, "p");
}
