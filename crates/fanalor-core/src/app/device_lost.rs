//! What a frame does once the GPU device is lost: draws nothing, says so
//! once, runs the app's hook, and has the device made again.
//!
//! `fanalor-render` records the loss (`GpuContext::is_lost`); deciding what
//! a player is told is the platform's, so it is here. Natively the loss is
//! a line in the log; in a browser it is also the page's status line,
//! since a canvas that stops changing says nothing by itself. The game
//! goes on ticking — its simulation, its network, its sound — while the
//! device and every GPU store are made again (`recovery.rs`, decision
//! d158); a device lost every time it is made is left lost, as stage 165
//! left every lost device
//! (docs/decisions/165-a-lost-device-stops-the-drawing.md).

use fanalor_ecs::World;
use fanalor_render::wgpu;

use super::App;

/// What the page's status line says once the device is gone for good.
#[cfg(target_arch = "wasm32")]
pub(super) const STOPPED: &str = "the GPU stopped; reload the page";

/// The hook [`App::with_device_lost`] or
/// [`App::with_every_device_loss`] installs.
pub(super) enum LostHook {
    /// Run on the first loss only.
    Once(Box<dyn FnOnce(&mut World)>),
    /// Run on every loss.
    Every(Box<dyn FnMut(&mut World)>),
}

impl App {
    /// Runs `hook` once, on the first frame after the GPU device is lost,
    /// with the world as it stands then. The device is usually made again
    /// right after (decision d158) and may be lost again later: a hook
    /// that keeps work safe belongs in
    /// [`with_every_device_loss`](Self::with_every_device_loss).
    pub fn with_device_lost(mut self, hook: impl FnOnce(&mut World) + 'static) -> Self {
        self.device_lost = Some(LostHook::Once(Box::new(hook)));
        self
    }

    /// Runs `hook` on the frame each loss of the GPU device is noticed,
    /// with the world as it stands then; replaces a hook installed with
    /// [`with_device_lost`](Self::with_device_lost).
    ///
    /// For work that would otherwise be lost with the pictures: the editor
    /// writes the open scene's unsaved changes to a recovery file. The
    /// device is made again right after (decision d158), and the UI runs
    /// again once it is; while it is not — nothing drawn, or the device
    /// left lost — a UI installed with [`with_ui`](Self::with_ui) does not
    /// run, and a close does not wait for it
    /// ([`with_close_guard`](Self::with_close_guard)). Every loss, not
    /// the first: the one that leaves the device lost may come after
    /// recoveries and edits made since.
    pub fn with_every_device_loss(mut self, hook: impl FnMut(&mut World) + 'static) -> Self {
        self.device_lost = Some(LostHook::Every(Box::new(hook)));
        self
    }

    /// Whether this frame may touch the GPU: false while the device is
    /// lost. The frame that notices a loss says it, runs the hook and
    /// starts making the device again ([`recover_when_due`]); a later one
    /// that finds a try due starts it. True with no renderer yet — the
    /// draws then skip themselves.
    ///
    /// [`recover_when_due`]: Self::recover_when_due
    pub(super) fn gpu_usable(&mut self) -> bool {
        if !self.notice_loss() && !self.surface_missing() {
            return true;
        }
        self.recover_when_due();
        false
    }

    /// Whether there is a window and nothing to draw on in it: a surface
    /// that could not be made again on a sound device (`off_screen.rs`),
    /// which another device may have.
    fn surface_missing(&self) -> bool {
        let has_surface = |r: &fanalor_render::Renderer| r.context().has_surface();
        self.window.is_some() && !self.renderer.as_ref().is_none_or(has_surface)
    }

    /// Whether the device is lost, saying a loss the first time it is
    /// noticed. Polls without waiting first, so a loss nothing else has
    /// polled for (a destroyed device) is noticed; the poll is skipped once
    /// lost.
    pub(super) fn notice_loss(&mut self) -> bool {
        let Some(renderer) = self.renderer.as_ref() else {
            return false;
        };
        let gpu = renderer.context();
        // Its errors, a timeout or the loss, are what the lines below read.
        let _ = gpu.poll(wgpu::PollType::Poll);
        let unsaid = gpu.take_unsaid_loss();
        let lost = gpu.is_lost();
        if let Some(loss) = unsaid {
            if self.plan_recovery() {
                log::error!("{loss} — making it again; the game goes on");
            } else {
                log::error!("{loss}");
                self.say_given_up();
            }
            match self.device_lost.take() {
                Some(LostHook::Once(hook)) => hook(&mut self.world),
                Some(LostHook::Every(mut hook)) => {
                    hook(&mut self.world);
                    self.device_lost = Some(LostHook::Every(hook));
                }
                None => {}
            }
        }
        lost
    }
}
