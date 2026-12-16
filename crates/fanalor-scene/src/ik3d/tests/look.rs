//! The look-at: at a target within its limit, and stopped at the limit.

use fanalor_ecs::{Entity, World};
use fanalor_render::glam::{Quat, Vec3};

use super::*;
use crate::hierarchy::{drawn_matrix_3d, set_parent};
use crate::Transform3D;

/// A joint looking down −Z, at the origin, its target named `target`.
pub(super) fn looker(limit: f32) -> (World, Entity, Entity) {
    let mut world = World::new();
    let root = spawn(&mut world, "Root", Transform3D::default());
    let head = spawn(&mut world, "Head", at(0.0, 1.6, 0.0));
    let target = spawn(&mut world, "target", at(0.0, 1.6, -3.0));
    set_parent(&mut world, head, root).expect("a plain reparent");
    set_parent(&mut world, target, root).expect("a plain reparent");
    world.insert(
        head,
        LookAt3D {
            limit_degrees: limit,
            ..LookAt3D::default()
        },
    );
    (world, head, target)
}

fn forward(world: &World, joint: Entity) -> Vec3 {
    drawn_matrix_3d(world, joint)
        .matrix3
        .mul_vec3(Vec3::NEG_Z)
        .normalize()
}

#[test]
fn a_look_points_at_a_target_inside_its_limit() {
    let (mut world, head, target) = looker(60.0);
    let mut seeded = Seeded(9);
    let mut worst = 0.0_f32;
    for _ in 0..200 {
        world.get_mut::<Transform3D>(head).expect("a head").rotation = Quat::IDENTITY;
        // Within 55° of straight ahead.
        let turn = Quat::from_axis_angle(seeded.direction(), seeded.range(0.0, 55f32.to_radians()));
        let to = turn * Vec3::NEG_Z * seeded.range(0.5, 5.0);
        world
            .get_mut::<Transform3D>(target)
            .expect("a target")
            .translation = Vec3::new(0.0, 1.6, 0.0) + to;
        Ik3D::new().apply(&mut world);
        worst = worst.max(forward(&world, head).angle_between(to));
    }
    assert!(worst < 1e-3, "{worst} rad");
}

#[test]
fn a_target_90_degrees_off_with_a_60_degree_limit_stops_at_60() {
    let (mut world, head, target) = looker(60.0);
    world
        .get_mut::<Transform3D>(target)
        .expect("a target")
        .translation = Vec3::new(3.0, 1.6, 0.0);
    Ik3D::new().apply(&mut world);
    let turned = forward(&world, head)
        .angle_between(Vec3::NEG_Z)
        .to_degrees();
    assert!((turned - 60.0).abs() < 0.1, "{turned}°");
    let left = forward(&world, head).angle_between(Vec3::X).to_degrees();
    assert!((left - 30.0).abs() < 0.1, "towards it: {left}° off");
}

#[test]
fn a_target_swept_round_behind_and_above_does_not_roll_the_head() {
    let (mut world, head, target) = looker(180.0);
    let up = |world: &World| {
        drawn_matrix_3d(world, head)
            .matrix3
            .mul_vec3(Vec3::Y)
            .normalize()
    };
    // One Ik3D across the frames, as the loop keeps one: each frame from
    // the clip's pose.
    let mut ik = Ik3D::new();
    let (mut worst_step, mut lowest) = (0.0_f32, 1.0_f32);
    let mut last: Option<Vec3> = None;
    for degree in 0..=720 {
        let turn = (degree as f32 * 0.5).to_radians();
        let at = Vec3::new(2.0 * turn.sin(), 1.6 + 0.3, -2.0 * turn.cos());
        world
            .get_mut::<Transform3D>(target)
            .expect("the target")
            .translation = at;
        ik.apply(&mut world);
        let now = up(&world);
        if let Some(last) = last {
            worst_step = worst_step.max(last.angle_between(now));
        }
        lowest = lowest.min(now.y);
        last = Some(now);
    }
    eprintln!(
        "roll: worst step {}°, lowest up.y {lowest}",
        worst_step.to_degrees()
    );
    assert!(
        worst_step.to_degrees() < 3.0,
        "a jump of {}°",
        worst_step.to_degrees()
    );
    assert!(lowest > 0.9, "the head went over: up.y {lowest}");
}
