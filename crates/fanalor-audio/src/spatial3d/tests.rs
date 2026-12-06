use super::*;
use crate::PlayParams;

/// The two channel gains a full-volume source at `local` is mixed at.
fn gains(local: [f32; 3], range: f32) -> (f32, f32) {
    PlayParams {
        volume: attenuation(local, range),
        pan: pan(local, range),
        ..PlayParams::default()
    }
    .gains()
}

#[test]
fn a_source_at_the_listener_is_at_full_volume_and_centred() {
    assert_eq!(attenuation([0.0; 3], 10.0), 1.0);
    assert_eq!(pan([0.0; 3], 10.0), 0.0);
}

#[test]
fn a_source_at_its_range_is_silent_in_every_direction() {
    // Exactly zero at the range and past it, whichever way it lies.
    for local in [
        [10.0, 0.0, 0.0],
        [0.0, -10.0, 0.0],
        [0.0, 0.0, 10.0],
        [6.0, 0.0, -8.0],
        [40.0, 40.0, 40.0],
    ] {
        assert_eq!(attenuation(local, 10.0), 0.0, "at {local:?}");
    }
}

#[test]
fn the_curve_is_2d_s_over_the_3d_distance() {
    // 2 + 3 + 6 squared is 7 squared: 7 m out of 10, the 2D curve's 0.09.
    let local = [2.0, -3.0, 6.0];
    let expected = spatial::attenuation(7.0, 10.0);
    assert!((attenuation(local, 10.0) - expected).abs() < 1e-6);
    assert!((expected - 0.09).abs() < 1e-6);
    // Half way out is a quarter, along any axis.
    assert!((attenuation([0.0, 0.0, -5.0], 10.0) - 0.25).abs() < 1e-6);
}

#[test]
fn right_is_plus_x_and_pans_hard_right() {
    assert_eq!(pan([3.0, 0.0, 0.0], 10.0), 1.0);
    assert_eq!(pan([-3.0, 0.0, 0.0], 10.0), -1.0);
    let (left, right) = gains([3.0, 0.0, 0.0], 10.0);
    assert!(left.abs() < 1e-6 && right > 0.0);
}

#[test]
fn ahead_behind_above_and_below_are_centred() {
    for local in [
        [0.0, 0.0, -4.0],
        [0.0, 0.0, 4.0],
        [0.0, 4.0, 0.0],
        [0.0, -4.0, 0.0],
    ] {
        assert_eq!(pan(local, 10.0), 0.0, "at {local:?}");
        let (left, right) = gains(local, 10.0);
        assert!((left - right).abs() < 1e-6, "equal power at {local:?}");
    }
}

#[test]
fn the_pan_is_the_sine_of_the_angle_off_the_median_plane() {
    // 30° to the right of straight ahead: half way, whatever the distance.
    let (s, c) = 30.0_f32.to_radians().sin_cos();
    for distance in [0.5, 2.0, 9.0] {
        let local = [s * distance, 0.0, -c * distance];
        assert!((pan(local, 10.0) - 0.5).abs() < 1e-6);
    }
}

#[test]
fn behind_is_panned_by_its_side_not_flipped() {
    // Behind and to the right (+Z is behind) pans right, exactly as far as
    // its mirror in front; behind and to the left pans left.
    let behind_right = pan([3.0, 0.0, 4.0], 10.0);
    let ahead_right = pan([3.0, 0.0, -4.0], 10.0);
    assert!((behind_right - 0.6).abs() < 1e-6, "got {behind_right}");
    assert_eq!(behind_right, ahead_right);
    assert!((pan([-3.0, 0.0, 4.0], 10.0) + 0.6).abs() < 1e-6);
    // Swept round the back from the right ear to the left one, the pan
    // falls monotonically through the centre and never jumps sides.
    let mut previous = f32::INFINITY;
    for step in 0..=36 {
        let angle = (step as f32 * 5.0).to_radians(); // 0° right, 90° behind
        let local = [angle.cos() * 5.0, 0.0, angle.sin() * 5.0];
        let now = pan(local, 10.0);
        assert!(now <= previous + 1e-6, "rose at {step}");
        assert!((now - angle.cos()).abs() < 1e-5, "at {step}");
        previous = now;
    }
}

#[test]
fn a_nan_or_infinite_offset_is_silent_and_centred() {
    for local in [
        [f32::NAN, 0.0, 0.0],
        [0.0, f32::NAN, 0.0],
        [1.0, 2.0, f32::NAN],
        [f32::INFINITY, 0.0, 0.0],
        [0.0, 0.0, f32::NEG_INFINITY],
    ] {
        assert_eq!(attenuation(local, 10.0), 0.0, "at {local:?}");
        assert_eq!(pan(local, 10.0), 0.0, "at {local:?}");
        assert_eq!(gains(local, 10.0), (0.0, 0.0));
    }
}

#[test]
fn a_range_of_zero_is_not_positional() {
    // Music and UI on a 3D entity: full volume, centred, anywhere.
    for range in [0.0, -1.0, f32::NAN] {
        assert_eq!(attenuation([500.0, 3.0, -2.0], range), 1.0);
        assert_eq!(pan([500.0, 3.0, -2.0], range), 0.0);
    }
}

#[test]
fn tiny_and_huge_offsets_keep_their_direction() {
    // Neither underflows to "on the listener" nor overflows to "nowhere".
    assert_eq!(pan([1e-30, 0.0, 0.0], 10.0), 1.0);
    assert!((pan([3e-30, 0.0, 4e-30], 10.0) - 0.6).abs() < 1e-6);
    assert!((pan([3e30, 0.0, -4e30], 1e31) - 0.6).abs() < 1e-6);
    assert!((attenuation([3e30, 0.0, -4e30], 1e31) - 0.25).abs() < 1e-5);
}
