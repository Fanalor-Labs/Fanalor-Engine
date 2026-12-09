//! A `Sprite3D` through the editor's ID pass on a headless device: the draw
//! list's quad, its generated surface and its masked texture picked only
//! where the picture is opaque — a ring's band names the sprite, its hole
//! the cube behind — from straight on and from the side, a billboard
//! turned to each camera.
//!
//! Skips itself when no GPU adapter is available.

use fanalor_assets::{AssetPath, BuiltinMesh, Meshes, Textures};
use fanalor_ecs::{Entity, World};
use fanalor_render::glam::{Affine3A, Quat, UVec2, Vec2, Vec3};
use fanalor_render::render3d::{
    IdScene3D, MeshDraw3D, PickPixels, PickWindow, StandardSurface, SurfaceMaterial3D,
    SurfaceTextures, View3D, PICK_NONE,
};
use fanalor_render::{wgpu, Renderer};
use fanalor_scene::draw3d::{DrawList3D, DrawSurface3D, Stores3D};
use fanalor_scene::{Billboard3D, MeshInstance3D, SceneId, Sprite3D, Transform3D};
use fanalor_testkit::{ring_png, scratch_root};

const SIZE: u32 = 64;
/// The ring's picture: 32 texels, hollow inside 6 of the middle, clear
/// past 14.
const SIDE: u32 = 32;

/// The id under the pointer of `scene`'s pick at `pointer`, waited for.
fn pick_at(renderer: &mut Renderer, scene: &IdScene3D<'_>, pointer: Vec2) -> u32 {
    let window = PickWindow::new(pointer, UVec2::splat(SIZE)).expect("inside");
    assert!(renderer.pick_3d(scene, window, 1), "not busy");
    for _ in 0..100 {
        renderer
            .context()
            .device()
            .poll(wgpu::PollType::wait_indefinitely())
            .expect("the device answers");
        if let Some(answer) = renderer.picked_3d() {
            let pixels: PickPixels = answer.expect("the readback maps");
            // The pointer's own texel: the square window's middle.
            let side = (pixels.texels.len() as f64).sqrt() as usize;
            return pixels.texels[(side / 2) * side + side / 2].id;
        }
    }
    panic!("the pick never came back");
}

fn spawn_3d(world: &mut World, placement: Transform3D) -> Entity {
    let e = world.spawn();
    world.insert(e, SceneId::new());
    world.insert(e, placement);
    e
}

/// A camera at `eye` looking at `at`, 60° tall, square.
fn looking(eye: Vec3, at: Vec3) -> View3D {
    let back = (eye - at).normalize();
    let right = Vec3::Y.cross(back).normalize();
    let up = back.cross(right);
    let rotation = Quat::from_mat3(&fanalor_render::glam::Mat3::from_cols(right, up, back));
    View3D::perspective(
        Affine3A::from_rotation_translation(rotation, eye),
        60f32.to_radians(),
        1.0,
        0.1,
        None,
    )
}

#[test]
fn a_billboard_is_picked_by_its_opaque_pixels() {
    let Some(mut renderer) = Renderer::headless(SIZE, SIZE) else {
        eprintln!("no GPU adapter; skipping");
        return;
    };
    renderer.set_msaa(1);
    let root = scratch_root();
    std::fs::write(root.join("ring.png"), ring_png(SIDE, 6.0, 14.0)).expect("the picture");
    let ring = AssetPath::new("ring.png").expect("a path");
    let device = renderer.context().device().clone();
    let queue = renderer.context().queue().clone();
    let mut textures = Textures::new(&device, &queue, renderer.texture_layout(), &*root);

    let mut world = World::new();
    // A 2 m ring 3 m ahead, turned to whoever looks; a 6 m cube 6 m behind.
    let sprite_at = Vec3::new(0.0, 0.0, -3.0);
    let sprite = spawn_3d(&mut world, Transform3D::from_translation(sprite_at));
    world.insert(
        sprite,
        Sprite3D {
            pixel_size: 2.0 / SIDE as f32,
            ..Sprite3D::new(ring.clone()).with_billboard(Billboard3D::Full)
        },
    );
    let cube = spawn_3d(
        &mut world,
        Transform3D::from_translation(Vec3::new(0.0, 0.0, -9.0)).with_scale(Vec3::splat(6.0)),
    );
    world.insert(cube, MeshInstance3D::new(BuiltinMesh::Cube));
    fanalor_scene::sprite3d::resolve_world(&world, &mut textures, None, &device, &queue);
    assert!(textures.by_path_handle(&ring).is_some(), "the ring loads");

    let mut meshes = Meshes::new();
    let mut list = DrawList3D::default();
    // Straight on, and from 50° to the side and a little above: the
    // billboard turns to each, so its ring is round on screen either way.
    let side_eye =
        sprite_at + Vec3::new(50f32.to_radians().sin(), 0.3, 50f32.to_radians().cos()) * 3.0;
    for (eye, behind_hole) in [(Vec3::ZERO, Some(cube)), (side_eye, None)] {
        let view = looking(eye, sprite_at);
        list.rebuild_from(
            &world,
            &view,
            Stores3D {
                images: Some(&textures),
                ..Stores3D::new(&mut meshes, None)
            },
            None,
        );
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
        // 3 m off, 60° tall on 64 px: 1 m is 18.5 px. The ring's band is
        // 0.375 to 0.875 m from its middle (7 to 16 px), its hole inside.
        let middle = Vec2::splat(SIZE as f32 * 0.5);
        for offset in [
            Vec2::new(11.0, 0.0),
            Vec2::new(0.0, -11.0),
            Vec2::new(-8.0, 8.0),
        ] {
            let id = pick_at(&mut renderer, &scene, middle + offset);
            assert_eq!(entity(id), Some(sprite), "from {eye}: the band at {offset}");
        }
        let hole = entity(pick_at(&mut renderer, &scene, middle));
        assert_ne!(hole, Some(sprite), "from {eye}: the hole is not the sprite");
        if let Some(cube) = behind_hole {
            assert_eq!(hole, Some(cube), "the cube shows through the hole");
        }
        // Past the band, inside the quad's corner: not the sprite either.
        let corner = entity(pick_at(&mut renderer, &scene, middle + Vec2::splat(15.0)));
        assert_ne!(corner, Some(sprite), "from {eye}: the clear corner");
    }
}
