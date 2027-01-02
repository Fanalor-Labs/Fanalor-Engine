use std::cell::RefCell;
use std::rc::Rc;

use fanalor_assets::AssetPath;
use fanalor_testkit::scratch_root;

use super::*;
use crate::Headless;

const FRAME: f32 = 1.0 / 60.0;

/// What each per-frame turn saw: `close_requested`, and its delta.
type Turns = Rc<RefCell<Vec<(bool, f32)>>>;

fn game() -> (App, Turns) {
    let turns = Turns::default();
    let log = turns.clone();
    let app = App::default().with_simulation().with_update(move |tick| {
        log.borrow_mut().push((tick.close_requested(), tick.delta));
    });
    (app, turns)
}

/// Whether each turn so far was told of a close.
fn told(turns: &Turns) -> Vec<bool> {
    turns.borrow().iter().map(|turn| turn.0).collect()
}

/// No redraw is asked for or waited on: what a minimised window, which has
/// none, needs. The app has neither window nor renderer here, so the frame
/// that ran is one that drew nothing.
#[test]
fn a_close_runs_one_last_frame_at_once_and_says_so() {
    let (mut app, turns) = game();
    app.advance(FRAME);
    app.advance(FRAME);
    assert_eq!(told(&turns), [false, false]);

    app.last_frame();
    assert_eq!(told(&turns), [false, false, true]);
    assert!(app.closing.is_over(), "nothing runs after it");
}

#[test]
fn a_second_close_and_the_loop_s_end_find_the_last_frame_behind_them() {
    let (mut app, turns) = game();
    app.advance(FRAME);
    app.last_frame();
    // Clicked again before the loop ended; then `exiting`.
    app.last_frame();
    app.last_frame();
    assert_eq!(told(&turns), [false, true]);
}

#[test]
fn every_hook_of_the_last_frame_is_told() {
    let hooks = Rc::new(RefCell::new(Vec::new()));
    let (update, fixed, late) = (hooks.clone(), hooks.clone(), hooks.clone());
    let mut session = Headless::new(
        App::default()
            .with_update(move |tick| update.borrow_mut().push(("update", tick.close_requested())))
            .with_fixed_update(move |tick| {
                fixed.borrow_mut().push(("fixed", tick.close_requested()));
            })
            .with_late_update(move |tick| late.borrow_mut().push(("late", tick.close_requested()))),
    );
    session.step(1, FRAME);
    hooks.borrow_mut().clear();
    assert!(session.request_close());
    session.step(1, FRAME);
    assert_eq!(
        *hooks.borrow(),
        [("update", true), ("fixed", true), ("late", true)]
    );
}

#[test]
fn a_quit_is_not_a_close() {
    let (app, turns) = game();
    let mut app = app.with_late_update(|tick| tick.quit());
    app.advance(FRAME);
    assert!(app.exit_after_frame().is_some());
    // What the loop does with it, `exiting` included.
    app.closing.end();
    app.last_frame();
    assert_eq!(told(&turns), [false], "it saved before it asked");
}

/// Its window is the UI's: closing the editor is not closing the game its
/// Play runs, and the UI's own answer (`with_close_guard`) came first.
#[test]
fn under_a_ui_the_game_is_told_nothing() {
    let (app, turns) = game();
    let mut app = app.with_ui(|_, _| {}).with_close_guard();
    app.advance(FRAME);
    assert!(
        !app.window_requests.on_close_requested(true),
        "the UI is asked, and the window waits"
    );
    app.advance(FRAME);
    app.window_requests.close();
    assert_eq!(app.exit_after_frame(), Some("as the UI asked"));
    app.last_frame();
    assert_eq!(told(&turns), [false, false]);
    assert!(app.closing.is_over());
}

#[test]
fn a_game_that_had_no_turn_gets_none_to_save_in() {
    let (mut app, turns) = game();
    app.last_frame();
    assert!(told(&turns).is_empty());
    assert!(app.closing.is_over());

    // Nor one whose app never simulates.
    let (mut app, turns) = game();
    app.set_simulating(false);
    app.advance(FRAME);
    app.last_frame();
    assert!(told(&turns).is_empty());
}

#[test]
fn a_paused_game_is_told_in_a_turn_of_no_time() {
    let (app, turns) = game();
    let mut session = Headless::new(app);
    session.step(1, FRAME);
    session.set_simulating(false);
    session.step(3, FRAME);
    assert_eq!(told(&turns), [false], "paused");

    assert!(session.request_close());
    session.step(1, FRAME);
    assert_eq!(*turns.borrow(), [(false, FRAME), (true, 0.0)]);
}

#[test]
fn a_game_changing_scene_is_told() {
    let root = scratch_root();
    std::fs::create_dir_all(root.join("scenes")).expect("dir");
    std::fs::write(root.join("scenes/next.ron"), "(version: 4, entities: [])").expect("writes");
    let (app, turns) = game();
    let mut app = app.with_asset_root(&*root);
    app.advance(FRAME);
    // Begun, and not one frame of it loaded.
    app.begin_scene_change(&AssetPath::new("scenes/next.ron").expect("a path"), None);
    assert!(app.is_changing_scene());

    app.last_frame();
    assert_eq!(told(&turns), [false, true]);
}

#[test]
fn a_headless_session_goes_on_after_the_frame_that_was_told() {
    let (app, turns) = game();
    let mut session = Headless::new(app);
    assert!(!session.request_close(), "no turn yet: nothing to keep");
    session.step(1, FRAME);
    // Twice before the frame is the same close.
    assert!(session.request_close());
    assert!(session.request_close());
    session.step(3, FRAME);
    assert_eq!(told(&turns), [false, true, false, false]);
}

/// A page left and macOS's Quit never drop the app.
#[test]
fn the_server_hears_the_goodbye_as_the_loop_ends_with_the_app_still_there() {
    use crate::net::{DisconnectReason, MemoryNetwork, NetConfig, NetEvent};

    let network = MemoryNetwork::new();
    let transport = network.endpoint();
    let address = transport.address();
    let mut server = Headless::new(App::default());
    server.net_mut().host_on(transport, NetConfig::default());
    let (mut client, _turns) = game();
    client
        .net
        .join_on(network.endpoint(), address, NetConfig::default());
    for _ in 0..240 {
        server.step(1, FRAME);
        client.advance(FRAME);
        if client.net.local_id().is_some() {
            break;
        }
    }
    assert!(client.net.local_id().is_some(), "never joined");

    client.loop_ended();
    let mut left = None;
    for _ in 0..5 {
        server.step(1, FRAME);
        for event in server.net().events() {
            if let NetEvent::Disconnected { reason, .. } = event {
                left = Some(*reason);
            }
        }
    }
    assert_eq!(left, Some(DisconnectReason::Closed));
    assert!(client.closing.is_over(), "and it is still here");
}
