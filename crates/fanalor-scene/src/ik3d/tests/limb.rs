//! The two-bone solve: reach, the pole's plane, weights, scale and mirror.

use fanalor_render::glam::{Quat, Vec3};

use super::*;
use crate::hierarchy::drawn_matrix_3d;
use crate::Transform3D;

#[test]
fn a_limb_reaches_1000_seeded_targets_with_its_middle_in_the_pole_plane() {
    let mut rig = Rig::new(Transform3D::default());
    let mut seeded = Seeded(176);
    let clip = rig.rotations();
    let (near, far) = ((UPPER - LOWER).abs() + 0.02, UPPER + LOWER - 0.02);
    let (mut worst_tip, mut worst_plane) = (0.0_f32, 0.0_f32);
    for _ in 0..1000 {
        // From a pose of its own each time, the clip's turned at random.
        rig.set_rotations(clip.map(|q| seeded.rotation(0.8) * q));
        let root = rig.position(rig.joints[0]);
        let goal = root + seeded.direction() * seeded.range(near, far);
        let pole = root + seeded.direction() * seeded.range(0.3, 2.0);
        rig.place(rig.target, goal);
        rig.place(rig.pole, pole);
        rig.solve();
        let [a, b, c] = rig.joints.map(|j| rig.position(j));
        worst_tip = worst_tip.max(c.distance(goal));
        // The middle joint lies in the plane of the root, the target and
        // the pole, on the pole's side of the line.
        let normal = (goal - a).cross(pole - a);
        if normal.length() > 1e-3 {
            let off = ((b - a).normalize().dot(normal.normalize())).abs().asin();
            worst_plane = worst_plane.max(off);
            let line = (goal - a).normalize();
            let side = |p: Vec3| (p - a) - line * (p - a).dot(line);
            assert!(side(b).dot(side(pole)) >= -1e-6, "towards the pole");
        }
    }
    assert!(worst_tip < 1e-4, "the tip within 1e-4 m: {worst_tip}");
    assert!(
        worst_plane < 1e-3,
        "the middle in the plane: {worst_plane} rad"
    );
}

#[test]
fn out_of_reach_the_limb_is_straight_at_the_target() {
    let mut rig = Rig::new(Transform3D::default());
    let root = rig.position(rig.joints[0]);
    for direction in [Vec3::X, Vec3::new(0.3, -1.0, 0.5).normalize(), Vec3::NEG_Z] {
        rig.place(rig.target, root + direction * 2.0);
        rig.solve();
        let [a, b, c] = rig.joints.map(|j| rig.position(j));
        let along = (c - a).dot(direction);
        assert!(
            (along - 0.87).abs() < 1e-4,
            "0.87 m along the line: {along}"
        );
        assert!((c - a).cross(direction).length() < 1e-4, "on the line");
        assert!((b - a).angle_between(c - b) < 1e-3, "straight");
    }
}

#[test]
fn weight_half_is_halfway_and_weight_zero_is_the_clip_bit_for_bit() {
    let mut rig = Rig::new(Transform3D::default());
    rig.ik().align_tip = true;
    rig.world
        .get_mut::<Transform3D>(rig.target)
        .expect("the target")
        .rotation = Quat::from_rotation_y(0.7);
    let clip = rig.rotations();
    rig.solve();
    let solved = rig.rotations();
    rig.set_rotations(clip);
    rig.ik().weight = 0.5;
    rig.solve();
    let half = rig.rotations();
    for i in 0..3 {
        let expected = clip[i].slerp(solved[i], 0.5);
        let off = apart(half[i], expected);
        assert!(off < 1e-4, "joint {i}: {off} rad from halfway");
        assert!(solved[i].angle_between(clip[i]) > 1e-2, "joint {i} moved");
    }
    rig.set_rotations(clip);
    let before: Vec<Transform3D> = rig
        .joints
        .iter()
        .map(|&j| *rig.world.get::<Transform3D>(j).expect("a joint"))
        .collect();
    rig.ik().weight = 0.0;
    rig.solve();
    for (joint, before) in rig.joints.iter().zip(before) {
        assert_eq!(
            *rig.world.get::<Transform3D>(*joint).expect("a joint"),
            before
        );
    }
}

#[test]
fn a_weight_below_one_does_not_creep_frame_by_frame() {
    // No clip keys these joints: each frame starts from the pose before the
    // last solve, put back, so frame 60 is frame 1.
    let mut rig = Rig::new(Transform3D::default());
    rig.ik().weight = 0.5;
    let mut ik = Ik3D::new();
    ik.apply(&mut rig.world);
    let first = rig.rotations();
    for _ in 0..59 {
        ik.put_back(&mut rig.world);
        ik.apply(&mut rig.world);
    }
    let last = rig.rotations();
    for i in 0..3 {
        assert!(apart(first[i], last[i]) < 1e-5, "joint {i}");
    }
    // And put back, the limb is as it was before any solve.
    ik.put_back(&mut rig.world);
    let clip = Rig::new(Transform3D::default()).rotations();
    assert_eq!(rig.rotations(), clip);
}

#[test]
fn under_a_root_scaled_twice_or_mirrored_the_tip_still_reaches() {
    for root in [
        Transform3D::default().with_scale(Vec3::splat(2.0)),
        Transform3D::default().with_scale(Vec3::new(-1.0, 1.0, 1.0)),
        Transform3D::default()
            .with_scale(Vec3::new(-2.0, 2.0, 2.0))
            .with_rotation(Quat::from_rotation_y(0.6)),
    ] {
        let scale = root.scale.x.abs();
        let mut rig = Rig::new(root);
        let mut seeded = Seeded(2);
        let clip = rig.rotations();
        let mut worst = 0.0_f32;
        for _ in 0..200 {
            rig.set_rotations(clip);
            let a = rig.position(rig.joints[0]);
            let reach = seeded.range(0.05, 0.85) * scale;
            let goal = a + seeded.direction() * reach;
            rig.place(rig.target, goal);
            rig.solve();
            worst = worst.max(rig.position(rig.joints[2]).distance(goal));
        }
        assert!(worst < 1e-4, "{root:?}: {worst}");
    }
}

#[test]
fn align_tip_gives_the_tip_the_target_s_rotation() {
    let mut rig = Rig::new(Transform3D::default().with_rotation(Quat::from_rotation_y(1.0)));
    rig.ik().align_tip = true;
    let turn = Quat::from_euler(fanalor_render::glam::EulerRot::YXZ, 0.4, -0.3, 0.2);
    rig.world
        .get_mut::<Transform3D>(rig.target)
        .expect("the target")
        .rotation = turn;
    rig.solve();
    let rotation = |e| Transform3D::from_matrix(drawn_matrix_3d(&rig.world, e)).rotation;
    let off = apart(rotation(rig.joints[2]), rotation(rig.target));
    assert!(off < 1e-4, "{off} rad");
}

#[test]
fn with_no_pole_the_limb_keeps_the_plane_it_bends_in() {
    let mut rig = Rig::new(Transform3D::default());
    rig.ik().pole = None;
    // The shin is bent about X: the limb bends in the YZ plane through x = 0.1.
    rig.place(rig.target, Vec3::new(0.1, 0.5, 0.3));
    rig.solve();
    for joint in rig.joints {
        assert!((rig.position(joint).x - 0.1).abs() < 1e-5);
    }
    assert!(
        rig.position(rig.joints[2])
            .distance(Vec3::new(0.1, 0.5, 0.3))
            < 1e-4
    );
}

#[test]
fn bend_two_bone_has_answers_for_the_degenerate_cases() {
    let (root, mid, tip) = (
        Vec3::ZERO,
        Vec3::new(0.0, -UPPER, 0.0),
        Vec3::new(0.0, -0.87, 0.0),
    );
    // A straight limb with no pole still bends, in some plane.
    let (m, t) = bend_two_bone(root, mid, tip, Vec3::new(0.0, -0.5, 0.0), None).expect("bends");
    assert!((m.length() - UPPER).abs() < 1e-5 && ((t - m).length() - LOWER).abs() < 1e-5);
    // A target on the root folds it along its own line.
    let (_, t) = bend_two_bone(root, mid, tip, Vec3::ZERO, None).expect("folds");
    assert!((t.length() - (UPPER - LOWER)).abs() < 1e-5);
    // Two equal bones and a target on the root: folded along the line, no
    // angle to divide by (it was NaN).
    let even = Vec3::new(0.0, -2.0 * UPPER, 0.0);
    let (m, t) = bend_two_bone(root, mid, even, Vec3::ZERO, None).expect("folds");
    assert!(m.is_finite() && t.is_finite(), "{m} {t}");
    assert!(
        (m.length() - UPPER).abs() < 1e-5 && t.length() < 1e-5,
        "{m} {t}"
    );
    // No length, or not finite: no answer.
    assert!(bend_two_bone(root, root, tip, Vec3::X, None).is_none());
    assert!(bend_two_bone(root, mid, tip, Vec3::NAN, None).is_none());
    // A pole on the line falls back to the current bend.
    let bent = Vec3::new(0.0, -0.4, 0.2);
    let (m, _) = bend_two_bone(
        root,
        bent,
        tip,
        Vec3::new(0.0, -0.6, 0.0),
        Some(Vec3::NEG_Y),
    )
    .expect("bends");
    assert!(m.z > 0.0 && m.x.abs() < 1e-6, "{m:?}");
}
