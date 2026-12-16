//! Pictures of a side world (`app/side_world.rs`) in a headless run: a
//! prefab or a scene drawn alone, framed by its bounds — what an asset's
//! thumbnail shows — and the side worlds opened and dropped.

use fanalor_render::{Filter, RenderTarget};

use super::{Screenshot, ScreenshotError};
use crate::app::headless::Headless;
use crate::app::side_world::{SideWorldError, SideWorldId, SideWorldSource};

impl Headless {
    /// Spawns `source` into a side world of its own beside the app's:
    /// never ticked, stepped, heard or replicated, drawn by
    /// [`side_world_screenshot`](Self::side_world_screenshot).
    pub fn open_side_world(
        &mut self,
        source: &SideWorldSource,
    ) -> Result<SideWorldId, SideWorldError> {
        self.app.open_side_world(source)
    }

    /// Drops the side world `id` — its entities now, the models only it
    /// named before the next screenshot, so one the next side world opened
    /// names is not read again; whether it was open.
    pub fn drop_side_world(&mut self, id: SideWorldId) -> bool {
        self.app.drop_side_world(id)
    }

    /// Draws the side world `id` alone, `width` by `height` pixels, all of
    /// it in view and transparent around it, and reads it back; `None`
    /// when `id` is not open. Its colours are premultiplied by its alpha
    /// (a 3D world's in linear light, before the sRGB encoding): divide
    /// them out before writing a straight-alpha PNG. The device is made as
    /// [`screenshot`](Self::screenshot) makes it, and fails as it fails.
    pub fn side_world_screenshot(
        &mut self,
        id: SideWorldId,
        width: u32,
        height: u32,
    ) -> Result<Option<Screenshot>, ScreenshotError> {
        let (width, height) = (width.max(1), height.max(1));
        self.ensure_renderer(width, height)?;
        if !self.app.gpu_usable() {
            return Err(ScreenshotError::DeviceLost);
        }
        let Some(renderer) = self.app.renderer.as_mut() else {
            return Err(ScreenshotError::NoDevice);
        };
        renderer.begin_frame();
        let output = RenderTarget::new(
            renderer.context().device(),
            "headless-side-world",
            renderer.context().format(),
            width,
            height,
            Filter::Linear,
        );
        if !self.app.draw_side_world(id, &output) {
            return Ok(None);
        }
        let Some(renderer) = self.app.renderer.as_ref() else {
            return Err(ScreenshotError::NoDevice);
        };
        let rgba = fanalor_render::read_rgba8(renderer.context(), output.texture(), width, height)?;
        Ok(Some(Screenshot {
            width,
            height,
            rgba,
        }))
    }
}
