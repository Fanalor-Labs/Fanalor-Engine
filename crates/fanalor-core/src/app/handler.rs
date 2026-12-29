//! The event loop's callbacks: the window made, its events, the frame asked
//! for.

use std::sync::Arc;

use winit::application::ApplicationHandler;
use winit::event::{DeviceEvent, DeviceId, StartCause, WindowEvent};
use winit::event_loop::ActiveEventLoop;
use winit::window::WindowId;

use super::{platform, App};

impl ApplicationHandler for App {
    fn new_events(&mut self, _event_loop: &ActiveEventLoop, cause: StartCause) {
        // An undrawn frame's wait ran out (`pacer.rs`).
        platform::resume_time_reached(self, cause);
    }

    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        // A phone resumes every time the app is back; only the first pass
        // builds.
        if self.window.is_some() {
            #[cfg(not(target_arch = "wasm32"))]
            self.back_on_screen();
            return;
        }

        let window = Arc::new(
            event_loop
                .create_window(self.config.to_attributes())
                .expect("failed to create window"),
        );

        // Held from here, so a second `resumed` while the renderer is still
        // on its way (the web) does not build a second one.
        self.window = Some(window.clone());
        self.clipboard = crate::clipboard::Clipboard::of_window(&window, event_loop);
        platform::start_renderer(self, window);
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn suspended(&mut self, event_loop: &ActiveEventLoop) {
        self.off_screen(event_loop);
    }

    fn user_event(&mut self, _event_loop: &ActiveEventLoop, (): ()) {
        // The one event sent to the loop: the web's renderer, built — the
        // first, or one made again after a loss.
        #[cfg(target_arch = "wasm32")]
        {
            if let Some(renderer) = self.take_renderer() {
                self.finish_resume(renderer);
            }
            if let Some(made) = self.take_recovered() {
                self.recovery_arrived(made);
            }
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        // Told to end already: what the loop still hands over before it does
        // — a second close, a redraw — finds the game's last frame behind it.
        if self.closing.is_over() {
            return;
        }
        // What the page's player pasted, before what was typed after it.
        #[cfg(target_arch = "wasm32")]
        for text in self.clipboard.take_pasted() {
            self.input.typing_mut().on_paste(&text);
        }
        // egui gets first refusal. A keystroke aimed at a text field must not
        // also fly the camera, and a click on a panel must not select in the
        // scene behind it.
        let consumed = match (self.egui.as_mut(), self.window.as_ref()) {
            (Some(egui), Some(window)) => egui.on_window_event(window, &event),
            _ => false,
        };
        // What egui leaves, and what of the editor's game view is the
        // playing game's though egui takes it (`app/game_input.rs`).
        self.feed_game_input(&event, consumed);
        // Before the renderer check: a key pressed while the device is still
        // on its way is the page's gesture all the same.
        #[cfg(target_arch = "wasm32")]
        self.on_web_event(&event);

        if self.renderer.is_none() {
            return;
        }

        match event {
            WindowEvent::CloseRequested => {
                // A UI that does not run, the device lost, cannot answer.
                let ui_answers = self.ui.is_some() && !self.notice_loss();
                if self.window_requests.on_close_requested(ui_answers) {
                    log::info!("close requested, shutting down");
                    // Now, not at a redraw: a minimised window has none.
                    self.last_frame();
                    event_loop.exit();
                }
            }
            WindowEvent::Resized(size) => {
                if let Some(renderer) = self.renderer.as_mut() {
                    renderer.resize(size.width, size.height);
                }
                // A resize is also how fullscreen arriving, or leaving by
                // the platform's own key, shows.
                self.refresh_game_window();
            }
            WindowEvent::Moved(_) | WindowEvent::ScaleFactorChanged { .. } => {
                // Another monitor, other modes.
                self.refresh_game_window();
            }
            WindowEvent::Focused(focused) => {
                // A held cursor is let go of at once, and held again on
                // the way back.
                self.on_window_focus(focused);
                #[cfg(target_os = "android")]
                if focused {
                    crate::start::fill_screen();
                }
            }
            // Asked for as the app left the screen: nothing to draw on.
            WindowEvent::RedrawRequested if self.off_screen => {}
            WindowEvent::RedrawRequested => {
                self.refresh_game_window_shown();
                self.update();

                // A lost device draws nothing while it is made again; the
                // game keeps ticking (`device_lost`), paced by `next_frame`.
                let drew = self.gpu_usable();
                if drew {
                    if self.ui.is_some() {
                        self.redraw_with_ui();
                    } else {
                        self.redraw_without_ui();
                    }
                }

                // Between this frame and the next, as the scene changes
                // were: fullscreen, size, vsync and the cursor change on a
                // window that is not being drawn into. Before the input
                // ends, which says whether the frame had a gesture.
                self.apply_game_window();

                // Must come after everything that reads input this frame.
                self.input.end_frame();

                // A close the UI agreed to, or asked for itself; or the
                // game's quit (`app/quit.rs`), after the frame it asked in.
                if let Some(why) = self.exit_after_frame() {
                    log::info!("closing, {why}");
                    self.closing.end();
                    event_loop.exit();
                    return;
                }

                platform::next_frame(self, event_loop, drew);
            }
            _ => {}
        }
    }

    fn exiting(&mut self, _event_loop: &ActiveEventLoop) {
        // Ended with no close asked first: the page left (winit's
        // `pagehide`), or macOS's Quit, which goes past the window. After
        // any other end the last frame is behind.
        self.loop_ended();
    }

    fn device_event(&mut self, _event_loop: &ActiveEventLoop, _id: DeviceId, event: DeviceEvent) {
        self.on_device_event(&event);
    }
}
