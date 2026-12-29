//! A game's clipboard: a text field's keys on it, and a tick's own reads
//! and copies, headless — on the run's own clipboard, never the system's.

use std::cell::RefCell;
use std::rc::Rc;

use fanalor_core::{App, Headless, KeyCode};
use fanalor_ecs::Entity;
use fanalor_render::glam::Vec2;
use fanalor_scene::{SceneId, UiHiddenText, UiRect, UiTextField};

const FRAME: f32 = 1.0 / 60.0;

/// A session with one field, focused, holding `text`.
fn field(app: App, text: &str) -> (Headless, Entity) {
    let mut session = Headless::new(app).with_screen(Vec2::new(400.0, 300.0));
    let world = session.world_mut();
    let field = world.spawn();
    world.insert(field, SceneId::new());
    world.insert(
        field,
        UiRect::pinned(Vec2::ZERO, Vec2::ZERO, Vec2::new(300.0, 30.0)),
    );
    world.insert(field, UiTextField::with_text(text));
    session.focus(Some(field));
    (session, field)
}

/// Presses `code`, typing `text`, with Ctrl held — Cmd on macOS — for one
/// frame, as a window would feed it.
fn command(session: &mut Headless, code: KeyCode, text: &str) {
    let (ctrl, logo) = (!cfg!(target_os = "macos"), cfg!(target_os = "macos"));
    let input = session.input_mut();
    input.typing_mut().on_modifiers(false, ctrl, false, logo);
    input.on_key(code, true, false);
    input.typing_mut().on_key(code, true, Some(text));
    session.step(1, FRAME);
    let input = session.input_mut();
    input.on_key(code, false, false);
    input.typing_mut().on_modifiers(false, false, false, false);
}

fn text(session: &Headless, field: Entity) -> String {
    let field = session.world().get::<UiTextField>(field);
    field.expect("a field").text.clone()
}

#[test]
fn an_invitation_is_pasted_in_a_focused_field_by_the_keys() {
    let (mut session, field) = field(App::default(), "");
    let invitation = format!("fan://{}", "7Qk2".repeat(31));
    session.clipboard_mut().set_text(&format!("{invitation}\n"));
    command(&mut session, KeyCode::KeyV, "v");
    assert_eq!(text(&session, field), invitation);
    assert!(session.controls().changed(field));
    assert!(!session.controls().submitted(field));
    // One press, one paste.
    session.step(2, FRAME);
    assert_eq!(text(&session, field), invitation);
}

#[test]
fn a_field_s_selection_is_copied_and_cut_by_the_keys() {
    let (mut session, field) = field(App::default(), "my key");
    command(&mut session, KeyCode::KeyA, "a");
    command(&mut session, KeyCode::KeyC, "c");
    assert_eq!(session.clipboard_mut().text().as_deref(), Some("my key"));
    assert_eq!(text(&session, field), "my key");
    session.clipboard_mut().set_text("");
    command(&mut session, KeyCode::KeyX, "x");
    assert_eq!(session.clipboard_mut().text().as_deref(), Some("my key"));
    assert_eq!(text(&session, field), "");
}

#[test]
fn a_hidden_field_takes_a_paste_and_gives_nothing_to_a_copy_or_a_cut() {
    let (mut session, field) = field(App::default(), "");
    session.world_mut().insert(field, UiHiddenText::default());
    session.clipboard_mut().set_text("hunter2");
    command(&mut session, KeyCode::KeyV, "v");
    assert_eq!(text(&session, field), "hunter2");
    session.clipboard_mut().set_text("before");
    command(&mut session, KeyCode::KeyA, "a");
    for (code, letter) in [(KeyCode::KeyC, "c"), (KeyCode::KeyX, "x")] {
        command(&mut session, code, letter);
        assert_eq!(session.clipboard_mut().text().as_deref(), Some("before"));
        assert_eq!(text(&session, field), "hunter2");
    }
}

#[test]
fn a_tick_reads_and_copies_with_no_field() {
    let read = Rc::new(RefCell::new(None));
    let seen = Rc::clone(&read);
    let app = App::default().with_update(move |tick| {
        if let Some(text) = tick.clipboard.text() {
            tick.clipboard.set_secret_text(&format!("{text}!"));
            *seen.borrow_mut() = Some(text);
        }
    });
    let mut session = Headless::new(app);
    session.step(1, FRAME);
    assert_eq!(*read.borrow(), None, "a run's clipboard starts empty");
    session.clipboard_mut().set_text("invite");
    session.step(1, FRAME);
    assert_eq!(read.borrow().as_deref(), Some("invite"));
    assert_eq!(session.clipboard_mut().text().as_deref(), Some("invite!"));
    assert_eq!(
        Headless::new(App::default()).clipboard_mut().text(),
        None,
        "each run has its own"
    );
}

/// A key typed in a field reaches the game's own reads too, and a game
/// asks `tick.ui.editing` before it acts: a paste's is no different.
#[test]
fn a_paste_s_key_reaches_the_game_as_a_typed_letter_s_does() {
    let seen = Rc::new(RefCell::new(Vec::new()));
    let presses = Rc::clone(&seen);
    let app = App::default().with_update(move |tick| {
        for code in [KeyCode::KeyV, KeyCode::KeyB] {
            if tick.input.was_key_pressed(code) {
                let editing = tick.ui.editing(tick.world).is_some();
                presses.borrow_mut().push((code, editing));
            }
        }
    });
    let (mut session, field) = field(app, "");
    session.clipboard_mut().set_text("p");
    command(&mut session, KeyCode::KeyV, "v");
    let input = session.input_mut();
    input.on_key(KeyCode::KeyB, true, false);
    input.typing_mut().on_key(KeyCode::KeyB, true, Some("b"));
    session.step(1, FRAME);
    assert_eq!(text(&session, field), "pb");
    assert_eq!(
        *seen.borrow(),
        [(KeyCode::KeyV, true), (KeyCode::KeyB, true)]
    );
}
