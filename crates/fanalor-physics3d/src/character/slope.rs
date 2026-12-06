//! Constant speed on slopes: a motion across turned to run along a floor,
//! covering the same ground across as it would on the flat.
//!
//! Without it, the part of a walk that goes into a slope is taken off, so a
//! slope walked up is slower. With it, the velocity kept is the walk across. Godot's
//! `floor_constant_speed` keeps the speed *along* the slope; this keeps it
//! across `up`, as 2D's does, so where a character ends up over the level's
//! plan does not depend on the ground it crossed.

use fanalor_render::glam::Vec3;

use super::slide::across;

/// A floor this close to facing across `up` (`cos` of its normal from
/// `up`) is too steep to stretch a motion along: it would be stretched
/// without bound.
const STEEPEST: f32 = 1e-3;

/// `motion`'s part across `up`, run along the floor of `normal` instead:
/// the same distance across, and up or down the slope as far as that
/// takes it. Nothing across — standing, or falling straight — is nothing.
pub(super) fn along_floor(motion: Vec3, normal: Vec3, up: Vec3) -> Vec3 {
    let flat = across(motion, up);
    if flat.length_squared() <= 0.0 || !flat.is_finite() {
        return Vec3::ZERO;
    }
    let facing = normal.dot(up);
    if facing < STEEPEST {
        return flat;
    }
    // Rise so the motion lies in the floor's plane: (flat + up·h)·n = 0.
    flat - up * (flat.dot(normal) / facing)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_walk_runs_up_and_down_a_slope_as_far_across() {
        // A 30° slope rising towards +x.
        let tilt = 30.0f32.to_radians();
        let normal = Vec3::new(-tilt.sin(), tilt.cos(), 0.0);
        let up_slope = along_floor(Vec3::new(1.0, -0.2, 0.0), normal, Vec3::Y);
        assert!(
            up_slope.distance(Vec3::new(1.0, tilt.tan(), 0.0)) < 1e-5,
            "{up_slope}"
        );
        let down = along_floor(Vec3::new(-1.0, 0.0, 0.0), normal, Vec3::Y);
        assert!(
            down.distance(Vec3::new(-1.0, -tilt.tan(), 0.0)) < 1e-5,
            "{down}"
        );
        // Across the slope, sideways: level.
        let side = along_floor(Vec3::Z, normal, Vec3::Y);
        assert!(side.distance(Vec3::Z) < 1e-6, "{side}");
        assert_eq!(along_floor(Vec3::NEG_Y, normal, Vec3::Y), Vec3::ZERO);
    }
}
