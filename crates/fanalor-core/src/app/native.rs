//! Starting the loop on a desktop or a phone: block on the device, run until closed.

use std::sync::Arc;
use std::time::Instant;

use fanalor_render::Renderer;
use winit::event::StartCause;
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::window::Window;

use super::App;

/// What the loop does between two drawn frames. A desktop's runs on, the
/// frame waiting in `present`. A phone's waits for the redraw each frame
/// asks for, which comes at once while the app is on the screen and not
/// before it is back: running on would hold a core for a game nobody sees.
const BETWEEN_FRAMES: ControlFlow = if cfg!(target_os = "android") {
    ControlFlow::Wait
} else {
    ControlFlow::Poll
};

/// Runs `app` on `event_loop` until the window closes.
pub(super) fn run(mut app: App, event_loop: EventLoop<()>) {
    event_loop.set_control_flow(BETWEEN_FRAMES);
    event_loop.run_app(&mut app).expect("event loop failed");
}

/// Builds the renderer for `window` now, blocking, and finishes startup.
pub(super) fn start_renderer(app: &mut App, window: Arc<Window>) {
    let size = window.inner_size();
    let renderer = Renderer::new(window, size.width, size.height);
    app.finish_resume(renderer);
}

/// Builds a renderer for `window` again, blocking, after the device was
/// lost (`recovery.rs`): its frame draws nothing either way.
pub(super) fn start_recovery(app: &mut App, window: Arc<Window>) {
    let size = window.inner_size();
    let made = Renderer::try_new(window, size.width, size.height);
    app.recovery_arrived(made);
    // The frame waited for the device and the stores, as startup's did:
    // the game did not live through that wait, so its next step does not
    // jump over it.
    app.clock.skip_stall();
}

/// Asks for the frame after one that `drew` or not. A drawn frame was paced
/// by `present`, so the next follows at once; an undrawn one waits for the
/// next 1/60 s (`pacer.rs`), and [`resume_time_reached`] asks for it then.
pub(super) fn next_frame(app: &mut App, event_loop: &ActiveEventLoop, drew: bool) {
    if drew {
        app.pacer.drawn();
        event_loop.set_control_flow(BETWEEN_FRAMES);
        if let Some(window) = app.window.as_ref() {
            window.request_redraw();
        }
    } else {
        let due = app.pacer.undrawn(Instant::now());
        event_loop.set_control_flow(ControlFlow::WaitUntil(due));
    }
}

/// The wait an undrawn frame set ran out: the next frame is due.
pub(super) fn resume_time_reached(app: &App, cause: StartCause) {
    if let StartCause::ResumeTimeReached { .. } = cause {
        if let Some(window) = app.window.as_ref() {
            window.request_redraw();
        }
    }
}
