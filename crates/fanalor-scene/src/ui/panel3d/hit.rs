//! Where a ray meets a panel: the point on its plane, in its UI's points,
//! and how far along the ray — what a pointer pressing a panel reads
//! (stage 179b).

use fanalor_render::glam::{Affine3A, Vec2, Vec3};
use fanalor_render::render3d::Winding;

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
    /// Whether the ray came from the face a one-sided panel is drawn on:
    /// the one its +Z looks out of — the other when its placement mirrors
    /// it, either when it is scaled flat along z, as the renderer culls
    /// (`Winding::of`).
    pub front: bool,
}

impl UiPanel3D {
    /// Where `ray` meets this panel's plane, the panel placed at
    /// `placement` (its entity's world matrix, as drawn): ahead of the
    /// ray's origin, on either face, inside the panel or not. `None` for
    /// a ray along the plane or away from it, a panel with no
    /// [`picture`](Self::picture), or a placement that flattens the quad
    /// itself (its x or y scaled to nothing). Its z does not matter: a
    /// panel scaled flat along it, or a tiny one, is met where it is drawn.
    ///
    /// The quad is `size` metres across before the placement's scale,
    /// centred on its entity and facing its +Z; its UI's top-left is the
    /// quad's top-left seen from the front. Seen from behind, a
    /// double-sided panel shows its picture mirrored, so a point keeps
    /// its place on the picture from either face.
    pub fn hit(&self, placement: Affine3A, ray: Ray3D) -> Option<PanelHit> {
        let picture = self.picture()?;
        if !placement.is_finite() || !ray.origin.is_finite() || !ray.direction.is_finite() {
            return None;
        }
        // The quad's plane from what draws it: its centre and the world
        // vectors of its local x and y; their cross is the face it shows.
        let centre = Vec3::from(placement.translation);
        let (x, y) = (
            Vec3::from(placement.matrix3.x_axis),
            Vec3::from(placement.matrix3.y_axis),
        );
        let normal = x.cross(y);
        let area = normal.length_squared();
        if area <= 0.0 || !area.is_finite() {
            return None;
        }
        let facing = normal.dot(ray.direction);
        // Along the plane, to within rounding: met nowhere.
        if facing.abs() <= 1e-6 * normal.length() * ray.direction.length() {
            return None;
        }
        let distance = normal.dot(centre - ray.origin) / facing;
        if !distance.is_finite() || distance <= 0.0 {
            return None;
        }
        // Its local x and y: `on − centre = u·x + v·y`, solved by the
        // crosses with the plane's normal, so a sheared placement holds.
        let on = ray.origin + ray.direction * distance - centre;
        let u = on.cross(y).dot(normal) / area;
        let v = x.cross(on).dot(normal) / area;
        let point = Vec2::new(
            (u / self.size.x + 0.5) * picture.points.x,
            (0.5 - v / self.size.y) * picture.points.y,
        );
        if !point.is_finite() {
            return None;
        }
        let inside = (0.0..=picture.points.x).contains(&point.x)
            && (0.0..=picture.points.y).contains(&point.y);
        // The face drawn as its front is the renderer's: mirrored, the
        // other one; flattened along z, both (no face culled).
        let front = match Winding::of(&placement) {
            Winding::CounterClockwise => facing < 0.0,
            Winding::Clockwise => facing > 0.0,
            Winding::Flat => true,
        };
        Some(PanelHit {
            distance,
            point,
            inside,
            front,
        })
    }

    /// Whether a pointer at `hit` is on what this panel draws: inside it,
    /// on its front — or either face when it is double-sided.
    pub fn shows(&self, hit: &PanelHit) -> bool {
        hit.inside && (hit.front || self.double_sided)
    }
}
