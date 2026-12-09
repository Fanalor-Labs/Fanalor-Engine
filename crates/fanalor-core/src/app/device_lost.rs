//! What a frame does once the GPU device is lost: draws nothing, and says
//! so once.
//!
//! `fanalor-render` records the loss (`GpuContext::is_lost`); deciding what
//! a player is told is the platform's, so it is here. Natively the loss is
//! an error in the log; in a browser it is also the page's status line,
//! since a canvas that stops changing says nothing by itself. The game
//! goes on ticking — its simulation, its network, its sound — and only the
//! drawing stops: recreating the device would need every GPU store rebuilt
//! (stage 165, docs/decisions/165-a-lost-device-stops-the-drawing.md).

use fanalor_render::Renderer;

use super::App;

/// What the page's status line says once the device is gone.
#[cfg(target_arch = "wasm32")]
const STOPPED: &str = "the GPU stopped; reload the page";

impl App {
    /// Whether this frame may touch the GPU: false once the device is
    /// lost, the first such frame saying so. True with no renderer yet —
    /// the draws then skip themselves.
    pub(super) fn gpu_usable(&self) -> bool {
        self.renderer.as_ref().is_none_or(usable)
    }
}

/// Whether `renderer`'s device lives; the first call after its loss says
/// it ([`fanalor_render::GpuContext::take_unsaid_loss`] answers once).
pub(super) fn usable(renderer: &Renderer) -> bool {
    let gpu = renderer.context();
    if let Some(loss) = gpu.take_unsaid_loss() {
        log::error!("{loss} — nothing more is drawn; the game goes on");
        #[cfg(target_arch = "wasm32")]
        crate::start::status(STOPPED);
    }
    !gpu.is_lost()
}
