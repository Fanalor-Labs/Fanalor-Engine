//! Mouse look's cursor (`src/look.rs`) through the headless input: a click
//! holds and hides it, Escape lets it go and shows it, and a click while
//! it is held changes nothing.

use fanalor_core::{CursorGrab, KeyCode, MouseButton};

#[path = "support/session.rs"]
mod session;

#[test]
fn a_click_holds_the_cursor_and_escape_lets_it_go() {
    let mut session = session::open(session::app(), 640, 360);
    session.step(1, session::FRAME);
    assert_eq!(session.window().cursor_grab(), CursorGrab::None);
    assert!(session.window().cursor_visible());

    let click = |session: &mut fanalor_core::Headless| {
        session.input_mut().on_mouse_button(MouseButton::Left, true);
        session.step(1, session::FRAME);
        session
            .input_mut()
            .on_mouse_button(MouseButton::Left, false);
        session.step(1, session::FRAME);
    };
    click(&mut session);
    assert_eq!(session.window().cursor_grab(), CursorGrab::Locked);
    assert!(!session.window().cursor_visible(), "hidden while held");
    click(&mut session);
    assert_eq!(session.window().cursor_grab(), CursorGrab::Locked);

    session.input_mut().on_key(KeyCode::Escape, true, false);
    session.step(1, session::FRAME);
    session.input_mut().on_key(KeyCode::Escape, false, false);
    session.step(1, session::FRAME);
    assert_eq!(session.window().cursor_grab(), CursorGrab::None);
    assert!(session.window().cursor_visible(), "shown again");
}
