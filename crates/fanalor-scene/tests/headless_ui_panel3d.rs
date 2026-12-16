//! A `UiPanel3D`'s picture on a headless device (stage 179a): its UI laid
//! out on its own 400 × 200 points, drawn into a texture the store made —
//! a red 100 × 50-point rect pinned top-left a red 100 × 50-pixel block
//! at its corner, opaque, the rest clear — and its quad through the
//! editor's ID pass, picked where it shows.
//!
//! Skips itself when no GPU adapter is available, unless
//! `FANALOR_REQUIRE_GPU` is set.

use fanalor_assets::{Meshes, Textures};
use fanalor_ecs::{Entity, World};
use fanalor_render::glam::{Affine3A, UVec2, Vec2, Vec3};
use fanalor_render::render3d::{
    IdScene3D, MeshDraw3D, PickPixels, PickWindow, StandardSurface, SurfaceMaterial3D,
    SurfaceTextures, View3D, PICK_NONE,
};
use fanalor_render::{wgpu, Layer, MeshDraw2D, Renderer, Texture};
use fanalor_scene::draw3d::{DrawList3D, DrawSurface3D, PanelPictures3D, Stores3D};
use fanalor_scene::sprite::sheets::Sheets;
use fanalor_scene::{
    hierarchy, ui, SceneId, Sprite2D, Transform3D, UiControls, UiLayout, UiPanel3D, UiRect,
};
use fanalor_testkit::scratch_root;

/// Set to `1`, a machine with no GPU adapter fails instead of skipping.
const REQUIRE_GPU: &str = "FANALOR_REQUIRE_GPU";
const SIZE: u32 = 64;

/// The one panel's texture.
struct Picture(Entity, fanalor_assets::Handle<Texture>);

impl PanelPictures3D for Picture {
    fn picture(&self, panel: Entity) -> Option<fanalor_assets::Handle<Texture>> {
        (panel == self.0).then_some(self.1)
    }
}

/// The id under the pointer of `scene`'s pick at `pointer`, waited for.
fn pick_at(renderer: &mut Renderer, scene: &IdScene3D<'_>, pointer: Vec2) -> u32 {
    let window = PickWindow::new(pointer, UVec2::splat(SIZE)).expect("inside");
    assert!(renderer.pick_3d(scene, window, 1), "not busy");
    for _ in 0..100 {
        renderer
            .context()
            .poll(wgpu::PollType::wait_indefinitely())
            .expect("the device answers");
        if let Some(answer) = renderer.picked_3d() {
            let pixels: PickPixels = answer.expect("the readback maps");
            let side = (pixels.texels.len() as f64).sqrt() as usize;
            return pixels.texels[(side / 2) * side + side / 2].id;
        }
    }
    panic!("the pick never came back");
}

#[test]
fn a_panels_red_corner_is_its_texture_corner_and_its_quad_is_picked() {
    let Some(mut renderer) = Renderer::headless(SIZE, SIZE) else {
        assert!(
            std::env::var(REQUIRE_GPU).is_err(),
            "{REQUIRE_GPU} is set and there is no GPU adapter"
        );
        eprintln!("no GPU adapter; skipping");
        return;
    };
    renderer.set_msaa(1);
    let root = scratch_root();
    let device = renderer.context().device().clone();
    let queue = renderer.context().queue().clone();
    let mut textures = Textures::new(&device, &queue, renderer.texture_layout(), &*root);
    textures.set_target_format(renderer.context().format());

    let mut world = World::new();
    let panel = world.spawn();
    world.insert(panel, SceneId::new());
    world.insert(panel, Transform3D::from_translation(Vec3::ZERO));
    world.insert(panel, UiPanel3D::new(Vec2::new(1.0, 0.5)));
    let red = world.spawn();
    world.insert(red, SceneId::new());
    world.insert(
        red,
        UiRect::pinned(Vec2::ZERO, Vec2::ZERO, Vec2::new(100.0, 50.0)),
    );
    world.insert(red, Sprite2D::new([1.0, 0.0, 0.0, 1.0]));
    hierarchy::set_parent(&mut world, red, panel).expect("parented");

    // 1 × 0.5 m at 400 a metre: a 400 × 200 target.
    let picture = UiPanel3D::new(Vec2::new(1.0, 0.5))
        .picture()
        .expect("drawable");
    assert_eq!(picture.pixels, UVec2::new(400, 200));
    let (w, h) = (picture.pixels.x, picture.pixels.y);
    let texture = textures.insert_target(&device, "panel", w, h);
    let layout = UiLayout::panel(&world, panel, picture.points);
    let batch = ui::mesh::batch(
        &world,
        Sheets::default(),
        &layout,
        picture.scale,
        &UiControls::default(),
    );
    let mesh = batch.upload(&device, &queue);
    let white = renderer.white_bind_group().clone();
    let draws: Vec<MeshDraw2D<'_>> = batch
        .ranges
        .iter()
        .map(|range| MeshDraw2D {
            texture: match range.texture {
                Some(handle) => textures.bind_group(handle),
                None => &white,
            },
            normal: None,
            light_layers: fanalor_render::DEFAULT_LIGHT_LAYERS,
            primitives: range.primitives.clone(),
            material: None,
        })
        .collect();
    let target = textures.made_target(texture).expect("made");
    renderer.render_ui_texture(
        target,
        Layer {
            mesh: mesh.as_ref(),
            draws: &draws,
        },
    );
    let rgba =
        fanalor_render::read_rgba8(renderer.context(), target.texture(), w, h).expect("read back");
    let at = |x: u32, y: u32| {
        let i = ((y * w + x) * 4) as usize;
        [rgba[i], rgba[i + 1], rgba[i + 2], rgba[i + 3]]
    };
    let mut block = 0;
    for y in 0..h {
        for x in 0..w {
            let p = at(x, y);
            if x < 100 && y < 50 {
                assert_eq!(p, [255, 0, 0, 255], "the corner at {x}, {y}");
                block += 1;
            } else {
                assert_eq!(p[3], 0, "clear at {x}, {y}: {p:?}");
            }
        }
    }
    assert_eq!(block, 100 * 50);

    // The quad 1 m off, straight on, 60° tall on 64 px: 55.4 px a metre,
    // the panel 55 × 28 px about the middle, the red quarter up and left.
    let view = View3D::perspective(
        Affine3A::from_translation(Vec3::new(0.0, 0.0, 1.0)),
        60f32.to_radians(),
        1.0,
        0.1,
        None,
    );
    let mut meshes = Meshes::new();
    let mut list = DrawList3D::default();
    let pictures = Picture(panel, texture);
    list.rebuild_from(
        &world,
        &view,
        Stores3D {
            images: Some(&textures),
            panels: Some(&pictures),
            ..Stores3D::new(&mut meshes, None)
        },
        None,
    );
    assert_eq!(list.entities, vec![panel], "the panel's quad alone");
    meshes.upload(&device, &queue);
    let materials: Vec<SurfaceMaterial3D> = list
        .draws
        .iter()
        .map(|draw| match draw.material {
            DrawSurface3D::Sprite(surface) => renderer.surface_material(
                &surface.standard(),
                &SurfaceTextures {
                    base_color: surface.texture.and_then(|t| textures.try_get(t)),
                    ..SurfaceTextures::NONE
                },
            ),
            _ => renderer.surface_material(&StandardSurface::DEFAULT, &SurfaceTextures::NONE),
        })
        .collect();
    let draws: Vec<MeshDraw3D<'_>> = list
        .draws
        .iter()
        .zip(&materials)
        .map(|(draw, material)| MeshDraw3D {
            mesh: meshes.gpu(draw.mesh).expect("uploaded"),
            material,
            instances: draw.instances.clone(),
            winding: draw.winding,
            skin: draw.skin,
        })
        .collect();
    let ids: Vec<u32> = (1..=list.instances.len() as u32).collect();
    let scene = IdScene3D {
        view,
        instances: &list.instances,
        ids: &ids,
        draws: &draws,
        time: 0.0,
        skins: &list.skins,
    };
    let entity = |id: u32| (id != PICK_NONE).then(|| list.entities[id as usize - 1]);
    let middle = Vec2::splat(SIZE as f32 * 0.5);
    let corner = entity(pick_at(
        &mut renderer,
        &scene,
        middle + Vec2::new(-20.0, -10.0),
    ));
    assert_eq!(corner, Some(panel), "its red corner is the panel");
    let below = entity(pick_at(
        &mut renderer,
        &scene,
        middle + Vec2::new(0.0, 25.0),
    ));
    assert_eq!(below, None, "below the quad: nothing");
}
