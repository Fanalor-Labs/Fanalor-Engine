//! What the editor's 3D view asks of the frame: its camera drawn next
//! frame, its picks answered, its camera inset, the meshes it frames by.

use super::UiFrame;
use crate::ui::TextureId;

impl<'a> UiFrame<'a> {
    /// Asks the next frame to draw the viewport as the editor's 3D view:
    /// the 3D world through `view`'s camera — no entity's — lit by its
    /// preview where the scene has no light or environment of its own,
    /// with its grid, opaque, no 2D over it. Honoured the next frame, as
    /// [`request_viewport_size`](Self::request_viewport_size) is; asked
    /// every frame the 3D view is shown, and forgotten when it is not —
    /// the 2D view is drawn then. The game view
    /// ([`show_game_frame`](Self::show_game_frame)) wins over it.
    pub fn show_view_3d(&mut self, view: crate::app::draw::EditorView3D) {
        *self.editor_view = Some(view);
    }

    /// The answers to the picks the 3D view asked for
    /// ([`EditorView3D::picks`](crate::app::draw::EditorView3D::picks)) that
    /// have come back from the GPU since the last call, oldest first,
    /// taken — each a frame or more after it was asked. Each tag says
    /// which ask it answers; every ask is answered once.
    pub fn take_picked_3d(&mut self) -> Vec<crate::app::draw::Picked3D> {
        self.picker.take()
    }

    /// The camera picture the 3D view asked for
    /// ([`EditorView3D::inset`](crate::app::draw::EditorView3D::inset)), as last
    /// drawn: its id for egui, its size in pixels and the camera it shows.
    /// `None` until the frame after it is first asked for, and while the
    /// camera asked for has no `Camera3D`.
    pub fn view_3d_inset(&self) -> Option<(TextureId, (u32, u32), fanalor_ecs::Entity)> {
        self.inset.shown()
    }

    /// The camera picture as last drawn, read back to the CPU — what
    /// [`view_3d_inset`](Self::view_3d_inset) shows; `None` when it shows
    /// nothing, an error when the GPU did not hand the picture back.
    pub fn capture_view_3d_inset(
        &self,
    ) -> Option<Result<crate::Screenshot, crate::ScreenshotError>> {
        let target = self.inset.target()?;
        let (width, height) = (target.width(), target.height());
        let rgba =
            fanalor_render::read_rgba8(self.device, self.queue, target.texture(), width, height);
        Some(rgba.map_err(Into::into).map(|rgba| crate::Screenshot {
            width,
            height,
            rgba,
        }))
    }

    /// The 3D meshes as the 3D view draws them — their bounds, their
    /// triangles — or `None` before the first 3D frame.
    pub fn meshes(&self) -> Option<&'a fanalor_assets::Meshes> {
        self.meshes
    }
}
