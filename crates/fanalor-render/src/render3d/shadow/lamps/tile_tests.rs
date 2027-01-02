use super::*;
use crate::render3d::SpotCone;

fn point() -> PunctualLight {
    PunctualLight {
        position: Vec3::new(3.0, 2.0, -1.0),
        color: [1.0; 3],
        energy: 1.0,
        range: 10.0,
        spot: None,
    }
}

fn spot(degrees: f32, direction: Vec3) -> PunctualLight {
    PunctualLight {
        spot: Some(SpotCone {
            direction,
            inner: 0.0,
            outer: degrees.to_radians(),
        }),
        ..point()
    }
}

/// Where `world` is in `tile`, in texels from its corner.
fn texel(tile: &LampTile3D, side: u32, world: Vec3) -> Option<Vec3> {
    let clip = tile.from_light * (world - tile.position).extend(1.0);
    (clip.w > 0.0).then(|| {
        let at = clip.truncate() / clip.w;
        let side = side as f32;
        Vec3::new((at.x * 0.5 + 0.5) * side, (0.5 - at.y * 0.5) * side, at.z)
    })
}

/// The face `lamps3d.wgsl`'s `lamp3d_face` picks.
fn face(d: Vec3) -> usize {
    let a = d.abs();
    let of = |v: f32, plus: usize| plus + usize::from(v <= 0.0);
    if a.x >= a.y && a.x >= a.z {
        of(d.x, 0)
    } else if a.y >= a.z {
        of(d.y, 2)
    } else {
        of(d.z, 4)
    }
}

#[test]
fn every_way_from_a_point_light_lands_inside_its_face_and_its_margin() {
    let mut lamps = LampShadows3D::new(2048);
    assert!(lamps.cast(0, &point(), &LampShadowSettings3D::default()));
    assert_eq!((lamps.tiles().len(), lamps.tile_side()), (6, 512));
    let mut seen = [0; 6];
    for i in 0..4000 {
        // A spiral over the sphere.
        let y = 1.0 - 2.0 * (i as f32 + 0.5) / 4000.0;
        let turn = i as f32 * 2.399_963;
        let r = (1.0 - y * y).sqrt();
        let d = Vec3::new(r * turn.cos(), y, r * turn.sin());
        let tile = &lamps.tiles()[face(d)];
        seen[face(d)] += 1;
        let at = texel(tile, 512, point().position + d * 4.0).expect("in front");
        // Its taps, half a texel off, read whole texels of its own.
        let range = MARGIN_TEXELS - 0.01..=512.0 - MARGIN_TEXELS + 0.01;
        assert!(range.contains(&at.x) && range.contains(&at.y), "{d}: {at}");
        assert!((0.0..1.0).contains(&at.z), "{d}: {at}");
    }
    assert!(seen.iter().all(|n| *n > 500), "{seen:?}");
}

#[test]
fn a_spots_cone_lands_inside_its_tile_up_to_80_degrees() {
    for degrees in [0.0, 1.0, 20.0, 45.0, 79.0, 85.0, 90.0] {
        for axis in [Vec3::NEG_Y, Vec3::X, Vec3::new(1.0, -2.0, 0.5).normalize()] {
            let light = spot(degrees, axis);
            let mut lamps = LampShadows3D::new(1024);
            assert!(lamps.cast(7, &light, &LampShadowSettings3D::default()));
            let tile = lamps.tiles()[0];
            assert!(tile.view_proj.is_finite());
            let across = axis.any_orthonormal_vector();
            let rim = degrees.to_radians().min(MAX_SPOT_HALF_ANGLE - 1e-3);
            for turn in 0..16 {
                let around =
                    across.cross(axis) * (turn as f32).sin() + across * (turn as f32).cos();
                let d = axis * rim.cos() + around * rim.sin();
                let at = texel(&tile, 256, light.position + d * 5.0).expect("in front");
                let range = MARGIN_TEXELS - 0.1..=256.0 - MARGIN_TEXELS + 0.1;
                assert!(
                    range.contains(&at.x) && range.contains(&at.y),
                    "{degrees}°: {at}"
                );
            }
        }
    }
}

#[test]
fn a_texel_is_as_wide_as_it_says() {
    let mut lamps = LampShadows3D::new(2048);
    assert!(lamps.cast(0, &point(), &LampShadowSettings3D::default()));
    for tile in lamps.tiles() {
        let right = tile.forward.any_orthonormal_vector();
        let at = tile.position + tile.forward * 3.0;
        let a = texel(tile, 512, at).expect("in front");
        let b = texel(tile, 512, at + right * tile.texel * 3.0).expect("in front");
        assert!(((b - a).truncate().length() - 1.0).abs() < 1e-3, "{a} {b}");
    }
}

#[test]
fn sixteen_tiles_hold_two_points_and_four_spots_and_no_more() {
    let mut lamps = LampShadows3D::new(2048);
    let settings = LampShadowSettings3D::default();
    assert!(lamps.cast(0, &point(), &settings));
    assert!(lamps.cast(1, &point(), &settings));
    assert!(!lamps.cast(2, &point(), &settings), "six more do not fit");
    for at in 3..7 {
        assert!(lamps.cast(at, &spot(30.0, Vec3::X), &settings));
    }
    assert!(!lamps.cast(7, &spot(30.0, Vec3::X), &settings));
    assert_eq!(lamps.tiles().len(), LAMP_TILES);
    let of: Vec<_> = lamps.lights().iter().map(|l| lamps.tiles_of(l)).collect();
    assert_eq!(of, [0..6, 6..12, 12..13, 13..14, 14..15, 15..16]);
}

#[test]
fn what_no_shadow_fits_gets_no_tile() {
    let settings = LampShadowSettings3D::default();
    for broken in [
        PunctualLight {
            range: 0.0,
            ..point()
        },
        PunctualLight {
            range: f32::NAN,
            ..point()
        },
        PunctualLight {
            position: Vec3::splat(f32::INFINITY),
            ..point()
        },
        spot(30.0, Vec3::ZERO),
        spot(f32::NAN, Vec3::X),
    ] {
        let mut lamps = LampShadows3D::new(2048);
        assert!(!lamps.cast(0, &broken, &settings), "{broken:?}");
        assert!(lamps.tiles().is_empty() && lamps.lights().is_empty());
    }
    assert!(!LampShadows3D::new(2048).cast(128, &point(), &settings));
    assert!(
        !LampShadows3D::new(32).cast(0, &point(), &settings),
        "eight texels"
    );
}

#[test]
fn a_caster_out_of_range_or_out_of_sight_is_not_the_tiles() {
    let mut lamps = LampShadows3D::new(2048);
    assert!(lamps.cast(0, &point(), &LampShadowSettings3D::default()));
    let cube = |at: Vec3| {
        let at = point().position + at;
        Aabb3::new(at - Vec3::splat(0.25), at + Vec3::splat(0.25))
    };
    let faces = |bounds: Aabb3| -> Vec<usize> {
        let sees = |i: &usize| lamps.tiles()[*i].may_shadow(&bounds);
        (0..6).filter(sees).collect()
    };
    for (i, (look, _)) in FACES.iter().enumerate() {
        assert_eq!(faces(cube(*look * 3.0)), [i]);
        assert_eq!(faces(cube(*look * 11.0)), [], "past its range");
    }
    assert_eq!(faces(cube(Vec3::new(3.0, 3.0, 0.0))), [0, 2], "on an edge");
    assert_eq!(faces(cube(Vec3::ZERO)).len(), 6, "around the light");
}
