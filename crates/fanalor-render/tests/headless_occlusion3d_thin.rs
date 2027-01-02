//! Ambient occlusion on what is a pixel or two wide, or seen along itself:
//! leaves, a cable, a step's top, a gap and a far floor, where the depth has
//! no two texels to tell a slope by.

mod common;

use std::f32::consts::TAU;

use common::occlusion::*;
use common::surface::WHITE;
use common::*;
use fanalor_render::glam::{Affine3A, Quat, Vec3};
use fanalor_render::render3d::{Instance3D, View3D};

/// Seen along it from a person's height, out to where the radius is no
/// pixel: a texel looks round itself at whole pixels, which are not quite
/// where the plane it looks along is.
#[test]
fn an_open_floor_keeps_its_light_out_to_the_distance() {
    let Some(mut gpu) = gpu() else {
        eprintln!("no adapter: skipping");
        return;
    };
    let stage = stage(&mut gpu);
    let size = (960, 1080);
    let floor = instance(
        Vec3::ZERO,
        Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2),
        3000.0,
        WHITE,
    );
    for (yaw, roll) in [(0.0, 0.0), (0.3, 0.0), (0.7, 0.2)] {
        let eye = Affine3A::from_rotation_translation(
            Quat::from_rotation_y(yaw) * Quat::from_rotation_z(roll),
            Vec3::new(0.0, 1.5, 0.0),
        );
        let fov = 60f32.to_radians();
        let view = View3D::perspective(eye, fov, 960.0 / 1080.0, 0.1, None);
        let of = (&stage.square, &stage.white);
        let (kept, off) = kept_of(&mut gpu, of, (size, view), &[floor]);
        let floor: Vec<f32> = kept
            .iter()
            .zip(&off)
            .filter(|(_, off)| off[1] > 100)
            .map(|(kept, _)| *kept)
            .collect();
        let least = floor.iter().copied().fold(f32::MAX, f32::min);
        let mean = floor.iter().sum::<f32>() / floor.len() as f32;
        println!("yaw {yaw}, roll {roll}: {least:.3} at least, {mean:.4} in the mean");
        assert!(floor.len() > 300_000, "{} pixels of floor", floor.len());
        assert!(least >= 0.98, "yaw {yaw}, roll {roll}: {least}");
    }
}

/// What a depth's last bit does to a flat floor, and a device does by how it
/// rounds, done on purpose: boards a tenth of a millimetre over or under each
/// other, so a neighbour is a hair over the plane of half of them.
#[test]
fn a_floor_uneven_by_a_hair_keeps_its_light() {
    let Some(mut gpu) = gpu() else {
        eprintln!("no adapter: skipping");
        return;
    };
    let stage = stage(&mut gpu);
    let size = (960, 1080);
    let eye = Affine3A::from_translation(Vec3::new(0.0, 1.5, 0.0));
    let fov = 60f32.to_radians();
    let view = View3D::perspective(eye, fov, 960.0 / 1080.0, 0.1, None);
    let flat = Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2);
    let wide = 0.2;
    for hair in [1.0e-5, 1.0e-4, 3.0e-4] {
        let boards: Vec<Instance3D> = (0..800)
            .map(|board| {
                let at = Vec3::new(
                    (board as f32 - 399.5) * wide,
                    [0.0, hair, -hair][board % 3],
                    -61.0,
                );
                scaled(at, flat, Vec3::new(wide * 0.5, 60.0, 1.0), WHITE)
            })
            .collect();
        let of = (&stage.square, &stage.white);
        let (kept, off) = kept_of(&mut gpu, of, (size, view), &boards);
        let shown = kept.iter().zip(&off).filter(|(_, off)| off[1] > 100);
        let (seen, least) = shown.fold((0, f32::MAX), |(seen, least), (kept, _)| {
            (seen + 1, least.min(*kept))
        });
        println!("uneven by {hair}: {least:.3} at least of {seen} pixels");
        assert!(seen > 300_000, "{seen}");
        assert!(least >= 0.98, "{hair}: {least}");
    }
}

/// Leaves and twigs one to three pixels wide with the sky round them, which
/// has no depth to tell a slope by.
#[test]
fn what_is_a_pixel_wide_against_the_sky_keeps_its_light() {
    let Some(mut gpu) = gpu() else {
        eprintln!("no adapter: skipping");
        return;
    };
    let stage = stage(&mut gpu);
    let size = (640, 360);
    let fov = 60f32.to_radians();
    let view = View3D::perspective(Affine3A::IDENTITY, fov, 640.0 / 360.0, 0.1, None);
    // All ten metres off, so none stands over another.
    let pixel = 10.0 * 2.0 * (fov * 0.5).tan() / 360.0;
    let mut leaves = Vec::new();
    for row in 0..12 {
        for column in 0..24 {
            let wide = [1.0, 1.5, 2.0, 3.0][(row + column) % 4] * pixel;
            let long = if row % 3 == 0 { wide * 9.0 } else { wide };
            // Another part of a pixel, and of a texel, each.
            let at = Vec3::new(
                (column as f32 * 25.37 - 290.0) * pixel,
                (row as f32 * 28.61 - 155.0) * pixel,
                -10.0,
            );
            let turned = Quat::from_rotation_z(column as f32 * 0.37);
            leaves.push(scaled(at, turned, Vec3::new(wide, long, 1.0) * 0.5, WHITE));
        }
    }
    let of = (&stage.square, &stage.white);
    let (kept, off) = kept_of(&mut gpu, of, (size, view), &leaves);
    let shown = kept.iter().zip(&off).filter(|(_, off)| off[1] > 100);
    let (mut seen, mut dark, mut least) = (0, 0, f32::MAX);
    for (kept, _) in shown {
        seen += 1;
        dark += u32::from(*kept < 0.98);
        least = least.min(*kept);
    }
    println!("{dark} of {seen} pixels darkened, to {least:.3}");
    assert!(seen > 500, "{seen}");
    assert_eq!(dark, 0, "to {least}");
}

/// A tree's crown: leaves a few pixels long, one behind another and turned
/// every way, held to the same crown drawn four times as large, where each is
/// wide enough to have a slope.
#[test]
fn a_crown_of_leaves_is_no_darker_than_it_is_seen_from_nearer() {
    let Some(mut gpu) = gpu() else {
        eprintln!("no adapter: skipping");
        return;
    };
    let stage = stage(&mut gpu);
    let mut seed = 7u32;
    let mut next = || {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (seed >> 8) as f32 / 16_777_216.0
    };
    let leaves: Vec<Instance3D> = (0..1500)
        .map(|_| {
            let (around, up, out) = (next() * TAU, next() * 2.0 - 1.0, next().powf(0.4) * 2.1);
            let flat = (1.0 - up * up).sqrt();
            let at = Vec3::new(around.cos() * flat, up * 0.7, around.sin() * flat) * out;
            let turned = Quat::from_rotation_y(next() * 6.0)
                * Quat::from_rotation_x(next() * 6.0)
                * Quat::from_rotation_z(next() * 6.0);
            let size = Vec3::new(0.07, 0.008, 0.13);
            scaled(at - Vec3::Z * 9.0, turned, size, WHITE)
        })
        .collect();
    let (wide, high) = (480, 270);
    let fov = 40f32.to_radians();
    let view = View3D::perspective(Affine3A::IDENTITY, fov, 480.0 / 270.0, 0.1, None);
    let of = (&stage.cube, &stage.white);
    let (small, off) = kept_of(&mut gpu, of, ((wide, high), view), &leaves);
    let (large, large_off) = kept_of(&mut gpu, of, ((wide * 4, high * 4), view), &leaves);
    let (mut shown, mut darker, mut black) = (0, 0, 0);
    for y in 1..high - 1 {
        for x in 1..wide - 1 {
            let at = (y * wide + x) as usize;
            if off[at][1] < 100 {
                continue;
            }
            // The darkest of what is within a pixel of it.
            let mut least = 1.0f32;
            for down in y * 4 - 4..y * 4 + 8 {
                for along in x * 4 - 4..x * 4 + 8 {
                    let at = (down * wide * 4 + along) as usize;
                    if large_off[at][1] > 100 {
                        least = least.min(large[at]);
                    }
                }
            }
            shown += 1;
            darker += u32::from(small[at] < least - 0.1);
            black += u32::from(small[at] < 0.3);
        }
    }
    println!("crown: {darker} darker, {black} black of {shown}");
    assert!(shown > 5000, "{shown}");
    // The larger has its own few, where a leaf is a pixel wide in it.
    assert!(darker * 100 <= shown, "{darker} of {shown}");
    assert!(black * 1000 <= shown, "{black} of {shown}");
}

/// A cable a texel of the occlusion wide before the seam: no neighbour of it
/// is on it, and it takes none of theirs.
#[test]
fn a_cable_before_a_corner_does_not_take_its_dark() {
    let Some(mut gpu) = gpu() else {
        eprintln!("no adapter: skipping");
        return;
    };
    let stage = stage(&mut gpu);
    let view = ((SIZE, SIZE), at_the_wall(1.0));
    // Two metres off a pixel is this wide.
    let pixel = 2.0 * 2.0 * 30f32.to_radians().tan() / SIZE as f32;
    for step in 0..8 {
        // Across the seam as it is seen, a quarter of a pixel lower each.
        let at = Vec3::new(0.0, 0.75 - step as f32 * 0.25 * pixel, 2.0);
        let size = Vec3::new(1.0, pixel, 1.0);
        let cable = scaled(at, Quat::IDENTITY, size, [1.0, 0.5, 0.5, 1.0]);
        let instances = [corner().as_slice(), &[cable]].concat();
        let of = (&stage.square, &stage.white);
        let (kept, off) = kept_of(&mut gpu, of, view, &instances);
        let on_it: Vec<f32> = kept
            .iter()
            .zip(&off)
            .filter(|(_, off)| off[0] > off[1] + 20)
            .map(|(kept, _)| *kept)
            .collect();
        let least = on_it.iter().copied().fold(f32::MAX, f32::min);
        println!("{step}: {least:.3} of {} pixels", on_it.len());
        assert!(on_it.len() >= 200, "{step}: {} pixels", on_it.len());
        assert!(least >= 0.97, "{step}: {least}");
    }
}

/// A box's top seen along it, one to four rows of it: the surface goes on to
/// the front's edge, if not as straight as two rows would show.
#[test]
fn a_top_a_few_rows_high_keeps_its_light() {
    let Some(mut gpu) = gpu() else {
        eprintln!("no adapter: skipping");
        return;
    };
    let stage = stage(&mut gpu);
    let view = ((SIZE, SIZE), at_the_wall(1.0));
    for step in 0..12 {
        let top = 1.5 - 0.03 - step as f32 * 0.02;
        let at = Vec3::new(0.1, top - 0.5, 2.0);
        let boxed = scaled(at, Quat::IDENTITY, Vec3::new(1.2, 1.0, 0.25), WHITE);
        let of = (&stage.cube, &stage.white);
        let (kept, off) = kept_of(&mut gpu, of, view, &[boxed]);
        // By itself and off the ground: nothing stands over any of it.
        let shown = kept.iter().zip(&off).filter(|(_, off)| off[1] > 100);
        let least = shown.fold(f32::MAX, |least, (k, _)| least.min(*k));
        println!("top {step}: {least:.3}");
        assert!(least >= 0.97, "{step}: {least}");
    }
}

/// The wall between two boxes against it, seen through a gap of a pixel or
/// three: dark, and not as if nothing were near. (One pixel wide, a gap between
/// two texels is seen by none.)
#[test]
fn a_gap_a_pixel_wide_is_dark() {
    let Some(mut gpu) = gpu() else {
        eprintln!("no adapter: skipping");
        return;
    };
    let stage = stage(&mut gpu);
    let pixel = 4.0 * 2.0 * 30f32.to_radians().tan() / SIZE as f32;
    for (gap, aside) in [(1.0, 0.1), (1.0, 0.6), (2.0, 0.3), (2.0, 1.3), (3.0, 0.2)] {
        let half = gap * 0.5 * pixel;
        let boxes = [-1.0, 1.0].map(|side| {
            let at = Vec3::new(side * (half + 0.25) + aside * pixel, 1.5, 0.15);
            let size = Vec3::new(0.5, 1.0, 0.3);
            scaled(at, Quat::IDENTITY, size, [1.0, 0.5, 0.5, 1.0])
        });
        let view = ((SIZE, SIZE), at_the_wall(1.0));
        let off = room(&mut gpu, &stage, view, ambient(), &boxes, None);
        let dark = room(&mut gpu, &stage, view, ambient(), &boxes, on());
        let kept = kept(&dark, &off);
        let wall = |at: usize| off[at][0].abs_diff(off[at][1]) < 5;
        // The middle of the boxes' height, between them.
        let (mut seen, mut most) = (0, 0.0f32);
        for y in 110..146 {
            for x in 120..136 {
                let at = y * SIZE as usize + x;
                if wall(at) {
                    seen += 1;
                    most = most.max(kept[at]);
                }
            }
        }
        println!("gap {gap}, {aside}: {most:.3} at most of {seen}");
        assert!(seen >= 30, "{gap}, {aside}: {seen}");
        assert!(most <= 0.75, "{gap}, {aside}: {most}");
    }
}
