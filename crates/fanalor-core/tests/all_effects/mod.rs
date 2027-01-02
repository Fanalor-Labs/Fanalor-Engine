//! A yard with everything a 3D frame can hold at once, drawn through the
//! engine's own frame: a ground of layers, a sun and lamps that cast,
//! decals, ambient occlusion, soft, lit and added particles, cut-out, moved
//! and glass surfaces, a sky that lights, fog, a minimap on a screen, a
//! panel of UI, and 2D over it.

use std::path::PathBuf;

use fanalor_assets::{AssetPath, BuiltinMesh};
use fanalor_core::{App, Headless, Screenshot, ScreenshotError};
use fanalor_ecs::{Entity, World};
use fanalor_render::glam::{Quat, Vec2, Vec3};
use fanalor_scene::particles3d::presets::Preset3D;
use fanalor_scene::{
    Ambient3D, Background3D, Camera2D, Camera3D, CameraTarget, Decal3D, DecalMark3D,
    DirectionalLight3D, Environment3D, Fog3D, LightShadows3D, MeshInstance3D, Name,
    ParticleEmitter2D, ParticleEmitter3D, PointLight3D, SceneId, Shadows3D, SpotLight3D, Sprite2D,
    Sprite3D, Transform2D, Transform3D, UiPanel3D,
};
use fanalor_testkit::{copy_workspace_asset, Scratch};

pub const WIDTH: u32 = 480;
pub const HEIGHT: u32 = 270;
pub const FRAME: f32 = 1.0 / 60.0;
/// The yard, as a scene file under [`root`].
pub const YARD: &str = "scenes/yard.ron";
/// A scene of one cube and a camera, to go to and come back from.
pub const EMPTY: &str = "scenes/empty.ron";
const MINIMAP: &str = "textures/screen.rendertexture.ron";

/// What the yard's surfaces, decals and sky read.
const FILES: &[&str] = &[
    "materials/ground.material.ron",
    "materials/ground.wgsl",
    "textures/ground/grass.png",
    "textures/ground/earth.png",
    "textures/ground/rock.png",
    "textures/ground/sand.png",
    "textures/ground/weights.png",
    "materials/grate.material.ron",
    "textures/grate.png",
    "materials/glass.material.ron",
    "materials/dissolve.material.ron",
    "materials/dissolve.wgsl",
    "textures/noise.png",
    "materials/sway.material.ron",
    "materials/sway.wgsl",
    "materials/screen.material.ron",
    MINIMAP,
    "textures/scorch.png",
    "textures/footprint.png",
    "skies/sky3d.hdr",
];

pub fn path(raw: &str) -> AssetPath {
    AssetPath::new(raw).expect("a path")
}

/// An asset root with what the yard reads, and the yard and [`EMPTY`] as
/// scene files.
pub fn root() -> Scratch {
    let root = fanalor_testkit::scratch_root();
    for file in FILES {
        copy_workspace_asset(&root, file);
    }
    std::fs::create_dir_all(root.join("scenes")).expect("a folder");
    let mut world = World::new();
    yard(&mut world);
    save(&root, YARD, &world);
    let mut world = World::new();
    camera(&mut world, Vec3::new(0.0, 1.0, 4.0), Vec3::ZERO);
    mesh(&mut world, Vec3::ZERO, Vec3::ONE, None);
    save(&root, EMPTY, &world);
    root
}

fn save(root: &std::path::Path, name: &str, world: &World) {
    let registry = fanalor_scene::ComponentRegistry::with_defaults();
    let file = fanalor_scene::format::to_scene_file(world, &registry).expect("saves");
    std::fs::write(root.join(name), ron::to_string(&file).expect("serialises")).expect("written");
}

/// The yard open, its fire and smoke a second old.
pub fn open(root: &std::path::Path) -> Headless {
    let app = App::default().with_asset_root(root.to_path_buf());
    let mut session = Headless::open(app, &path(YARD)).expect("the yard loads");
    session.step(60, FRAME);
    session
}

/// The world as it stands, in a picture kept as `name` when
/// `FANALOR_SHOT_DIR` is set; `None`, said, without a GPU adapter.
pub fn shoot(session: &mut Headless, name: &str) -> Option<Screenshot> {
    shoot_at(session, (WIDTH, HEIGHT), name)
}

pub fn shoot_at(session: &mut Headless, size: (u32, u32), name: &str) -> Option<Screenshot> {
    let shot = match session.screenshot(size.0, size.1) {
        Ok(shot) => shot,
        Err(ScreenshotError::NoDevice) if std::env::var_os("FANALOR_REQUIRE_GPU").is_none() => {
            eprintln!("no GPU adapter; skipping");
            return None;
        }
        Err(e) => panic!("{name}: {e}"),
    };
    if let Some(dir) = std::env::var_os("FANALOR_SHOT_DIR") {
        shot.save_png(&PathBuf::from(dir).join(format!("{name}.png")))
            .expect("the picture is written");
    }
    Some(shot)
}

/// How many pixels of `a` and `b` are more than `by` apart in a channel.
pub fn apart(a: &Screenshot, b: &Screenshot, by: u8) -> usize {
    assert_eq!((a.width, a.height), (b.width, b.height));
    a.rgba
        .chunks(4)
        .zip(b.rgba.chunks(4))
        .filter(|(a, b)| a.iter().zip(*b).any(|(a, b)| a.abs_diff(*b) > by))
        .count()
}

/// The most a channel of `a` and `b` is apart.
pub fn most_apart(a: &Screenshot, b: &Screenshot) -> u8 {
    let by = a.rgba.iter().zip(&b.rgba).map(|(a, b)| a.abs_diff(*b));
    by.max().unwrap_or(0)
}

/// The pixel `point` lands on through the yard's own camera.
pub fn pixel_of(world: &World, point: Vec3) -> (u32, u32) {
    let aspect = WIDTH as f32 / HEIGHT as f32;
    let view = fanalor_scene::camera3d::active_view(world, aspect).expect("a 3D camera");
    let clip = view.view_projection() * point.extend(1.0);
    let ndc = clip / clip.w;
    (
        ((ndc.x * 0.5 + 0.5) * WIDTH as f32) as u32,
        ((0.5 - ndc.y * 0.5) * HEIGHT as f32) as u32,
    )
}

/// The mean of the three channels over five pixels by five around `at`.
pub fn around(shot: &Screenshot, at: (u32, u32)) -> f32 {
    let mut sum = 0.0;
    for (x, y) in (0..25).map(|i| (at.0 - 2 + i % 5, at.1 - 2 + i / 5)) {
        let pixel = shot.pixel(x, y).expect("on the picture");
        sum += pixel[..3].iter().map(|c| f32::from(*c)).sum::<f32>() / 3.0;
    }
    sum / 25.0
}

/// The entity the yard calls `name`.
pub fn named(world: &World, name: &str) -> Entity {
    world
        .query::<Name>()
        .find(|(_, n)| n.as_str() == name)
        .unwrap_or_else(|| panic!("{name} is in the yard"))
        .0
}

fn place(world: &mut World, name: &str, at: Transform3D) -> Entity {
    let entity = world.spawn();
    world.insert(entity, SceneId::new());
    world.insert(entity, Name::new(name));
    world.insert(entity, at);
    entity
}

pub fn camera(world: &mut World, at: Vec3, target: Vec3) -> Entity {
    let at = Transform3D::from_translation(at).looking_at(target, Vec3::Y);
    let entity = place(world, "Camera", at);
    world.insert(entity, Camera3D::default());
    entity
}

fn mesh(world: &mut World, at: Vec3, size: Vec3, material: Option<&str>) -> Entity {
    let name = material.unwrap_or("Box");
    let at = Transform3D::from_translation(at).with_scale(size);
    let entity = place(world, name, at);
    let mut mesh = MeshInstance3D::new(BuiltinMesh::Cube);
    mesh.material = material.map(path);
    world.insert(entity, mesh);
    entity
}

fn decal(world: &mut World, name: &str, at: Vec3, decal: Decal3D) {
    let entity = place(world, name, Transform3D::from_translation(at));
    world.insert(entity, decal);
}

fn emitter(world: &mut World, name: &str, at: Vec3, emitter: ParticleEmitter3D) {
    let entity = place(world, name, Transform3D::from_translation(at));
    world.insert(entity, emitter);
}

/// Everything.
fn yard(world: &mut World) {
    let eye = camera(world, Vec3::new(0.0, 3.6, 7.5), Vec3::new(0.0, 0.7, 0.0));
    world.insert(
        eye,
        Environment3D {
            ambient: Ambient3D::FromSky,
            ambient_energy: 0.12,
            background: Background3D::Panorama {
                path: path("skies/sky3d.hdr"),
            },
            fog: Some(Fog3D {
                density: 0.004,
                ..Fog3D::default()
            }),
        },
    );
    surfaces(world);
    lights(world);
    marks(world);
    particles(world);
    shown_on_surfaces(world);
    flat_over_it(world);
}

fn surfaces(world: &mut World) {
    let ground = place(
        world,
        "Ground",
        Transform3D::default().with_scale(Vec3::new(14.0, 1.0, 14.0)),
    );
    let plane = MeshInstance3D::new(BuiltinMesh::Plane);
    world.insert(
        ground,
        plane.with_material(path("materials/ground.material.ron")),
    );
    mesh(
        world,
        Vec3::new(0.0, 1.5, -3.6),
        Vec3::new(14.0, 3.0, 0.2),
        None,
    );
    mesh(world, Vec3::new(2.6, 0.5, 0.6), Vec3::ONE, None);
    mesh(
        world,
        Vec3::new(-2.6, 0.8, 0.0),
        Vec3::new(1.6, 1.6, 0.05),
        Some("materials/grate.material.ron"),
    );
    mesh(
        world,
        Vec3::new(-0.9, 0.6, -2.2),
        Vec3::splat(1.2),
        Some("materials/dissolve.material.ron"),
    );
    mesh(
        world,
        Vec3::new(4.2, 1.0, -1.8),
        Vec3::new(0.3, 2.0, 0.3),
        Some("materials/sway.material.ron"),
    );
    mesh(
        world,
        Vec3::new(0.9, 0.7, 2.2),
        Vec3::new(1.2, 1.4, 0.05),
        Some("materials/glass.material.ron"),
    );
}

fn lights(world: &mut World) {
    let down = Quat::from_rotation_y(0.7) * Quat::from_rotation_x(-0.8);
    let sun = place(world, "Sun", Transform3D::default().with_rotation(down));
    world.insert(
        sun,
        DirectionalLight3D {
            energy: 0.5,
            shadows: Some(Shadows3D::default()),
            ..DirectionalLight3D::default()
        },
    );
    let lamp = place(
        world,
        "Lamp",
        Transform3D::from_translation(Vec3::new(1.2, 1.6, 0.9)),
    );
    world.insert(
        lamp,
        PointLight3D {
            color: [1.0, 0.6, 0.3],
            energy: 30.0,
            range: 6.0,
            shadows: Some(LightShadows3D::default()),
            ..PointLight3D::default()
        },
    );
    let beam = Transform3D::from_translation(Vec3::new(-4.0, 3.0, 2.6))
        .looking_at(Vec3::new(-2.0, 0.0, -0.8), Vec3::Y);
    let spot = place(world, "Spot", beam);
    world.insert(
        spot,
        SpotLight3D {
            color: [0.5, 0.7, 1.0],
            energy: 25.0,
            range: 10.0,
            shadows: Some(LightShadows3D::default()),
            ..SpotLight3D::default()
        },
    );
}

fn marks(world: &mut World) {
    let picture = |file| DecalMark3D::Picture(path(file));
    decal(
        world,
        "Scorch",
        Vec3::new(-0.6, 0.0, 1.6),
        Decal3D {
            size: Vec3::new(2.0, 1.0, 2.0),
            mark: picture("textures/scorch.png"),
            ..Decal3D::default()
        },
    );
    // Over the ground and the box, in the lamp's light and its shadow.
    decal(
        world,
        "Ring",
        Vec3::new(3.0, 0.5, 0.8),
        Decal3D {
            size: Vec3::new(3.0, 2.0, 3.0),
            mark: DecalMark3D::Ring { width: 0.15 },
            color: [1.0, 0.1, 0.05],
            emission: 0.4,
            order: 1,
            ..Decal3D::default()
        },
    );
    for step in 0..6 {
        let at = Vec3::new(-4.0 + 0.5 * step as f32, 0.0, 2.6 + 0.2 * (step % 2) as f32);
        let print = Decal3D {
            size: Vec3::new(0.3, 0.4, 0.6),
            mark: picture("textures/footprint.png"),
            ..Decal3D::default()
        };
        decal(world, "Print", at, print);
    }
}

fn particles(world: &mut World) {
    emitter(
        world,
        "Fire",
        Vec3::new(0.2, 0.0, -0.4),
        Preset3D::Fire.emitter(),
    );
    emitter(
        world,
        "Smoke",
        Vec3::new(0.2, 0.3, -0.4),
        Preset3D::Smoke.emitter(),
    );
    emitter(
        world,
        "Sparks",
        Vec3::new(2.6, 1.1, 0.6),
        Preset3D::Sparks.emitter(),
    );
    emitter(
        world,
        "Dust",
        Vec3::new(-2.0, 1.0, 1.0),
        Preset3D::Dust.emitter(),
    );
}

/// What draws a picture of its own first and shows it on a surface: a
/// camera over the yard, a panel of UI; and a picture that is a sprite.
fn shown_on_surfaces(world: &mut World) {
    let above = Transform3D::from_translation(Vec3::new(0.0, 12.0, 0.1))
        .looking_at(Vec3::ZERO, Vec3::NEG_Z);
    let map = place(world, "Minimap", above);
    world.insert(
        map,
        Camera3D {
            priority: -1,
            ..Camera3D::default()
        },
    );
    world.insert(map, CameraTarget::new(path(MINIMAP)));
    mesh(
        world,
        Vec3::new(3.2, 2.0, -3.4),
        Vec3::new(2.4, 1.35, 0.1),
        Some("materials/screen.material.ron"),
    );
    let panel = place(
        world,
        "Panel",
        Transform3D::from_translation(Vec3::new(-3.4, 2.1, -3.45)).with_scale(Vec3::splat(2.0)),
    );
    world.insert(panel, UiPanel3D::default());
    let back = world.spawn();
    world.insert(back, SceneId::new());
    world.insert(back, Sprite2D::new([0.1, 0.5, 0.2, 1.0]));
    world.insert(
        back,
        fanalor_scene::UiRect::pinned(Vec2::ZERO, Vec2::ZERO, Vec2::new(200.0, 100.0)),
    );
    fanalor_scene::hierarchy::set_parent(world, back, panel).expect("parents");
    let sign = place(
        world,
        "Sign",
        Transform3D::from_translation(Vec3::new(1.4, 0.6, -1.6)),
    );
    world.insert(sign, Sprite3D::new(path("textures/scorch.png")));
}

/// A 2D camera over the 3D one, with a sprite and an emitter of its own.
fn flat_over_it(world: &mut World) {
    let eye = world.spawn();
    world.insert(eye, SceneId::new());
    world.insert(eye, Transform2D::default());
    world.insert(eye, Camera2D::new(5.0));
    let mark = world.spawn();
    world.insert(mark, SceneId::new());
    world.insert(
        mark,
        Transform2D::from_translation(Vec2::new(-8.0, 4.0)).with_scale(Vec2::splat(0.8)),
    );
    world.insert(mark, Sprite2D::new([0.9, 0.8, 0.1, 1.0]));
    let puff = world.spawn();
    world.insert(puff, SceneId::new());
    world.insert(
        puff,
        Transform2D::from_translation(Vec2::new(7.5, -4.0)).with_scale(Vec2::splat(0.5)),
    );
    world.insert(puff, ParticleEmitter2D::default());
}
