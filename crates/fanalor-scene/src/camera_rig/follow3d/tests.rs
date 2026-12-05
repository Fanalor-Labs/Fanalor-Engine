//! A 3D follower: behind its target, turned by look, kept off walls.

use std::cell::Cell;
use std::f32::consts::{FRAC_PI_2, PI};

use fanalor_ecs::{Entity, World};
use fanalor_render::glam::{Quat, Vec2, Vec3};

use super::*;
use crate::camera_rig::update_3d;
use crate::hierarchy::set_parent;
use crate::Transform3D;

const DT: f32 = 1.0 / 60.0;

fn placed(world: &mut World, at: Vec3) -> Entity {
    let entity = world.spawn();
    world.insert(entity, SceneId::new());
    world.insert(entity, Transform3D::from_translation(at));
    entity
}

fn rig(world: &mut World, target: Entity, follow: CameraFollow3D) -> Entity {
    let camera = placed(world, Vec3::ZERO);
    let id = *world.get::<SceneId>(target).expect("an id");
    world.insert(
        camera,
        CameraFollow3D {
            target: Some(id),
            ..follow
        },
    );
    camera
}

fn pose(world: &World, entity: Entity) -> Transform3D {
    *world.get::<Transform3D>(entity).expect("placed")
}

fn follow(world: &World, entity: Entity) -> &CameraFollow3D {
    world.get::<CameraFollow3D>(entity).expect("a follower")
}

/// No input.
fn still(_: &str, _: &str) -> f32 {
    0.0
}

/// An arm cast that stops at `free` metres, whatever the direction.
struct Wall(Cell<f32>);

impl ArmCast for Wall {
    fn cast(&self, _: &World, from: Vec3, to: Vec3, _: f32, _: &[Entity]) -> f32 {
        from.distance(to).min(self.0.get())
    }
}

fn looking() -> Option<LookActions> {
    Some(LookActions {
        left: "look_left".into(),
        right: "look_right".into(),
        down: "look_down".into(),
        up: "look_up".into(),
    })
}

#[test]
fn a_third_person_camera_sits_behind_the_pivot_looking_where_it_was_put() {
    let mut world = World::new();
    let player = placed(&mut world, Vec3::new(2.0, 0.0, 1.0));
    let camera = rig(&mut world, player, CameraFollow3D::default());
    // Put looking down +x: a yaw of a quarter turn right.
    world.get_mut::<Transform3D>(camera).expect("t").rotation = Quat::from_rotation_y(-FRAC_PI_2);
    update_3d(&mut world, DT, &still, &NoArmCast);
    let rig = follow(&world, camera);
    assert!((rig.yaw() + FRAC_PI_2).abs() < 1e-5 && rig.pitch().abs() < 1e-5);
    let at = pose(&world, camera);
    // 4 m behind the pivot 1.5 m up, behind being −x, on the first frame.
    let expected = Vec3::new(2.0 - 4.0, 1.5, 1.0);
    assert!(
        at.translation.distance(expected) < 1e-4,
        "{}",
        at.translation
    );
    assert!((at.rotation * Vec3::NEG_Z).distance(Vec3::X) < 1e-5);
    let (forward, right) = rig.flat_basis();
    assert!(forward.distance(Vec3::X) < 1e-5 && right.distance(Vec3::Z) < 1e-5);
}

#[test]
fn a_held_look_turns_as_far_in_a_second_at_60_or_144_frames() {
    let turned = |rate: u32| {
        let mut world = World::new();
        let player = placed(&mut world, Vec3::ZERO);
        let camera = rig(
            &mut world,
            player,
            CameraFollow3D {
                look: looking(),
                look_speed: 2.0,
                ..CameraFollow3D::default()
            },
        );
        // Held half left and a quarter up, as a stick or a steady mouse.
        let input = |negative: &str, positive: &str| match (negative, positive) {
            ("look_right", "look_left") => 0.5,
            ("look_down", "look_up") => 0.25,
            _ => 0.0,
        };
        update_3d(&mut world, 0.0, &input, &NoArmCast);
        for _ in 0..rate {
            update_3d(&mut world, 1.0 / rate as f32, &input, &NoArmCast);
        }
        (follow(&world, camera).yaw(), follow(&world, camera).pitch())
    };
    let (yaw_60, pitch_60) = turned(60);
    let (yaw_144, pitch_144) = turned(144);
    assert!((yaw_60 - 1.0).abs() < 1e-4, "{yaw_60}");
    assert!((pitch_60 - 0.5).abs() < 1e-4, "{pitch_60}");
    assert!((yaw_144 - yaw_60).abs() < 1e-4 && (pitch_144 - pitch_60).abs() < 1e-4);
}

#[test]
fn pitch_and_yaw_stay_inside_their_limits() {
    let mut world = World::new();
    let player = placed(&mut world, Vec3::ZERO);
    let camera = rig(
        &mut world,
        player,
        CameraFollow3D {
            look: looking(),
            look_speed: 10.0,
            pitch_limits: Vec2::new(-0.5, 0.8),
            yaw_limits: Some(Vec2::new(-1.0, 1.0)),
            ..CameraFollow3D::default()
        },
    );
    let up_left = |negative: &str, _: &str| {
        if negative == "look_right" || negative == "look_down" {
            -1.0
        } else {
            0.0
        }
    };
    for _ in 0..60 {
        update_3d(&mut world, DT, &up_left, &NoArmCast);
    }
    assert_eq!(
        (follow(&world, camera).yaw(), follow(&world, camera).pitch()),
        (-1.0, -0.5)
    );
    // A game's own turn is held to them too, and unbounded yaw wraps.
    let rig = world.get_mut::<CameraFollow3D>(camera).expect("r");
    rig.turn(5.0, 5.0);
    assert_eq!((rig.yaw(), rig.pitch()), (1.0, 0.8));
    rig.yaw_limits = None;
    rig.pitch_limits = Vec2::new(-3.0, 3.0);
    rig.turn(2.0 * PI, 5.0);
    assert!((rig.yaw() - 1.0).abs() < 1e-5, "{}", rig.yaw());
    assert!(rig.pitch() < FRAC_PI_2, "kept short of straight up");
}

#[test]
fn limits_written_high_to_low_hold_as_if_low_to_high() {
    let mut follow = CameraFollow3D {
        pitch_limits: Vec2::new(0.8, -0.5),
        yaw_limits: Some(Vec2::new(1.0, -1.0)),
        ..CameraFollow3D::default()
    };
    follow.turn(5.0, 5.0);
    assert_eq!((follow.yaw(), follow.pitch()), (1.0, 0.8));
    follow.turn(-10.0, -10.0);
    assert_eq!((follow.yaw(), follow.pitch()), (-1.0, -0.5));
    // Pitch limits past straight up are held short of it, both of them.
    follow.pitch_limits = Vec2::new(3.0, 2.0);
    follow.turn(0.0, -1.0);
    assert!(
        (follow.pitch() - STEEPEST).abs() < 1e-6,
        "{}",
        follow.pitch()
    );
}

#[test]
fn a_first_person_camera_is_at_the_eyes_with_no_arm() {
    let mut world = World::new();
    let player = placed(&mut world, Vec3::new(1.0, 0.0, -3.0));
    let camera = rig(
        &mut world,
        player,
        CameraFollow3D::first_person(SceneId::new(), 1.7),
    );
    let wall = Wall(Cell::new(0.0));
    update_3d(&mut world, DT, &still, &wall);
    assert!(
        pose(&world, camera)
            .translation
            .distance(Vec3::new(1.0, 1.7, -3.0))
            < 1e-5
    );
}

#[test]
fn the_arm_shortens_at_once_behind_a_wall_and_lets_out_smoothly() {
    let mut world = World::new();
    let player = placed(&mut world, Vec3::ZERO);
    let camera = rig(&mut world, player, CameraFollow3D::default());
    let wall = Wall(Cell::new(10.0));
    let behind = |world: &World| pose(world, camera).translation.z;
    update_3d(&mut world, DT, &still, &wall);
    assert!((behind(&world) - 4.0).abs() < 1e-5);
    // A wall 1.5 m behind the pivot: there on the same frame.
    wall.0.set(1.5);
    update_3d(&mut world, DT, &still, &wall);
    assert!((behind(&world) - 1.5).abs() < 1e-5, "{}", behind(&world));
    // Gone: let out at the smoothing rate, never past full length.
    wall.0.set(10.0);
    update_3d(&mut world, DT, &still, &wall);
    let rate = 1.0 - (-10.0f32 * DT).exp();
    assert!(
        (behind(&world) - (1.5 + 2.5 * rate)).abs() < 1e-4,
        "{}",
        behind(&world)
    );
    for _ in 0..120 {
        update_3d(&mut world, DT, &still, &wall);
    }
    assert!((behind(&world) - 4.0).abs() < 1e-3, "{}", behind(&world));
}

#[test]
fn a_despawned_target_holds_the_camera_still_until_it_is_back() {
    let mut world = World::new();
    let player = placed(&mut world, Vec3::ZERO);
    let id = *world.get::<SceneId>(player).expect("an id");
    let camera = rig(&mut world, player, CameraFollow3D::default());
    update_3d(&mut world, DT, &still, &NoArmCast);
    let held = pose(&world, camera);
    world.despawn(player);
    for _ in 0..3 {
        update_3d(&mut world, DT, &still, &NoArmCast);
    }
    assert_eq!(pose(&world, camera), held);
    assert!(follow(&world, camera).state.missing, "said once");
    // A new entity with the identity — a respawn — is followed again.
    let back = placed(&mut world, Vec3::new(0.0, 0.0, -2.0));
    world.insert(back, id);
    update_3d(&mut world, DT, &still, &NoArmCast);
    assert!(!follow(&world, camera).state.missing);
    assert!(pose(&world, camera).translation.z < held.translation.z);
}

#[test]
fn a_parented_camera_is_put_in_the_world_through_its_parent() {
    let mut world = World::new();
    let player = placed(&mut world, Vec3::new(0.0, 0.0, 5.0));
    let camera = rig(&mut world, player, CameraFollow3D::default());
    let holder = placed(&mut world, Vec3::new(10.0, 0.0, 0.0));
    world.get_mut::<Transform3D>(holder).expect("t").rotation = Quat::from_rotation_y(1.0);
    set_parent(&mut world, camera, holder).expect("a camera under a holder");
    update_3d(&mut world, DT, &still, &NoArmCast);
    // Its first yaw is where its parent turned it: a radian left.
    assert!((follow(&world, camera).yaw() - 1.0).abs() < 1e-5);
    let at = crate::hierarchy::world_transform_3d(&world, camera);
    let expected = Vec3::new(0.0, 1.5, 5.0) + Quat::from_rotation_y(1.0) * Vec3::Z * 4.0;
    assert!(
        at.translation.distance(expected) < 1e-4,
        "{}",
        at.translation
    );
    let facing = Quat::from_rotation_y(1.0) * Vec3::NEG_Z;
    assert!((at.rotation * Vec3::NEG_Z).distance(facing) < 1e-4);
}

#[test]
fn a_camera_under_its_interpolated_target_is_drawn_where_it_was_put() {
    use crate::hierarchy::drawn_matrix_3d;
    use crate::physics_interpolation::TickPoses;
    let mut world = World::new();
    // The target ticked from x 0 to x 1 and is drawn halfway.
    let player = placed(&mut world, Vec3::new(1.0, 0.0, 0.0));
    let mut poses = TickPoses::at(Transform3D::from_translation(Vec3::new(1.0, 0.0, 0.0)));
    poses.set_previous(Transform3D::default());
    poses.set_drawn(Transform3D::from_translation(Vec3::new(0.5, 0.0, 0.0)));
    world.insert(player, poses);
    let camera = rig(
        &mut world,
        player,
        CameraFollow3D {
            mode: FollowMode3D::FirstPerson,
            smoothing: 0.0,
            ..CameraFollow3D::default()
        },
    );
    set_parent(&mut world, camera, player).expect("a camera under its target");
    for _ in 0..3 {
        update_3d(&mut world, DT, &still, &NoArmCast);
        let drawn = Vec3::from(drawn_matrix_3d(&world, camera).translation);
        let eyes = Vec3::new(0.5, 0.0, 0.0) + follow(&world, camera).offset;
        assert!(drawn.distance(eyes) < 1e-5, "drawn at {drawn}, not {eyes}");
    }
}
