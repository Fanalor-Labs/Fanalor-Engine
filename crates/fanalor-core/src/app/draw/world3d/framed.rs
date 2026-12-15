//! A world drawn whole into a target, framed by the bounds of everything
//! it draws: a side world drawn alone (`app/side_world.rs`) — a prefab's
//! or a scene's picture.

use fanalor_assets::Meshes;
use fanalor_render::render3d::{Look3D, Overlay3D};
use fanalor_render::{Layer, RenderTarget, Renderer};
use fanalor_scene::draw3d::Stores3D;
use fanalor_scene::lighting3d::Preview3D;
use fanalor_scene::CameraClear;

use super::model_previews::framing::framing;
use super::shot::Eye3D;
use super::{Picture3D, Sources3D, World3D};

/// The eye a framed world's automatic exposure adapts as: neither a
/// camera entity's nor the editor view's, so neither is disturbed.
const FRAMED_EYE: u64 = u64::MAX - 1;

impl World3D {
    /// Draws `sources.world` into `output`, all of it in view — seen from
    /// the front, above and to the right, as a model's thumbnail is —
    /// lit by its own lights and the preview's sun and sky where it has
    /// none, through the default curve, cleared transparent around it,
    /// `ui` over it.
    pub fn draw_framed(
        &mut self,
        renderer: &mut Renderer,
        sources: Sources3D<'_>,
        output: &RenderTarget,
        ui: Layer<'_>,
    ) {
        let aspect = output.width().max(1) as f32 / output.height().max(1) as f32;
        // Gathered once through any view, for the bounds of all it draws:
        // what the view below is placed by. Sprites face that first view;
        // a billboard's turn moves its corners by less than its size.
        let meshes = self.meshes.get_or_insert_with(Meshes::new);
        self.list.rebuild_merged(
            sources.world,
            sources.merged,
            &framing(None, aspect),
            Stores3D {
                images: Some(sources.textures),
                atlases: Some(sources.atlases),
                ..Stores3D::new(meshes, sources.materials)
            },
            None,
        );
        let view = framing(self.list.gathered_bounds(), aspect);
        let look = Look3D {
            eye: FRAMED_EYE,
            ..Look3D::default()
        };
        let eye = Eye3D {
            camera: None,
            target: None,
            editor: None,
            view,
            clear: CameraClear::Color([0.0; 4]),
            look,
            preview: Preview3D::for_world(sources.world, true),
            overlay: Overlay3D::NONE,
        };
        self.draw_eye(renderer, sources, &eye, Some(output), Picture3D::Opaque, ui);
    }

    /// The bounds of everything the last list gathered, seen or not:
    /// what the last framed draw placed its view by.
    #[cfg(test)]
    pub fn gathered_bounds(&self) -> Option<fanalor_render::render3d::Aabb3> {
        self.list.gathered_bounds()
    }
}
