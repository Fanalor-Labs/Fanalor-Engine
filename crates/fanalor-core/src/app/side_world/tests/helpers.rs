//! What the side world's tests share: the asset roots, a scene read from
//! a world built in code, the editor's 3D view and the scene's render
//! textures drawn and picked by hand, pixels compared and lines counted.

use std::path::PathBuf;

use fanalor_assets::{AssetPath, BuiltinMesh, MeshPath};
use fanalor_ecs::{Entity, World};
use fanalor_render::glam::{Affine3A, BVec3, Vec2, Vec3};
use fanalor_render::render3d::Aabb3;
use fanalor_render::{wgpu, Filter, RenderTarget};
use fanalor_scene::format::{to_scene_file, SceneFile};
use fanalor_scene::{MeshInstance3D, Name, Projection3D, SceneId, Transform3D};

use crate::app::draw::frame::FrameDraw;
use crate::app::draw::shots::ShotDraw;
use crate::app::draw::world3d::{shader_seconds, Sources3D};
use crate::app::draw::{EditorView3D, PickRequest3D, Picked3D};
use crate::app::headless::{Headless, ScreenshotError};
use crate::app::App;
use crate::logging::LogLine;
use crate::Screenshot;

/// Set to `1`, a machine with no GPU adapter fails the test instead of
/// skipping it.
const REQUIRE_GPU: &str = "FANALOR_REQUIRE_GPU";

/// The engine's sample assets.
pub fn assets() -> PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets")
}

/// The courtyard sample's assets: its player prefab and character model.
pub fn courtyard() -> PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../games/courtyard/assets")
}

/// What a draw answered, or `None` — said — where there is no adapter
/// and none is required.
pub fn ready<T>(drawn: Result<T, ScreenshotError>) -> Option<T> {
    match drawn {
        Ok(drawn) => Some(drawn),
        Err(ScreenshotError::NoDevice) if std::env::var_os(REQUIRE_GPU).is_none() => {
            eprintln!("no GPU adapter; skipping");
            None
        }
        Err(e) => panic!("the draw: {e}"),
    }
}

/// The scene `fill` builds in a world of its own, read as a file is —
/// through `session`'s registry, every entity given an id.
pub fn loaded(session: &Headless, fill: impl FnOnce(&mut World)) -> SceneFile {
    let mut world = World::new();
    fill(&mut world);
    let entities: Vec<Entity> = world.entities().collect();
    for entity in entities {
        world.insert(entity, SceneId::new());
    }
    to_scene_file(&world, session.registry()).expect("the built world saves")
}

/// Every entity of `world` whose name starts with `prefix`.
pub fn named(world: &World, prefix: &str) -> Vec<Entity> {
    world
        .query::<Name>()
        .filter(|(_, name)| name.0.starts_with(prefix))
        .map(|(entity, _)| entity)
        .collect()
}

/// Whether `a`'s colour is within `by` of `b`'s on each channel.
pub fn near(a: [u8; 4], b: [u8; 4], by: i32) -> bool {
    (0..3).all(|i| (i32::from(a[i]) - i32::from(b[i])).abs() <= by)
}

/// Linear to the 8-bit sRGB a screenshot holds.
pub fn encode(linear: [f32; 3]) -> [u8; 3] {
    linear.map(|c| {
        let s = if c <= 0.003_130_8 {
            c * 12.92
        } else {
            1.055 * c.powf(1.0 / 2.4) - 0.055
        };
        (s * 255.0).round() as u8
    })
}

/// Whether every pixel on `shot`'s edge is transparent: what is drawn
/// stops short of it.
pub fn edge_clear(shot: &Screenshot) -> bool {
    let (w, h) = (shot.width, shot.height);
    let edge = (0..w)
        .flat_map(|x| [(x, 0), (x, h - 1)])
        .chain((0..h).flat_map(|y| [(0, y), (w - 1, y)]));
    edge.into_iter()
        .all(|(x, y)| shot.pixel(x, y).is_some_and(|p| p[3] == 0))
}

/// The eight corners of `bounds`.
pub fn corners(bounds: Aabb3) -> [Vec3; 8] {
    std::array::from_fn(|i| {
        Vec3::select(
            BVec3::new(i & 1 == 0, i & 2 == 0, i & 4 == 0),
            bounds.min,
            bounds.max,
        )
    })
}

/// How many of `lines` say `needle`.
pub fn said(lines: &[LogLine], needle: &str) -> usize {
    lines.iter().filter(|l| l.message.contains(needle)).count()
}

/// A cube of `color` at `x` on the X axis, drawn unlit, so its pixels
/// are its colour.
pub fn unlit_cube(color: [f32; 4], x: f32) -> (MeshInstance3D, Transform3D) {
    let mut mesh = MeshInstance3D::new(MeshPath::Builtin(BuiltinMesh::Cube));
    mesh.color = color;
    mesh.material = Some(AssetPath::new("materials/unlit.material.ron").expect("valid"));
    (mesh, Transform3D::from_translation(Vec3::new(x, 0.0, 0.0)))
}

/// The share of `shot`'s pixels drawn on: not transparent.
pub fn opaque_share(shot: &Screenshot) -> f32 {
    let drawn = shot.rgba.chunks(4).filter(|p| p[3] != 0).count();
    drawn as f32 / (shot.width * shot.height) as f32
}

/// Where `point` lands, in pixels from the top left of a `size`-pixel
/// square seen through `projection` from `placement`.
pub fn pixel_of(projection: &Projection3D, placement: Affine3A, point: Vec3, size: u32) -> Vec2 {
    let clip = projection.view(placement, 1.0).view_projection() * point.extend(1.0);
    let ndc = clip.truncate() / clip.w;
    Vec2::new(ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5) * size as f32
}

/// A `size`-pixel square target in the device's format.
pub fn target(app: &App, size: u32) -> RenderTarget {
    let renderer = app.renderer.as_ref().expect("a screenshot made it");
    RenderTarget::new(
        renderer.context().device(),
        "side-world-test",
        renderer.context().format(),
        size,
        size,
        Filter::Linear,
    )
}

/// The app's world drawn through the editor's 3D view `asked`, its
/// merged side worlds among it — as a frame draws it — and read back.
pub fn view_draw(app: &mut App, asked: &EditorView3D, size: u32) -> Screenshot {
    let output = target(app, size);
    app.resolve_side_worlds();
    let root = app.asset_root.clone().expect("set by the test");
    let (Some(renderer), Some(textures), Some(atlases)) = (
        app.renderer.as_mut(),
        app.textures.as_ref(),
        app.atlases.as_ref(),
    ) else {
        panic!("a screenshot made the stores");
    };
    renderer.begin_frame();
    app.world3d.prepare(renderer, &root);
    let merged = app.side_worlds.merged(&asked.merged);
    let sources = Sources3D {
        world: &app.world,
        merged: &merged,
        textures,
        atlases,
        materials: app.materials.as_ref(),
        time: shader_seconds(app.elapsed),
    };
    app.world3d.draw_view(renderer, sources, asked, &output);
    let rgba = fanalor_render::read_rgba8(renderer.context(), output.texture(), size, size)
        .expect("read back");
    Screenshot {
        width: size,
        height: size,
        rgba,
    }
}

/// The app world's render-texture shots drawn, as an editor frame draws
/// them before its 3D view (`app/draw.rs`): rebuilds that merge no side
/// world.
pub fn frame_textures(app: &mut App, size: u32) {
    let root = app.asset_root.clone().expect("set by the test");
    let (Some(renderer), Some(textures), Some(atlases), Some(fonts)) = (
        app.renderer.as_mut(),
        app.textures.as_mut(),
        app.atlases.as_ref(),
        app.fonts.as_ref(),
    ) else {
        panic!("a screenshot made the stores");
    };
    renderer.begin_frame();
    let device = renderer.context().device().clone();
    let queue = renderer.context().queue().clone();
    fanalor_scene::camera::target::resolve_world(&mut app.world, textures, &device, &queue);
    let shown = fanalor_scene::camera::shown_by_3d(&app.world, app.materials.as_ref(), textures);
    let frame = fanalor_scene::camera::frame_shots_showing(&app.world, (size, size), &shown);
    FrameDraw {
        shots: ShotDraw {
            world: &app.world,
            renderer,
            textures,
            atlases,
            fonts,
            silhouettes: app.silhouettes.as_mut(),
            sorting_layers: &app.sorting_layers,
            batch: &mut app.frame_batch,
            tile_meshes: &mut app.tile_meshes,
            gpu_rings: &app.gpu_rings,
            skins: &app.skinned_meshes,
            materials: app.materials.as_ref(),
            material_bank: &mut app.material_bank,
            pool: &mut app.camera_pool,
            elapsed: app.elapsed,
            controls: &app.ui_controls,
        },
        world3d: &mut app.world3d,
        root: &root,
        scale: 1.0,
    }
    .textures(&frame);
}

/// `picks` asked of the view `asked`, drawn frame after frame — one in
/// flight at a time, as the editor's are — until each is answered.
pub fn pick(
    app: &mut App,
    asked: &EditorView3D,
    picks: &[PickRequest3D],
    size: u32,
) -> Vec<Picked3D> {
    app.world3d.picker.ask(picks.iter().copied());
    let mut answers = Vec::new();
    for _ in 0..4 * picks.len() {
        view_draw(app, asked, size);
        let renderer = app.renderer.as_mut().expect("made");
        renderer
            .context()
            .poll(wgpu::PollType::wait_indefinitely())
            .expect("the device answers");
        app.world3d.picker.collect(renderer, &app.world);
        answers.extend(app.world3d.picker.take());
        if answers.len() == picks.len() {
            break;
        }
    }
    answers
}
