//! A decal's box, which way it lays, and its picture's top.

use fanalor_render::glam::{Affine3A, Vec3};
use fanalor_scene::Decal3D;

use super::{cuboid, Segment3D, DECAL};

/// The lines of `decal`'s box placed by `matrix`, an arrow from its middle
/// down its −Y, the way it lays, and a tick at its −Z side: a picture's top.
pub(super) fn reach(out: &mut Vec<Segment3D>, decal: &Decal3D, matrix: Affine3A) {
    let half = decal.size * 0.5;
    if !matrix.is_finite() || !half.is_finite() {
        return;
    }
    let first = out.len();
    cuboid(out, half, DECAL);
    let (across, tip) = (Vec3::X * half * 0.1, Vec3::NEG_Y * half);
    out.push((Vec3::ZERO, tip, DECAL));
    for side in [across, -across] {
        out.push((tip, tip * 0.8 + side, DECAL));
    }
    let top = Vec3::new(0.0, half.y, -half.z);
    for side in [across, -across] {
        out.push((top + side + Vec3::Z * half * 0.1, top, DECAL));
    }
    for (from, to, _) in &mut out[first..] {
        *from = matrix.transform_point3(*from);
        *to = matrix.transform_point3(*to);
    }
}

#[cfg(test)]
mod tests {
    use fanalor_render::glam::Quat;

    use super::*;

    #[test]
    fn the_box_is_the_decal_s_and_its_arrow_points_the_way_it_lays() {
        // Turned to lay along −X, as on a wall, and twice as large.
        let matrix = Affine3A::from_scale_rotation_translation(
            Vec3::splat(2.0),
            Quat::from_rotation_z(-std::f32::consts::FRAC_PI_2),
            Vec3::new(3.0, 1.0, -2.0),
        );
        let decal = Decal3D {
            size: Vec3::new(1.0, 0.5, 3.0),
            ..Decal3D::default()
        };
        // What was there before stays.
        let mut out = vec![(Vec3::ZERO, Vec3::ONE, [0; 4])];
        reach(&mut out, &decal, matrix);
        assert_eq!(out.remove(0), (Vec3::ZERO, Vec3::ONE, [0; 4]));
        assert_eq!(out.len(), 12 + 5);
        let back = matrix.inverse();
        for p in out.iter().flat_map(|l| [l.0, l.1]) {
            let p = back.transform_point3(p);
            assert!((p.abs() - decal.size * 0.5).max_element() < 1.0e-5, "{p}");
        }
        let (from, to, _) = out[12];
        assert!(
            (to - from - Vec3::NEG_X * 0.5).length() < 1.0e-5,
            "{from} {to}"
        );
    }

    #[test]
    fn a_box_of_no_number_draws_none() {
        let decal = Decal3D {
            size: Vec3::new(1.0, f32::NAN, 1.0),
            ..Decal3D::default()
        };
        let mut out = Vec::new();
        reach(&mut out, &decal, Affine3A::IDENTITY);
        assert!(out.is_empty());
    }
}
