//! The grid the 3D view asks the renderer for: on the ground, or — in an
//! orthographic view along X or Z — on the plane the view faces, as
//! Blender's and Godot's side views draw theirs (stage 180; edge-on, the
//! ground is one line there). Its spacing grows with the eye's height as
//! the 2D grid's doubles with the zoom, its fade with the distance it can
//! see.
//!
//! The spacing starts at the snap step (the 2D grid's, "The editor snaps
//! to a grid") and doubles until the eye's height is at most
//! [`LINES_UNDER_EYE`] spacings: from a metre up a 0.5 m grid stays, from a
//! hundred it is 4 m. The renderer thins the minor lines that would crowd
//! under a pixel on its own; the doubling keeps the major ones apart.

use fanalor_render::render3d::{Grid3D, GridPlane3D};

use super::camera::ViewportCamera3D;

/// The most spacings the eye's height may be before the spacing doubles.
pub const LINES_UNDER_EYE: f32 = 25.0;

/// How many spacings the grid reaches before it has faded, at the least.
pub const MIN_CELLS: f32 = 40.0;

/// How many of the eye's heights the grid reaches before it has faded.
pub const HEIGHTS: f32 = 60.0;

/// The furthest the grid reaches, metres.
pub const MAX_EXTENT: f32 = 50_000.0;

/// The lines' colour: a light grey, half covering.
pub const COLOR: [f32; 4] = [0.55, 0.55, 0.55, 0.5];

/// Minor lines a major one spans.
pub const MAJOR_EVERY: u32 = 10;

/// How near an axis an orthographic view must look to be that axis's view
/// — the cosine between its forward and the axis: the axis views' own
/// turns, rounded.
pub const ALONG_AXIS: f32 = 1.0 - 1.0e-4;

/// The plane the grid lies on through `camera`: the one an orthographic
/// view along Z (front, back) or X (right, left) faces; the ground
/// otherwise — in perspective, from above or below, or turned off an axis.
pub fn plane_for(camera: &ViewportCamera3D) -> GridPlane3D {
    if !camera.orthographic {
        return GridPlane3D::Ground;
    }
    let forward = camera.forward();
    if forward.z.abs() >= ALONG_AXIS {
        GridPlane3D::Front
    } else if forward.x.abs() >= ALONG_AXIS {
        GridPlane3D::Side
    } else {
        GridPlane3D::Ground
    }
}

/// The grid for `camera` with the snap `step` (metres; not positive or
/// not a number: 1).
pub fn grid_for(camera: &ViewportCamera3D, step: f32) -> Grid3D {
    let step = if step.is_finite() && step > 0.0 {
        step
    } else {
        1.0
    };
    // An orthographic view is as high as what it shows; a perspective one
    // as its eye.
    let eye = camera.eye();
    let height = if camera.orthographic {
        camera.half_height_at_pivot()
    } else {
        eye.y.abs()
    };
    let height = if height.is_finite() { height } else { 0.0 };
    let mut spacing = step;
    while height / spacing > LINES_UNDER_EYE && spacing < MAX_EXTENT {
        spacing *= 2.0;
    }
    let plane = plane_for(camera);
    let center = plane.on_plane(if camera.orthographic {
        camera.pivot()
    } else {
        eye
    });
    let extent = (height * HEIGHTS)
        .max(spacing * MIN_CELLS)
        .max(camera.distance() * 2.0)
        .min(MAX_EXTENT);
    Grid3D {
        spacing,
        major_every: MAJOR_EVERY,
        plane,
        center,
        extent,
        color: COLOR,
    }
}

#[cfg(test)]
mod tests {
    use fanalor_render::glam::{Vec2, Vec3};

    use super::*;
    use crate::view3d::camera::AxisView;

    fn at_height(height: f32) -> ViewportCamera3D {
        let mut camera = ViewportCamera3D::default();
        camera.look_at(Vec3::new(3.0, height, 4.0), Vec3::ZERO);
        camera
    }

    #[test]
    fn the_spacing_doubles_with_height_from_the_snap_step() {
        let low = grid_for(&at_height(1.0), 0.5);
        assert_eq!(low.spacing, 0.5);
        let high = grid_for(&at_height(100.0), 0.5);
        assert_eq!(high.spacing, 4.0, "100 / 4 is under 25, 100 / 2 is not");
        let higher = grid_for(&at_height(1_000.0), 0.5);
        assert!(higher.spacing > high.spacing);
        assert_eq!((higher.spacing / 0.5).log2().fract(), 0.0, "a doubling");
        for grid in [low, high, higher] {
            assert!(grid.extent >= grid.spacing * MIN_CELLS - 1.0e-3);
        }
        assert!(
            higher.extent > low.extent,
            "it reaches further from higher up"
        );
    }

    #[test]
    fn it_is_centred_under_the_eye_or_on_the_pivot_and_survives_odd_numbers() {
        let camera = at_height(10.0);
        let grid = grid_for(&camera, 1.0);
        assert!(
            grid.center.abs_diff_eq(Vec2::new(3.0, 4.0), 1.0e-4),
            "{}",
            grid.center
        );
        let mut flat = camera;
        flat.orthographic = true;
        assert_eq!(grid_for(&flat, 1.0).center, Vec2::ZERO);
        for step in [0.0, -1.0, f32::NAN, f32::INFINITY] {
            let grid = grid_for(&camera, step);
            assert!(grid.spacing.is_finite() && grid.spacing > 0.0, "{step}");
            assert!(grid.extent.is_finite() && grid.extent <= MAX_EXTENT);
        }
    }

    #[test]
    fn an_orthographic_axis_view_faces_its_grid_and_the_rest_keep_the_ground() {
        let mut camera = at_height(10.0);
        assert_eq!(plane_for(&camera), GridPlane3D::Ground, "perspective");
        camera.orthographic = true;
        assert_eq!(
            plane_for(&camera),
            GridPlane3D::Ground,
            "turned off an axis"
        );
        for (view, plane) in [
            (AxisView::Front, GridPlane3D::Front),
            (AxisView::Back, GridPlane3D::Front),
            (AxisView::Right, GridPlane3D::Side),
            (AxisView::Left, GridPlane3D::Side),
            (AxisView::Top, GridPlane3D::Ground),
            (AxisView::Bottom, GridPlane3D::Ground),
        ] {
            camera.set_axis_view(view);
            assert_eq!(plane_for(&camera), plane, "{view:?}");
            let grid = grid_for(&camera, 1.0);
            assert_eq!(grid.plane, plane);
            assert_eq!(grid.center, plane.on_plane(camera.pivot()), "{view:?}");
        }
        camera.set_axis_view(AxisView::Front);
        camera.orthographic = false;
        assert_eq!(
            plane_for(&camera),
            GridPlane3D::Ground,
            "front, in perspective"
        );
    }
}
