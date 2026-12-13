//! Starting the loop in a browser, where nothing may block.
//!
//! The device arrives through promises, so the renderer is built in a
//! future (`spawn_local`) and handed back to the loop through a slot the
//! loop owns, with a wake-up through the event loop's proxy: the loop then
//! finishes `resumed` in `user_event`, on its own turn, exactly as natively
//! it does inline. Bevy and every winit-on-the-web sample take this shape;
//! the slot rather than the renderer in the event keeps the proxy's event
//! type `()` on both targets.
//!
//! The page's rules also live here: sound waits for a user gesture, and keys
//! reach the canvas only while it has the focus.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use fanalor_render::{GpuInitError, Renderer};
use winit::event::{StartCause, TouchPhase, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy};
use winit::platform::web::EventLoopExtWebSys;
use winit::window::Window;

use super::App;

/// The renderer on its way, and how to say it has arrived.
#[derive(Default)]
pub(super) struct WebState {
    slot: Rc<RefCell<Option<Renderer>>>,
    /// A renderer made again after a loss, or why there is none.
    recovered: Rc<RefCell<Option<Result<Renderer, GpuInitError>>>>,
    proxy: Option<EventLoopProxy<()>>,
}

/// Hands `app` to the browser's event loop and returns at once: the page's
/// animation frames drive it from here.
pub(super) fn run(mut app: App, event_loop: EventLoop<()>) {
    // A frame is asked for at the end of every frame, and the browser paces
    // those to the display; polling between them would spin for nothing.
    event_loop.set_control_flow(ControlFlow::Wait);
    app.web.proxy = Some(event_loop.create_proxy());
    event_loop.spawn_app(app);
}

/// Starts building the renderer for `window`; [`App::finish_resume`] runs
/// when it is done, from `user_event`.
pub(super) fn start_renderer(app: &mut App, window: Arc<Window>) {
    let Some(proxy) = app.web.proxy.clone() else {
        log::error!("no event loop proxy: App::run was bypassed, so nothing can draw");
        return;
    };
    let slot = Rc::clone(&app.web.slot);
    wasm_bindgen_futures::spawn_local(async move {
        // The canvas may not be laid out yet; the size is corrected once
        // the renderer is in place (`take_renderer`'s caller resizes).
        let size = window.inner_size();
        let renderer = Renderer::new_async(window, size.width, size.height).await;
        *slot.borrow_mut() = Some(renderer);
        if proxy.send_event(()).is_err() {
            log::error!("the event loop closed before the renderer was ready");
        }
    });
}

/// Starts building a renderer for `window` again, after the device was
/// lost (`recovery.rs`); it arrives through `user_event`, as the first did,
/// or says why it could not be made.
pub(super) fn start_recovery(app: &mut App, window: Arc<Window>) {
    let Some(proxy) = app.web.proxy.clone() else {
        app.recovery_arrived(Err(GpuInitError::Device(
            "no event loop proxy to hand a renderer back through".to_owned(),
        )));
        return;
    };
    let slot = Rc::clone(&app.web.recovered);
    wasm_bindgen_futures::spawn_local(async move {
        let size = window.inner_size();
        let made = Renderer::try_new_async(window, size.width, size.height).await;
        *slot.borrow_mut() = Some(made);
        if proxy.send_event(()).is_err() {
            log::error!("the event loop closed before the renderer was made again");
        }
    });
}

/// Asks for the next frame. The browser paces it to the display whether
/// the last one drew or not, so nothing waits here (`pacer.rs` is native).
pub(super) fn next_frame(app: &mut App, _event_loop: &ActiveEventLoop, _drew: bool) {
    if let Some(window) = app.window.as_ref() {
        window.request_redraw();
    }
}

/// Nothing: the browser never sets a time to resume at.
pub(super) fn resume_time_reached(_app: &App, _cause: StartCause) {}

/// Gives the canvas the keyboard once the game can draw: a page's keys go
/// to whatever has the focus, and a canvas has none until clicked.
pub(super) fn started(window: &Window) {
    window.focus_window();
}

impl App {
    /// The renderer, if it arrived since the last call.
    pub(super) fn take_renderer(&mut self) -> Option<Renderer> {
        self.web.slot.borrow_mut().take()
    }

    /// The renderer made again after a loss, or why it could not be, if
    /// either arrived since the last call.
    pub(super) fn take_recovered(&mut self) -> Option<Result<Renderer, GpuInitError>> {
        self.web.recovered.borrow_mut().take()
    }

    /// Asks for the sound to start on each of the page's keys, clicks and
    /// touches until it has.
    ///
    /// Browsers keep an `AudioContext` suspended until the user interacts
    /// with the page, and only a call made while handling an event that
    /// *activates* it lifts that; Godot's and Unity's web exports wait for
    /// the same gesture. The HTML standard's list is a key down (not
    /// Escape), a mouse button down, and a touch's or a pen's pointer
    /// *up*, never a touch's pointer down — Safari keeps to it. So both
    /// ends of a click and of a touch ask, and asking does not end until
    /// the context reports running ([`Audio::is_running`]): a touch's
    /// down, refused, is followed by its lift, which works. Once running,
    /// nothing more is asked; a context the browser suspends again (a
    /// phone's call, the page hidden) is asked again by the next gesture.
    ///
    /// [`Audio::is_running`]: fanalor_audio::Audio::is_running
    pub(super) fn on_web_event(&mut self, event: &WindowEvent) {
        let gesture = match event {
            WindowEvent::KeyboardInput { event, .. } => event.state.is_pressed() && !event.repeat,
            WindowEvent::MouseInput { .. } => true,
            WindowEvent::Touch(touch) => {
                matches!(touch.phase, TouchPhase::Started | TouchPhase::Ended)
            }
            _ => false,
        };
        // Nothing to start while there is no device yet: the page remembers
        // its activation (sticky activation), so the stream opened later
        // starts on its own, and a gesture after that still asks here.
        if gesture && !self.audio.is_silent() && !self.audio.is_running() {
            self.audio.resume();
        }
    }
}
