//! An emitter's shape, where its particles are born, and which way they
//! leave.

use fanalor_render::glam::{Affine3A, Vec3};
use fanalor_scene::particles3d::EmitShape3D;
use fanalor_scene::ParticleEmitter3D;

use super::{circle, Segment3D, EMITTER};

/// The direction arrow's length, in the emitter's space.
const ARROW: f32 = 0.5;

/// The lines of `emitter`'s shape placed by `matrix` — its entity's scale
/// and all, as the particles are born — and an arrow along its direction.
pub(super) fn shape(out: &mut Vec<Segment3D>, emitter: &ParticleEmitter3D, matrix: Affine3A) {
    if !matrix.is_finite() {
        return;
    }
    let first = out.len();
    match emitter.shape {
        EmitShape3D::Point => {}
        EmitShape3D::Sphere { radius } => {
            for (u, v) in [(Vec3::X, Vec3::Y), (Vec3::Y, Vec3::Z), (Vec3::Z, Vec3::X)] {
                circle(out, Vec3::ZERO, u * radius, v * radius, EMITTER);
            }
        }
        EmitShape3D::Box { half_extents } => cuboid(out, half_extents),
        EmitShape3D::Cone { radius, height } => {
            let top = Vec3::Y * height;
            level(out, top, radius);
            for rim in [Vec3::X, Vec3::Z, Vec3::NEG_X, Vec3::NEG_Z] {
                out.push((Vec3::ZERO, top + rim * radius, EMITTER));
            }
        }
        EmitShape3D::Ring { inner, outer } => {
            level(out, Vec3::ZERO, outer);
            if inner != 0.0 && inner != outer {
                level(out, Vec3::ZERO, inner);
            }
        }
    }
    let way = emitter.direction.normalize_or_zero();
    if way != Vec3::ZERO {
        let tip = way * ARROW;
        out.push((Vec3::ZERO, tip, EMITTER));
        let side = way.any_orthonormal_vector() * ARROW * 0.1;
        for side in [side, -side] {
            out.push((tip, tip * 0.8 + side, EMITTER));
        }
    }
    for (from, to, _) in &mut out[first..] {
        *from = matrix.transform_point3(*from);
        *to = matrix.transform_point3(*to);
    }
    // A radius that is no number draws nothing.
    let mut at = 0;
    out.retain(|(from, to, _)| {
        at += 1;
        at <= first || (from.is_finite() && to.is_finite())
    });
}

/// A circle of `radius` round `centre`, flat.
fn level(out: &mut Vec<Segment3D>, centre: Vec3, radius: f32) {
    circle(out, centre, Vec3::X * radius, Vec3::Z * radius, EMITTER);
}

/// The twelve edges of a box about the origin.
fn cuboid(out: &mut Vec<Segment3D>, half: Vec3) {
    let corner = |i: usize| {
        let side = |bit: usize| if i >> bit & 1 == 0 { -1.0 } else { 1.0 };
        half * Vec3::new(side(0), side(1), side(2))
    };
    for from in 0..8 {
        for bit in 0..3 {
            let to = from | 1 << bit;
            if to != from {
                out.push((corner(from), corner(to), EMITTER));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use fanalor_render::glam::Quat;

    use super::*;

    fn lines(shape: EmitShape3D, direction: Vec3, matrix: Affine3A) -> Vec<Segment3D> {
        let emitter = ParticleEmitter3D {
            shape,
            direction,
            ..ParticleEmitter3D::default()
        };
        // What was there before stays.
        let mut out = vec![(Vec3::ZERO, Vec3::ONE, [0; 4])];
        super::shape(&mut out, &emitter, matrix);
        assert_eq!(out.remove(0), (Vec3::ZERO, Vec3::ONE, [0; 4]));
        out
    }

    #[test]
    fn each_shape_is_drawn_where_its_particles_are_born() {
        let matrix = Affine3A::from_scale_rotation_translation(
            Vec3::splat(2.0),
            Quat::from_rotation_z(0.7),
            Vec3::new(3.0, 1.0, -2.0),
        );
        for shape in EmitShape3D::ALL {
            let drawn = lines(shape, Vec3::ZERO, matrix);
            assert_eq!(drawn.is_empty(), shape.is_point(), "{shape:?}");
            let (half, middle) = shape.bounds();
            let back = matrix.inverse();
            for p in drawn.iter().flat_map(|l| [l.0, l.1]) {
                let p = back.transform_point3(p) - middle;
                assert!((p.abs() - half).max_element() < 1.0e-4, "{shape:?}: {p}");
            }
        }
        let cube = EmitShape3D::Box {
            half_extents: Vec3::ONE,
        };
        assert_eq!(lines(cube, Vec3::ZERO, matrix).len(), 12);
    }

    #[test]
    fn an_arrow_points_its_direction_and_a_broken_shape_draws_none() {
        let turned = Affine3A::from_rotation_z(-std::f32::consts::FRAC_PI_2);
        let arrow = lines(EmitShape3D::Point, Vec3::Y * 9.0, turned);
        assert!((arrow[0].1 - Vec3::X * ARROW).length() < 1.0e-5);
        let broken = EmitShape3D::Sphere { radius: f32::NAN };
        assert!(lines(broken, Vec3::ZERO, Affine3A::IDENTITY).is_empty());
    }
}
