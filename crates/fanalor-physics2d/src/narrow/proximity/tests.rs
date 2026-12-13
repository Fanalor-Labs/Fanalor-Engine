//! `proximity` against `manifold` and `speculative`.

use super::*;
use crate::narrow::tests::{at, boxed, circle};
use fanalor_scene::{ConvexPolygon, Transform2D};

const MARGIN: f32 = 0.02;

fn near(a: Shape<'_>, b: Shape<'_>, margin: f32) -> Option<Vec2> {
    match proximity(a, b, margin) {
        Proximity::Overlap(manifold) => Some(manifold.normal),
        Proximity::Near(normal) => Some(normal),
        Proximity::Apart => None,
    }
}

/// `proximity` agrees with `manifold` on the overlaps, and with
/// `speculative` on whether, and near enough on which way.
fn agrees(a: Shape<'_>, b: Shape<'_>) {
    let answer = proximity(a, b, MARGIN);
    match (answer, manifold(a, b)) {
        (Proximity::Overlap(fast), Some(general)) => assert_eq!(fast, general),
        (Proximity::Overlap(_), None) | (_, Some(_)) => {
            panic!("{a:?} {b:?}: {answer:?} against the manifold")
        }
        _ => {}
    }
    let fast = near(a, b, MARGIN);
    let general = speculative(a, b, MARGIN).map(|manifold| manifold.normal);
    assert_eq!(
        fast.is_some(),
        general.is_some(),
        "{a:?} {b:?}: {fast:?} {general:?}"
    );
    if let (Some(fast), Some(general)) = (fast, general) {
        assert!(
            fast.dot(general) > 0.99,
            "{a:?} {b:?}: {fast:?} {general:?}"
        );
        assert!((fast.length() - 1.0).abs() < 1e-4, "{fast:?}");
    }
}

fn turned(x: f32, y: f32, rotation: f32) -> Transform2D {
    Transform2D {
        rotation,
        ..at(x, y)
    }
}

#[test]
fn circles_a_hair_apart_are_near_and_a_margin_apart_are_not() {
    let (c, origin) = (circle(0.5), at(0.0, 0.0));
    assert_eq!(
        proximity((&c, &at(1.01, 0.0)), (&c, &origin), MARGIN),
        Proximity::Near(Vec2::X)
    );
    assert_eq!(
        proximity((&c, &at(1.03, 0.0)), (&c, &origin), MARGIN),
        Proximity::Apart
    );
    for x in [0.9, 1.0, 1.005, 1.019, 1.021, 1.05] {
        agrees((&c, &at(x, 0.3)), (&c, &origin));
    }
}

#[test]
fn a_circle_near_a_turned_box_agrees_with_the_general_test() {
    let (b, c) = (boxed(0.5), circle(0.25));
    for rotation in [0.0, 0.3, std::f32::consts::FRAC_PI_4, 2.0] {
        let at_box = turned(0.0, 0.0, rotation);
        for (x, y) in [
            (0.76, 0.0),
            (0.0, 0.765),
            (0.78, 0.0),
            (0.7, 0.7),
            (0.62, 0.62),
            (0.3, 0.0),
        ] {
            agrees((&b, &at_box), (&c, &at(x, y)));
            agrees((&c, &at(x, y)), (&b, &at_box));
        }
    }
}

#[test]
fn boxes_face_to_face_and_corner_to_corner_agree_with_the_general_test() {
    let b = boxed(0.5);
    let origin = at(0.0, 0.0);
    // Overlapping, face to face a hair and a margin apart.
    for y in [0.9, 1.0, 1.01, 1.019, 1.021, 1.1] {
        agrees((&b, &at(0.3, y)), (&b, &origin));
    }
    // Corner to corner: within the margin on both face axes, farther
    // than it diagonally — the case face axes alone get wrong.
    let diagonal = 1.0 + 0.015;
    assert_eq!(
        proximity((&b, &at(diagonal, diagonal)), (&b, &origin), MARGIN),
        Proximity::Apart
    );
    agrees((&b, &at(diagonal, diagonal)), (&b, &origin));
    agrees((&b, &at(1.005, 1.005)), (&b, &origin));
    // Turned against each other.
    for rotation in [0.2, std::f32::consts::FRAC_PI_4, 1.3] {
        for x in [1.1, 1.2, 1.21, 1.22, 1.25] {
            agrees((&b, &turned(x, 0.1, rotation)), (&b, &origin));
        }
    }
}

#[test]
fn no_margin_finds_only_overlaps() {
    let b = boxed(0.5);
    let c = circle(0.5);
    for margin in [0.0, -1.0, f32::NAN] {
        assert_eq!(
            proximity((&b, &at(0.0, 1.01)), (&b, &at(0.0, 0.0)), margin),
            Proximity::Apart
        );
        assert_eq!(
            proximity((&c, &at(0.0, 1.01)), (&c, &at(0.0, 0.0)), margin),
            Proximity::Apart
        );
        assert!(matches!(
            proximity((&b, &at(0.0, 0.9)), (&b, &at(0.0, 0.0)), margin),
            Proximity::Overlap(_)
        ));
    }
}

#[test]
fn a_shape_with_no_area_is_apart_from_everything() {
    let flat = Collider2D::Box {
        half_extents: Vec2::ZERO,
    };
    assert_eq!(
        proximity((&flat, &at(0.0, 0.0)), (&boxed(0.5), &at(0.0, 0.0)), MARGIN),
        Proximity::Apart
    );
}

#[test]
fn other_shapes_take_the_general_test() {
    let triangle = Collider2D::Polygon {
        points: ConvexPolygon::new(&[
            Vec2::new(-0.5, -0.5),
            Vec2::new(0.5, -0.5),
            Vec2::new(0.0, 0.5),
        ])
        .expect("a triangle is convex"),
        radius: 0.0,
    };
    for y in [0.9, 1.01, 1.05] {
        agrees((&triangle, &at(0.0, y)), (&boxed(0.5), &at(0.0, 0.0)));
    }
}

#[test]
fn a_nan_distance_is_apart() {
    let (c, b) = (circle(0.2), boxed(0.5));
    let nowhere = at(f32::NAN, 0.0);
    assert_eq!(
        circle_circle((&c, &nowhere), (&c, &at(0.0, 0.0)), MARGIN),
        None
    );
    assert_eq!(
        box_circle((&b, &at(0.0, 0.0)), (&c, &nowhere), MARGIN),
        None
    );
}
