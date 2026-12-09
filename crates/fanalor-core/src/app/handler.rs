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
        // Android and iOS resume more than once; only the first pass builds.
        if self.window.is_some() {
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
        platform::start_renderer(self, window);
    }

    fn user_event(&mut self, _event_loop: &ActiveEventLoop, (): ()) {
        // The one event sent to the loop: the web's renderer, built.
        #[cfg(target_arch = "wasm32")]
        if let Some(renderer) = self.take_renderer() {
            self.finish_resume(renderer);
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        // egui gets first refusal. A keystroke aimed at a text field must not
        // also fly the camera, and a click on a panel must not select in the
        // scene behind it.
        let consumed = match (self.egui.as_mut(), self.window.as_ref()) {
            (Some(egui), Some(window)) => egui.on_window_event(window, &event),
            _ => false,
        };
        // Over the editor's game view, a playing game's buttons and wheel
        // are its own as well as egui's — unless egui draws something over
        // the view there, which its topmost layer under the cursor says.
        self.game_pointer.track(&event);
        let layer_at = self
            .game_pointer
            .cursor_in_points()
            .zip(self.egui.as_ref())
            .and_then(|(at, egui)| egui.context().layer_id_at(at));
        let games = consumed
            && self.game_pointer.is_games(
                &event,
                self.game_window.cursor_captured(),
                &self.input,
                layer_at,
            );
        if !consumed || games {
            self.input.process_window_event(&event);
        }
        // Before the renderer check: a key pressed while the device is still
        // on its way is the page's gesture all the same.
        #[cfg(target_arch = "wasm32")]
        self.on_web_event(&event);

        if self.renderer.is_none() {
            return;
        }

        match event {
            WindowEvent::CloseRequested => {
                // A UI that no longer runs, the device lost, cannot answer.
                let ui_answers = self.ui.is_some() && self.gpu_usable();
                if self.window_requests.on_close_requested(ui_answers) {
                    log::info!("close requested, shutting down");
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
            }
            WindowEvent::RedrawRequested => {
                self.refresh_game_window_shown();
                self.update();

                // A lost device draws nothing more; the game keeps ticking
                // (`device_lost`), paced by `next_frame`.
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

                // A close the UI agreed to, or asked for itself.
                if self.window_requests.should_exit() {
                    log::info!("closing, as the UI asked");
                    event_loop.exit();
                    return;
                }

                platform::next_frame(self, event_loop, drew);
            }
            _ => {}
        }
    }

    fn device_event(&mut self, _event_loop: &ActiveEventLoop, _id: DeviceId, event: DeviceEvent) {
        self.on_device_event(&event);
    }
}
