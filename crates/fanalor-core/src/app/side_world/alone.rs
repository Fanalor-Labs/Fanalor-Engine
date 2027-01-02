//! A side world drawn alone into a target, framed by its bounds, by its
//! dimension: a 3D shot when it draws anything in 3D, else a 2D view.

use fanalor_ecs::World;
use fanalor_render::{Layer, RenderTarget};
use fanalor_scene::sprite::sheets::Sheets;
use fanalor_scene::{MeshInstance3D, ParticleEmitter3D, Sprite3D};

use super::flat::{Flat, FlatStores};
use super::SideWorldId;
use crate::app::draw::resolve::finish_texture_levels;
use crate::app::draw::world3d::{shader_seconds, Sources3D};
use crate::app::draw::{mesh_draws, prepare_text, ui_batch};
use crate::app::App;

impl App {
    /// Draws the side world `id` alone into `output`, all of it in view,
    /// cleared transparent around it, its HUD over it at one pixel a
    /// point: a 3D world through a view framing its meshes and sprites
    /// (lit by its own lights, the preview's where it has none), a 2D one
    /// through a view fitted to everything its batch draws (2D parts of a
    /// world that draws in 3D are Not yet). Its assets are resolved first,
    /// its surfaces' smaller levels waited for — its own, no other world's —
    /// and the models only side worlds dropped since named let go. The
    /// picture's colours are premultiplied by its alpha (the 3D one's in
    /// linear light, before the sRGB encoding): a straight-alpha file
    /// divides them out first. Whether it was drawn: not when `id` is not
    /// open or there is no device.
    pub(in crate::app) fn draw_side_world(
        &mut self,
        id: SideWorldId,
        output: &RenderTarget,
    ) -> bool {
        self.resolve_side_worlds();
        if let (Some(side), Some(renderer), Some(textures), Some(materials)) = (
            self.side_worlds.worlds.get(&id),
            self.renderer.as_ref(),
            self.textures.as_mut(),
            self.materials.as_mut(),
        ) {
            let (gpu, loading) = (renderer.context(), &mut self.scenes.loading);
            finish_texture_levels(&side.world, materials, textures, gpu, loading);
        }
        self.release_dropped_side_worlds();
        let root = self
            .asset_root
            .clone()
            .unwrap_or_else(fanalor_assets::default_root);
        let (Some(side), Some(renderer), Some(textures), Some(atlases), Some(fonts)) = (
            self.side_worlds.worlds.get_mut(&id),
            self.renderer.as_mut(),
            self.textures.as_mut(),
            self.atlases.as_ref(),
            self.fonts.as_mut(),
        ) else {
            return false;
        };
        if !draws_in_3d(&side.world) {
            side.flat.get_or_insert_with(Flat::default).draw(
                &side.world,
                renderer,
                FlatStores {
                    textures,
                    atlases,
                    fonts,
                    materials: self.materials.as_ref(),
                    silhouettes: self.silhouettes.as_mut(),
                    sorting_layers: &self.sorting_layers,
                },
                output,
            );
            return true;
        }
        let device = renderer.context().device().clone();
        let queue = renderer.context().queue().clone();
        prepare_text(&side.world, fonts, textures, &device, &queue, 1.0);
        let sheets = Sheets::new(atlases, textures).with_fonts(fonts);
        let hud = ui_batch(
            &side.world,
            sheets,
            (output.width(), output.height()),
            1.0,
            &fanalor_scene::UiControls::default(),
        );
        let hud_mesh = hud.upload(&device, &queue);
        let white = renderer.white_bind_group().clone();
        let hud_draws = mesh_draws(&hud, textures, &white);
        self.world3d.prepare(renderer, &root);
        self.world3d.draw_framed(
            renderer,
            Sources3D {
                world: &side.world,
                merged: &[],
                textures,
                atlases,
                materials: self.materials.as_ref(),
                time: shader_seconds(self.elapsed),
            },
            output,
            Layer {
                mesh: hud_mesh.as_ref(),
                draws: &hud_draws,
            },
            &mut side.framed,
        );
        true
    }
}

/// Whether `world` draws anything in 3D: a mesh, a 3D sprite or a 3D
/// emitter.
fn draws_in_3d(world: &World) -> bool {
    let any = |count: Option<usize>| count.is_some_and(|n| n > 0);
    any(world.components::<MeshInstance3D>().map(|c| c.len()))
        || any(world.components::<Sprite3D>().map(|c| c.len()))
        || any(world.components::<ParticleEmitter3D>().map(|c| c.len()))
}
