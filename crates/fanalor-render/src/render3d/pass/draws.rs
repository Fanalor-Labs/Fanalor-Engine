//! The main pass's draws: each mesh draw through its material's pipeline,
//! the sky and the editor's grid between the opaque and the blended, the
//! emitters' particles among the blended.

use super::super::grid::GridPipeline;
use super::super::instance::Instance3D;
use super::super::particles::ParticlePipeline;
use super::super::scene::Scene3D;
use super::super::skin::{bind_skin, vertex_of, JointPalettes3D};
use super::super::sky::SkyPipeline;
use super::super::surface::{AlphaClass, SurfaceBank, SurfaceKey, SurfacePass};
use super::super::{MeshDraw3D, SurfaceMaterial3D};

/// What is drawn between the opaque and masked draws and the blended:
/// the sky (its pipeline and its panorama group), then the grid — each
/// when there is one.
pub(super) struct Between<'a> {
    pub sky: Option<(&'a SkyPipeline, &'a wgpu::BindGroup)>,
    pub grid: Option<&'a GridPipeline>,
}

impl Between<'_> {
    /// Records what there is into `pass`, group 0 already bound; whether
    /// anything was, so the caller binds its pipeline again.
    fn draw(&self, pass: &mut wgpu::RenderPass<'_>) -> bool {
        if let Some((sky, panorama)) = self.sky {
            sky.draw(pass, panorama);
        }
        if let Some(grid) = self.grid {
            grid.draw(pass);
        }
        self.sky.is_some() || self.grid.is_some()
    }
}

/// What is drawn among the meshes that is none: the sky and the grid
/// between the opaque and the blended, and the emitters' particles — with
/// their pipeline, written for the scene, when there are any — among the
/// blended.
pub(super) struct Around<'a> {
    pub between: Between<'a>,
    pub particles: Option<&'a ParticlePipeline>,
}

/// What the last mesh draw bound, so the next binds only what changed.
#[derive(Default)]
struct Bound<'a> {
    pipeline: Option<SurfaceKey>,
    material: Option<&'a SurfaceMaterial3D>,
}

/// What every mesh draw of a pass reads: the pipelines, the instances'
/// buffer and how many it holds, the skins' palettes.
struct MeshSources<'a> {
    bank: &'a SurfaceBank,
    instances: &'a wgpu::Buffer,
    count: u32,
    palettes: &'a JointPalettes3D,
}

/// Records `scene`'s draws into `pass`, group 0 already bound, through
/// `bank`'s pipelines (prepared for them) over `instances` (the scene's,
/// uploaded; `None` when there are none) — a skinned draw's palette from
/// `palettes` (the scene's skins, uploaded) — with what is `around` them:
/// the sky and the grid after the opaque and masked and before the
/// blended, each emitter's particles before the draw they name.
pub(super) fn draw_meshes(
    pass: &mut wgpu::RenderPass<'_>,
    bank: &SurfaceBank,
    scene: &Scene3D<'_>,
    instances: Option<&wgpu::Buffer>,
    palettes: &JointPalettes3D,
    around: &Around<'_>,
) {
    let sources = instances.map(|instances| MeshSources {
        bank,
        instances,
        count: scene.instances.len() as u32,
        palettes,
    });
    let last = scene.draws.len();
    // The sky goes in before the first blended draw: the draws are in
    // order, the blended last.
    let blended_from = scene
        .draws
        .iter()
        .position(|draw| draw.material.alpha() == AlphaClass::Blend)
        .unwrap_or(last);
    let mut particles = scene.particles.draws.iter().peekable();
    let particle_count = scene.particles.instances.len() as u32;
    let mut bound = Bound::default();
    for at in 0..=last {
        if at == blended_from && around.between.draw(pass) {
            bound = Bound::default();
        }
        // None before the sky, which would cover it: particles leave no
        // depth behind.
        while let Some(draw) = particles
            .next_if(|draw| at == last || (at >= blended_from && draw.before as usize <= at))
        {
            if let Some(pipeline) = around.particles {
                pipeline.draw(pass, draw, particle_count);
                bound = Bound::default();
            }
        }
        if let (Some(draw), Some(sources)) = (scene.draws.get(at), &sources) {
            draw_mesh(pass, sources, draw, &mut bound);
        }
    }
}

/// Records one mesh draw into `pass`, binding what differs from `bound`.
fn draw_mesh<'a>(
    pass: &mut wgpu::RenderPass<'_>,
    sources: &MeshSources<'_>,
    draw: &MeshDraw3D<'a>,
    bound: &mut Bound<'a>,
) {
    let range = &draw.instances;
    if range.start >= range.end {
        return;
    }
    if range.end > sources.count {
        log::error!(
            "a 3D draw names instances {range:?} of {}; skipped (a draw list bug)",
            sources.count
        );
        return;
    }
    let key = key(draw);
    if bound.pipeline != Some(key) {
        let Some(pipeline) = sources.bank.pipeline(key) else {
            return;
        };
        pass.set_pipeline(pipeline);
        bound.pipeline = Some(key);
    }
    if !bound
        .material
        .is_some_and(|material| std::ptr::eq(material, draw.material))
    {
        pass.set_bind_group(1, draw.material.bind_group(), &[]);
        bound.material = Some(draw.material);
    }
    if !bind_skin(pass, draw, sources.palettes, false) {
        return;
    }
    pass.set_vertex_buffer(0, draw.mesh.vertices().slice(..));
    // Bound at the run's first instance rather than drawn with a
    // first instance: the same on every backend, WebGL2 included.
    let stride = size_of::<Instance3D>() as wgpu::BufferAddress;
    pass.set_vertex_buffer(
        1,
        sources
            .instances
            .slice(u64::from(range.start) * stride..u64::from(range.end) * stride),
    );
    pass.set_index_buffer(draw.mesh.indices().slice(..), wgpu::IndexFormat::Uint32);
    pass.draw_indexed(0..draw.mesh.index_count(), 0, 0..range.end - range.start);
}

/// The pipeline variant `draw` is drawn with.
pub(super) fn key(draw: &MeshDraw3D<'_>) -> SurfaceKey {
    SurfaceKey {
        shader: draw.material.shader().revision(),
        vertex: vertex_of(draw),
        alpha: draw.material.alpha(),
        double_sided: draw.material.double_sided(),
        winding: draw.winding,
        pass: SurfacePass::Main,
    }
}
