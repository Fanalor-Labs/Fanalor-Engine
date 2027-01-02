//! What a foot's ray stands on: a player, a capsule 0.3 m round, on a
//! static floor whose top is at y = 0; each case adds one thing under or
//! beside a foot.

use fanalor_render::glam::Quat;
use fanalor_scene::{Collider3D, ColliderShape3D, RigidBody3D, Transform3D};

use super::*;

/// Where the rays start, over the floor, and how far down they reach.
const FROM: f32 = 0.5;
const REACH: f32 = 1.0;

/// A box of half extents `half` at `at`, turned `turn`, of `body`.
fn block(world: &mut World, at: Vec3, half: Vec3, turn: Quat, body: RigidBody3D) -> Entity {
    let e = world.spawn();
    world.insert(
        e,
        Transform3D {
            translation: at,
            rotation: turn,
            ..Transform3D::default()
        },
    );
    world.insert(e, body);
    world.insert(e, Collider3D::cuboid(half));
    e
}

/// The floor, and a player standing on it at the origin.
fn yard() -> (World, Entity) {
    let mut world = World::new();
    let floor = Vec3::new(5.0, 0.5, 5.0);
    block(
        &mut world,
        Vec3::new(0.0, -0.5, 0.0),
        floor,
        Quat::IDENTITY,
        RigidBody3D::default(),
    );
    let player = world.spawn();
    world.insert(
        player,
        Transform3D::from_translation(Vec3::new(0.0, 0.9, 0.0)),
    );
    world.insert(player, CharacterBody3D::default());
    world.insert(
        player,
        Collider3D::new(ColliderShape3D::Capsule {
            half_height: 0.9,
            radius: 0.3,
        }),
    );
    (world, player)
}

/// The ground under a foot at `foot`.
fn ground(world: &World, player: Entity, foot: Vec3) -> Option<f32> {
    let physics = PhysicsWorld3D::default();
    Column::of(world, player)
        .ground(world, &physics, foot, FROM, REACH)
        .map(|hit| hit.point.y)
}

/// A block 1 m across, centred `z` ahead (−Z), from under the floor to
/// `height` up.
fn ahead(world: &mut World, z: f32, height: f32, body: RigidBody3D) -> Entity {
    let at = Vec3::new(0.0, (height - 1.0) / 2.0, -z);
    let half = Vec3::new(0.5, (height + 1.0) / 2.0, 0.5);
    block(world, at, half, Quat::IDENTITY, body)
}

#[test]
fn a_foot_out_past_the_capsule_is_pulled_in_to_it() {
    let (world, player) = yard();
    let column = Column::of(&world, player);
    let start = column.start(Vec3::new(0.0, 0.0, -1.0), FROM);
    assert!(
        (start - Vec3::new(0.0, FROM, -0.3)).length() < 1e-5,
        "{start}"
    );
    let inside = column.start(Vec3::new(0.1, 0.0, 0.0), FROM);
    assert!(
        (inside - Vec3::new(0.1, FROM, 0.0)).length() < 1e-5,
        "{inside}"
    );
}

#[test]
fn a_toe_in_a_wall_stands_on_the_floor_inside_the_capsule() {
    let (mut world, player) = yard();
    // A wall whose face is 0.32 m ahead, 3 m tall; the toe 0.4 m in.
    ahead(&mut world, 0.82, 3.0, RigidBody3D::default());
    let at = ground(&world, player, Vec3::new(0.0, 0.0, -0.4));
    assert_eq!(at.map(|y| (y * 1e4).round()), Some(0.0), "{at:?}");
}

#[test]
fn a_ray_begun_inside_a_solid_meets_no_ground() {
    let (mut world, player) = yard();
    // A box the whole column stands in: the ray starts inside it.
    ahead(&mut world, 0.0, 1.0, RigidBody3D::default());
    assert_eq!(ground(&world, player, Vec3::ZERO), None);
}

#[test]
fn a_crate_s_top_and_another_player_are_no_ground_a_static_step_is() {
    for (body, stands) in [
        (RigidBody3D::default(), true),
        (RigidBody3D::new_dynamic(20.0), false),
    ] {
        let (mut world, player) = yard();
        // A 0.1 m step under the capsule's front, the foot over it.
        ahead(&mut world, 0.75, 0.1, body);
        let at = ground(&world, player, Vec3::new(0.0, 0.0, -0.28));
        let want = stands.then_some(0.1);
        assert_eq!(at.map(|y| (y * 1e4).round() / 1e4), want);
    }
    let (mut world, player) = yard();
    let other = ahead(&mut world, 0.75, 0.1, RigidBody3D::default());
    world.insert(other, CharacterBody3D::default());
    assert_eq!(ground(&world, player, Vec3::new(0.0, 0.0, -0.28)), None);
}

#[test]
fn ground_steeper_than_the_body_s_floor_angle_is_no_ground() {
    // The default floor angle is 45°: a ramp at 30° stands, one at 60° not.
    for (degrees, stands) in [(30.0_f32, true), (60.0, false)] {
        let (mut world, player) = yard();
        let turn = Quat::from_rotation_x(degrees.to_radians());
        // A plate, so the ray down its middle meets its top face.
        let ramp = block(
            &mut world,
            Vec3::new(0.0, 0.1, -0.25),
            Vec3::new(0.5, 0.02, 0.5),
            turn,
            RigidBody3D::default(),
        );
        let at = ground(&world, player, Vec3::new(0.0, 0.0, -0.25));
        let normal = world.get::<Transform3D>(ramp).expect("placed").rotation * Vec3::Y;
        assert_eq!(
            at.is_some(),
            stands,
            "{degrees}°, {at:?}, its top facing {normal}"
        );
    }
}
