//! A knee stays a hinge (stage 176's review): the middle joint bends
//! about the axis the clip bends it about, and the root joint alone turns
//! the limb's plane to the pole — Unity's and Unreal's order. A free
//! shortest arc at the middle joint would swing the shin sideways.

use fanalor_render::glam::{Quat, Vec3};

use super::*;
use crate::hierarchy::drawn_matrix_3d;
use crate::Transform3D;

/// The axis the knee bends about, in the thigh's own space.
fn hinge(rig: &Rig) -> Vec3 {
    let [a, b, c] = rig.joints.map(|j| rig.position(j));
    let thigh = drawn_matrix_3d(&rig.world, rig.joints[0]).matrix3;
    (thigh.inverse() * (b - a).cross(c - b)).normalize()
}

#[test]
fn a_pole_60_degrees_off_the_clip_s_bend_turns_the_hip_not_the_knee() {
    let mut rig = Rig::new(Transform3D::default());
    let mut seeded = Seeded(60);
    let clip = rig.rotations();
    let mut worst = (0.0_f32, 0.0_f32, 0.0_f32);
    for _ in 0..200 {
        rig.set_rotations(clip.map(|q| seeded.rotation(0.5) * q));
        let before = hinge(&rig);
        let [root, mid, _] = rig.joints.map(|j| rig.position(j));
        let goal = root + seeded.direction() * seeded.range(0.2, 0.8);
        // The pole: the clip's knee side of the root–target line, turned
        // 60° about it.
        let line = (goal - root).normalize();
        let side = (mid - root) - line * (mid - root).dot(line);
        let Some(side) = side.try_normalize() else {
            continue;
        };
        let pole = root + Quat::from_axis_angle(line, 60f32.to_radians()) * side;
        rig.place(rig.target, goal);
        rig.place(rig.pole, pole);
        rig.solve();
        let [a, b, c] = rig.joints.map(|j| rig.position(j));
        let axis = before.angle_between(hinge(&rig));
        let normal = (goal - a).cross(pole - a).normalize();
        let plane = (b - a).normalize().dot(normal).abs().asin();
        worst = (
            worst.0.max(axis),
            worst.1.max(c.distance(goal)),
            worst.2.max(plane),
        );
    }
    eprintln!(
        "hinge {} rad, tip {} m, plane {} rad",
        worst.0, worst.1, worst.2
    );
    assert!(worst.0 < 1e-3, "the knee's hinge moved {} rad", worst.0);
    assert!(worst.1 < 1e-4, "the tip {} m off", worst.1);
    assert!(
        worst.2 < 1e-3,
        "the knee {} rad off the pole's plane",
        worst.2
    );
}
