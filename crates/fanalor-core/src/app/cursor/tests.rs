use fanalor_render::glam::Vec2;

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
