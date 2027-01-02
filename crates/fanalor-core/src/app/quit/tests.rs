use std::cell::Cell;
use std::rc::Rc;

use super::super::ui_frame::{replace_game, Session};
use super::*;
use crate::window::fake::{Call, FakeWindow};
use crate::window::Fullscreen;

const FRAME: f32 = 1.0 / 60.0;

/// A frame as the window's loop runs one, up to the question it ends on.
fn frame(app: &mut App, window: &mut FakeWindow) -> Option<&'static str> {
    app.advance(FRAME);
    app.carry_out_window_requests(window);
    app.input.end_frame();
    app.exit_after_frame()
}

/// A game that quits on its third frame — three times, and from its fixed
/// hook too — then goes on with the frame.
fn quits_on_the_third_frame(after: Rc<Cell<bool>>) -> App {
    let mut frames = 0;
    App::default()
        .with_simulation()
        .with_update(move |tick| {
            frames += 1;
            if frames == 3 {
                tick.quit();
                tick.quit();
                // The rest of the frame is still the game's.
                tick.window.set_fullscreen(Fullscreen::Borderless);
                tick.quit();
                after.set(true);
            }
        })
        .with_fixed_update(|tick| {
            if tick.quit.is_asked() {
                tick.quit();
            }
        })
}

#[test]
fn the_loop_ends_after_the_frame_the_game_asked_in() {
    let after = Rc::new(Cell::new(false));
    let mut app = quits_on_the_third_frame(after.clone());
    let mut window = FakeWindow::desktop();
    assert_eq!(frame(&mut app, &mut window), None);
    assert_eq!(frame(&mut app, &mut window), None);
    assert_eq!(
        frame(&mut app, &mut window),
        Some("as the game asked"),
        "after the frame it was asked in, not the next"
    );
    assert!(after.get(), "the tick ran on past its quit");
    assert_eq!(
        window.calls,
        vec![Call::Fullscreen(Fullscreen::Borderless)],
        "the frame's window requests carried out before the loop ends"
    );
    // Asked again and again, one request: a frame more still ends the loop,
    // and nothing takes it back.
    assert_eq!(frame(&mut app, &mut window), Some("as the game asked"));
}

/// Frames until the loop ends, and the frame the request was made in.
fn frames_to_the_end(app: &mut App, asked_in: &Cell<Option<u32>>, delta: f32) -> (u32, u32) {
    let mut window = FakeWindow::desktop();
    for frame in 1..=10 {
        app.advance(delta);
        app.carry_out_window_requests(&mut window);
        app.input.end_frame();
        if app.exit_after_frame().is_some() {
            let asked = asked_in.get().expect("asked before the loop ended");
            return (frame, asked);
        }
    }
    panic!("the loop never ended");
}

#[test]
fn a_quit_from_the_fixed_hook_ends_the_loop_after_its_frame() {
    // The frame each hook runs in, counted by the per-frame hook, which
    // runs first.
    let frame = Rc::new(Cell::new(0));
    let asked_in = Rc::new(Cell::new(None));
    let (count, asked) = (frame.clone(), asked_in.clone());
    let mut fixed = 0;
    let mut app = App::default()
        .with_simulation()
        .with_update(move |_| count.set(count.get() + 1))
        .with_fixed_update(move |tick| {
            fixed += 1;
            if fixed == 3 {
                tick.quit();
                asked.set(Some(frame.get()));
            }
        });
    // About two fixed steps a frame, so the third falls in a later frame
    // than the first, whichever way the clock rounds.
    let (ended, asked) = frames_to_the_end(&mut app, &asked_in, 2.0 / 60.0);
    assert!(asked > 1, "asked in frame {asked}");
    assert_eq!(ended, asked, "after the frame whose step asked");
}

#[test]
fn a_quit_from_the_late_hook_ends_the_loop_after_its_frame() {
    let asked_in = Rc::new(Cell::new(None));
    let asked = asked_in.clone();
    let mut late = 0;
    let mut app = App::default()
        .with_simulation()
        .with_late_update(move |tick| {
            late += 1;
            if late == 2 {
                tick.quit();
                asked.set(Some(late));
            }
        });
    let (ended, asked) = frames_to_the_end(&mut app, &asked_in, FRAME);
    assert_eq!(
        (ended, asked),
        (2, 2),
        "after the frame whose late turn asked"
    );
}

#[test]
fn the_ui_s_close_still_ends_the_loop_first() {
    let mut app = App::default().with_simulation();
    let mut window = FakeWindow::desktop();
    app.window_requests.close();
    app.quit.ask();
    assert_eq!(frame(&mut app, &mut window), Some("as the UI asked"));
}

#[test]
fn with_a_ui_the_ui_answers_and_stop_forgets_an_unanswered_one() {
    let after = Rc::new(Cell::new(false));
    let mut app = quits_on_the_third_frame(after).with_ui(|_, _| {});
    let mut window = FakeWindow::desktop();
    for _ in 0..4 {
        assert_eq!(
            frame(&mut app, &mut window),
            None,
            "the editor's window is not the game's to close"
        );
    }
    assert!(app.quit.is_asked(), "kept for the UI");
    assert!(app.quit.take(), "the editor takes it, and stops its play");
    assert!(!app.quit.take(), "once");

    // A hot reload is the same session: the request stays for the UI.
    app.quit.ask();
    let replace = |app: &mut App, session| {
        replace_game(
            &mut app.game,
            &mut app.game_window,
            &mut app.ui_controls,
            (&mut app.quit, &mut app.graphics),
            None,
            session,
        );
    };
    replace(&mut app, Session::GoesOn);
    assert!(app.quit.is_asked());
    // Stop with it unanswered: the next Play is not stopped by it.
    replace(&mut app, Session::Ends);
    assert!(!app.quit.is_asked());
}
