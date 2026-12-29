//! A mesh collider no step has built: met by every query, and by a
//! character's move, from the meshes the physics was handed (decision
//! d172). No test here steps a world, but where it says so.

mod common;

use std::sync::Arc;

use common::{Scene, DT};
use fanalor_assets::{AssetPath, BuiltinMesh, MeshPath, Meshes};
use fanalor_ecs::Entity;
use fanalor_physics3d::query3d::{overlap, ray, shape_cast, QueryFilter};
use fanalor_physics3d::{move_and_slide, refresh_contact};
use fanalor_render::glam::{Quat, Vec3};
use fanalor_scene::{hierarchy, CharacterBody3D, Collider3D, ColliderShape3D, Transform3D};

const MODEL: &str = "models/rock.glb#mesh0";

fn model() -> AssetPath {
    AssetPath::new(MODEL).expect("a path")
}

fn mesh(mesh: MeshPath, convex: bool) -> Collider3D {
    Collider3D::new(ColliderShape3D::Mesh { mesh, convex })
}

fn cube() -> Collider3D {
    mesh(MeshPath::Builtin(BuiltinMesh::Cube), false)
}

/// Stores the built-in cube, `size` metres a side, as the model's mesh.
fn store(meshes: &mut Meshes, size: f32) {
    let cube = MeshPath::Builtin(BuiltinMesh::Cube);
    let mut data = meshes.data_of(&cube).expect("a built-in").clone();
    for vertex in &mut data.vertices {
        vertex.position = vertex.position.map(|at| at * size);
    }
    meshes.insert_file(&model(), data).expect("a cube");
}

impl Scene {
    /// Hands the meshes over, as the app does before each tick.
    fn read(&mut self) {
        self.physics.read_meshes(&self.meshes);
    }

    fn solid(&mut self, collider: Collider3D, at: Vec3) -> Entity {
        let entity = self.spawn(Transform3D::from_translation(at));
        self.world.insert(entity, collider);
        entity
    }

    /// The height of what is under `x`, by a ray from 50 m up.
    fn height(&self, x: f32) -> Option<f32> {
        let from = Vec3::new(x, 50.0, 0.0);
        let filter = QueryFilter::new();
        let hit = ray(&self.world, &self.physics, from, Vec3::NEG_Y, 100.0, filter);
        hit.map(|hit| 50.0 - hit.distance)
    }

    fn assert_height(&self, x: f32, expected: Option<f32>, what: &str) {
        let found = self.height(x);
        let same = match (found, expected) {
            (Some(found), Some(expected)) => (found - expected).abs() < 1e-3,
            (found, expected) => found == expected,
        };
        assert!(same, "{what}: {found:?}, not {expected:?}");
    }
}

#[test]
fn every_query_and_a_move_meet_a_mesh_in_a_world_never_stepped() {
    let mut scene = Scene::new();
    let mut floor = Transform3D::from_translation(Vec3::NEG_Y);
    floor.scale = Vec3::new(40.0, 2.0, 40.0);
    let ground = scene.spawn(floor);
    scene.world.insert(ground, cube());
    let ball = ColliderShape3D::Sphere { radius: 0.5 };
    let at = Transform3D::from_translation(Vec3::Y * 0.2);
    let walker = scene.solid(
        Collider3D::new(ColliderShape3D::Capsule {
            half_height: 1.0,
            radius: 0.3,
        }),
        Vec3::new(5.0, 1.5, 0.0),
    );
    scene.world.insert(walker, CharacterBody3D::default());

    // Asked before the meshes were handed over: nothing to build it from.
    scene.assert_height(0.0, None, "not handed over");
    scene.read();
    scene.assert_height(0.0, Some(0.0), "handed over, nothing written since");
    let every = QueryFilter::new();
    let found = overlap(&scene.world, &scene.physics, &ball, &at, every);
    assert_eq!(found, [ground]);
    let high = Transform3D::from_translation(Vec3::Y * 3.0);
    let (world, physics) = (&scene.world, &scene.physics);
    let hit = shape_cast(world, physics, &ball, &high, Vec3::NEG_Y * 9.0, every);
    assert!((hit.expect("the floor").distance - 2.5).abs() < 1e-2);

    for _ in 0..60 {
        let down = Vec3::new(1.0, -3.0, 0.0);
        move_and_slide(&mut scene.world, &scene.physics, walker, down, DT).expect("moves");
    }
    let stood = scene.position(walker);
    assert!((stood.y - 1.0).abs() < 0.05 && stood.x > 5.9, "{stood}");
    let contact = refresh_contact(&mut scene.world, &scene.physics, walker);
    assert_eq!(contact.expect("a character").floor, Some(ground));
    assert_eq!(scene.physics.steps(), 0);
}

#[test]
fn a_mesh_put_in_scaled_moved_or_swapped_is_met_at_once() {
    let mut scene = Scene::new();
    scene.read();
    let entity = scene.solid(cube(), Vec3::ZERO);
    scene.assert_height(0.0, Some(0.5), "the line after it was put in");
    let put = |scene: &mut Scene, at: Transform3D| {
        *scene.world.get_mut::<Transform3D>(entity).expect("one") = at;
    };
    let mut at = Transform3D {
        scale: Vec3::splat(4.0),
        ..Default::default()
    };
    put(&mut scene, at);
    scene.assert_height(0.0, Some(2.0), "scaled");
    at.translation = Vec3::new(20.0, 1.0, 0.0);
    put(&mut scene, at);
    scene.assert_height(20.0, Some(3.0), "moved");
    scene.assert_height(0.0, None, "from there");
    let parent = scene.spawn(Transform3D {
        scale: Vec3::splat(0.5),
        ..Transform3D::default()
    });
    hierarchy::set_parent(&mut scene.world, entity, parent).expect("a plain link");
    scene.assert_height(10.0, Some(1.5), "hung under one half the size");
    scene.world.insert(entity, Collider3D::sphere(0.25));
    scene.assert_height(10.0, Some(1.0), "another shape");
    scene
        .world
        .insert(entity, mesh(MeshPath::Builtin(BuiltinMesh::Cube), true));
    scene.assert_height(10.0, Some(1.5), "a hull");
    scene.world.remove::<Collider3D>(entity);
    scene.assert_height(10.0, None, "taken off");
    scene.world.insert(entity, cube());
    scene.assert_height(10.0, Some(1.5), "put back");
    scene.world.despawn(entity);
    scene.assert_height(10.0, None, "despawned");
}

#[test]
fn a_mesh_stored_replaced_or_removed_is_met_as_it_was_last_handed_over() {
    let mut scene = Scene::new();
    scene.solid(mesh(MeshPath::File(model()), false), Vec3::ZERO);
    scene.read();
    scene.assert_height(0.0, None, "its model not loaded");
    store(&mut scene.meshes, 2.0);
    scene.read();
    scene.assert_height(0.0, Some(1.0), "loaded");
    store(&mut scene.meshes, 6.0);
    scene.assert_height(0.0, Some(1.0), "not handed over yet");
    scene.read();
    scene.assert_height(0.0, Some(3.0), "reloaded");
    // The step takes over what the queries built, and back.
    scene.step();
    scene.assert_height(0.0, Some(3.0), "stepped");
    store(&mut scene.meshes, 4.0);
    scene.read();
    scene.assert_height(0.0, Some(2.0), "reloaded after a step");
    assert!(scene.meshes.remove_file(&model()));
    scene.read();
    scene.assert_height(0.0, None, "its model let go");
    scene.physics.reset();
    store(&mut scene.meshes, 2.0);
    scene.read();
    scene.assert_height(0.0, Some(1.0), "after a reset");
}

#[test]
fn a_character_of_a_mesh_s_hull_moves_before_any_step() {
    let mut scene = Scene::new();
    scene.floor(20.0);
    scene.read();
    let hull = mesh(MeshPath::Builtin(BuiltinMesh::Cube), true);
    let walker = scene.solid(hull, Vec3::Y);
    scene.world.insert(walker, CharacterBody3D::default());
    for _ in 0..60 {
        let slide = move_and_slide(&mut scene.world, &scene.physics, walker, Vec3::NEG_Y, DT);
        assert!(slide.is_some(), "from the first move");
    }
    assert!((scene.position(walker).y - 0.5).abs() < 0.05);
}

#[test]
fn a_mesh_carried_by_what_turns_is_built_once() {
    // Its scale is taken out of a matrix, and comes back a few bits off
    // each time what is above it turns: the same size all the while.
    for stepped in [false, true] {
        let mut scene = Scene::new();
        scene.read();
        let mut mount = Transform3D::from_translation(Vec3::Y);
        mount.scale = Vec3::new(-1.3, 1.3, 1.3);
        let table = scene.spawn(mount);
        let mut on_it = Transform3D::from_translation(Vec3::new(0.4, 0.1, 0.0));
        on_it.scale = Vec3::new(1.7, 0.6, 2.3);
        let plate = scene.spawn(on_it);
        scene.world.insert(plate, cube());
        hierarchy::set_parent(&mut scene.world, plate, table).expect("a plain link");
        let axis = Vec3::new(0.3, 1.0, 0.2).normalize();
        // Held, so that no two have one address.
        let mut built = Vec::new();
        let mut scales = Vec::new();
        for tick in 0..120 {
            mount.rotation = Quat::from_axis_angle(axis, tick as f32 * 0.021);
            *scene.world.get_mut::<Transform3D>(table).expect("one") = mount;
            if stepped {
                scene.step();
            }
            assert!(scene.height(0.0).is_some(), "found at tick {tick}");
            let scale = hierarchy::world_transform_3d(&scene.world, plate).scale;
            let shapes = scene.physics.shapes();
            let shape = shapes.lookup(plate, &cube(), scale).expect("built");
            if !built.iter().any(|kept| Arc::ptr_eq(kept, &shape.0)) {
                built.push(shape.0);
            }
            if !scales.contains(&scale) {
                scales.push(scale);
            }
        }
        assert!(scales.len() > 10, "the scale wavers: {}", scales.len());
        assert_eq!(built.len(), 1, "stepped: {stepped}");
        // And one that did change is built again.
        mount.scale *= 1.01;
        *scene.world.get_mut::<Transform3D>(table).expect("one") = mount;
        scene.height(0.0);
        let scale = hierarchy::world_transform_3d(&scene.world, plate).scale;
        let shape = scene.physics.shapes().lookup(plate, &cube(), scale);
        assert!(!Arc::ptr_eq(&built[0], &shape.expect("built").0));
    }
}
