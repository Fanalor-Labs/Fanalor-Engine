//! A lost device panics nothing (stage 165): after `destroy`, a hundred
//! frames of sprite batches, mesh uploads and lit draws on the strict
//! headless device — the one that panics on a stray uncaptured error in a
//! debug build — run to the end, their errors counted.
//!
//! Before the stage, the first upload after the loss panicked:
//! `create_buffer_init` maps at creation and `expect`s the mapped range.
//!
//! Skips itself when no GPU adapter is available.

use std::panic::{catch_unwind, AssertUnwindSafe};

use fanalor_assets::BuiltinMesh;
use fanalor_ecs::World;
use fanalor_render::glam::Vec2;
use fanalor_render::render3d::Mesh3D;
use fanalor_render::{
    wgpu, Filter, Layer, Lighting2D, LineBatch, MeshBuffers, MeshDraw2D, Occluder, PointLight,
    PostSettings, RenderTarget, Renderer, SceneDraw, Shadow, ALL_LIGHT_LAYERS,
};
use fanalor_scene::sprite::sheets::Sheets;
use fanalor_scene::{Sprite2D, SpriteBatch, TileMeshCache, Transform2D};

const SIZE: u32 = 32;
const FRAMES: usize = 100;

/// A row of sprites, a shadowed lamp and a box in its light: every buffer
/// a lit 2D frame makes — the batch, the lights, the shadow edges.
fn scene() -> (World, Lighting2D) {
    let mut world = World::new();
    for i in 0..8 {
        let entity = world.spawn();
        let at = Vec2::new(i as f32 * 0.2 - 0.8, 0.0);
        world.insert(
            entity,
            Transform2D::from_translation(at).with_scale(Vec2::splat(0.1)),
        );
        world.insert(entity, Sprite2D::new([1.0, 0.5, 0.2, 1.0]));
    }
    let lighting = Lighting2D {
        ambient: Some([0.2; 3]),
        lights: vec![PointLight {
            position: Vec2::ZERO,
            color: [1.0; 3],
            intensity: 1.0,
            radius: 1.0,
            falloff: 1.0,
            shadow: Some(Shadow {
                strength: 1.0,
                softness: 0.0,
            }),
            cone: None,
            height: None,
            layers: ALL_LIGHT_LAYERS,
            cookie: None,
        }],
        occluders: vec![Occluder {
            points: vec![
                Vec2::new(0.2, 0.2),
                Vec2::new(0.4, 0.2),
                Vec2::new(0.4, 0.4),
                Vec2::new(0.2, 0.4),
            ],
            closed: true,
            self_shadow: false,
            layers: ALL_LIGHT_LAYERS,
        }],
        ..Lighting2D::default()
    };
    (world, lighting)
}

#[test]
fn a_hundred_frames_after_the_loss_panic_nothing_on_the_strict_device() {
    let Some(mut renderer) = Renderer::headless(SIZE, SIZE) else {
        eprintln!("no GPU adapter; skipping");
        return;
    };
    let device = renderer.context().device().clone();
    let queue = renderer.context().queue().clone();
    let format = renderer.context().format();
    let target = RenderTarget::new(&device, "lost-scene", format, SIZE, SIZE, Filter::Linear);
    let graded = RenderTarget::new(&device, "lost-graded", format, SIZE, SIZE, Filter::Linear);
    let (world, lighting) = scene();
    renderer.lighting = lighting;
    let mut batch = SpriteBatch::default();
    let mut tiles = TileMeshCache::default();
    let mut kept = MeshBuffers::default();
    let cube = BuiltinMesh::Cube.generate();
    let mut lines = LineBatch::default();
    lines.push(Vec2::ZERO, Vec2::ONE, 0.05, [1.0; 4]);

    device.destroy();
    let _ = renderer.context().poll(wgpu::PollType::Poll);
    assert!(renderer.context().is_lost(), "lost after one poll");

    let white = renderer.white_bind_group().clone();
    let mut panics = 0;
    for _ in 0..FRAMES {
        let frame = catch_unwind(AssertUnwindSafe(|| {
            batch.rebuild(&world, Sheets::default(), &mut tiles);
            let fresh = batch.upload(&device, &queue);
            let _ = batch.upload_into(&device, &queue, &mut kept);
            let _ = Mesh3D::new(&device, &queue, "lost-cube", &cube);
            let _ = lines.upload(&device, &queue);
            let draws: Vec<SceneDraw<'_>> = batch
                .ranges
                .iter()
                .map(|range| {
                    SceneDraw::Mesh(MeshDraw2D {
                        texture: &white,
                        normal: None,
                        light_layers: fanalor_render::DEFAULT_LIGHT_LAYERS,
                        primitives: range.primitives.clone(),
                        material: None,
                    })
                })
                .collect();
            renderer.begin_frame();
            renderer.render_scene(
                &target,
                &graded,
                fresh.as_ref(),
                &draws,
                Layer::EMPTY,
                &PostSettings::default(),
            );
        }));
        if frame.is_err() {
            panics += 1;
        }
    }
    eprintln!(
        "{FRAMES} frames after the loss: {panics} panics, {} uncaptured errors counted",
        renderer.context().uncaptured_errors()
    );
    assert_eq!(panics, 0, "0 panics in {FRAMES} frames after the loss");
    assert!(renderer.context().is_lost(), "and still lost");
    // The frames did reach the device: what they did wrong was counted,
    // not panicked on, though this headless device is strict.
    assert!(
        renderer.context().uncaptured_errors() > 0,
        "the frames' errors reached the handler"
    );
}
