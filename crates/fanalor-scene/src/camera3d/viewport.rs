//! A 3D view and the rectangle it is shown in: a world point projected to
//! the rectangle, and the ray under a point of it — what a game asks to put
//! a name tag over a head or to click into the world.
//!
//! Points are the rectangle's own, from its top left, y down: pixels for a
//! picture, points for the HUD — whichever `size` is in.

use fanalor_render::glam::{Affine3A, Vec2, Vec3};
use fanalor_render::render3d::View3D;

use super::Camera3D;

/// A ray: where it starts and which way it goes, unit length.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ray3D {
    /// Where it starts: the eye in perspective, the eye's plane in
    /// orthographic.
    pub origin: Vec3,
    /// Which way it goes, unit length.
    pub direction: Vec3,
}

impl Ray3D {
    /// The point `t` metres along it.
    pub fn at(&self, t: f32) -> Vec3 {
        self.origin + self.direction * t
    }
}

/// Where `point` lands seen through `view` in a rectangle `size` across,
/// from its top left, y down; `None` behind the eye (or on its plane), or
/// not a number. Off the rectangle is still an answer.
pub fn project(view: &View3D, size: Vec2, point: Vec3) -> Option<Vec2> {
    let clip = view.view_projection() * point.extend(1.0);
    if !clip.is_finite() || clip.w <= 1.0e-6 || view.depth(point) <= 0.0 {
        return None;
    }
    let ndc = clip.truncate() / clip.w;
    let at = Vec2::new((ndc.x + 1.0) * 0.5 * size.x, (1.0 - ndc.y) * 0.5 * size.y);
    at.is_finite().then_some(at)
}

/// The ray under the point `at` of a rectangle `size` across showing
/// `view`, from the eye (perspective) or the eye's plane (orthographic),
/// through the view's own matrices rather than by unprojecting two depths:
/// two points a near plane apart lose the direction's precision a few
/// hundred metres out. `None` for a rectangle with no area or a point that
/// is not a number.
pub fn ray(view: &View3D, size: Vec2, at: Vec2) -> Option<Ray3D> {
    if !(size.x > 0.0 && size.y > 0.0 && size.is_finite()) {
        return None;
    }
    let ndc = Vec2::new(at.x / size.x * 2.0 - 1.0, 1.0 - at.y / size.y * 2.0);
    let projection = view.projection;
    let (sx, sy) = (projection.x_axis.x, projection.y_axis.y);
    if sx.abs() <= f32::EPSILON || sy.abs() <= f32::EPSILON || !ndc.is_finite() {
        return None;
    }
    let across = Vec2::new(ndc.x / sx, ndc.y / sy);
    let (origin, direction) = if view.is_orthographic() {
        (across.extend(0.0), Vec3::NEG_Z)
    } else {
        (Vec3::ZERO, across.extend(-1.0))
    };
    let to_world = view.view.inverse();
    let ray = Ray3D {
        origin: to_world.transform_point3(origin),
        direction: to_world.transform_vector3(direction).normalize_or_zero(),
    };
    (ray.origin.is_finite() && ray.direction != Vec3::ZERO && ray.direction.is_finite())
        .then_some(ray)
}

impl Camera3D {
    /// Where the world `point` lands in a viewport `size` across — pixels
    /// or points, from its top left, y down — this camera placed at
    /// `placement` (its world matrix:
    /// [`hierarchy::drawn_matrix_3d`](crate::hierarchy::drawn_matrix_3d)
    /// of its entity). `None` behind the camera. Unity's
    /// `Camera.WorldToScreenPoint`, Godot's `unproject_position`.
    pub fn world_to_viewport(&self, placement: Affine3A, size: Vec2, point: Vec3) -> Option<Vec2> {
        let view = self.projection.view(placement, aspect(size));
        project(&view, size, point)
    }

    /// The ray into the world under `at`, a point of a viewport `size`
    /// across, this camera placed at `placement`: what a click picks along.
    /// Unity's `Camera.ScreenPointToRay`, Godot's `project_ray_origin` and
    /// `project_ray_normal`.
    pub fn viewport_to_ray(&self, placement: Affine3A, size: Vec2, at: Vec2) -> Option<Ray3D> {
        let view = self.projection.view(placement, aspect(size));
        ray(&view, size, at)
    }
}

/// `size`'s width over its height, 1 where it has none.
fn aspect(size: Vec2) -> f32 {
    let aspect = size.x / size.y;
    if aspect.is_finite() && aspect > 0.0 {
        aspect
    } else {
        1.0
    }
}

#[cfg(test)]
mod tests {
    use fanalor_render::glam::Quat;

    use super::*;

    #[test]
    fn a_projected_point_is_where_its_ray_passes() {
        let camera = Camera3D::default();
        let placement = Affine3A::from_rotation_translation(
            Quat::from_rotation_y(0.4) * Quat::from_rotation_x(-0.2),
            Vec3::new(1.0, 2.0, 6.0),
        );
        let size = Vec2::new(640.0, 360.0);
        let point = Vec3::new(0.5, 0.8, -1.0);
        let at = camera
            .world_to_viewport(placement, size, point)
            .expect("in front");
        let ray = camera.viewport_to_ray(placement, size, at).expect("a ray");
        let to = point - ray.origin;
        let off = (to - ray.direction * to.dot(ray.direction)).length();
        assert!(off < 1e-4, "{off}");
        // The camera's own forward lands mid-screen.
        let ahead = placement.transform_point3(Vec3::new(0.0, 0.0, -10.0));
        let middle = camera
            .world_to_viewport(placement, size, ahead)
            .expect("ahead");
        assert!((middle - size * 0.5).length() < 1e-3, "{middle}");
        // Behind it there is no answer.
        let behind = placement.transform_point3(Vec3::new(0.0, 0.0, 3.0));
        assert_eq!(camera.world_to_viewport(placement, size, behind), None);
    }
}
