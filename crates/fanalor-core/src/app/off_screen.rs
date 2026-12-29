//! An app that leaves the screen and comes back: a phone's, when its player
//! looks at another.
//!
//! The system takes the window's surface away as the app leaves and gives it
//! another on the way back, any number of times. The surface has to be let
//! go of before the call that says so returns, or the driver draws into
//! memory that is no longer the app's; the device and everything loaded on
//! it stay, so coming back takes a frame and not a loading screen. Nothing
//! ticks in between: the system gives an app nobody sees next to no time,
//! and may end it with no further word.

use winit::event_loop::{ActiveEventLoop, ControlFlow};

use super::App;

impl App {
    /// The surface is about to go: draws nothing, ticks nothing and is not
    /// heard until [`back_on_screen`](Self::back_on_screen).
    pub(super) fn off_screen(&mut self, event_loop: &ActiveEventLoop) {
        self.off_screen = true;
        if let Some(renderer) = self.renderer.as_mut() {
            renderer.release_surface();
        }
        self.audio.pause();
        // Until something happens, whatever an undrawn frame was waiting for.
        event_loop.set_control_flow(ControlFlow::Wait);
        log::info!("off the screen: waiting to be back");
    }

    /// There is a surface again: goes on from where it was.
    pub(super) fn back_on_screen(&mut self) {
        let Some(window) = self.window.clone() else {
            return;
        };
        if !std::mem::take(&mut self.off_screen) {
            return;
        }
        let size = window.inner_size();
        // A lost device's is made with the next one (`recovery.rs`).
        let sound = self.renderer.as_mut().filter(|r| !r.context().is_lost());
        let restored = sound.map(|r| r.restore_surface(window.clone(), size.width, size.height));
        if let Some(Err(e)) = restored {
            log::warn!("the window's surface could not be made again: {e}");
            // So is this one's, from the next frame on.
            if !self.plan_recovery() {
                self.say_given_up();
            }
        }
        self.audio.resume();
        // A field still typed in asks for its keyboard again.
        self.ime = Default::default();
        // The game did not live through the time away, so its next step does
        // not jump over it.
        self.clock.skip_stall();
        self.refresh_game_window();
        window.request_redraw();
        log::info!("back on the screen, {}×{}", size.width, size.height);
    }
}

#[cfg(all(test, target_os = "linux"))]
mod tests;
