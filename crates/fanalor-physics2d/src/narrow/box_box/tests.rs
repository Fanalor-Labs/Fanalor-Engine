//! Box against box: the manifold's shape, ids and normals.

use crate::narrow::manifold;
use crate::narrow::tests::at;
use fanalor_render::glam::Vec2;
use fanalor_scene::{Collider2D, Transform2D};
use std::f32::consts::FRAC_PI_4;

/// A wide, thin floor whose top face is at y = 0.
fn floor() -> Collider2D {
    Collider2D::Box {
        half_extents: Vec2::new(5.0, 1.0),
    }
}

fn floor_at() -> Transform2D {
    Transform2D::from_translation(Vec2::new(0.0, -1.0))
}

/// A unit box, half extents 0.5.
fn unit() -> Collider2D {
    Collider2D::Box {
        half_extents: Vec2::splat(0.5),
    }
}

fn unit_at(y: f32, rotation: f32) -> Transform2D {
    Transform2D::from_translation(Vec2::new(0.0, y)).with_rotation(rotation)
}

#[test]
fn two_boxes_resting_face_to_face_give_two_points() {
    // The box's bottom face is 0.1 below the floor's top face.
    let m = manifold((&floor(), &floor_at()), (&unit(), &unit_at(0.4, 0.0))).expect("they overlap");

    assert_eq!(m.points().len(), 2, "{m:?}");
    assert!((m.normal - Vec2::NEG_Y).length() < 1e-5, "{m:?}");
    for point in m.points() {
        assert!((point.separation + 0.1).abs() < 1e-4, "{point:?}");
    }
}

#[test]
fn the_two_points_are_the_ends_of_the_overlapping_face() {
    let m = manifold((&floor(), &floor_at()), (&unit(), &unit_at(0.4, 0.0))).expect("they overlap");

    let xs: Vec<f32> = m.points().iter().map(|point| point.point.x).collect();
    assert!(xs.iter().any(|x| (*x + 0.5).abs() < 1e-4), "{xs:?}");
    assert!(xs.iter().any(|x| (*x - 0.5).abs() < 1e-4), "{xs:?}");
}

#[test]
fn a_corner_contact_gives_one_point() {
    // Turned 45°, the box reaches down to its corner at -√2/2 ≈ -0.707.
    let m = manifold(
        (&floor(), &floor_at()),
        (&unit(), &unit_at(0.65, FRAC_PI_4)),
    )
    .expect("the corner is through the floor");

    assert_eq!(m.points().len(), 1, "{m:?}");
    assert!((m.normal - Vec2::NEG_Y).length() < 1e-5, "{m:?}");
}

#[test]
fn separated_boxes_report_nothing() {
    assert!(manifold((&floor(), &floor_at()), (&unit(), &unit_at(2.0, 0.0))).is_none());
    assert!(manifold((&floor(), &floor_at()), (&unit(), &unit_at(2.0, FRAC_PI_4))).is_none());
}

#[test]
fn touching_exactly_is_not_a_collision() {
    // Zero penetration hands the solver a contact with nothing to resolve,
    // on every frame two bodies rest against each other.
    assert!(manifold((&floor(), &floor_at()), (&unit(), &unit_at(0.5, 0.0))).is_none());
}

#[test]
fn the_normal_always_pushes_a_away_from_b() {
    let one =
        manifold((&floor(), &floor_at()), (&unit(), &unit_at(0.4, 0.0))).expect("they overlap");
    let other =
        manifold((&unit(), &unit_at(0.4, 0.0)), (&floor(), &floor_at())).expect("they overlap");

    assert!((one.normal - Vec2::NEG_Y).length() < 1e-5, "{one:?}");
    assert!((other.normal - Vec2::Y).length() < 1e-5, "{other:?}");
}

#[test]
fn the_point_ids_are_stable_while_the_features_are() {
    let ids = |transform: &Transform2D| {
        manifold((&floor(), &floor_at()), (&unit(), transform))
            .expect("they overlap")
            .points()
            .iter()
            .map(|point| point.id)
            .collect::<Vec<_>>()
    };

    assert_eq!(ids(&unit_at(0.4, 0.0)), ids(&unit_at(0.399, 0.0)));
}

#[test]
fn the_two_points_of_a_manifold_have_different_ids() {
    let m = manifold((&floor(), &floor_at()), (&unit(), &unit_at(0.4, 0.0))).expect("they overlap");

    assert_ne!(m.points()[0].id, m.points()[1].id, "{m:?}");
}

#[test]
fn boxes_report_the_axis_of_least_penetration() {
    // Overlapping 0.2 in x and 1.5 in y: the way out is x, because it is
    // nearer. Choosing the deeper axis pushes a box through its neighbour.
    let m = manifold((&unit(), &at(0.0, 0.0)), (&unit(), &at(0.8, 0.5))).expect("they overlap");

    assert!(
        m.normal.y.abs() < 1e-5,
        "expected an x normal, got {:?}",
        m.normal
    );
    assert!((m.deepest_separation() + 0.2).abs() < 1e-4, "{m:?}");
}

#[test]
fn a_reference_face_does_not_flip_between_two_near_equal_axes() {
    // A square overlapping a square by the same amount on both axes: the
    // two candidate references separate equally, and a solver that changes
    // its mind each step throws away its warm start.
    let first = manifold((&unit(), &at(0.0, 0.0)), (&unit(), &at(0.6, 0.6))).expect("overlap");
    let second =
        manifold((&unit(), &at(0.0, 0.0)), (&unit(), &at(0.6, 0.600001))).expect("overlap");

    assert!(
        (first.normal - second.normal).length() < 1e-3,
        "{first:?} {second:?}"
    );
}

#[test]
fn a_rotated_box_meets_a_rotated_floor_squarely() {
    // Both turned by the same angle: the contact is still face to face, so
    // it is still two points, and the normal is the turned floor's.
    let angle = 0.3;
    let floor_transform = Transform2D::from_translation(Vec2::new(0.0, -1.0)).with_rotation(angle);
    let rotation = Vec2::from_angle(angle);
    let box_transform = Transform2D::from_translation(
        floor_transform.translation + rotation.rotate(Vec2::new(0.0, 1.4)),
    )
    .with_rotation(angle);

    let m =
        manifold((&floor(), &floor_transform), (&unit(), &box_transform)).expect("they overlap");

    assert_eq!(m.points().len(), 2, "{m:?}");
    assert!(
        (m.normal + rotation.rotate(Vec2::Y)).length() < 1e-4,
        "{m:?}"
    );
}

#[test]
fn coincident_boxes_give_a_finite_normal() {
    let m =
        manifold((&unit(), &at(0.0, 0.0)), (&unit(), &at(0.0, 0.0))).expect("fully overlapping");

    assert!(
        m.normal.is_finite() && (m.normal.length() - 1.0).abs() < 1e-5,
        "{m:?}"
    );
    assert!(m.deepest_separation() < 0.0, "{m:?}");
    assert!(!m.points().is_empty(), "{m:?}");
}

#[test]
fn a_deeply_buried_box_still_reports_one_normal() {
    // A small box entirely inside a large one: every axis overlaps, and the
    // least of them is the answer rather than a NaN.
    let big = Collider2D::Box {
        half_extents: Vec2::splat(4.0),
    };
    let m = manifold((&big, &at(0.0, 0.0)), (&unit(), &at(1.0, 0.0))).expect("inside");

    assert!((m.normal.length() - 1.0).abs() < 1e-5, "{m:?}");
    assert!(!m.points().is_empty(), "{m:?}");
}
