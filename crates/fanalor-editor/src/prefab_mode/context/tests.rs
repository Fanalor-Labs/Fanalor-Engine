//! Where the scene stands around a prefab opened in context, what of it
//! is drawn, and how the view's camera sees it.

use std::f32::consts::FRAC_PI_2;

use fanalor_assets::AssetPath;
use fanalor_render::glam::{Quat, Vec3};
use fanalor_scene::format::to_scene_file;
use fanalor_scene::hierarchy::set_parent;
use fanalor_scene::{ComponentRegistry, PrefabInstance, PrefabPart, Transform2D};

use super::*;

/// A scene of a lamp post and a 3D instance of a crate prefab — turned a
/// quarter about Y, three metres along X and two back — with a lid under
/// it a metre up. Answers the world, the instance's root, its lid and the
/// post.
fn scene() -> (World, Entity, Entity, Entity) {
    let mut world = World::new();
    let post = world.spawn();
    world.insert(post, SceneId::new());
    world.insert(
        post,
        Transform3D::from_translation(Vec3::new(-4.0, 0.0, 0.0)),
    );
    let root = world.spawn();
    world.insert(root, SceneId::new());
    world.insert(
        root,
        Transform3D {
            translation: Vec3::new(3.0, 0.0, -2.0),
            rotation: Quat::from_rotation_y(FRAC_PI_2),
            scale: Vec3::ONE,
        },
    );
    let path = AssetPath::new("prefabs/crate.prefab.ron").expect("a path");
    world.insert(root, PrefabInstance::new(path));
    world.insert(root, PrefabPart::new(SceneId::new()));
    let lid = world.spawn();
    world.insert(lid, SceneId::new());
    world.insert(lid, Transform3D::from_translation(Vec3::Y));
    world.insert(lid, PrefabPart::new(SceneId::new()));
    set_parent(&mut world, lid, root).expect("a plain reparent");
    (world, root, lid, post)
}

fn near(a: Vec3, b: Vec3) -> bool {
    (a - b).abs().max_element() < 1e-5
}

#[test]
fn the_scene_stands_so_the_instance_s_place_is_the_prefab_s_origin() {
    let (world, root, lid, _) = scene();
    // From the lid: the instance is found by its root.
    let anchor = Anchor::of(&world, lid).expect("a 3D instance");

    // The instance's root lands on the origin, its lid a metre above it —
    // where the prefab's own root and lid are drawn.
    let root_at = hierarchy::world_matrix_3d(&world, root).translation.into();
    assert!(near(anchor.placement.transform_point3(root_at), Vec3::ZERO));
    let lid_at = hierarchy::world_matrix_3d(&world, lid).translation.into();
    assert!(near(anchor.placement.transform_point3(lid_at), Vec3::Y));
    // A point a metre along the instance's own −Z is a metre along the
    // prefab's: the turn undone too.
    let ahead = hierarchy::world_matrix_3d(&world, root).transform_point3(Vec3::NEG_Z);
    assert!(near(anchor.placement.transform_point3(ahead), Vec3::NEG_Z));
}

#[test]
fn the_instance_is_left_out_of_the_scene_drawn_around_it() {
    let (world, root, lid, post) = scene();
    let registry = ComponentRegistry::with_defaults();
    let parked = to_scene_file(&world, &registry).expect("set aside");
    assert_eq!(parked.entities.len(), 3);

    let around = Anchor::of(&world, root)
        .expect("a 3D instance")
        .around(&parked);

    let ids: Vec<SceneId> = around.entities.iter().map(|r| r.id).collect();
    assert_eq!(ids, [*world.get::<SceneId>(post).expect("an id")]);
    assert!(!ids.contains(world.get::<SceneId>(lid).expect("an id")));
    assert_eq!(around.version, parked.version);
}

#[test]
fn the_view_sees_the_scene_around_the_prefab_as_it_saw_the_scene() {
    let (world, root, _, _) = scene();
    let anchor = Anchor::of(&world, root).expect("a 3D instance");
    let mut parked = ViewportCamera3D::default();
    assert!(parked.look_at(Vec3::new(8.0, 5.0, 6.0), Vec3::new(3.0, 0.5, -2.0)));

    let camera = anchor.camera(&parked);

    // The eye is where the anchor carries it; the camera's frame is the
    // parked one's, carried: so every scene point is seen where it was.
    let expected = anchor.placement * parked.placement();
    let got = camera.placement();
    assert!(near(got.translation.into(), expected.translation.into()));
    for axis in [Vec3::X, Vec3::Y, Vec3::Z] {
        assert!(
            near(
                got.transform_vector3(axis),
                expected.transform_vector3(axis)
            ),
            "{axis}: {} against {}",
            got.transform_vector3(axis),
            expected.transform_vector3(axis)
        );
    }
    assert!((camera.distance() - parked.distance()).abs() < 1e-4);
}

#[test]
fn only_a_3d_instance_that_is_not_flat_has_a_context() {
    let (mut world, root, _, post) = scene();
    assert!(Anchor::of(&world, post).is_err(), "no instance");

    let flat = Transform3D {
        scale: Vec3::new(1.0, 0.0, 1.0),
        ..Transform3D::default()
    };
    world.insert(root, flat);
    assert!(Anchor::of(&world, root).is_err(), "no inverse");

    world.remove::<Transform3D>(root);
    world.insert(root, Transform2D::default());
    assert!(Anchor::of(&world, root).is_err(), "a 2D instance");
}
