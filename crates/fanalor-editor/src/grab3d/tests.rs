use fanalor_render::glam::Quat;
use fanalor_scene::{Collider3D, RigidBody3D};

use super::*;

fn crate_at(world: &mut World, at: Vec3) -> Entity {
    let entity = world.spawn();
    world.insert(entity, SceneId::new());
    world.insert(entity, Transform3D::from_translation(at));
    world.insert(entity, Collider3D::cuboid(Vec3::splat(0.5)));
    world.insert(entity, RigidBody3D::new_dynamic(2.0));
    entity
}

/// A ray from 10 m in front of `at`, looking down −Z at it.
fn looking_at(at: Vec3) -> Ray3D {
    Ray3D {
        origin: at + Vec3::Z * 10.0,
        direction: Vec3::NEG_Z,
    }
}

#[test]
fn a_press_on_a_body_pulls_it_where_the_pointer_goes() {
    let mut world = World::new();
    let body = crate_at(&mut world, Vec3::ZERO);
    let mut physics = PhysicsWorld3D::new();
    let pressed = Vec3::new(0.25, 0.1, 0.0);
    let joint = grab(&mut world, &physics, looking_at(pressed)).expect("a body is there");
    let held = world.get::<Joint3D>(joint).expect("the joint");
    // Met on its face towards the eye, half a metre out.
    let grip = Vec3::new(0.25, 0.1, 0.5);
    assert!((held.anchor_a - grip).length() < 1e-5, "{}", held.anchor_a);
    assert!((held.anchor_b - grip).length() < 1e-5);
    assert!(world.get::<SceneId>(joint).is_none(), "transient");
    match held.kind {
        JointKind3D::Mouse { max_force, .. } => assert!((max_force - 2000.0).abs() < 1e-2),
        other => panic!("a mouse joint, not {other:?}"),
    }
    // The pointer moved up and right: the target moves on the plane
    // through it facing the view, at the depth it was picked.
    follow(
        &mut world,
        joint,
        looking_at(Vec3::new(3.0, 1.0, 0.0)),
        Vec3::Z,
    );
    let target = world.get::<Joint3D>(joint).expect("joint").anchor_b;
    assert!(
        (target - Vec3::new(3.0, 1.0, 0.5)).length() < 1e-5,
        "{target}"
    );
    let meshes = fanalor_assets::Meshes::new();
    for _ in 0..120 {
        physics.step_once(&mut world, &meshes, Vec3::new(0.0, -9.81, 0.0), 1.0 / 60.0);
    }
    let placed = world.get::<Transform3D>(body).expect("body");
    let reached = Joint3D::anchor_in_world(placed, grip);
    assert!(
        (reached - target).length() < 0.05,
        "the gripped point follows the pointer: {reached}"
    );
}

#[test]
fn a_turned_body_is_gripped_where_it_was_pressed() {
    let mut world = World::new();
    let body = crate_at(&mut world, Vec3::ZERO);
    world.get_mut::<Transform3D>(body).expect("placed").rotation = Quat::from_rotation_y(0.5);
    let physics = PhysicsWorld3D::new();
    let joint = grab(&mut world, &physics, looking_at(Vec3::ZERO)).expect("grabbed");
    let held = world.get::<Joint3D>(joint).expect("joint");
    let placed = world.get::<Transform3D>(body).expect("body");
    let back = Joint3D::anchor_in_world(placed, held.anchor_a);
    assert!(
        (back - held.anchor_b).length() < 1e-5,
        "{back} vs {}",
        held.anchor_b
    );
}

#[test]
fn empty_space_and_a_static_body_grab_nothing() {
    let mut world = World::new();
    let floor = crate_at(&mut world, Vec3::ZERO);
    world.insert(floor, RigidBody3D::new_static());
    let physics = PhysicsWorld3D::new();
    assert!(grab(&mut world, &physics, looking_at(Vec3::ZERO)).is_none());
    assert!(grab(&mut world, &physics, looking_at(Vec3::new(5.0, 0.0, 0.0))).is_none());
}

#[test]
fn a_target_is_left_where_it_is_by_a_ray_along_its_plane() {
    let mut world = World::new();
    crate_at(&mut world, Vec3::ZERO);
    let physics = PhysicsWorld3D::new();
    let joint = grab(&mut world, &physics, looking_at(Vec3::ZERO)).expect("grabbed");
    let before = world.get::<Joint3D>(joint).expect("joint").anchor_b;
    let along = Ray3D {
        origin: Vec3::new(-5.0, 0.0, 0.5),
        direction: Vec3::X,
    };
    follow(&mut world, joint, along, Vec3::Z);
    assert_eq!(world.get::<Joint3D>(joint).expect("joint").anchor_b, before);
}

#[test]
fn a_despawned_body_or_a_broken_joint_is_let_go() {
    let mut world = World::new();
    let body = crate_at(&mut world, Vec3::ZERO);
    let physics = PhysicsWorld3D::new();
    let joint = grab(&mut world, &physics, looking_at(Vec3::ZERO)).expect("grabbed");
    assert!(holds(&world, joint));
    world.despawn(body);
    assert!(!holds(&world, joint), "nothing left to pull");
    let mut grab3d = Grab3D { joint: Some(joint) };
    grab3d.release(&mut world);
    assert!(!world.is_alive(joint) && !grab3d.is_holding());

    let body = crate_at(&mut world, Vec3::ZERO);
    let joint = grab(&mut world, &physics, looking_at(Vec3::ZERO)).expect("grabbed");
    world.remove::<Joint3D>(joint);
    assert!(!holds(&world, joint), "broken: the component is gone");
    let mut grab3d = Grab3D { joint: Some(joint) };
    grab3d.release(&mut world);
    assert!(!world.is_alive(joint) && world.is_alive(body));
}
