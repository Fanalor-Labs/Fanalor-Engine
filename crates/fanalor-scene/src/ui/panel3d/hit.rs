//! Where a ray meets a panel: the point on its plane, in its UI's points,
//! and how far along the ray — what a pointer pressing a panel reads
//! (stage 179b).

use fanalor_render::glam::{Affine3A, Vec2};

use super::UiPanel3D;
use crate::camera3d::Ray3D;

/// A ray met with a panel's plane.
///
/// Non-exhaustive: a 0.6.x patch may add a field, so outside this crate it
/// is made by [`UiPanel3D::hit`] and read field by field; a struct literal
/// does not compile (stage 173b,
/// docs/decisions/173b-from-0-6-a-patch-keeps-the-api.md):
///
/// ```compile_fail
/// use fanalor_scene::ui::PanelHit as S;
///
/// fn rebuilt(s: S) -> S {
///     S {
///         distance: s.distance,
///         point: s.point,
///         inside: s.inside,
///         front: s.front,
///     }
/// }
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct PanelHit {
    /// How far along the ray, in metres when its direction is unit length.
    pub distance: f32,
    /// The point met, in the panel's points from its UI's top-left: what
    /// its controls are hit-tested at. Off the panel past its edges.
    pub point: Vec2,
    /// Whether the point is on the panel: within its size.
    pub inside: bool,
    /// Whether the ray came from the face its +Z looks out of — the one a
    /// one-sided panel is drawn on.
    pub front: bool,
}

impl UiPanel3D {
    /// Where `ray` meets this panel's plane, the panel placed at
    /// `placement` (its entity's world matrix, as drawn): ahead of the
    /// ray's origin, on either face, inside the panel or not. `None` for
    /// a ray along the plane or away from it, a panel with no
    /// [`picture`](Self::picture), or a placement that does not turn back
    /// (a scale of zero).
    ///
    /// The quad is `size` metres across before the placement's scale,
    /// centred on its entity and facing its +Z; its UI's top-left is the
    /// quad's top-left seen from the front. Seen from behind, a
    /// double-sided panel shows its picture mirrored, so a point keeps
    /// its place on the picture from either face.
    pub fn hit(&self, placement: Affine3A, ray: Ray3D) -> Option<PanelHit> {
        let picture = self.picture()?;
        if !placement.is_finite() || placement.matrix3.determinant().abs() <= f32::EPSILON {
            return None;
        }
        let local = placement.inverse();
        let origin = local.transform_point3(ray.origin);
        let direction = local.transform_vector3(ray.direction);
        if !origin.is_finite() || !direction.is_finite() || direction.z == 0.0 {
            return None;
        }
        // The same `t` along the ray in either space: the map is affine.
        let distance = -origin.z / direction.z;
        if !distance.is_finite() || distance <= 0.0 {
            return None;
        }
        let on = origin + direction * distance;
        let point = Vec2::new(
            (on.x / self.size.x + 0.5) * picture.points.x,
            (0.5 - on.y / self.size.y) * picture.points.y,
        );
        if !point.is_finite() {
            return None;
        }
        let inside = (0.0..=picture.points.x).contains(&point.x)
            && (0.0..=picture.points.y).contains(&point.y);
        Some(PanelHit {
            distance,
            point,
            inside,
            front: origin.z > 0.0,
        })
    }

    /// Whether a pointer at `hit` is on what this panel draws: inside it,
    /// on its front — or either face when it is double-sided.
    pub fn shows(&self, hit: &PanelHit) -> bool {
        hit.inside && (hit.front || self.double_sided)
    }
}
