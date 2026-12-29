//! A renderer made where making one may fail: again, after its device was
//! lost — a new instance, adapter, device and surface, the way the first
//! was made.
//!
//! Everything a `Renderer` owns (its pipelines, bindings, passes, targets,
//! the 3D world's state) is made fresh by the constructor, so recreating
//! the renderer *is* rebuilding them; the stores outside it rebuild against
//! the new one (decision d158, docs/decisions/d158-a-lost-device-is-made-again.md).

use wgpu::SurfaceTarget;

use super::Renderer;
use crate::context::{GpuContext, GpuInitError};

impl Renderer {
    /// [`Renderer::new`], answering why when there is no device to be had
    /// rather than panicking: what recreating one after a loss needs.
    /// Native only — see [`GpuContext::try_new`].
    #[cfg(not(target_arch = "wasm32"))]
    pub fn try_new(
        target: impl Into<SurfaceTarget<'static>>,
        width: u32,
        height: u32,
    ) -> Result<Self, GpuInitError> {
        let ctx = GpuContext::try_new(target, width, height)?;
        Ok(Self::with_context(ctx, width, height))
    }

    /// [`Renderer::try_new`], awaited: the web's way.
    pub async fn try_new_async(
        target: impl Into<SurfaceTarget<'static>>,
        width: u32,
        height: u32,
    ) -> Result<Self, GpuInitError> {
        let ctx = GpuContext::try_new_async(target, width, height).await?;
        Ok(Self::with_context(ctx, width, height))
    }

    /// Lets go of the window's surface — see
    /// [`GpuContext::release_surface`]: what a lost renderer does before
    /// the one replacing it makes its own.
    pub fn release_surface(&mut self) {
        self.ctx.release_surface();
    }

    /// Draws to `target`'s surface from now on, on the same device — see
    /// [`GpuContext::restore_surface`]: what a phone's app does on its way
    /// back to the screen, everything it had loaded still there.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn restore_surface(
        &mut self,
        target: impl Into<SurfaceTarget<'static>>,
        width: u32,
        height: u32,
    ) -> Result<(), GpuInitError> {
        self.ctx.restore_surface(target, width, height)?;
        self.resize(width, height);
        Ok(())
    }
}
