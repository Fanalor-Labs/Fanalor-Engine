use fanalor_render::glam::Vec2;

use super::super::ui_frame::Session;
use super::*;
use crate::window::fake::{Call, FakeWindow};
use crate::window::CursorGrab;

const FRAME: f32 = 1.0 / 60.0;

/// A game that asks for the cursor locked and hidden on its first frame.
fn mouse_look() -> App {
    let mut asked = false;
    App::default().with_simulation().with_update(move |tick| {
        if !asked {
            tick.window.set_cursor_grab(CursorGrab::Locked);
            tick.window.set_cursor_visible(false);
            asked = true;
        }
    })
}

fn frame(app: &mut App, window: &mut FakeWindow) {
    app.advance(FRAME);
    app.carry_out_window_requests(window);
    app.input.end_frame();
}

#[test]
fn a_grab_is_released_on_focus_loss_and_asked_again_on_focus() {
    let mut app = mouse_look();
    let mut window = FakeWindow::desktop();
    frame(&mut app, &mut window);
    assert_eq!(
        window.calls,
        vec![
            Call::CursorVisible(false),
            Call::CursorGrab(CursorGrab::Locked)
        ],
        "carried out between frames"
    );
    assert_eq!(app.game_window.cursor_grab(), CursorGrab::Locked);

    window.calls.clear();
    app.focus_cursor(false, &mut window);
    assert_eq!(
        window.calls,
        vec![
            Call::CursorVisible(true),
            Call::CursorGrab(CursorGrab::None)
        ],
        "let go of at once, shown again"
    );
    assert_eq!(app.game_window.cursor_grab(), CursorGrab::None);
    assert_eq!(app.game_window.cursor_grab_wanted(), CursorGrab::Locked);
    // Frames while away ask for nothing.
    window.calls.clear();
    frame(&mut app, &mut window);
    assert!(window.calls.is_empty(), "{:?}", window.calls);

    app.focus_cursor(true, &mut window);
    assert_eq!(
        window.calls,
        vec![
            Call::CursorVisible(false),
            Call::CursorGrab(CursorGrab::Locked)
        ],
        "asked for again on the way back, with no frame and no click"
    );
    assert_eq!(app.game_window.cursor_grab(), CursorGrab::Locked);
}

#[test]
fn where_there_is_no_lock_the_cursor_is_confined() {
    let mut app = mouse_look();
    let mut window = FakeWindow::x11();
    frame(&mut app, &mut window);
    assert!(window
        .calls
        .contains(&Call::CursorGrab(CursorGrab::Confined)));
    assert_eq!(app.game_window.cursor_grab(), CursorGrab::Confined);
    assert_eq!(app.game_window.cursor_grab_wanted(), CursorGrab::Locked);
    // Granted as it could be: not asked again every frame.
    window.calls.clear();
    frame(&mut app, &mut window);
    assert!(window.calls.is_empty());
}

#[test]
fn a_page_locks_after_a_gesture_and_its_release_is_read_back() {
    let mut app = mouse_look();
    let mut window = FakeWindow::browser();
    app.game_window.refresh(&window);
    frame(&mut app, &mut window);
    frame(&mut app, &mut window);
    assert_eq!(
        window.calls,
        vec![Call::CursorVisible(false)],
        "no lock without a gesture"
    );
    assert_eq!(app.game_window.cursor_grab(), CursorGrab::None);

    // A click: the lock is asked for at the end of that frame.
    app.input.on_mouse_button(crate::MouseButton::Left, true);
    frame(&mut app, &mut window);
    assert_eq!(
        window.calls.last(),
        Some(&Call::CursorGrab(CursorGrab::Locked))
    );
    app.input.on_mouse_button(crate::MouseButton::Left, false);
    app.game_window.refresh_shown(&window);
    assert_eq!(app.game_window.cursor_grab(), CursorGrab::Locked);

    // The browser lets go (Escape): read back before the next frame,
    // the wish kept, nothing asked until the next gesture.
    window.page_lock = Some(CursorGrab::None);
    window.calls.clear();
    app.game_window.refresh_shown(&window);
    assert_eq!(app.game_window.cursor_grab(), CursorGrab::None);
    assert_eq!(app.game_window.cursor_grab_wanted(), CursorGrab::Locked);
    frame(&mut app, &mut window);
    assert!(window.calls.is_empty(), "{:?}", window.calls);
    app.input.on_key(crate::KeyCode::KeyW, true, false);
    frame(&mut app, &mut window);
    assert_eq!(window.calls, vec![Call::CursorGrab(CursorGrab::Locked)]);
}

#[test]
fn the_editor_holds_the_cursor_only_while_the_game_view_does() {
    let mut app = mouse_look().with_ui(|_, _| {});
    let mut window = FakeWindow::desktop();
    // The game asks; the editor's cursor is not the game's to take.
    for _ in 0..3 {
        frame(&mut app, &mut window);
    }
    assert!(window.calls.is_empty(), "{:?}", window.calls);
    app.on_device_event(&DeviceEvent::MouseMotion { delta: (5.0, 0.0) });
    assert_eq!(
        app.input.mouse_motion(),
        Vec2::ZERO,
        "not the game's motion"
    );

    // The game view was clicked: held from the end of that frame, and
    // the motion is the game's. Hidden by the game view, not the window.
    app.game_window.capture_cursor();
    frame(&mut app, &mut window);
    assert_eq!(window.calls, vec![Call::CursorGrab(CursorGrab::Locked)]);
    app.on_device_event(&DeviceEvent::MouseMotion { delta: (5.0, 0.0) });
    assert_eq!(app.input.mouse_motion(), Vec2::new(5.0, 0.0));

    // Escape, Stop or another view: the game view stops asking, and the
    // cursor is let go of at the end of that frame.
    window.calls.clear();
    frame(&mut app, &mut window);
    assert_eq!(window.calls, vec![Call::CursorGrab(CursorGrab::None)]);
    assert_eq!(app.game_window.cursor_grab_wanted(), CursorGrab::Locked);
    app.on_device_event(&DeviceEvent::MouseMotion { delta: (5.0, 0.0) });
    assert_eq!(app.input.mouse_motion(), Vec2::ZERO);
}

#[test]
fn a_focus_round_trip_in_the_editor_holds_nothing_without_a_click() {
    let mut app = mouse_look().with_ui(|_, _| {});
    let mut window = FakeWindow::desktop();
    app.game_window.capture_cursor();
    frame(&mut app, &mut window);
    assert_eq!(window.calls, vec![Call::CursorGrab(CursorGrab::Locked)]);

    // Away and back with no frame between: the game view's hold went with
    // the focus, and only a click hands the cursor over again.
    window.calls.clear();
    app.focus_cursor(false, &mut window);
    app.focus_cursor(true, &mut window);
    assert_eq!(window.calls, vec![Call::CursorGrab(CursorGrab::None)]);
    assert!(!app.game_window.cursor_captured());
    frame(&mut app, &mut window);
    assert_eq!(window.calls, vec![Call::CursorGrab(CursorGrab::None)]);
}

/// A page with the lock granted after a click.
fn locked_page() -> (App, FakeWindow) {
    let mut app = mouse_look();
    let mut window = FakeWindow::browser();
    app.game_window.refresh(&window);
    app.input.on_mouse_button(crate::MouseButton::Left, true);
    frame(&mut app, &mut window);
    app.input.on_mouse_button(crate::MouseButton::Left, false);
    window.page_lock = Some(CursorGrab::Locked);
    app.game_window.refresh_shown(&window);
    assert_eq!(app.game_window.cursor_grab(), CursorGrab::Locked);
    window.calls.clear();
    (app, window)
}

#[test]
fn escape_letting_go_of_a_page_s_lock_does_not_ask_for_it_again() {
    let (mut app, mut window) = locked_page();
    // The browser's Escape: the page lets go, and the key reaches the game.
    window.page_lock = Some(CursorGrab::None);
    app.game_window.refresh_shown(&window);
    app.input.on_key(crate::KeyCode::Escape, true, false);
    assert!(!app.input.saw_gesture(), "Escape is no gesture");
    frame(&mut app, &mut window);
    assert!(window.calls.is_empty(), "{:?}", window.calls);
    assert_eq!(app.game_window.cursor_grab(), CursorGrab::None);
    assert_eq!(app.game_window.cursor_grab_wanted(), CursorGrab::Locked);
}

#[test]
fn a_page_s_lock_is_not_asked_for_in_the_frame_it_was_let_go_of() {
    let (mut app, mut window) = locked_page();
    window.page_lock = Some(CursorGrab::None);
    app.game_window.refresh_shown(&window);
    app.input.on_mouse_button(crate::MouseButton::Left, true);
    frame(&mut app, &mut window);
    assert!(window.calls.is_empty(), "{:?}", window.calls);
    // The next gesture asks.
    app.input.on_key(crate::KeyCode::KeyW, true, false);
    app.game_window.refresh_shown(&window);
    frame(&mut app, &mut window);
    assert_eq!(window.calls, vec![Call::CursorGrab(CursorGrab::Locked)]);
}

/// A game that asks for nothing.
struct Quiet;

impl crate::Game for Quiet {}

/// A game that asks for the cursor locked on its first turn.
struct Looks(bool);

impl crate::Game for Looks {
    fn update(&mut self, tick: &mut crate::Tick<'_>) {
        if !self.0 {
            tick.window.set_cursor_grab(CursorGrab::Locked);
            self.0 = true;
        }
    }
}

#[test]
fn a_stopped_game_s_cursor_wish_is_not_the_next_play_s() {
    let mut app = App::default().with_simulation().with_ui(|_, _| {});
    let mut window = FakeWindow::desktop();
    // Play: the game asks for the lock, and the game view holds it.
    super::super::ui_frame::replace_game(
        &mut app.game,
        &mut app.game_window,
        &mut app.ui_controls,
        (&mut app.quit, &mut app.graphics),
        Some(Box::new(Looks(false))),
        Session::Ends,
    );
    frame(&mut app, &mut window);
    app.game_window.capture_cursor();
    frame(&mut app, &mut window);
    assert_eq!(window.calls, vec![Call::CursorGrab(CursorGrab::Locked)]);
    assert!(app.game_window.wants_cursor());
    app.ui_controls.set_scale(1.5);

    // Stop, then Play a game that asks for nothing.
    super::super::ui_frame::replace_game(
        &mut app.game,
        &mut app.game_window,
        &mut app.ui_controls,
        (&mut app.quit, &mut app.graphics),
        None,
        Session::Ends,
    );
    assert!(!app.game_window.wants_cursor(), "forgotten on Stop");
    assert_eq!(app.ui_controls.scale(), 1.0, "its HUD size too");
    frame(&mut app, &mut window);
    assert_eq!(app.game_window.cursor_grab(), CursorGrab::None);
    super::super::ui_frame::replace_game(
        &mut app.game,
        &mut app.game_window,
        &mut app.ui_controls,
        (&mut app.quit, &mut app.graphics),
        Some(Box::new(Quiet)),
        Session::Ends,
    );
    frame(&mut app, &mut window);
    assert!(!app.game_window.wants_cursor(), "until the game asks");
}

#[test]
fn a_hot_reload_keeps_the_hud_size_and_the_quality_and_stop_does_not() {
    let mut app = App::default().with_simulation().with_ui(|_, _| {});
    let replace = |app: &mut App, game: Option<Box<dyn crate::Game>>, session| {
        super::super::ui_frame::replace_game(
            &mut app.game,
            &mut app.game_window,
            &mut app.ui_controls,
            (&mut app.quit, &mut app.graphics),
            game,
            session,
        );
    };
    replace(&mut app, Some(Box::new(Quiet)), Session::Ends);
    app.ui_controls.set_scale(1.25);
    let low = crate::GraphicsQuality::Low;
    app.graphics.set_quality(low);
    // The editor's reload: the old game's turns end, the new code's begin
    // — or the old code's again when the swap failed.
    replace(&mut app, None, Session::GoesOn);
    replace(&mut app, Some(Box::new(Quiet)), Session::GoesOn);
    assert_eq!(app.ui_controls.scale(), 1.25, "kept over the reload");
    assert_eq!(app.graphics.quality(), low);
    replace(&mut app, None, Session::Ends);
    assert_eq!(app.ui_controls.scale(), 1.0, "Stop puts it back");
    assert_eq!(app.graphics.quality(), crate::GraphicsQuality::High);
}
