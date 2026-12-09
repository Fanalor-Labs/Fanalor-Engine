//! What a frame does once the GPU device is lost: draws nothing, says so
//! once, and runs the app's hook.
//!
//! `fanalor-render` records the loss (`GpuContext::is_lost`); deciding what
//! a player is told is the platform's, so it is here. Natively the loss is
//! an error in the log; in a browser it is also the page's status line,
//! since a canvas that stops changing says nothing by itself. The game
//! goes on ticking — its simulation, its network, its sound — and only the
//! drawing stops: recreating the device would need every GPU store rebuilt
//! (stage 165, docs/decisions/165-a-lost-device-stops-the-drawing.md).

use fanalor_ecs::World;
use fanalor_render::wgpu;

use super::App;

/// What the page's status line says once the device is gone.
#[cfg(target_arch = "wasm32")]
const STOPPED: &str = "the GPU stopped; reload the page";

/// The hook [`App::with_device_lost`] installs.
pub(super) type LostFn = Box<dyn FnOnce(&mut World)>;

impl App {
    /// Runs `hook` once, on the first frame after the GPU device is lost,
    /// with the world as it stands then.
    ///
    /// For work that would otherwise be lost with the pictures: the editor
    /// writes the open scene's unsaved changes to a recovery file. Nothing
    /// is drawn from then on, so a UI installed with
    /// [`with_ui`](Self::with_ui) no longer runs, and a close no longer
    /// waits for it ([`with_close_guard`](Self::with_close_guard)).
    pub fn with_device_lost(mut self, hook: impl FnOnce(&mut World) + 'static) -> Self {
        self.device_lost = Some(Box::new(hook));
        self
    }

    /// Whether this frame may touch the GPU: false once the device is
    /// lost, the first such frame saying so and running the hook. True with
    /// no renderer yet — the draws then skip themselves.
    ///
    /// Polls without waiting first, so a loss nothing else has polled for
    /// (a destroyed device) is noticed; the poll is skipped once lost.
    pub(super) fn gpu_usable(&mut self) -> bool {
        let Some(renderer) = self.renderer.as_ref() else {
            return true;
        };
        let gpu = renderer.context();
        // Its errors, a timeout or the loss, are what the lines below read.
        let _ = gpu.poll(wgpu::PollType::Poll);
        let unsaid = gpu.take_unsaid_loss();
        let lost = gpu.is_lost();
        if let Some(loss) = unsaid {
            log::error!("{loss} — nothing more is drawn; the game goes on");
            #[cfg(target_arch = "wasm32")]
            crate::start::status(STOPPED);
            if let Some(hook) = self.device_lost.take() {
                hook(&mut self.world);
            }
        }
        !lost
    }
}
