use super::*;
use crate::{AngleLimit, Motor};

#[test]
fn a_default_joint_writes_little_and_reads_back() {
    let text = ron::to_string(&Joint3D::default()).expect("writes");
    assert!(
        !text.contains("impulses") && !text.contains("reference") && !text.starts_with("(a:"),
        "{text}"
    );
    let back: Joint3D = ron::from_str(&text).expect("reads");
    assert_eq!(back, Joint3D::default());
}

#[test]
fn every_kind_a_reference_and_a_break_round_trip() {
    for name in JointKind3D::NAMES {
        let joint = Joint3D {
            b: Some(SceneId::new()),
            anchor_b: Vec3::new(1.0, 2.0, 3.0),
            reference: Quat::from_rotation_y(0.5),
            kind: JointKind3D::named(name),
            break_force: Some(50.0),
            break_torque: Some(5.0),
            ..Joint3D::default()
        };
        assert_eq!(joint.kind.name(), name);
        let text = ron::to_string(&joint).expect("writes");
        let back: Joint3D = ron::from_str(&text).expect("reads");
        assert_eq!(back, joint, "{text}");
    }
}

#[test]
fn a_kind_written_short_takes_its_defaults() {
    let hinge: Joint3D = ron::from_str("(kind: Hinge())").expect("reads");
    assert_eq!(hinge.kind, JointKind3D::hinge(Vec3::Y));
    let ball: Joint3D = ron::from_str("(kind: Ball(cone_limit: Some(0.5)))").expect("reads");
    assert!(
        matches!(ball.kind, JointKind3D::Ball { axis, cone_limit: Some(c), twist_limit: None }
            if axis == Vec3::NEG_Y && c == 0.5)
    );
    let slider: Joint3D = ron::from_str("(kind: Prismatic())").expect("reads");
    assert_eq!(slider.kind, JointKind3D::prismatic(Vec3::X));
    let rope: Joint3D = ron::from_str("(kind: Distance(max: 2.0))").expect("reads");
    assert_eq!(rope.kind, JointKind3D::rope(2.0));
    let mouse: Joint3D = ron::from_str("(kind: Mouse(max_force: 5.0))").expect("reads");
    assert!(
        matches!(mouse.kind, JointKind3D::Mouse { max_force, hertz, .. }
            if max_force == 5.0 && hertz == 5.0)
    );
    let fixed: Joint3D = ron::from_str("(kind: Fixed)").expect("reads");
    assert_eq!(fixed.kind, JointKind3D::Fixed);
}

#[test]
fn a_motor_or_a_hand_drives_and_nothing_else_does() {
    let motor = JointKind3D::Hinge {
        axis: Vec3::Y,
        limit: Some(AngleLimit::default()),
        motor: Some(Motor::default()),
        spring: None,
    };
    assert!(motor.is_driven());
    assert!(JointKind3D::mouse().is_driven());
    for name in ["fixed", "hinge", "ball", "prismatic", "distance"] {
        assert!(!JointKind3D::named(name).is_driven(), "{name}");
    }
}

#[test]
fn a_threshold_breaks_only_past_it() {
    let joint = Joint3D {
        break_force: Some(10.0),
        ..Joint3D::default()
    };
    assert!(
        !joint.breaks_under(10.0, 1e9),
        "at it holds; no torque limit"
    );
    assert!(joint.breaks_under(-10.5, 0.0), "either way");
    let nan = Joint3D {
        break_torque: Some(f32::NAN),
        ..Joint3D::default()
    };
    assert!(!nan.breaks_under(0.0, 1e9), "not a number never breaks");
}

#[test]
fn an_anchor_turns_and_moves_with_its_body_but_does_not_scale() {
    let placed = Transform3D {
        translation: Vec3::new(2.0, 1.0, 0.0),
        rotation: Quat::from_rotation_z(std::f32::consts::FRAC_PI_2),
        scale: Vec3::splat(3.0),
    };
    let world = Joint3D::anchor_in_world(&placed, Vec3::X);
    assert!(
        (world - Vec3::new(2.0, 2.0, 0.0)).length() < 1e-5,
        "{world}"
    );
    let back = Joint3D::anchor_on(&placed, world);
    assert!((back - Vec3::X).length() < 1e-5, "{back}");
}

use crate::Transform3D;
