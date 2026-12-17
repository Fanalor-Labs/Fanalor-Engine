//! Where the scene stands around a prefab opened in context, what of it
//! is drawn, and how the view's camera sees it.

use std::f32::consts::FRAC_PI_2;

use fanalor_assets::AssetPath;
use fanalor_core::{App, Headless};
use fanalor_render::glam::{Quat, Vec3};
use fanalor_scene::format::to_scene_file;
use fanalor_scene::hierarchy::set_parent;
use fanalor_scene::{ComponentRegistry, PrefabInstance, Transform2D};

use super::*;
use crate::prefab_mode::{Parked, PrefabMode};

/// The crate prefab's root record, which the instance's root is.
fn root_record() -> SceneId {
    static RECORD: std::sync::OnceLock<SceneId> = std::sync::OnceLock::new();
    *RECORD.get_or_init(SceneId::new)
}

/// The crate prefab as prefab mode opens it: its root at `saved`, the
/// turn and scale it was saved with and no move, under its own record.
fn opened(saved: Transform3D) -> World {
    let mut world = World::new();
    let root = world.spawn();
    world.insert(root, root_record());
    world.insert(root, saved);
    world
}

/// The crate prefab's root as saved: unturned, unscaled.
fn plain() -> World {
    opened(Transform3D::default())
}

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
    world.insert(root, PrefabPart::new(root_record()));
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
    let placement = anchor.placement(&plain());

    // The instance's root lands on the origin, its lid a metre above it —
    // where the prefab's own root and lid are drawn.
    let root_at = hierarchy::world_matrix_3d(&world, root).translation.into();
    assert!(near(placement.transform_point3(root_at), Vec3::ZERO));
    let lid_at = hierarchy::world_matrix_3d(&world, lid).translation.into();
    assert!(near(placement.transform_point3(lid_at), Vec3::Y));
    // A point a metre along the instance's own −Z is a metre along the
    // prefab's: the turn undone too.
    let ahead = hierarchy::world_matrix_3d(&world, root).transform_point3(Vec3::NEG_Z);
    assert!(near(placement.transform_point3(ahead), Vec3::NEG_Z));
}

fn same(a: Affine3A, b: Affine3A) -> bool {
    a.abs_diff_eq(b, 1e-5)
}

/// A prefab saved from an entity turned a quarter about Y and scaled
/// twice: its root opens so, and an instance of it, placed by a move
/// alone, is the move and that root. Answers the opened prefab, the
/// root's matrix, and a scene of the instance.
fn turned() -> (World, Affine3A, World, Entity) {
    let saved = Transform3D {
        translation: Vec3::ZERO,
        rotation: Quat::from_rotation_y(FRAC_PI_2),
        scale: Vec3::splat(2.0),
    };
    let (mut world, root, _, _) = scene();
    world.insert(
        root,
        Transform3D {
            translation: Vec3::new(3.0, 0.0, -2.0),
            ..saved
        },
    );
    (opened(saved), saved.matrix(), world, root)
}

#[test]
fn a_turned_and_scaled_prefab_root_is_not_turned_and_scaled_twice() {
    let (prefab, at_root, world, root) = turned();
    let placement = Anchor::of(&world, root)
        .expect("a 3D instance")
        .placement(&prefab);

    // The instance's root lands on the prefab's, its own turn and scale
    // and all: the scene around it moves, and only moves.
    let instance = hierarchy::world_matrix_3d(&world, root);
    assert!(same(placement * instance, at_root), "{placement:?}");
    assert!(same(
        placement,
        Affine3A::from_translation(Vec3::new(-3.0, 0.0, 2.0))
    ));
}

#[test]
fn an_instance_under_a_tilted_scaled_parent_lands_on_the_prefab_s_root() {
    let (prefab, at_root, mut world, root) = turned();
    let parent = world.spawn();
    world.insert(parent, SceneId::new());
    world.insert(
        parent,
        Transform3D {
            translation: Vec3::new(-1.0, 4.0, 2.5),
            rotation: Quat::from_rotation_x(0.4) * Quat::from_rotation_z(-0.3),
            scale: Vec3::new(1.5, 0.5, 3.0),
        },
    );
    set_parent(&mut world, root, parent).expect("a plain reparent");
    let lid_local = Affine3A::from_translation(Vec3::Y);

    let placement = Anchor::of(&world, root)
        .expect("a 3D instance")
        .placement(&prefab);

    let instance = hierarchy::world_matrix_3d(&world, root);
    assert!(same(placement * instance, at_root), "{placement:?}");
    // What is under the root follows it: the lid where the prefab's is.
    assert!(same(placement * instance * lid_local, at_root * lid_local));
}

#[test]
fn a_root_the_prefab_does_not_hold_is_taken_at_the_origin() {
    let (world, root, _, _) = scene();
    let anchor = Anchor::of(&world, root).expect("a 3D instance");
    let instance = hierarchy::world_matrix_3d(&world, root);
    assert!(same(anchor.placement(&World::new()), instance.inverse()));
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
    let context = InContext {
        world: some_side_world(),
        placement: anchor.placement(&plain()),
        shown: true,
    };
    let mut parked = ViewportCamera3D::default();
    assert!(parked.look_at(Vec3::new(8.0, 5.0, 6.0), Vec3::new(3.0, 0.5, -2.0)));

    let camera = context.camera(&parked);

    // The eye is where the context carries it; the camera's frame is the
    // parked one's, carried: so every scene point is seen where it was.
    let expected = context.placement * parked.placement();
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

/// A headless run to open side worlds in.
fn host() -> Headless {
    Headless::new(App::default())
}

/// A side world's id, for a context that never draws.
fn some_side_world() -> SideWorldId {
    let mut host = host();
    let empty = SceneFile {
        version: fanalor_scene::format::VERSION,
        entities: Vec::new(),
    };
    host.open_side_world(&SideWorldSource::Loaded(empty))
        .expect("an empty scene opens")
}

/// The yard set aside, opened around the instance in `host`.
fn open_in(host: &mut Headless) -> InContext {
    let (world, root, _, _) = scene();
    let registry = ComponentRegistry::with_defaults();
    let parked = to_scene_file(&world, &registry).expect("set aside");
    let anchor = Anchor::of(&world, root).expect("a 3D instance");
    InContext::open(host, &parked, &anchor, anchor.placement(&plain())).expect("opens")
}

/// A document set aside, its scene drawn around it when `context`.
fn parked(context: Option<InContext>) -> Parked {
    Parked {
        scene: SceneFile {
            version: fanalor_scene::format::VERSION,
            entities: Vec::new(),
        },
        document: Default::default(),
        history: Default::default(),
        selected: Vec::new(),
        camera: Default::default(),
        view: Default::default(),
        camera3d: ViewportCamera3D::default(),
        context,
    }
}

#[test]
fn a_context_opens_a_side_world_and_closing_it_drops_it() {
    let mut host = host();
    let context = open_in(&mut host);
    let world = context.world;

    context.close(&mut host);

    assert!(!host.drop_side_world(world), "dropped already");
}

#[test]
fn abandoning_prefab_mode_drops_every_scene_drawn_around_a_prefab() {
    let mut host = host();
    // A scene, a prefab opened over it in context, another in isolation
    // over that, and a third in context over the second.
    let outer = open_in(&mut host);
    let inner = open_in(&mut host);
    let ids = [outer.world, inner.world];
    let mut mode = PrefabMode {
        stack: vec![parked(None), parked(Some(outer)), parked(None)],
        pending: None,
        context: Some(inner),
    };

    mode.abandon(&mut host);

    assert!(!mode.is_active());
    assert_eq!(mode.context(), None);
    for id in ids {
        assert!(!host.drop_side_world(id), "{id:?} left open");
    }
}
