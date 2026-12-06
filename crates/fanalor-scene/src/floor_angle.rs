//! How steep a floor may be, in either dimension: the limit a character
//! sets, and the slack a measured slope is given against it.

/// How far past a character's `floor_max_angle` a slope may measure and
/// still be a floor, in radians — about 0.57°.
///
/// A slope authored at exactly the limit is measured a few millionths
/// either side of it (`f32` rotations, and a cast's normal), and a test
/// with none turns a 45° ramp under a 45° limit into a wall at random.
/// Godot adds the same 0.01 rad (`FLOOR_ANGLE_THRESHOLD`) to its
/// `floor_max_angle`. Small enough that a slope one degree past the
/// limit is still a wall.
pub const FLOOR_ANGLE_SLACK: f32 = 0.01;

/// The cosine a floor's normal must reach against `up`, for a character
/// whose steepest floor is `max_angle` radians: a normal `n` is a floor
/// when `n.dot(up) >= floor_cos(max_angle)`. The angle with its
/// [`FLOOR_ANGLE_SLACK`], kept within `0..=π`.
pub fn floor_cos(max_angle: f32) -> f32 {
    (max_angle + FLOOR_ANGLE_SLACK)
        .clamp(0.0, std::f32::consts::PI)
        .cos()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::{FRAC_PI_4, PI};

    #[test]
    fn the_limit_is_a_floor_and_a_degree_past_it_is_not() {
        let up = 1.0f32;
        let at = FRAC_PI_4.cos() * up;
        let past = (FRAC_PI_4 + 1f32.to_radians()).cos() * up;
        assert!(at >= floor_cos(FRAC_PI_4));
        assert!(past < floor_cos(FRAC_PI_4));
    }

    #[test]
    fn a_limit_outside_a_half_turn_is_clamped() {
        assert_eq!(floor_cos(-1.0), 1.0);
        assert_eq!(floor_cos(4.0), PI.cos());
    }
}
