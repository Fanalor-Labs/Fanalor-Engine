use std::cell::RefCell;
use std::rc::Rc;

use super::*;
use crate::window::fake::{Call, FakeWindow, HD};

const FRAME: f32 = 1.0 / 60.0;

#[test]
fn each_request_from_a_tick_reaches_the_window_between_frames() {
    // What the tick saw of the window each frame.
    let seen = Rc::new(RefCell::new(Vec::new()));
    let log = seen.clone();
    let mut frame = 0;
    let mut app = App::default().with_simulation().with_update(move |tick| {
        log.borrow_mut()
            .push((tick.window.fullscreen(), tick.window.size()));
        match frame {
            0 => {
                assert_eq!(tick.window.modes().len(), 2, "the monitor's modes");
                tick.window.set_fullscreen(Fullscreen::Exclusive(HD));
            }
            1 => tick.window.set_fullscreen(Fullscreen::Borderless),
            2 => {
                tick.window.set_size(1024, 576);
                tick.window.set_fullscreen(Fullscreen::Windowed);
                tick.window.set_vsync(false);
            }
            _ => {}
        }
        frame += 1;
    });
    let mut window = FakeWindow::desktop();
    app.game_window.refresh(&window);
    for _ in 0..4 {
        app.advance(FRAME);
        app.carry_out_window_requests(&mut window);
    }

    assert_eq!(
        window.calls,
        vec![
            Call::Fullscreen(Fullscreen::Exclusive(HD)),
            Call::Fullscreen(Fullscreen::Borderless),
            Call::Fullscreen(Fullscreen::Windowed),
            Call::Size(1024, 576),
            Call::Vsync(false),
        ]
    );
    assert_eq!(
        *seen.borrow(),
        vec![
            (Fullscreen::Windowed, (1280, 720)),
            (Fullscreen::Exclusive(HD), (1280, 720)),
            (Fullscreen::Borderless, (1920, 1080)),
            (Fullscreen::Windowed, (1024, 576)),
        ],
        "each frame reads what the last one asked for"
    );
    assert!(!app.game_window.vsync());
}

#[test]
fn the_editor_s_window_is_not_the_game_s() {
    let mut app = App::default()
        .with_ui(|_, _| {})
        .with_simulation()
        .with_update(|tick| tick.window.set_fullscreen(Fullscreen::Borderless));
    let mut window = FakeWindow::desktop();
    app.advance(FRAME);
    app.carry_out_window_requests(&mut window);
    assert!(window.calls.is_empty());
}
