//! A cast shape's contact with a piece, measured from its core where it
//! has one.
//!
//! parry's `contact` between two convex shapes is GJK's distance while they
//! are apart and EPA's penetration once they overlap. EPA started from an
//! overlap of a hair is not to be trusted: a capsule 60 µm into a box,
//! its axis over the diagonal of the box's top face,
//! leaves GJK a simplex with an edge through the origin — the edge between
//! two opposite corners of that face — and EPA expands from there to the
//! far face, answering the box's bottom and the whole height as the depth
//! (#245). Off the diagonal by a tenth of a millimetre, it answers the top.
//!
//! A rounded shape is a core grown by a margin: a capsule its segment by
//! its radius, a round box, cylinder or hull its inner shape by its border
//! — every shape a character's skin makes. Measured from the core, an
//! overlap shallower than the margin is the distance between shapes still
//! apart, which GJK gets exactly, and EPA only meets an overlap deeper than
//! the margin, far from the degenerate start. Jolt and Bullet keep a convex
//! radius for the same reason. A ball against a convex piece is parry's
//! exact projection already, and a shape with no margin is measured whole.
//!
//! That leaves EPA for a shape with no margin — a hull with no skin on a
//! hull floor falls the same way — and for an overlap deeper than one. So
//! an overlap is measured both ways round, the piece against the shape as
//! well, and the shallower kept: EPA's answer is a face of the shapes'
//! difference, a push that does separate them, so the true depth is no
//! deeper than either, and the degenerate start of one order is not the
//! other's — swapped, #245's pose answers the top.

use parry3d::math::Pose;
use parry3d::query::{self, Contact};
use parry3d::shape::Shape;

use super::TOUCH;

/// The contact of `shape` at `at` with `other` at `pose`, within
/// `prediction` — parry's [`query::contact`], world-space, with `dist`
/// below zero for an overlap — measured from `shape`'s core.
///
/// Within means within: parry's GJK can stop with shapes farther apart
/// than the prediction it was given and still answer them.
pub(super) fn contact(
    at: &Pose,
    shape: &dyn Shape,
    pose: &Pose,
    other: &dyn Shape,
    prediction: f32,
) -> Option<Contact> {
    let contact = match core(shape) {
        Some((core, margin)) => {
            let mut contact = measured(at, core, pose, other, prediction + margin)?;
            // From the core's surface out to the shape's: the same normal,
            // the gap a margin less.
            contact.point1 += contact.normal1 * margin;
            contact.dist -= margin;
            contact
        }
        None => measured(at, shape, pose, other, prediction)?,
    };
    (contact.dist <= prediction).then_some(contact)
}

/// parry's [`query::contact`] of `shape` at `at` with `other` at `pose`,
/// an overlap deeper than a touch measured both ways round and the
/// shallower kept.
fn measured(
    at: &Pose,
    shape: &dyn Shape,
    pose: &Pose,
    other: &dyn Shape,
    prediction: f32,
) -> Option<Contact> {
    let contact = query::contact(at, shape, pose, other, prediction)
        .ok()
        .flatten()?;
    if contact.dist >= -TOUCH {
        return Some(contact);
    }
    // World-space both ways: flipped, the points, normals and parts are
    // the shape's first again.
    let swapped = query::contact(pose, other, at, shape, prediction)
        .ok()
        .flatten()
        .map(Contact::flipped);
    Some(match swapped {
        Some(swapped) if swapped.dist > contact.dist => swapped,
        _ => contact,
    })
}

/// The shape `shape` is a margin around, and the margin; `None` for a ball,
/// which parry measures exactly, and for a shape with no margin.
pub(super) fn core(shape: &dyn Shape) -> Option<(&dyn Shape, f32)> {
    if let Some(capsule) = shape.as_capsule() {
        return Some((&capsule.segment, capsule.radius));
    }
    if let Some(round) = shape.as_round_cuboid() {
        return Some((&round.inner_shape, round.border_radius));
    }
    if let Some(round) = shape.as_round_cylinder() {
        return Some((&round.inner_shape, round.border_radius));
    }
    if let Some(round) = shape.as_round_convex_polyhedron() {
        return Some((&round.inner_shape, round.border_radius));
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use fanalor_render::glam::Vec3;
    use parry3d::shape::{Capsule, Cuboid, RoundShape};

    /// A floor 130 by 100 m, its top at y = 0.
    fn floor() -> (Cuboid, Pose) {
        (
            Cuboid::new(Vec3::new(65.0, 0.5, 50.0)),
            Pose::from_translation(Vec3::new(0.0, -0.5, 0.0)),
        )
    }

    #[test]
    fn a_capsule_a_hair_into_a_floor_over_its_diagonal_is_pushed_up() {
        // The pose #245's walk met: the axis over the top face's diagonal
        // (z = -x · 50/65), 60 µm into the floor.
        let capsule = Capsule::new_y(0.55, 0.36);
        let at = Pose::from_translation(Vec3::new(-4.923169, 0.90993947, 3.787051));
        // parry 0.31.1's `contact` of the whole capsule with the box
        // answers the far face here: dist -2.82, normal1 +y.
        let (box_, pose) = floor();
        let contact = contact(&at, &capsule, &pose, &box_, 1e-4).expect("overlapping");
        assert_on_top(&contact);
        // The whole capsule, measured both ways round, as a shape with no
        // margin is.
        let whole = measured(&at, &capsule, &pose, &box_, 1e-4).expect("overlapping");
        assert_on_top(&whole);
    }

    /// 60 µm into the floor's top, pushed straight up out of it.
    fn assert_on_top(contact: &Contact) {
        assert!((contact.dist + 6.05e-5).abs() < 1e-5, "{contact:?}");
        assert!(
            (contact.normal1 - Vec3::NEG_Y).length() < 1e-4,
            "{contact:?}"
        );
        assert!(contact.point2.y.abs() < 1e-5, "on the top: {contact:?}");
        assert!(contact.point1.y.abs() < 1e-4, "the capsule's: {contact:?}");
    }

    #[test]
    fn a_round_box_is_measured_from_its_inner_box() {
        let (box_, pose) = floor();
        let round = RoundShape {
            inner_shape: Cuboid::new(Vec3::splat(0.5)),
            border_radius: 0.01,
        };
        let at = Pose::from_translation(Vec3::new(1.0, 0.505, -1.0));
        // Its inner box 5 mm above the floor, its border 5 mm into it.
        let overlap = contact(&at, &round, &pose, &box_, 1e-4).expect("overlapping");
        assert!((overlap.dist + 0.005).abs() < 1e-5, "{overlap:?}");
        assert!(
            (overlap.normal1 - Vec3::NEG_Y).length() < 1e-4,
            "{overlap:?}"
        );
        assert!((overlap.point1.y + 0.005).abs() < 1e-5, "{overlap:?}");
        // Apart by more than the prediction: none.
        let above = Pose::from_translation(Vec3::new(1.0, 0.52, -1.0));
        let apart = contact(&above, &round, &pose, &box_, 1e-4);
        assert!(apart.is_none(), "{apart:?}");
    }
}
