//! A query answers for the colliders where they are now, not where the
//! last query or the last step saw them: each way a collider's place can
//! change between two queries, on its own (#271, decision d165). Every
//! test asks once first, so that what the queries keep is of the world
//! before the change.

mod common;

use common::Scene;
use fanalor_assets::{AssetPath, BuiltinMesh, MeshPath};
use fanalor_ecs::{Entity, World};
use fanalor_physics3d::query3d::{overlap, QueryFilter};
use fanalor_physics3d::PhysicsWorld3D;
use fanalor_render::glam::Vec3;
use fanalor_scene::{
    hierarchy, Collider3D, ColliderShape3D, CollisionLayers, Parent, RigidBody3D, Transform3D,
};

/// Far from [`HERE`], for what is to be moved.
const THERE: Vec3 = Vec3::new(40.0, 0.0, 0.0);
const HERE: Vec3 = Vec3::ZERO;

/// Every collider within a metre of `at`.
fn around(world: &World, physics: &PhysicsWorld3D, at: Vec3) -> Vec<Entity> {
    let ball = ColliderShape3D::Sphere { radius: 1.0 };
    let at = Transform3D::from_translation(at);
    overlap(world, physics, &ball, &at, QueryFilter::new())
}

impl Scene {
    fn at(&self, at: Vec3) -> Vec<Entity> {
        around(&self.world, &self.physics, at)
    }

    fn cube(&mut self, at: Vec3) -> Entity {
        let entity = self.spawn(Transform3D::from_translation(at));
        self.world.insert(entity, Collider3D::default());
        entity
    }

    fn node(&mut self, at: Vec3) -> Entity {
        self.spawn(Transform3D::from_translation(at))
    }

    fn put(&mut self, entity: Entity, at: Vec3) {
        let transform = self.world.get_mut::<Transform3D>(entity);
        transform.expect("a transform").translation = at;
    }

    fn hang(&mut self, child: Entity, parent: Entity) {
        hierarchy::set_parent(&mut self.world, child, parent).expect("a plain link");
    }
}

/// A stepped scene with a cube at [`THERE`], asked about once.
fn one_cube() -> (Scene, Entity) {
    let mut scene = Scene::new();
    let cube = scene.cube(THERE);
    scene.step();
    assert_eq!(scene.at(THERE), [cube]);
    assert_eq!(scene.at(HERE), []);
    (scene, cube)
}

#[test]
fn one_spawned_since_is_found_and_one_despawned_is_not() {
    let (mut scene, cube) = one_cube();
    let new = scene.cube(HERE);
    assert_eq!(scene.at(HERE), [new]);
    scene.world.despawn(cube);
    assert_eq!(scene.at(THERE), []);
    // Its place in the world taken by another.
    let next = scene.cube(HERE);
    assert_eq!(next.index(), cube.index());
    assert_eq!(scene.at(HERE), [new, next]);
}

#[test]
fn one_moved_is_found_where_it_went_only() {
    let (mut scene, cube) = one_cube();
    scene.put(cube, HERE);
    assert_eq!(scene.at(HERE), [cube]);
    assert_eq!(scene.at(THERE), []);
    // The one written last, written again.
    scene.put(cube, THERE);
    assert_eq!(scene.at(THERE), [cube]);
}

#[test]
fn every_one_moved_in_a_pass_is_found_where_it_went() {
    let (mut scene, cube) = one_cube();
    for (_, transform) in scene.world.query_mut::<Transform3D>() {
        transform.translation -= THERE;
    }
    assert_eq!(scene.at(HERE), [cube]);
    assert_eq!(scene.at(THERE), []);
}

#[test]
fn one_moved_more_often_than_is_remembered_is_found() {
    let (mut scene, cube) = one_cube();
    let lamp = scene.node(HERE);
    scene.put(cube, HERE);
    for _ in 0..2000 {
        scene.put(lamp, HERE);
    }
    assert_eq!(scene.at(HERE), [cube]);
}

#[test]
fn what_hangs_under_a_moved_entity_moves_with_it() {
    let mut scene = Scene::new();
    // A lift, a node of it with no collider, and a crate on that.
    let lift = scene.node(THERE);
    let deck = scene.node(Vec3::Y);
    let load = scene.cube(Vec3::NEG_Y);
    scene.hang(deck, lift);
    scene.hang(load, deck);
    scene.step();
    assert_eq!(scene.at(THERE), [load]);
    scene.put(lift, HERE);
    assert_eq!(scene.at(HERE), [load], "two links up");
    scene.put(deck, THERE + Vec3::Y);
    assert_eq!(scene.at(THERE), [load], "one link up");
    // In a pass over every transform as well.
    for (entity, transform) in scene.world.query_mut::<Transform3D>() {
        if entity == lift {
            transform.translation = -THERE;
        }
    }
    assert_eq!(scene.at(HERE), [load]);
}

#[test]
fn one_hung_elsewhere_or_let_go_is_found_where_that_puts_it() {
    let mut scene = Scene::new();
    let (near, far) = (scene.node(HERE), scene.node(THERE));
    let group = scene.node(Vec3::ZERO);
    let cube = scene.cube(Vec3::ZERO);
    scene.hang(cube, group);
    scene.hang(group, far);
    scene.step();
    assert_eq!(scene.at(THERE), [cube]);
    scene.hang(group, near);
    assert_eq!(scene.at(HERE), [cube], "the link above its own changed");
    assert_eq!(scene.at(THERE), []);
    scene.hang(cube, far);
    assert_eq!(scene.at(THERE), [cube], "its own did");
    // No longer moved by what it hung under.
    scene.put(near, THERE);
    scene.put(far, Vec3::ZERO);
    assert_eq!(scene.at(HERE), [cube]);
    scene.put(far, THERE);
    hierarchy::clear_parent(&mut scene.world, cube);
    assert_eq!(scene.at(HERE), [cube]);
}

#[test]
fn one_whose_parent_was_despawned_is_where_it_says_itself() {
    let mut scene = Scene::new();
    let parent = scene.node(THERE);
    let cube = scene.cube(Vec3::ZERO);
    scene.hang(cube, parent);
    scene.step();
    assert_eq!(scene.at(THERE), [cube]);
    scene.world.despawn(parent);
    assert_eq!(scene.at(HERE), [cube]);
    assert_eq!(scene.at(THERE), []);
}

#[test]
fn one_resized_reaches_as_far_as_it_does_now() {
    let (mut scene, cube) = one_cube();
    let grown = Collider3D::cuboid(Vec3::splat(60.0));
    scene.world.insert(cube, grown);
    assert_eq!(scene.at(HERE), [cube]);
    let collider = scene.world.get_mut::<Collider3D>(cube).expect("one");
    collider.shape = ColliderShape3D::Sphere { radius: 0.5 };
    assert_eq!(scene.at(HERE), []);
    let transform = scene.world.get_mut::<Transform3D>(cube).expect("one");
    transform.scale = Vec3::splat(100.0);
    assert_eq!(scene.at(HERE), [cube], "scaled");
    scene.world.remove::<Collider3D>(cube);
    assert_eq!(scene.at(HERE), [], "taken off");
    scene.world.insert(cube, Collider3D::default());
    assert_eq!(scene.at(THERE), [cube], "and put back");
}

#[test]
fn a_mesh_is_found_from_the_step_that_builds_it() {
    let (mut scene, _) = one_cube();
    let mesh = scene.node(HERE);
    let shape = ColliderShape3D::Mesh {
        mesh: MeshPath::Builtin(BuiltinMesh::Cube),
        convex: false,
    };
    scene.world.insert(mesh, Collider3D::new(shape));
    assert_eq!(scene.at(HERE), [], "a query has no store to build it from");
    scene.step();
    assert_eq!(scene.at(HERE), [mesh]);
    // Scaled, it is another shape, and waits for the next step again.
    let transform = scene.world.get_mut::<Transform3D>(mesh).expect("one");
    transform.scale = Vec3::splat(2.0);
    assert_eq!(scene.at(HERE), []);
    scene.step();
    assert_eq!(scene.at(HERE), [mesh]);
}

#[test]
fn a_reloaded_mesh_is_found_where_its_new_triangles_are() {
    let (mut scene, _) = one_cube();
    let path = AssetPath::new("models/rock.glb#mesh0").expect("a path");
    let cube = MeshPath::Builtin(BuiltinMesh::Cube);
    let small = scene.meshes.data_of(&cube).expect("a built-in").clone();
    let mut large = small.clone();
    for vertex in &mut large.vertices {
        vertex.position = vertex.position.map(|at| at * 100.0);
    }
    scene.meshes.insert_file(&path, small).expect("a cube");
    let mesh = scene.node(Vec3::Y * 20.0);
    let shape = ColliderShape3D::Mesh {
        mesh: MeshPath::File(path.clone()),
        convex: true,
    };
    scene.world.insert(mesh, Collider3D::new(shape));
    scene.step();
    assert_eq!(scene.at(HERE), []);
    scene.meshes.insert_file(&path, large).expect("a cube");
    assert_eq!(scene.at(HERE), [], "the step has not read it");
    // Nothing of the world was written: the step says so itself.
    scene.step();
    assert_eq!(scene.at(HERE), [mesh]);
    assert!(scene.meshes.remove_file(&path));
    scene.step();
    assert_eq!(scene.at(HERE), [], "no longer there to collide with");
}

#[test]
fn a_pass_over_every_collider_or_link_loses_none() {
    let (mut scene, cube) = one_cube();
    let near = scene.node(HERE);
    scene.hang(cube, near);
    assert_eq!(scene.at(THERE), [cube]);
    for (_, collider) in scene.world.query_mut::<Collider3D>() {
        collider.offset = -THERE;
    }
    assert_eq!(scene.at(HERE), [cube]);
    assert_eq!(scene.at(THERE), []);
    scene.put(near, THERE);
    assert_eq!(scene.at(THERE), [cube]);
    for (_, link) in scene.world.query_mut::<Parent>() {
        link.entity = None;
    }
    assert_eq!(scene.at(HERE), [cube], "let go");
    assert_eq!(scene.at(THERE), []);
}

#[test]
fn layers_and_bodies_are_read_as_they_are_now() {
    let (mut scene, cube) = one_cube();
    scene.world.insert(cube, CollisionLayers::new(0b10, 0b10));
    let ball = ColliderShape3D::Sphere { radius: 1.0 };
    let at = Transform3D::from_translation(THERE);
    let filter = QueryFilter::new().looking_at(0b01);
    let found = overlap(&scene.world, &scene.physics, &ball, &at, filter);
    assert_eq!(found, []);
    // A body made of the lift takes the cube on it as its own.
    let lift = scene.node(THERE);
    scene.put(cube, Vec3::ZERO);
    scene.hang(cube, lift);
    assert_eq!(scene.at(THERE), [cube]);
    scene.world.insert(lift, RigidBody3D::new_kinematic());
    let filter = QueryFilter::new().excluding(lift);
    let found = overlap(&scene.world, &scene.physics, &ball, &at, filter);
    assert_eq!(found, []);
}

#[test]
fn one_lost_to_a_number_that_is_none_is_found_once_it_is_put_right() {
    let mut scene = Scene::new();
    let parent = scene.node(HERE);
    let cube = scene.cube(Vec3::ZERO);
    scene.hang(cube, parent);
    scene.step();
    assert_eq!(scene.at(HERE), [cube]);
    scene.put(parent, Vec3::NAN);
    assert_eq!(scene.at(HERE), []);
    scene.put(parent, THERE);
    assert_eq!(scene.at(THERE), [cube]);
}

#[test]
fn one_larger_than_any_level_is_found_from_anywhere_in_it() {
    let (mut scene, cube) = one_cube();
    let sea = scene.node(Vec3::NEG_Y * 4.0e6);
    let water = Collider3D::cuboid(Vec3::splat(4.0e6));
    scene.world.insert(sea, water);
    assert_eq!(scene.at(HERE), [sea]);
    assert_eq!(scene.at(THERE), [cube, sea]);
    scene.world.despawn(sea);
    assert_eq!(scene.at(HERE), []);
}

#[test]
fn a_query_of_another_world_answers_for_that_world() {
    let (scene, cube) = one_cube();
    let mut other = Scene::new();
    other.cube(HERE);
    let here = other.cube(HERE);
    assert_eq!(around(&other.world, &scene.physics, HERE).len(), 2);
    assert_eq!(around(&other.world, &scene.physics, THERE), []);
    assert_eq!(scene.at(THERE), [cube], "and back");
    other.world.clear();
    assert_eq!(around(&other.world, &scene.physics, HERE), []);
    let again = other.cube(HERE);
    assert_ne!(again, here);
    assert_eq!(around(&other.world, &scene.physics, HERE), [again]);
}

#[test]
fn a_reset_world_is_asked_afresh() {
    let (mut scene, cube) = one_cube();
    scene.physics.reset();
    assert_eq!(scene.at(THERE), [cube]);
}

#[test]
fn colliders_are_found_in_the_order_the_world_stores_them() {
    let mut scene = Scene::new();
    let cubes: Vec<Entity> = (0..5).map(|_| scene.cube(HERE)).collect();
    scene.step();
    assert_eq!(scene.at(HERE), cubes);
    // The last takes the place of the one that goes.
    scene.world.despawn(cubes[1]);
    assert_eq!(scene.at(HERE), [cubes[0], cubes[4], cubes[2], cubes[3]]);
}
