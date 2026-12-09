//! Sprite batching: a world of quads into instances and ranges, and the
//! upload that hands them to the renderer.

use fanalor_assets::Handle;
use fanalor_ecs::World;
use fanalor_render::glam::Vec2;
use fanalor_render::{GpuContext, MeshBuffers};
use fanalor_scene::sprite::sheets::Sheets;
use fanalor_scene::{Sprite2D, SpriteBatch, TileMeshCache, Transform2D};

use super::{Bench, Outcome};
use crate::harness::{iter, measure};

/// Distinct textures the sprites are spread over: a level's sprites come
/// from a handful of sheets, so the batch splits into that many runs.
const TEXTURES: usize = 8;

pub(super) fn benches() -> Vec<Bench> {
    // Thresholds from the noise measured in stage 107
    // (docs/decisions/d150-benchmarks-are-an-in-house-harness-compared-base.md):
    // 10k is short enough for a preempted slice to show.
    let mut benches: Vec<Bench> = [(10_000, 40.0), (50_000, 25.0), (100_000, 30.0)]
        .into_iter()
        .map(|(count, threshold)| {
            Bench::new(
                format!("batch/sprites/{}k", count / 1000),
                threshold,
                move |config| {
                    let world = sprites(count);
                    let mut batch = SpriteBatch::default();
                    let mut tiles = TileMeshCache::default();
                    let stats = measure(
                        config,
                        1,
                        iter(|| batch.rebuild(&world, Sheets::default(), &mut tiles)),
                    );
                    debug_assert_eq!(batch.sprite_count(), count);
                    stats.into()
                },
            )
        })
        .collect();
    benches.push(Bench::new("batch/upload/100k", 20.0, upload));
    benches.push(Bench::new("batch/upload-fresh/100k", 20.0, upload_fresh));
    benches
}

/// `count` sprites in a square grid, every one in view (no camera culls
/// them), each run of `count / TEXTURES` sharing a texture — what the
/// draw path rebuilds every frame.
fn sprites(count: usize) -> World {
    let mut world = World::new();
    let side = (count as f32).sqrt().ceil() as usize;
    for i in 0..count {
        let entity = world.spawn();
        let at = Vec2::new((i % side) as f32, (i / side) as f32);
        world.insert(entity, Transform2D::from_translation(at));
        let texture = (i * TEXTURES / count) as u32;
        world.insert(
            entity,
            Sprite2D {
                // Never resolved: the batch only compares handles to split
                // its runs, and draws nothing.
                texture_handle: Some(Handle::forge(texture, 0)),
                ..Sprite2D::default()
            },
        );
    }
    world
}

/// 100k quads written to the device as the draw path writes them: into
/// buffers kept from the frame before (`SpriteBatch::upload_into`), then
/// submitted, as a frame's submission carries the writes. Stage 107 timed
/// fresh buffers made every frame (`SpriteBatch::upload`), which the draw
/// path no longer does (stage 108); `upload_fresh` times that path.
fn upload(config: &crate::harness::Config) -> Outcome {
    let (gpu, batch) = match upload_setup() {
        Ok(setup) => setup,
        Err(skipped) => return skipped,
    };
    let mut buffers = MeshBuffers::default();
    measure(
        config,
        1,
        iter(|| {
            let drawn = batch
                .upload_into(gpu.device(), gpu.queue(), &mut buffers)
                .map(|mesh| mesh.quad_count());
            submit(&gpu);
            drawn
        }),
    )
    .into()
}

/// 100k quads into buffers made for them, every iteration: the one-off
/// path a screenshot or a test takes (`SpriteBatch::upload`), which since
/// stage 165 makes each buffer unmapped and writes it through the queue
/// (`fanalor_render::upload_buffer`) rather than mapping it at creation.
fn upload_fresh(config: &crate::harness::Config) -> Outcome {
    let (gpu, batch) = match upload_setup() {
        Ok(setup) => setup,
        Err(skipped) => return skipped,
    };
    measure(
        config,
        1,
        iter(|| {
            let drawn = batch
                .upload(gpu.device(), gpu.queue())
                .map(|mesh| mesh.quad_count());
            submit(&gpu);
            drawn
        }),
    )
    .into()
}

/// A device, and the batch of 100k sprites the upload benches hand it; a
/// skipped outcome without an adapter.
fn upload_setup() -> Result<(GpuContext, SpriteBatch), Outcome> {
    let gpu = GpuContext::headless(1, 1).ok_or(Outcome::Skipped("no GPU adapter".to_owned()))?;
    let mut batch = SpriteBatch::default();
    batch.rebuild(
        &sprites(100_000),
        Sheets::default(),
        &mut TileMeshCache::default(),
    );
    Ok((gpu, batch))
}

/// Submits the iteration's writes, as a frame's submission carries them,
/// and lets the device free their staging; without the poll they pile up
/// unfreed.
fn submit(gpu: &GpuContext) {
    gpu.queue().submit([]);
    let _ = gpu.poll(fanalor_render::wgpu::PollType::Poll);
}
