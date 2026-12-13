//! Making the GPU device again after a loss, and every store with it.
//!
//! Recovery is startup again, keeping the CPU side: the lost renderer lets
//! go of the window's surface, a new one is built the way the first was
//! (natively at once, blocking; on the web in a future, back through
//! `user_event`; headless at once), and every store holding GPU objects is
//! rebuilt against it from what it kept on the CPU, under the handles the
//! world already holds (`recovery/stores.rs`). The frame that notices the
//! loss draws nothing; the one after draws again. Bevy's `Recover` takes
//! the same shape: renderer creation run again, then its startup systems
//! (docs/decisions/d158-a-lost-device-is-made-again.md).
//!
//! When to try, and when to stop, is `recovery/attempts.rs`'s.

mod attempts;
mod stores;

use fanalor_render::{wgpu, GpuInitError, Renderer, View2D};
// `std::time::Instant` panics on the web; `web-time`'s is the same type
// natively and `performance.now()` there.
#[cfg(not(target_arch = "wasm32"))]
use std::time::Instant;
#[cfg(target_arch = "wasm32")]
use web_time::Instant;

use super::{platform, App};

/// What the page's status line says while the device is made again.
#[cfg(target_arch = "wasm32")]
const RESTARTING: &str = "the GPU stopped; restarting it";

/// Recovery's state: its tries, and whether one is under way.
#[derive(Debug, Default)]
pub(super) struct Recovery {
    attempts: attempts::Attempts,
    /// A renderer is being built (the web's, in a future).
    in_flight: bool,
}

/// What the game set on the lost renderer and keeps no GPU object of:
/// carried onto the new one. Not its 2D `lighting`: the frame gathers it
/// from the world again, and its cookies are bind groups of the lost
/// device.
struct Kept {
    camera: View2D,
    clear_color: wgpu::Color,
    vsync: bool,
}

impl Kept {
    fn of(renderer: &Renderer) -> Self {
        Self {
            camera: renderer.camera,
            clear_color: renderer.clear_color,
            vsync: renderer.vsync(),
        }
    }

    fn onto(self, renderer: &mut Renderer) {
        renderer.camera = self.camera;
        renderer.clear_color = self.clear_color;
        renderer.set_vsync(self.vsync);
    }
}

impl App {
    /// A loss was just noticed: schedules the first try. Answers `false`
    /// when the run of losses is out of tries — the device is left lost
    /// ([`say_given_up`](Self::say_given_up)).
    pub(super) fn plan_recovery(&mut self) -> bool {
        self.recovery.attempts.lost(Instant::now())
    }

    /// Starts a try if one is due and none is under way.
    pub(super) fn recover_when_due(&mut self) {
        if self.recovery.in_flight || !self.recovery.attempts.is_due(Instant::now()) {
            return;
        }
        self.recovery.attempts.begin();
        self.recovery.in_flight = true;
        if let Some(renderer) = self.renderer.as_mut() {
            // Before the new surface: one window, one surface at a time.
            renderer.release_surface();
        }
        match self.window.clone() {
            Some(window) => {
                #[cfg(target_arch = "wasm32")]
                crate::start::status(RESTARTING);
                platform::start_recovery(self, window);
            }
            None => {
                let (width, height) = self
                    .scene_target
                    .as_ref()
                    .map_or((1, 1), |target| (target.width(), target.height()));
                let made = Renderer::headless(width, height).ok_or(GpuInitError::Adapter(
                    "no adapter for a headless device".to_owned(),
                ));
                self.recovery_arrived(made);
            }
        }
    }

    /// A try's renderer, or why there is none.
    pub(super) fn recovery_arrived(&mut self, made: Result<Renderer, GpuInitError>) {
        self.recovery.in_flight = false;
        match made {
            Ok(renderer) => self.install_recovered(renderer),
            Err(e) => self.recovery_failed(&e.to_string()),
        }
    }

    /// Puts `renderer` in the lost one's place and rebuilds every store
    /// against it — unless it is itself lost already, which is a failed try.
    pub(super) fn install_recovered(&mut self, mut renderer: Renderer) {
        // A loss before anything is built on it is recorded by this poll,
        // so the builds below are never the first to meet it.
        let _ = renderer.context().poll(wgpu::PollType::Poll);
        if renderer.context().is_lost() {
            let _ = renderer.context().take_unsaid_loss();
            self.recovery_failed("the new device was lost before anything was built on it");
            return;
        }
        if let Some(old) = self.renderer.take() {
            Kept::of(&old).onto(&mut renderer);
        }
        let adapter = renderer.context().device().adapter_info().name;
        self.renderer = Some(renderer);
        self.rebuild_gpu_stores();
        self.recovery.attempts.recovered(Instant::now());
        log::info!("the GPU device was made again on {adapter}; drawing again");
        #[cfg(target_arch = "wasm32")]
        crate::start::status("");
    }

    fn recovery_failed(&mut self, why: &str) {
        let now = Instant::now();
        if self.recovery.attempts.failed(now) {
            let wait = self.recovery.attempts.wait(now).unwrap_or_default();
            log::warn!(
                "could not make the GPU device again: {why}; trying again in {} s",
                wait.as_secs_f32()
            );
        } else {
            log::error!("could not make the GPU device again: {why}");
            self.say_given_up();
        }
    }

    /// Says the device is left lost: nothing more is drawn.
    pub(super) fn say_given_up(&self) {
        let why = self
            .recovery
            .attempts
            .gave_up()
            .map_or_else(String::new, |why| format!(" {why}"));
        log::error!(
            "gave up making the GPU device again{why} — nothing more is drawn; the game goes on"
        );
        #[cfg(target_arch = "wasm32")]
        crate::start::status(super::device_lost::STOPPED);
    }
}
