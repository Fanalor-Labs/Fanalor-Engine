//! The draw list over sprites: each a quad among the meshes, instanced by
//! surface, the blended sorted with the rest, a camera's own texture left
//! out.

use std::collections::HashMap;

use fanalor_assets::{AssetPath, BuiltinMesh, Handle, Materials, Meshes, TextureSizes};
use fanalor_ecs::{Entity, World};
use fanalor_render::glam::{Affine3A, UVec2, Vec3};
use fanalor_render::render3d::{AlphaClass, View3D};
use fanalor_render::Texture;

use super::{DrawList3D, DrawSurface3D, SpriteImages3D, Stores3D};
use crate::sprite3d::quad::quad_axes;
use crate::{MeshInstance3D, SceneId, Sprite3D, SpriteAlpha3D, Transform3D};

/// Images by path, each with a size.
struct Images(HashMap<AssetPath, (Handle<Texture>, UVec2)>);

impl TextureSizes for Images {
    fn size(&self, texture: Handle<Texture>) -> Option<UVec2> {
        self.0
            .values()
            .find(|(h, _)| *h == texture)
            .map(|(_, size)| *size)
    }

    fn placeholder(&self) -> Handle<Texture> {
        Handle::forge(0, 0)
    }
}

impl SpriteImages3D for Images {
    fn find(&self, path: &AssetPath) -> Option<Handle<Texture>> {
        self.0.get(path).map(|(h, _)| *h)
    }
}

fn path(raw: &str) -> AssetPath {
    AssetPath::new(raw).expect("a path")
}

fn images() -> Images {
    Images(HashMap::from([
        (path("tree.png"), (Handle::forge(1, 0), UVec2::new(64, 32))),
        (path("rock.png"), (Handle::forge(2, 0), UVec2::new(16, 16))),
        (
            path("screen.rendertexture.ron"),
            (Handle::forge(3, 0), UVec2::new(128, 128)),
        ),
    ]))
}

fn view() -> View3D {
    View3D::perspective(
        Affine3A::IDENTITY,
        std::f32::consts::FRAC_PI_2,
        1.0,
        0.1,
        None,
    )
}

fn sprite(world: &mut World, at: Vec3, sprite: Sprite3D) -> Entity {
    let e = world.spawn();
    world.insert(e, SceneId::new());
    world.insert(e, Transform3D::from_translation(at));
    world.insert(e, sprite);
    e
}

fn rebuild(world: &World, images: &Images, target: Option<Handle<Texture>>) -> DrawList3D {
    rebuild_with(world, images, target, None)
}

fn rebuild_with(
    world: &World,
    images: &Images,
    target: Option<Handle<Texture>>,
    materials: Option<&Materials>,
) -> DrawList3D {
    let mut meshes = Meshes::new();
    let mut list = DrawList3D::default();
    list.rebuild_from(
        world,
        &view(),
        Stores3D {
            images: Some(images),
            target,
            ..Stores3D::new(&mut meshes, materials)
        },
        None,
    );
    list
}

#[test]
fn sprites_of_one_surface_are_one_instanced_draw_sized_by_their_texels() {
    let mut world = World::new();
    let tree = Sprite3D::new(path("tree.png"));
    let a = sprite(&mut world, Vec3::new(-1.0, 0.0, -5.0), tree.clone());
    let b = sprite(&mut world, Vec3::new(1.0, 0.0, -6.0), tree.clone());
    sprite(
        &mut world,
        Vec3::new(0.0, 1.0, -5.0),
        Sprite3D::new(path("rock.png")),
    );
    let list = rebuild(&world, &images(), None);
    assert_eq!(list.draws.len(), 2, "{:?}", list.draws);
    let trees = list
        .draws
        .iter()
        .find(|d| d.instances.len() == 2)
        .expect("the trees in one draw");
    let DrawSurface3D::Sprite(surface) = trees.material else {
        panic!("a sprite surface: {:?}", trees.material);
    };
    assert_eq!(surface.alpha_class(), AlphaClass::Mask);
    assert!(surface.standard().unlit);
    let ids: Vec<_> = (trees.instances.start..trees.instances.end)
        .map(|i| list.entities[i as usize])
        .collect();
    assert!(ids.contains(&a) && ids.contains(&b));
    // 64 × 32 texels at 0.01 m: 0.64 × 0.32 m.
    let at = trees.instances.start as usize;
    let model = list.instances[at].model;
    let affine = Affine3A::from_cols_array_2d(&[
        [model[0][0], model[1][0], model[2][0]],
        [model[0][1], model[1][1], model[2][1]],
        [model[0][2], model[1][2], model[2][2]],
        [model[0][3], model[1][3], model[2][3]],
    ]);
    let (right, up) = quad_axes(&affine);
    assert!((right.length() - 0.64).abs() < 1e-5, "{right}");
    assert!((up.length() - 0.32).abs() < 1e-5, "{up}");
}

#[test]
fn blended_sprites_sort_by_depth_with_the_blended_meshes() {
    let mut world = World::new();
    let glassy = Sprite3D::new(path("rock.png")).with_alpha(SpriteAlpha3D::Blend);
    let near = sprite(&mut world, Vec3::new(0.0, 0.0, -3.0), glassy.clone());
    let far = sprite(&mut world, Vec3::new(0.0, 0.0, -9.0), glassy);
    let opaque = world.spawn();
    world.insert(opaque, SceneId::new());
    world.insert(
        opaque,
        Transform3D::from_translation(Vec3::new(0.0, 0.0, -6.0)),
    );
    world.insert(opaque, MeshInstance3D::new(BuiltinMesh::Cube));
    let list = rebuild(&world, &images(), None);
    assert_eq!(list.entities, vec![opaque, far, near]);
    // Blended, it casts nothing.
    assert!(!world
        .get::<Sprite3D>(near)
        .expect("a sprite")
        .casts_shadows());
}

#[test]
fn another_mode_splits_a_draw_and_an_unloaded_image_waits() {
    let mut world = World::new();
    sprite(
        &mut world,
        Vec3::new(0.0, 0.0, -5.0),
        Sprite3D::new(path("tree.png")),
    );
    let mut other = Sprite3D::new(path("tree.png"));
    other.double_sided = false;
    sprite(&mut world, Vec3::new(0.0, 0.0, -6.0), other);
    sprite(
        &mut world,
        Vec3::new(0.0, 0.0, -7.0),
        Sprite3D::new(path("not_loaded.png")),
    );
    let list = rebuild(&world, &images(), None);
    assert_eq!(list.draws.len(), 2, "two surfaces, the unloaded one waits");
    assert_eq!(list.instances.len(), 2);
}

#[test]
fn a_camera_leaves_out_what_shows_its_own_texture() {
    let root = fanalor_testkit::scratch_root();
    std::fs::create_dir_all(root.join("m")).expect("a folder");
    std::fs::write(
        root.join("m/monitor.material.ron"),
        "(version: 1, domain: Surface, standard: (base_color_texture: \
         \"screen.rendertexture.ron\"))",
    )
    .expect("written");
    let mut materials = Materials::new(root.path());
    materials.load(&path("m/monitor.material.ron"));
    assert!(
        materials
            .by_path_handle(&path("m/monitor.material.ron"))
            .and_then(|h| materials.get(h))
            .and_then(|m| m.surface())
            .is_some(),
        "the material loads"
    );
    let mut world = World::new();
    let shows = sprite(
        &mut world,
        Vec3::new(0.0, 0.0, -5.0),
        Sprite3D::new(path("screen.rendertexture.ron")),
    );
    let mesh = world.spawn();
    world.insert(mesh, SceneId::new());
    world.insert(
        mesh,
        Transform3D::from_translation(Vec3::new(1.0, 0.0, -5.0)),
    );
    world.insert(
        mesh,
        MeshInstance3D::new(BuiltinMesh::Plane).with_material(path("m/monitor.material.ron")),
    );
    let images = images();
    let seen = rebuild_with(&world, &images, None, Some(&materials));
    assert_eq!(seen.instances.len(), 2, "another camera sees both");
    assert!(seen.entities.contains(&shows) && seen.entities.contains(&mesh));
    let own = images.find(&path("screen.rendertexture.ron"));
    let drawing = rebuild_with(&world, &images, own, Some(&materials));
    assert!(drawing.instances.is_empty(), "{:?}", drawing.entities);
}
