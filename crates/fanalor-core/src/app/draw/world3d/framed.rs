//! A world drawn whole into a target, framed by the bounds of everything
//! it draws: a side world drawn alone (`app/side_world.rs`) — a prefab's
//! or a scene's picture.

use std::collections::HashSet;

use fanalor_assets::Meshes;
use fanalor_ecs::Entity;
use fanalor_render::render3d::{Look3D, Overlay3D, View3D};
use fanalor_render::{Layer, RenderTarget, Renderer};
use fanalor_scene::draw3d::{DrawList3D, Stores3D};
use fanalor_scene::lighting3d::Preview3D;
use fanalor_scene::CameraClear;

use super::shot::Eye3D;
use super::{Picture3D, Sources3D, World3D};
use framing::framing;

pub(super) mod framing;

/// What one world drawn alone keeps from one draw to the next: its draw
/// list, which of its lights cast, and what was said about its meshes,
/// sprites and lights. Its own, not the app's world's, as its entities share
/// their indices: a problem of one is said once, and never taken for the
/// other's.
#[derive(Debug, Default)]
pub(in crate::app) struct Framed3D {
    list: DrawList3D,
    light_warned: HashSet<(Option<Entity>, &'static str)>,
    lamps: super::lamps::LampEyes,
    crowded_warned: bool,
    decals_warned: super::decals::DecalWarnings,
    /// The view the last draw was seen through.
    #[cfg(test)]
    drawn: Option<fanalor_render::render3d::View3D>,
}

#[cfg(test)]
impl Framed3D {
    /// The bounds the last draw framed: everything it gathered.
    pub fn gathered_bounds(&self) -> Option<fanalor_render::render3d::Aabb3> {
        self.list.gathered_bounds()
    }

    /// The view the last draw was seen through.
    pub fn drawn(&self) -> Option<&fanalor_render::render3d::View3D> {
        self.drawn.as_ref()
    }
}

impl World3D {
    /// Draws `sources.world` into `output`, all of it in view — seen from
    /// above, to the right and from +Z, as a model's thumbnail is — lit by
    /// its own lights and the preview's sun and sky where it has none,
    /// through the default curve, cleared transparent around it, `ui` over
    /// it. Its list and what is said about it are `own`'s, the world's
    /// own (see [`Framed3D`]). The picture's colours are premultiplied by
    /// its alpha, in linear light before the sRGB encoding.
    pub fn draw_framed(
        &mut self,
        renderer: &mut Renderer,
        sources: Sources3D<'_>,
        output: &RenderTarget,
        ui: Layer<'_>,
        own: &mut Framed3D,
    ) {
        self.swap_framed(own);
        let drawn = self.draw_framed_with_own(renderer, sources, output, ui);
        self.swap_framed(own);
        #[cfg(test)]
        {
            own.drawn = Some(drawn);
        }
        #[cfg(not(test))]
        let _ = drawn;
    }

    /// Puts `own`'s list, lights and warnings in place of the frame's, or back.
    fn swap_framed(&mut self, own: &mut Framed3D) {
        std::mem::swap(&mut self.list, &mut own.list);
        std::mem::swap(&mut self.light_warned, &mut own.light_warned);
        std::mem::swap(&mut self.lamps, &mut own.lamps);
        std::mem::swap(&mut self.crowded_warned, &mut own.crowded_warned);
        std::mem::swap(&mut self.decals_warned, &mut own.decals_warned);
    }

    /// [`draw_framed`](Self::draw_framed), its world's own list in place;
    /// the view it was seen through.
    fn draw_framed_with_own(
        &mut self,
        renderer: &mut Renderer,
        sources: Sources3D<'_>,
        output: &RenderTarget,
        ui: Layer<'_>,
    ) -> View3D {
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
        let eye = Eye3D {
            camera: None,
            target: None,
            editor: None,
            view,
            clear: CameraClear::Color([0.0; 4]),
            look: Look3D::default(),
            // Its lights and look are every thumbnail's: a change to them
            // (or to `Preview3D`'s sun and sky) bumps `VERSION` in
            // `app/draw/thumbnails/key.rs`.
            preview: Preview3D::for_world(sources.world, true),
            overlay: Overlay3D::NONE,
        };
        self.draw_eye(renderer, sources, &eye, Some(output), Picture3D::Opaque, ui);
        view
    }
}
