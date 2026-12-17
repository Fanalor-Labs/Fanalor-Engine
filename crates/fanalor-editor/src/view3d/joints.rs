//! What the 3D view draws for a selected entity's 3D joint: its two
//! anchors and the link between them, its axis, and its limits — a
//! hinge's arc with a ray at the angle it stands at, a slider's travel,
//! a ball's cone, a distance's range — as Godot draws a selected
//! `Joint3D`'s gizmo and Jolt's debug renderer a constraint's.
//!
//! Pure, as [`overlays`](super::overlays) is: [`segments`] is a list of
//! world-space lines, read from where the bodies stand now, so the gizmo
//! follows them in play. Drawn for the entity carrying the joint, which
//! names the bodies it joins.

use fanalor_ecs::{Entity, World};
use fanalor_render::glam::{Quat, Vec3};
use fanalor_scene::format::entity_with_id;
use fanalor_scene::{hierarchy, Joint3D, JointKind3D, Transform3D};

use super::overlays::Segment3D;

mod shapes;

use shapes::{arc, cross, perpendicular};

/// A joint's anchors, link and axis: Godot's joint orange.
pub const JOINT: [u8; 4] = [255, 150, 60, 230];

/// Its limits: the same, fainter.
pub const LIMIT: [u8; 4] = [255, 150, 60, 140];

/// How far the axis, the arcs and the cone reach from the anchor, metres.
pub const REACH: f32 = 0.5;

/// Half the size of an anchor's mark, metres.
pub const MARK: f32 = 0.06;

/// The lines drawn for the 3D joint `entity` carries: empty with none, or
/// with a body it names gone or placed where no number is.
pub fn segments(world: &World, entity: Entity) -> Vec<Segment3D> {
    let out = Vec::new();
    let Some(joint) = world.get::<Joint3D>(entity) else {
        return out;
    };
    let Some(a) = joint.a.map_or(Some(entity), |id| entity_with_id(world, id)) else {
        return out;
    };
    let Some(placed_a) = placed(world, a) else {
        return out;
    };
    // The world stands still where `b` is the world: its anchor is the
    // point, its turn none.
    let placed_b = match joint.b {
        None => Transform3D::default(),
        Some(id) => match entity_with_id(world, id).and_then(|b| placed(world, b)) {
            Some(placed) => placed,
            None => return out,
        },
    };
    between(joint, &placed_a, &placed_b)
}

/// The lines drawn for `joint` holding a body placed at `placed_a` to one
/// at `placed_b` (unscaled): what [`segments`] draws for an entity's
/// joint, and the 3D view for a ragdoll's links before they are spawned
/// (stage 177b). Empty where no number is.
pub fn between(joint: &Joint3D, placed_a: &Transform3D, placed_b: &Transform3D) -> Vec<Segment3D> {
    let mut out = Vec::new();
    let pa = Joint3D::anchor_in_world(placed_a, joint.anchor_a);
    let pb = Joint3D::anchor_in_world(placed_b, joint.anchor_b);
    let (qa, qb) = (placed_a.rotation, placed_b.rotation);
    let reference = joint.reference.normalize();
    if !pa.is_finite() || !pb.is_finite() || !reference.is_finite() {
        return out;
    }
    cross(&mut out, pa, MARK, JOINT);
    cross(&mut out, pb, MARK, JOINT);
    out.push((pa, pb, JOINT));
    // The axis in the world: `b`'s, which the angles and travel are
    // measured along.
    let axis = joint
        .kind
        .axis()
        .and_then(|axis| (qb * axis).try_normalize());
    match (joint.kind, axis) {
        (JointKind3D::Hinge { limit, .. }, Some(axis)) => {
            out.push((pb - axis * REACH, pb + axis * REACH, JOINT));
            // Zero is a perpendicular in `b`'s frame; where `a` stands is
            // the same line carried by `a`, through the reference.
            let zero = perpendicular(axis);
            let now = qa * (reference.inverse() * (qb.inverse() * zero));
            let now = (now - axis * now.dot(axis)).try_normalize().unwrap_or(zero);
            out.push((pb, pb + now * REACH, JOINT));
            if let Some(limit) = limit {
                if limit.lower <= limit.upper {
                    arc(
                        &mut out,
                        pb,
                        axis,
                        zero,
                        REACH,
                        limit.lower,
                        limit.upper,
                        LIMIT,
                    );
                    for angle in [limit.lower, limit.upper] {
                        let ray = Quat::from_axis_angle(axis, angle) * zero;
                        out.push((pb, pb + ray * REACH, LIMIT));
                    }
                }
            }
        }
        (JointKind3D::Ball { cone_limit, .. }, Some(axis)) => {
            out.push((pb, pb + axis * REACH, JOINT));
            if let Some(cone) = cone_limit.filter(|cone| cone.is_finite() && *cone >= 0.0) {
                let cone = cone.min(std::f32::consts::PI);
                // The rim, where a line swung `cone` from the axis
                // reaches `REACH`, and four such lines to it.
                let (u, v) = (perpendicular(axis), axis.cross(perpendicular(axis)));
                let rim = pb + axis * (REACH * cone.cos());
                let radius = REACH * cone.sin();
                arc(
                    &mut out,
                    rim,
                    axis,
                    u,
                    radius,
                    0.0,
                    std::f32::consts::TAU,
                    LIMIT,
                );
                for side in [u, v, -u, -v] {
                    out.push((pb, rim + side * radius, LIMIT));
                }
            }
        }
        (JointKind3D::Prismatic { limit, .. }, Some(axis)) => {
            out.push((pb - axis * REACH, pb + axis * REACH, JOINT));
            if let Some(limit) = limit.filter(|limit| limit.lower <= limit.upper) {
                let (lower, upper) = (pb + axis * limit.lower, pb + axis * limit.upper);
                out.push((lower, upper, LIMIT));
                let across = perpendicular(axis) * MARK * 1.5;
                for end in [lower, upper] {
                    out.push((end - across, end + across, LIMIT));
                }
            }
        }
        (JointKind3D::Distance { min, max, .. }, _) => {
            let toward = (pa - pb).try_normalize().unwrap_or(Vec3::Y);
            let across = perpendicular(toward) * MARK * 1.5;
            for length in [min, max]
                .into_iter()
                .filter(|l| l.is_finite() && *l >= 0.0)
            {
                let at = pb + toward * length;
                out.push((at - across, at + across, LIMIT));
            }
        }
        _ => {}
    }
    out
}

/// Where `entity` stands in the world, unscaled, as the solver places a
/// body; `None` without a `Transform3D`.
fn placed(world: &World, entity: Entity) -> Option<Transform3D> {
    world.get::<Transform3D>(entity)?;
    let placed = Transform3D::from_matrix(hierarchy::world_matrix_3d(world, entity));
    let rotation = placed.rotation.normalize();
    (placed.translation.is_finite() && rotation.is_finite()).then_some(Transform3D {
        translation: placed.translation,
        rotation,
        ..Default::default()
    })
}

#[cfg(test)]
mod tests;
