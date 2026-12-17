//! A 2D side world drawn alone: through a view fitted to the bounds of
//! everything its batch draws, cleared transparent around it, its HUD
//! over it.

use fanalor_assets::{Atlases, Fonts, Materials, Silhouettes, Textures};
use fanalor_ecs::World;
use fanalor_render::glam::Vec2;
use fanalor_render::material::MaterialBank;
use fanalor_render::{Filter, Grade, Layer, RenderTarget, Renderer, View2D};
use fanalor_scene::sprite::sheets::Sheets;
use fanalor_scene::{SortingLayers, SpriteBatch, TileMeshCache, UiControls};

use super::super::draw::{mesh_draws, prepare_text, ui_batch};
use super::super::gpu_particles::GpuParticleRings;
use super::super::scene_draws::{prepare_materials, scene_draws};
use super::super::skinned_meshes::SkinnedMeshes;

// A change to how a 2D world is framed or lit here changes every
// thumbnail kept on disk: bump `VERSION` in `app/draw/thumbnails/key.rs`.

/// How much room is left around a world's bounds: a twentieth of them.
const MARGIN: f32 = 1.05;

/// What drawing a side world alone in 2D keeps: its batch and tile
/// chunks — keyed by entity, and its entities are not the app's — its
/// sprite materials' bank, and the scene target the picture is graded
/// from. The bank is keyed by material revision and format and could be
/// the app's, but its uniforms are written for the batch last prepared,
/// which the app's own frame may not have submitted yet: one of its own
/// is the safe one, at the cost of its pipelines made again (Not yet,
/// decision 181).
#[derive(Default)]
pub(in crate::app) struct Flat {
    batch: SpriteBatch,
    tiles: TileMeshCache,
    bank: Option<MaterialBank>,
    scene: Option<RenderTarget>,
    /// None: a side world's GPU emitters are never stepped, so draw
    /// nothing; its skinned sprites are Not yet drawn.
    rings: GpuParticleRings,
    skins: SkinnedMeshes,
    /// Its HUD's controls, at rest: a side world is never pressed.
    controls: UiControls,
}

/// The app's stores a 2D side world is drawn from.
pub(in crate::app) struct FlatStores<'a> {
    pub textures: &'a mut Textures,
    pub atlases: &'a Atlases,
    pub fonts: &'a mut Fonts,
    pub materials: Option<&'a Materials>,
    pub silhouettes: Option<&'a mut Silhouettes>,
    pub sorting_layers: &'a SortingLayers,
}

impl Flat {
    /// Draws `world` into `output`, framed whole — the renderer's camera
    /// and 2D lighting put back after, as the frame's are.
    pub fn draw(
        &mut self,
        world: &World,
        renderer: &mut Renderer,
        stores: FlatStores<'_>,
        output: &RenderTarget,
    ) {
        let device = renderer.context().device().clone();
        let queue = renderer.context().queue().clone();
        let (width, height) = (output.width(), output.height());
        prepare_text(world, stores.fonts, stores.textures, &device, &queue, 1.0);
        let textures = &*stores.textures;
        let fonts = &*stores.fonts;
        let base = Sheets::new(stores.atlases, textures)
            .with_fonts(fonts)
            .with_layers(stores.sorting_layers);
        let base = match stores.materials {
            Some(materials) => base.with_materials(materials),
            None => base,
        };
        // Built once uncut, for the bounds of all it draws.
        self.batch.rebuild(world, base, &mut self.tiles);
        let view = fitted(bounds(&self.batch), width as f32 / height.max(1) as f32);
        let sheets = base.through(&view);
        self.batch.rebuild(world, sheets, &mut self.tiles);
        let mesh = self.batch.upload(&device, &queue);
        let white = renderer.white_bind_group().clone();
        let format = renderer.context().format();
        let bank = prepare_materials(
            &mut self.bank,
            renderer,
            format,
            &self.batch,
            stores.materials,
        );
        let draws = scene_draws(
            &self.batch,
            textures,
            &white,
            (&self.rings, &self.skins),
            bank,
            None,
        );
        let hud = ui_batch(world, base, (width, height), 1.0, &self.controls);
        let hud_mesh = hud.upload(&device, &queue);
        let hud_draws = mesh_draws(&hud, textures, &white);
        let ui = Layer {
            mesh: hud_mesh.as_ref(),
            draws: &hud_draws,
        };
        let scene = self.scene.get_or_insert_with(|| {
            RenderTarget::new(
                &device,
                "side-world-scene",
                format,
                width,
                height,
                Filter::Nearest,
            )
        });
        scene.resize(&device, width, height);
        let post = fanalor_scene::post::active(world);
        let lighting =
            super::super::draw::lighting(world, &view, sheets, stores.silhouettes, textures);
        let camera = std::mem::replace(&mut renderer.camera, view);
        let lit = std::mem::replace(&mut renderer.lighting, lighting);
        // Cleared transparent: a thumbnail shows what is drawn, not the
        // scene's background.
        renderer.render_scene_as(
            scene,
            output,
            mesh.as_ref(),
            &draws,
            ui,
            &post,
            Grade::Overlay,
        );
        renderer.camera = camera;
        renderer.lighting = lit;
    }
}

/// The world box around every quad and triangle of `batch`, in the space
/// it was built in; `None` when it draws nothing finite.
fn bounds(batch: &SpriteBatch) -> Option<(Vec2, Vec2)> {
    let quads = batch.quads.iter().flat_map(|quad| {
        let (origin, across, down) = (
            Vec2::from(quad.origin),
            Vec2::from(quad.across),
            Vec2::from(quad.down),
        );
        [
            origin,
            origin + across,
            origin + down,
            origin + across + down,
        ]
    });
    let vertices = batch.vertices.iter().map(|v| Vec2::from(v.position));
    quads
        .chain(vertices)
        .filter(|p| p.is_finite())
        .fold(None, |bounds, p| match bounds {
            None => Some((p, p)),
            Some((min, max)) => Some((p.min(min), p.max(max))),
        })
}

/// A view of `aspect` showing all of `bounds`, a little room around them,
/// however large or small they are (`View2D::framing`, not held to the
/// zoom a person may use); a unit square at the origin when there is
/// nothing to frame.
pub(super) fn fitted(bounds: Option<(Vec2, Vec2)>, aspect: f32) -> View2D {
    let (min, max) = bounds.unwrap_or((Vec2::splat(-0.5), Vec2::splat(0.5)));
    let aspect = if aspect.is_finite() && aspect > 0.0 {
        aspect
    } else {
        1.0
    };
    let half = (max - min) * 0.5 * MARGIN;
    let half_height = half.y.max(half.x / aspect);
    View2D::framing((min + max) * 0.5, half_height, aspect)
}
