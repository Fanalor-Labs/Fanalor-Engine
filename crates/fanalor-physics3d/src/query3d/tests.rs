//! The three queries: nearest, filtered, exact, from inside.

use fanalor_ecs::{Entity, World};
use fanalor_render::glam::{Quat, Vec3};
use fanalor_scene::{
    hierarchy, Collider3D, ColliderShape3D, CollisionLayers, RigidBody3D, SceneId, Sensor,
    Transform3D,
};

use super::*;
use crate::PhysicsWorld3D;

mod outside;

fn spawn(world: &mut World, at: Vec3, collider: Collider3D) -> Entity {
    let entity = world.spawn();
    world.insert(entity, SceneId::new());
    world.insert(entity, Transform3D::from_translation(at));
    world.insert(entity, collider);
    entity
}

fn cube(half: f32) -> Collider3D {
    Collider3D::cuboid(Vec3::splat(half))
}

#[test]
fn a_ray_hits_the_nearest_collider_and_respects_layers() {
    let mut world = World::new();
    let physics = PhysicsWorld3D::new();
    let near = spawn(&mut world, Vec3::new(0.0, 0.0, -5.0), cube(0.5));
    let far = spawn(&mut world, Vec3::new(0.0, 0.0, -10.0), cube(0.5));
    world.insert(
        near,
        CollisionLayers {
            layers: 0b10,
            mask: CollisionLayers::ALL,
        },
    );

    let hit = ray(
        &world,
        &physics,
        Vec3::ZERO,
        Vec3::NEG_Z,
        100.0,
        QueryFilter::new(),
    )
    .expect("a hit");
    assert_eq!(hit.entity, near);
    assert!((hit.distance - 4.5).abs() < 1e-4, "{hit:?}");
    assert!(hit.point.distance(Vec3::new(0.0, 0.0, -4.5)) < 1e-4);
    assert!(hit.normal.distance(Vec3::Z) < 1e-4, "{:?}", hit.normal);

    // Not looking at the near one's layer: the far one, 9.5 m away.
    let past = ray(
        &world,
        &physics,
        Vec3::ZERO,
        Vec3::NEG_Z,
        100.0,
        QueryFilter::new().looking_at(0b01),
    )
    .expect("the far one");
    assert_eq!(past.entity, far);
    assert!((past.distance - 9.5).abs() < 1e-4, "{past:?}");
    // Too short, and a ray of no direction.
    assert!(ray(
        &world,
        &physics,
        Vec3::ZERO,
        Vec3::NEG_Z,
        4.0,
        QueryFilter::new()
    )
    .is_none());
    assert!(ray(
        &world,
        &physics,
        Vec3::ZERO,
        Vec3::ZERO,
        9.0,
        QueryFilter::new()
    )
    .is_none());
}

#[test]
fn a_ray_from_inside_hits_at_once_and_sensors_are_skipped_unless_asked() {
    let mut world = World::new();
    let physics = PhysicsWorld3D::new();
    let room = spawn(&mut world, Vec3::ZERO, cube(1.0));
    let hit = ray(
        &world,
        &physics,
        Vec3::ZERO,
        Vec3::X,
        5.0,
        QueryFilter::new(),
    )
    .expect("inside");
    assert_eq!((hit.entity, hit.distance), (room, 0.0));
    assert_eq!(hit.normal, Vec3::NEG_X);

    let trigger = spawn(&mut world, Vec3::new(0.0, 0.0, -3.0), cube(0.5));
    world.insert(trigger, Sensor);
    let filter = QueryFilter::new().excluding(room);
    assert!(ray(&world, &physics, Vec3::ZERO, Vec3::NEG_Z, 9.0, filter).is_none());
    let seen = ray(
        &world,
        &physics,
        Vec3::ZERO,
        Vec3::NEG_Z,
        9.0,
        filter.with_sensors(),
    );
    assert_eq!(seen.map(|hit| hit.entity), Some(trigger));
}

#[test]
fn a_hit_names_the_body_and_excluding_the_body_skips_its_compound() {
    let mut world = World::new();
    let physics = PhysicsWorld3D::new();
    let crate_ = spawn(&mut world, Vec3::new(0.0, 0.0, -4.0), cube(0.5));
    world.insert(crate_, RigidBody3D::new_dynamic(1.0));
    let lid = world.spawn();
    world.insert(lid, SceneId::new());
    world.insert(lid, Transform3D::from_translation(Vec3::new(0.0, 0.0, 1.0)));
    world.insert(lid, cube(0.25));
    hierarchy::set_parent(&mut world, lid, crate_).expect("a part of the crate");

    let hit = ray(
        &world,
        &physics,
        Vec3::ZERO,
        Vec3::NEG_Z,
        9.0,
        QueryFilter::new(),
    )
    .expect("the lid, in front");
    assert_eq!((hit.entity, hit.body), (lid, crate_));
    assert!((hit.distance - 2.75).abs() < 1e-4, "{hit:?}");
    let filter = QueryFilter::new().excluding(crate_);
    assert!(ray(&world, &physics, Vec3::ZERO, Vec3::NEG_Z, 9.0, filter).is_none());
}

#[test]
fn a_cast_stops_at_the_first_face_and_reports_an_overlap() {
    let mut world = World::new();
    let physics = PhysicsWorld3D::new();
    let wall = spawn(&mut world, Vec3::new(3.0, 0.0, 0.0), cube(0.5));
    let ball = ColliderShape3D::Sphere { radius: 0.5 };
    let at = Transform3D::default();

    let hit = shape_cast(
        &world,
        &physics,
        &ball,
        &at,
        Vec3::new(4.0, 0.0, 0.0),
        QueryFilter::new(),
    )
    .expect("the wall");
    assert_eq!(hit.entity, wall);
    // Its face at x = 2.5, the ball's edge 0.5 ahead of its centre.
    assert!((hit.distance - 2.0).abs() < 1e-3, "{hit:?}");
    assert!((hit.fraction - 0.5).abs() < 1e-3);
    assert!(hit.normal.distance(Vec3::NEG_X) < 1e-3, "{:?}", hit.normal);
    assert!(
        hit.point.distance(Vec3::new(2.5, 0.0, 0.0)) < 1e-3,
        "{:?}",
        hit.point
    );

    // From inside: at once, with the way out.
    let inside = Transform3D::from_translation(Vec3::new(2.2, 0.0, 0.0));
    let out = shape_cast(
        &world,
        &physics,
        &ball,
        &inside,
        Vec3::X,
        QueryFilter::new(),
    )
    .expect("overlapping");
    assert_eq!(out.fraction, 0.0);
    // Its edge at 2.7, the face at 2.5.
    assert!((out.depth - 0.2).abs() < 1e-3, "{out:?}");
    assert!(out.normal.distance(Vec3::NEG_X) < 1e-3);
}

#[test]
fn touching_a_floor_and_sliding_along_it_is_no_hit_but_its_wall_is() {
    // One mesh holding a floor and walls: the inside of a 10 m box, floor
    // at y = 0 and walls at x = ±5 — what a level model is.
    let mut world = World::new();
    let mut physics = PhysicsWorld3D::new();
    let meshes = fanalor_assets::Meshes::new();
    let room = world.spawn();
    world.insert(room, SceneId::new());
    world.insert(
        room,
        Transform3D {
            translation: Vec3::new(0.0, 1.5, 0.0),
            scale: Vec3::new(10.0, 3.0, 10.0),
            ..Transform3D::default()
        },
    );
    world.insert(
        room,
        Collider3D::new(ColliderShape3D::Mesh {
            mesh: fanalor_assets::MeshPath::Builtin(fanalor_assets::BuiltinMesh::Cube),
            convex: false,
        }),
    );
    // A step builds the mesh into the cache, as the engine's would.
    physics.step_once(&mut world, &meshes, Vec3::ZERO, 1.0 / 60.0);

    let ball = ColliderShape3D::Sphere { radius: 0.5 };
    let resting = Transform3D::from_translation(Vec3::new(0.0, 0.5, 0.0));
    let filter = QueryFilter::new();
    let hit = shape_cast(
        &world,
        &physics,
        &ball,
        &resting,
        Vec3::new(6.0, 0.0, 0.0),
        filter,
    )
    .expect("the wall, past the floor it touches");
    assert_eq!(hit.entity, room);
    assert!((hit.distance - 4.5).abs() < 1e-3, "{hit:?}");
    assert!(hit.normal.distance(Vec3::NEG_X) < 1e-3, "{:?}", hit.normal);
    // Along it, short of the walls: nothing.
    let along = shape_cast(
        &world,
        &physics,
        &ball,
        &resting,
        Vec3::new(0.0, 0.0, 3.0),
        filter,
    );
    assert!(along.is_none(), "{along:?}");
    // Into it: at once.
    let down = shape_cast(&world, &physics, &ball, &resting, Vec3::NEG_Y, filter)
        .expect("pressing into the floor");
    assert_eq!(down.fraction, 0.0);
    assert!(down.normal.distance(Vec3::Y) < 1e-3, "{:?}", down.normal);
    // A ray from inside the room meets the far wall's inside face.
    let seen = ray(
        &world,
        &physics,
        Vec3::new(0.0, 1.0, 0.0),
        Vec3::X,
        9.0,
        filter,
    )
    .expect("the wall");
    assert!((seen.distance - 5.0).abs() < 1e-3, "{seen:?}");
    assert!(
        seen.normal.distance(Vec3::NEG_X) < 1e-3,
        "{:?}",
        seen.normal
    );
}

#[test]
fn a_fast_cast_does_not_tunnel_a_thin_wall() {
    let mut world = World::new();
    let physics = PhysicsWorld3D::new();
    let wall = spawn(
        &mut world,
        Vec3::new(50.0, 0.0, 0.0),
        Collider3D::cuboid(Vec3::new(0.025, 2.0, 2.0)),
    );
    let ball = ColliderShape3D::Sphere { radius: 0.1 };
    let hit = shape_cast(
        &world,
        &physics,
        &ball,
        &Transform3D::default(),
        Vec3::new(300.0, 0.0, 0.0),
        QueryFilter::new(),
    )
    .expect("the wall");
    assert_eq!(hit.entity, wall);
    assert!((hit.distance - 49.875).abs() < 1e-2, "{hit:?}");
}

#[test]
fn an_overlap_is_exact_and_filtered() {
    let mut world = World::new();
    let physics = PhysicsWorld3D::new();
    let turned = spawn(&mut world, Vec3::new(1.6, 0.0, 0.0), cube(0.5));
    world.get_mut::<Transform3D>(turned).expect("t").rotation =
        Quat::from_rotation_z(std::f32::consts::FRAC_PI_4);
    let inside = spawn(&mut world, Vec3::new(0.0, 0.0, 0.0), cube(0.2));
    let probe = ColliderShape3D::Box {
        half_extents: Vec3::splat(0.5),
    };
    // The turned cube's corner reaches x ≈ 0.89 and its bounds 0.89 too,
    // but at y = 0.45 its edge is past 1.3: the box ends at 0.5 x, and
    // the corner region it covers is empty.
    let at = Transform3D::from_translation(Vec3::new(0.0, 0.45, 0.0));
    let found = overlap(&world, &physics, &probe, &at, QueryFilter::new());
    assert_eq!(found, vec![inside]);
    let wider = Transform3D::from_translation(Vec3::new(0.5, 0.0, 0.0));
    let mut both = overlap(&world, &physics, &probe, &wider, QueryFilter::new());
    both.sort();
    let mut expected = vec![turned, inside];
    expected.sort();
    assert_eq!(both, expected);
    let excluded = overlap(
        &world,
        &physics,
        &probe,
        &wider,
        QueryFilter::new().excluding(inside),
    );
    assert_eq!(excluded, vec![turned]);
}
