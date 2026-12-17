//! Where a model's thumbnail, or a side world drawn alone
//! (`app/side_world.rs`), is seen from: all of it, whatever its size.

use fanalor_render::glam::{Affine3A, Mat3, Vec3};
use fanalor_render::render3d::{Aabb3, View3D};

// A change to how a world is framed changes every thumbnail kept on
// disk: bump `VERSION` in `app/draw/thumbnails/key.rs` with it.

/// The vertical field of view a model is framed with.
const FOV_Y_DEGREES: f32 = 30.0;

/// A view of `aspect` (width over height) seeing all of `bounds` from the
/// front, above and to the right; a unit box at the origin when there is
/// nothing to frame.
pub(in crate::app) fn framing(bounds: Option<Aabb3>, aspect: f32) -> View3D {
    let bounds = bounds
        .filter(Aabb3::is_finite)
        .unwrap_or_else(|| Aabb3::new(Vec3::splat(-0.5), Vec3::splat(0.5)));
    let centre = bounds.center();
    let radius = bounds.half_extents().length().max(1e-3);
    let fov = FOV_Y_DEGREES.to_radians();
    let aspect = if aspect.is_finite() && aspect > 0.0 {
        aspect
    } else {
        1.0
    };
    // The narrower of the two angles holds the bounds' sphere.
    let fov_x = 2.0 * ((fov * 0.5).tan() * aspect).atan();
    let distance = radius / (fov.min(fov_x) * 0.5).sin() * 1.05;
    let eye = centre + Vec3::new(1.0, 0.8, 1.6).normalize() * distance;
    // Looking down its −Z at the centre, +Y up: never along Y, as the
    // direction above is fixed off it.
    let forward = (centre - eye).normalize();
    let right = forward.cross(Vec3::Y).normalize();
    let up = right.cross(forward);
    let placement = Affine3A::from_mat3_translation(Mat3::from_cols(right, up, -forward), eye);
    View3D::perspective(
        placement,
        fov,
        aspect,
        (distance - radius * 1.5).max(distance * 0.01),
        Some(distance + radius * 1.5),
    )
}

#[cfg(test)]
mod tests {
    use fanalor_render::glam::Vec3;
    use fanalor_render::render3d::Aabb3;

    use super::framing;

    #[test]
    fn a_model_is_framed_whole_from_any_size_at_any_aspect() {
        for (half, aspect) in [0.01f32, 1.0, 250.0]
            .into_iter()
            .flat_map(|half| [0.5f32, 1.0, 2.0].map(|aspect| (half, aspect)))
        {
            let centre = Vec3::new(3.0, -half, 2.0);
            let bounds = Aabb3::new(centre - half, centre + half);
            let view = framing(Some(bounds), aspect);
            let clip = view.projection * view.view;
            for corner in 0..8u32 {
                let pick = |bit: u32, lo: f32, hi: f32| if corner & bit == 0 { lo } else { hi };
                let p = Vec3::new(
                    pick(1, bounds.min.x, bounds.max.x),
                    pick(2, bounds.min.y, bounds.max.y),
                    pick(4, bounds.min.z, bounds.max.z),
                );
                let c = clip * p.extend(1.0);
                let ndc = c.truncate() / c.w;
                assert!(ndc.x.abs() <= 1.0 && ndc.y.abs() <= 1.0, "{half}: {ndc:?}");
                assert!((0.0..=1.0).contains(&ndc.z), "{half}: depth {}", ndc.z);
            }
        }
    }
}
