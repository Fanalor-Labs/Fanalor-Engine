//! The stores `device_lost.rs`'s sample scenes do not reach, made again
//! after a loss (decision d158): a surface material's pipelines
//! (`materials.ron`'s hit flash and outline), a GPU particle emitter's
//! rings, the 3D emitters' pipelines and a skinned sprite's buffers. On the strict headless device one
//! left on the lost device panics; the frame after the recovery is the
//! healthy one again — the emitter's, whose particles start over, once it
//! has emitted again. Each skips without a GPU adapter, unless
//! `FANALOR_REQUIRE_GPU=1`; the emitter also without compute shaders.

use std::path::Path;

use fanalor_assets::AssetPath;
use fanalor_core::{logging, App, Headless, Screenshot, ScreenshotError, WindowConfig};
use fanalor_render::glam::Vec2;
use fanalor_render::wgpu;
use fanalor_scene::hierarchy::set_parent;
use fanalor_scene::particles::Simulation;
use fanalor_scene::skinned::{generate, pose, weights};
use fanalor_scene::{
    Bone2D, Camera2D, Name, ParticleEmitter2D, SceneId, Skeleton2D, SkinnedSprite, Transform2D,
};

const SIZE: u32 = 64;
const FRAME: f32 = 1.0 / 60.0;
/// Set to `1`, a machine with no GPU adapter fails the test instead of
/// skipping it.
const REQUIRE_GPU: &str = "FANALOR_REQUIRE_GPU";

/// The session's first, healthy frame; `None` without an adapter.
fn healthy(session: &mut Headless) -> Option<Screenshot> {
    logging::init_captured();
    match session.screenshot(SIZE, SIZE) {
        Ok(shot) => Some(shot),
        Err(ScreenshotError::NoDevice) if std::env::var_os(REQUIRE_GPU).is_none() => {
            eprintln!("no GPU adapter; skipping");
            None
        }
        Err(e) => panic!("the healthy frame: {e}"),
    }
}

/// Destroys the session's device and screenshots until one draws again:
/// that frame. The screenshot that notices the loss makes the device
/// again and draws nothing, and the very next one draws. Counted, not
/// timed: how long making a device takes is the machine's.
fn lose_and_redraw(session: &mut Headless) -> Screenshot {
    let gpu = session.gpu().expect("a screenshot made the device");
    gpu.device().destroy();
    let _ = gpu.poll(wgpu::PollType::Poll);
    assert!(gpu.is_lost(), "lost after one poll");
    assert_eq!(
        session.screenshot(SIZE, SIZE),
        Err(ScreenshotError::DeviceLost),
        "the screenshot noticing the loss draws nothing"
    );
    session.screenshot(SIZE, SIZE).unwrap_or_else(|e| {
        let logs = session.take_logs();
        panic!("the very next screenshot draws: {e}; the engine said {logs:#?}")
    })
}

/// How many pixels differ between two shots of one size.
fn differing(a: &Screenshot, b: &Screenshot) -> usize {
    a.rgba
        .chunks(4)
        .zip(b.rgba.chunks(4))
        .filter(|(x, y)| x != y)
        .count()
}

/// A camera two units tall over the origin.
fn camera(app: &mut App) {
    let camera = app.world.spawn();
    app.world.insert(camera, Transform2D::default());
    app.world.insert(camera, Camera2D::new(2.0));
}

#[test]
fn a_surface_materials_pipelines_are_made_again() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
    let app = App::default().with_asset_root(root);
    let scene = AssetPath::new("scenes/materials.ron").expect("valid");
    let mut session = Headless::open(app, &scene).expect("the materials sample loads");
    let Some(healthy) = healthy(&mut session) else {
        return;
    };
    let again = lose_and_redraw(&mut session);
    assert_eq!(
        differing(&healthy, &again),
        0,
        "the {SIZE}x{SIZE} frame again"
    );
}

#[test]
fn a_3d_emitters_pipelines_are_made_again_and_its_particles_stay() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
    let app = App::default().with_asset_root(root);
    let scene = AssetPath::new("scenes/particles3d.ron").expect("valid");
    let mut session = Headless::open(app, &scene).expect("the particle sample loads");
    // Burning for a second before the first frame is drawn.
    session.step(60, FRAME);
    let Some(healthy) = healthy(&mut session) else {
        return;
    };
    let again = lose_and_redraw(&mut session);
    assert_eq!(
        differing(&healthy, &again),
        0,
        "simulated on the CPU, the same particles: the same frame"
    );
}

#[test]
fn a_gpu_emitters_rings_are_made_again_and_its_particles_start_over() {
    let mut app = App::new(WindowConfig::default());
    camera(&mut app);
    let emitter = app.world.spawn();
    app.world.insert(emitter, Transform2D::default());
    app.world.insert(
        emitter,
        ParticleEmitter2D {
            simulation: Simulation::Gpu,
            rate: 600.0,
            lifetime: (10.0, 10.0),
            speed: (0.0, 0.0),
            spread: 0.0,
            acceleration: Vec2::ZERO,
            size: (1.0, 1.0),
            color_start: [1.0; 4],
            color_end: [1.0; 4],
            ..ParticleEmitter2D::default()
        },
    );
    let mut session = Headless::new(app);
    if healthy(&mut session).is_none() {
        return;
    }
    // Emitting for a few frames on the GPU, as in the window.
    let mut shot = None;
    for _ in 0..10 {
        session.step(1, FRAME);
        shot = Some(session.screenshot(SIZE, SIZE).expect("a frame"));
    }
    let on_gpu = |session: &Headless| {
        session
            .world()
            .query::<ParticleEmitter2D>()
            .any(|(_, emitter)| emitter.gpu_capacity().is_some())
    };
    if !on_gpu(&session) {
        eprintln!("the adapter cannot run GPU particles; skipping");
        return;
    }
    let emitting = shot.expect("ten frames");

    lose_and_redraw(&mut session);
    let mut again = None;
    for _ in 0..10 {
        session.step(1, FRAME);
        again = Some(session.screenshot(SIZE, SIZE).expect("a frame"));
    }
    assert!(on_gpu(&session), "still simulated on the GPU");
    assert_eq!(
        differing(&emitting, &again.expect("ten frames")),
        0,
        "ten frames of emitting after the recovery, as ten before it"
    );
}

#[test]
fn a_skinned_sprites_buffers_are_made_again() {
    let root = fanalor_testkit::scratch_root();
    fanalor_testkit::write_png(root.path(), "arm.png", 16, 32);
    let mut app = App::new(WindowConfig::default()).with_asset_root(root.path().to_path_buf());
    camera(&mut app);
    let world = &mut app.world;
    let named = |world: &mut fanalor_ecs::World, name: &str| {
        let entity = world.spawn();
        world.insert(entity, SceneId::new());
        world.insert(entity, Name::new(name));
        world.insert(entity, Transform2D::default());
        entity
    };
    let rig = named(world, "Rig");
    world.insert(rig, Skeleton2D::default());
    let bone = named(world, "bone");
    let down = Transform2D::default().with_rotation(-std::f32::consts::FRAC_PI_2);
    world.insert(bone, down);
    world.insert(bone, Bone2D::new(1.0, down));
    set_parent(world, bone, rig).expect("parented");
    let art = named(world, "arm");
    set_parent(world, art, rig).expect("parented");

    // A unit wide and a half, as the 16 x 32 image at 32 pixels a unit.
    let (size, ppu) = (Vec2::new(16.0, 32.0), 32.0);
    let outline = [
        Vec2::new(-0.25, -0.5),
        Vec2::new(0.25, -0.5),
        Vec2::new(0.25, 0.5),
        Vec2::new(-0.25, 0.5),
    ];
    let mut skinned = SkinnedSprite {
        texture: Some(AssetPath::new("arm.png").expect("a path")),
        pixels_per_unit: ppu,
        bones: vec!["bone".to_owned()],
        mesh: generate::from_outline(&outline, 0.125, |p| generate::uv_at(p, size, ppu)),
        ..SkinnedSprite::default()
    };
    let segments = pose::bone_segments(world, art, &skinned);
    weights::automatic(&mut skinned.mesh, &segments);
    world.insert(art, skinned);

    let mut session = Headless::new(app);
    let Some(healthy) = healthy(&mut session) else {
        return;
    };
    let clear = healthy.pixel(0, 0).expect("a corner");
    let drawn = healthy.rgba.chunks(4).filter(|p| *p != clear).count();
    assert!(drawn > 100, "the skinned sprite drawn: {drawn} pixels");
    let again = lose_and_redraw(&mut session);
    assert_eq!(
        differing(&healthy, &again),
        0,
        "the {SIZE}x{SIZE} frame again, {drawn} of its pixels the sprite's"
    );
}
