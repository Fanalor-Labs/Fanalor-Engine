use super::*;
use fanalor_render::glam::Quat;

/// The angle between two rotations, in radians, either sign of either.
fn apart(a: Quat, b: Quat) -> f32 {
    2.0 * (a * b.conjugate()).xyz().length().min(1.0).asin()
}

/// The bound the stage's acceptance names.
const BOUND: f32 = 1.5e-4;

/// A deterministic stream of floats in [−1, 1).
struct Noise(u64);

impl Noise {
    fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 40) as f32 / (1u64 << 23) as f32 - 1.0
    }

    fn quat(&mut self) -> Quat {
        loop {
            let q = Quat::from_xyzw(self.next(), self.next(), self.next(), self.next());
            if q.length_squared() > 1e-3 && q.length_squared() <= 1.0 {
                return q.normalize();
            }
        }
    }
}

fn round_trip(q: Quat) -> Quat {
    SmallestThree::encode(q).decode()
}

#[test]
fn the_worst_rotation_a_sweep_finds_is_within_the_bound() {
    let mut worst = (0.0f32, Quat::IDENTITY);
    let mut keep = |q: Quat| {
        let error = apart(q, round_trip(q));
        if error > worst.0 {
            worst = (error, q);
        }
    };
    // A million uniform rotations.
    let mut noise = Noise(0x2545_f491_4f6c_dd1d);
    for _ in 0..1_000_000 {
        keep(noise.quat());
    }
    // And a grid of every axis and angle, where a level's rounding lines up.
    for i in 0..64 {
        for j in 0..64 {
            let (theta, phi) = (i as f32 / 64.0 * std::f32::consts::TAU, j as f32 / 64.0);
            let axis = Vec3::new(
                (1.0 - phi * phi).sqrt() * theta.cos(),
                (1.0 - phi * phi).sqrt() * theta.sin(),
                phi,
            );
            for k in 0..64 {
                keep(Quat::from_axis_angle(
                    axis,
                    k as f32 / 64.0 * std::f32::consts::TAU,
                ));
            }
        }
    }
    // And where the error peaks, which neither finds: all four components
    // near ½, the three kept each half a level off the same way, so the
    // largest, rebuilt from them, is off by three times as much (found at
    // stage 156's review; see `rotation.rs` for the bound).
    keep(Quat::from_xyzw(
        0.49995548, 0.49995548, 0.49969652, 0.50039226,
    ));
    log::info!(
        "worst smallest-three error {} rad at {:?}",
        worst.0,
        worst.1
    );
    assert!(worst.0 < BOUND, "{} rad at {:?}", worst.0, worst.1);
    assert!(
        worst.0 > 1.49e-4,
        "the sweep reaches the worst case, √12 levels: {} rad at {:?}",
        worst.0,
        worst.1
    );
}

#[test]
fn near_equal_quaternions_and_ties_round_trip_within_the_bound() {
    // Two components equal in size: the largest is a tie, and a hair
    // either side changes which is dropped.
    let half = std::f32::consts::FRAC_1_SQRT_2;
    let mut noise = Noise(7);
    for _ in 0..20_000 {
        let hair = noise.next() * 1e-6;
        for (a, b) in [(0, 3), (1, 2), (0, 1), (2, 3)] {
            let mut q = [0.0; 4];
            q[a] = half + hair;
            q[b] = -half;
            let q = Quat::from_array(q).normalize();
            assert!(apart(q, round_trip(q)) < BOUND, "{q:?}");
        }
        // All four nearly equal: a turn of 120° about a diagonal.
        let q = Quat::from_xyzw(0.5 + hair, 0.5, -0.5, 0.5).normalize();
        assert!(apart(q, round_trip(q)) < BOUND, "{q:?}");
    }
    // Two quaternions a hair apart decode a hair apart.
    let a = Quat::from_rotation_y(1.0);
    let b = Quat::from_rotation_y(1.0 + 2e-4);
    let between = apart(round_trip(a), round_trip(b));
    assert!((between - 2e-4).abs() < BOUND, "{between}");
}

#[test]
fn q_and_minus_q_encode_alike_and_one_rotation_is_one_byte_string() {
    let mut noise = Noise(99);
    for _ in 0..100_000 {
        let q = noise.quat();
        assert_eq!(SmallestThree::encode(q), SmallestThree::encode(-q), "{q:?}");
        // One not unit length is normalised first: the same rotation.
        assert!(apart(round_trip(q * 3.0), q) < BOUND);
    }
    // The tie, both signs: the lower index is dropped either way.
    let half = std::f32::consts::FRAC_1_SQRT_2;
    let tie = Quat::from_xyzw(-half, 0.0, 0.0, half);
    assert_eq!(SmallestThree::encode(tie), SmallestThree::encode(-tie));
    // Zero and minus zero are one level.
    assert_eq!(
        SmallestThree::encode(Quat::from_xyzw(0.0, 0.0, 0.0, 1.0)),
        SmallestThree::encode(Quat::from_xyzw(-0.0, 0.0, -0.0, 1.0))
    );
}

#[test]
fn the_identity_and_a_turn_about_one_axis_keep_their_zeros() {
    assert_eq!(round_trip(Quat::IDENTITY), Quat::IDENTITY);
    assert_eq!(
        SmallestThree::encode(Quat::IDENTITY),
        SmallestThree::IDENTITY
    );
    let turned = round_trip(Quat::from_rotation_y(0.7));
    assert_eq!((turned.x, turned.z), (0.0, 0.0));
    // Not a rotation: sent as none.
    for bad in [
        Quat::from_xyzw(0.0, 0.0, 0.0, 0.0),
        Quat::from_xyzw(f32::NAN, 0.0, 0.0, 1.0),
    ] {
        assert_eq!(round_trip(bad), Quat::IDENTITY);
    }
}

#[test]
fn a_transform_is_23_bytes_uniformly_scaled_and_31_not() {
    let t = Transform3D::from_translation(Vec3::new(1.5, -2.0, 300.25))
        .with_rotation(Quat::from_rotation_y(0.3) * Quat::from_rotation_x(-1.1))
        .with_scale(Vec3::splat(2.0));
    let plain = postcard::to_allocvec(&t).expect("encodes");
    let wire = postcard::to_allocvec(&Transform3DWire::from(&t)).expect("encodes");
    assert_eq!(plain.len(), 40);
    assert_eq!(wire.len(), 23);
    let back = Transform3D::from(postcard::from_bytes::<Transform3DWire>(&wire).expect("reads"));
    assert_eq!(back.translation, t.translation, "exact");
    assert_eq!(back.scale, t.scale, "exact");
    assert!(apart(back.rotation, t.rotation) < BOUND);

    let squashed = t.with_scale(Vec3::new(1.0, 0.5, 1.0));
    let wire = postcard::to_allocvec(&Transform3DWire::from(&squashed)).expect("encodes");
    assert_eq!(wire.len(), 31);
    let back = Transform3D::from(postcard::from_bytes::<Transform3DWire>(&wire).expect("reads"));
    assert_eq!(back.scale, squashed.scale);
}

#[test]
fn junk_reads_as_an_error_or_a_usable_transform_never_a_panic() {
    // The spare bit, and a component past its last level, are refused.
    assert!(SmallestThree::try_from([0x80, 0, 0, 0, 0, 0]).is_err());
    assert!(SmallestThree::try_from([0x1f, 0xff, 0xc0, 0, 0, 0]).is_err());
    let mut noise = Noise(3);
    for len in 0..2000 {
        let bytes: Vec<u8> = (0..len % 40)
            .map(|_| (noise.next() * 128.0 + 128.0) as u8)
            .collect();
        if let Ok(wire) = postcard::from_bytes::<Transform3DWire>(&bytes) {
            let t = Transform3D::from(wire);
            assert!(t.translation.is_finite() && t.scale.is_finite());
            assert!((t.rotation.length() - 1.0).abs() < 1e-5, "{:?}", t.rotation);
        }
    }
    // Not finite on the wire: repaired on the way in, as a file's is.
    let broken = Transform3DWire {
        translation: [f32::NAN, 0.0, 0.0],
        rotation: SmallestThree::IDENTITY,
        scale: WireScale::Uniform(f32::INFINITY),
    };
    assert_eq!(Transform3D::from(broken), Transform3D::default());
}
