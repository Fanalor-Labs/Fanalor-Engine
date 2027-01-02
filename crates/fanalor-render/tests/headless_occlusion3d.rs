//! Ambient occlusion on a headless device: a corner darker than the open
//! wall, by the ambient alone, no halo on what is far behind, every view
//! with its own, and nothing at all made while it is off.

mod common;

use common::occlusion::*;
use common::surface::WHITE;
use common::*;
use fanalor_render::glam::{Affine3A, Quat, Vec3};
use fanalor_render::render3d::{
    AmbientOcclusion3D, DecalInstance3D, DecalSets3D, DecalShows3D, Decals3D, DirectionalLight,
    Instance3D, LightList3D, Lighting3D, Mesh3D, ParticleDraws3D, PunctualLight, StandardSurface,
    SurfaceMaterial3D, SurfaceTextures, View3D,
};

const SIZE: u32 = 256;

fn on() -> Option<AmbientOcclusion3D> {
    Some(AmbientOcclusion3D::default())
}

struct Stage {
    square: Mesh3D,
    cube: Mesh3D,
    white: SurfaceMaterial3D,
}

fn stage(gpu: &mut Gpu) -> Stage {
    let mesh = |data| Mesh3D::new(&gpu.device, &gpu.queue, "mesh", &data).expect("a mesh");
    Stage {
        square: mesh(square(1.0)),
        cube: mesh(cube()),
        white: shadows::white(&mut gpu.renderer),
    }
}

/// The corner, and what of `boxes` stands in it, lit by `lighting`.
fn room(
    gpu: &mut Gpu,
    stage: &Stage,
    (size, view): ((u32, u32), View3D),
    lighting: Lighting3D,
    boxes: &[Instance3D],
    look: Option<AmbientOcclusion3D>,
) -> Vec<[u8; 4]> {
    let mut instances = [&corner(), boxes].concat();
    if !lighting.punctual.is_empty() {
        for instance in &mut instances {
            instance.set_lights(&LightList3D::new(1, &[0]));
        }
    }
    let count = instances.len() as u32;
    let draws = [
        of(&stage.square, &stage.white, 0..2),
        of(&stage.cube, &stage.white, 2..count),
    ];
    let drawn = if boxes.is_empty() { 1 } else { 2 };
    let shot = Shot {
        size,
        view,
        lighting,
        instances: &instances,
        draws: &draws[..drawn],
        particles: ParticleDraws3D::NONE,
        skins: &[],
        decals: Decals3D::NONE,
    };
    gpu.occluded(&shot, look)
}

/// How much of `off`'s light is left in `on`, pixel by pixel.
fn kept(on: &[[u8; 4]], off: &[[u8; 4]]) -> Vec<f32> {
    let lights = on.iter().zip(off);
    lights
        .map(|(on, off)| light(*on) / light(*off).max(1.0e-3))
        .collect()
}

/// The least and the most of column `x`'s rows `rows`.
fn of_column(kept: &[f32], width: u32, x: u32, rows: std::ops::Range<u32>) -> (f32, f32) {
    let column = rows.map(|y| kept[(y * width + x) as usize]);
    column.fold((f32::MAX, f32::MIN), |(l, m), k| (l.min(k), m.max(k)))
}

/// The corner's seam a fifth darker at least, the wall a metre from it
/// within a fiftieth of what it was, in every column: `view` shows the seam
/// below its middle and the open wall over it.
fn darkens_the_seam_alone(
    gpu: &mut Gpu,
    stage: &Stage,
    (size, view): ((u32, u32), View3D),
    what: &str,
) {
    let off = room(gpu, stage, (size, view), ambient(), &[], None);
    let on = room(gpu, stage, (size, view), ambient(), &[], on());
    let kept = kept(&on, &off);
    let (width, height) = size;
    for x in [0, width / 4, width / 2, width - 1] {
        let (seam, _) = of_column(&kept, width, x, height / 2..height);
        let open = of_column(&kept, width, x, 0..height / 3);
        println!("{what}, column {x}: seam {seam:.3}, open {open:.3?}");
        assert!(seam <= 0.8, "{what}, column {x}: the seam keeps {seam}");
        assert!(
            open.0 >= 0.98 && open.1 <= 1.02,
            "{what}, column {x}: {open:?}"
        );
    }
}

#[test]
fn a_corner_in_ambient_light_is_darker_than_the_open_wall() {
    let Some(mut gpu) = gpu() else {
        eprintln!("no adapter: skipping");
        return;
    };
    for samples in [1, 4] {
        gpu.renderer.set_msaa(samples);
        let stage = stage(&mut gpu);
        let view = ((SIZE, SIZE), at_the_wall(1.0));
        darkens_the_seam_alone(&mut gpu, &stage, view, &format!("{samples} samples"));
    }
}

#[test]
fn an_orthographic_camera_darkens_the_same_corner() {
    let Some(mut gpu) = gpu() else {
        eprintln!("no adapter: skipping");
        return;
    };
    let stage = stage(&mut gpu);
    // Down at 30° from 6 metres off, 2 metres to each side.
    let eye = Affine3A::from_rotation_translation(
        Quat::from_rotation_x(-30f32.to_radians()),
        Vec3::new(0.0, 4.0, 5.5),
    );
    let view = View3D::orthographic(eye, 2.0, 1.0, 0.0, 30.0);
    darkens_the_seam_alone(&mut gpu, &stage, ((SIZE, SIZE), view), "orthographic");
}

#[test]
fn the_sun_the_lamps_and_what_glows_are_not_darkened() {
    let Some(mut gpu) = gpu() else {
        eprintln!("no adapter: skipping");
        return;
    };
    let mut stage = stage(&mut gpu);
    let view = ((SIZE, SIZE), at_the_wall(1.0));
    let mut lighting = Lighting3D::sun(
        DirectionalLight {
            direction: Vec3::new(-0.3, -1.0, -0.8).normalize(),
            color: [1.0; 3],
            energy: 1.0,
        },
        [0.0; 3],
    );
    lighting.punctual.push(PunctualLight {
        position: Vec3::new(1.0, 1.0, 1.0),
        color: [1.0; 3],
        energy: 1.0,
        range: 8.0,
        spot: None,
    });
    let boxes = [instance(
        Vec3::new(0.0, 0.5, 0.6),
        Quat::IDENTITY,
        1.0,
        WHITE,
    )];
    let off = room(&mut gpu, &stage, view, lighting.clone(), &boxes, None);
    let dark = room(&mut gpu, &stage, view, lighting.clone(), &boxes, on());
    assert!(off.iter().any(|p| p[1] > 60), "something is lit");
    assert_eq!(apart(&off, &dark), 0, "lit by the sun and a lamp");
    stage.white = gpu.renderer.surface_material(
        &StandardSurface {
            emissive: [0.4; 3],
            ..StandardSurface::DEFAULT
        },
        &SurfaceTextures::NONE,
    );
    let off = room(&mut gpu, &stage, view, Lighting3D::DARK, &boxes, None);
    let dark = room(&mut gpu, &stage, view, Lighting3D::DARK, &boxes, on());
    assert_eq!(apart(&off, &dark), 0, "lit by itself");
}

#[test]
fn a_box_off_the_floor_has_no_halo_on_the_wall_far_behind() {
    let Some(mut gpu) = gpu() else {
        eprintln!("no adapter: skipping");
        return;
    };
    let stage = stage(&mut gpu);
    let view = ((SIZE, SIZE), at_the_wall(1.0));
    // Half a metre of box 2 metres from the wall and 1.25 off the floor.
    let boxes = [instance(
        Vec3::new(0.0, 1.5, 2.0),
        Quat::IDENTITY,
        0.5,
        WHITE,
    )];
    let off = room(&mut gpu, &stage, view, ambient(), &boxes, None);
    let dark = room(&mut gpu, &stage, view, ambient(), &boxes, on());
    // Above the seam there is the box and the wall, and nothing near either.
    let least = kept(&dark, &off)[..(SIZE * SIZE * 2 / 3) as usize]
        .iter()
        .fold(f32::MAX, |least, k| least.min(*k));
    println!("the least kept round the box: {least:.3}");
    assert!(least >= 0.98, "{least}");
}

/// `instances` of `mesh` in the ambient, with the occlusion over without.
fn kept_of(
    gpu: &mut Gpu,
    (mesh, material): (&Mesh3D, &SurfaceMaterial3D),
    (size, view): ((u32, u32), View3D),
    instances: &[Instance3D],
) -> (Vec<f32>, Vec<[u8; 4]>) {
    let shot = Shot {
        size,
        view,
        lighting: ambient(),
        instances,
        draws: &[of(mesh, material, 0..instances.len() as u32)],
        particles: ParticleDraws3D::NONE,
        skins: &[],
        decals: Decals3D::NONE,
    };
    let off = gpu.occluded(&shot, None);
    let dark = gpu.occluded(&shot, on());
    (kept(&dark, &off), off)
}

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

#[test]
fn off_draws_no_pass_keeps_no_texture_and_changes_nothing() {
    let Some(mut gpu) = gpu() else {
        eprintln!("no adapter: skipping");
        return;
    };
    gpu.renderer.set_msaa(4);
    let stage = stage(&mut gpu);
    let view = ((SIZE, SIZE), at_the_wall(1.0));
    let drawn = |gpu: &Gpu| {
        let renderer = &gpu.renderer;
        (
            renderer.occlusions_drawn_3d(),
            renderer.kept_occlusions_3d(),
        )
    };
    let never = room(&mut gpu, &stage, view, ambient(), &[], None);
    assert_eq!(drawn(&gpu), (0, 0));
    let with = room(&mut gpu, &stage, view, ambient(), &[], on());
    assert_eq!(drawn(&gpu), (1, 1));
    assert!(apart(&never, &with) > 10);
    // Another look, at once.
    let strong = Some(AmbientOcclusion3D::new(1.0, 2.0));
    let stronger = room(&mut gpu, &stage, view, ambient(), &[], strong);
    let sum = |p: &[[u8; 4]]| p.iter().map(|p| light(*p)).sum::<f32>();
    assert!(sum(&stronger) < sum(&with) && sum(&with) < sum(&never));
    // None of it, for the depth alone: a pass, and the same picture.
    let depth = Some(AmbientOcclusion3D::new(0.5, 0.0));
    assert_eq!(room(&mut gpu, &stage, view, ambient(), &[], depth), never);
    assert_eq!(drawn(&gpu), (3, 1));
    // And off again: to the bit, and nothing kept.
    assert_eq!(room(&mut gpu, &stage, view, ambient(), &[], None), never);
    assert_eq!(drawn(&gpu), (3, 0));
    // And on again: what it was.
    assert_eq!(room(&mut gpu, &stage, view, ambient(), &[], on()), with);
}

#[test]
fn cameras_of_two_sizes_each_have_their_own() {
    let Some(mut gpu) = gpu() else {
        eprintln!("no adapter: skipping");
        return;
    };
    let wide = ((301, 97), at_the_wall(301.0 / 97.0));
    let tall = ((64, 255), at_the_wall(64.0 / 255.0));
    let flat = (
        (128, 128),
        View3D::orthographic(
            Affine3A::from_translation(Vec3::new(0.0, 1.0, 5.0)),
            1.5,
            1.0,
            0.0,
            20.0,
        ),
    );
    let boxes = [instance(
        Vec3::new(0.2, 0.4, 0.4),
        Quat::IDENTITY,
        0.8,
        WHITE,
    )];
    let alone = [wide, tall, flat].map(|view| {
        let mut gpu = common::gpu().expect("one was made above");
        let stage = stage(&mut gpu);
        room(&mut gpu, &stage, view, ambient(), &boxes, on())
    });
    let stage = stage(&mut gpu);
    for frame in 0..3 {
        gpu.renderer.begin_frame();
        for (view, alone) in [wide, tall, flat].into_iter().zip(&alone) {
            let together = room(&mut gpu, &stage, view, ambient(), &boxes, on());
            assert_eq!(apart(&together, alone), 0, "frame {frame}, {:?}", view.0);
        }
        assert_eq!(gpu.renderer.kept_occlusions_3d(), 3);
    }
    // A view no longer drawn lets its textures go with its targets.
    for _ in 0..3 {
        gpu.renderer.begin_frame();
        room(&mut gpu, &stage, wide, ambient(), &boxes, on());
    }
    assert_eq!(gpu.renderer.kept_occlusions_3d(), 1);
}

#[test]
fn a_surface_s_own_occlusion_and_what_stands_round_it_multiply() {
    let Some(mut gpu) = gpu() else {
        eprintln!("no adapter: skipping");
        return;
    };
    let mut stage = stage(&mut gpu);
    let view = ((SIZE, SIZE), at_the_wall(1.0));
    let plain = room(&mut gpu, &stage, view, ambient(), &[], None);
    let round = room(&mut gpu, &stage, view, ambient(), &[], on());
    let map = surface::strip(&gpu, &[[128, 255, 255, 255]]);
    stage.white = gpu.renderer.surface_material(
        &StandardSurface::DEFAULT,
        &SurfaceTextures {
            occlusion: Some(&map),
            ..SurfaceTextures::NONE
        },
    );
    let own = room(&mut gpu, &stage, view, ambient(), &[], None);
    let both = room(&mut gpu, &stage, view, ambient(), &[], on());
    for at in 0..plain.len() {
        let [plain, round, own, both] = [&plain, &round, &own, &both].map(|p| light(p[at]));
        // A level of each byte's rounding either way.
        assert!((both * plain - own * round).abs() < 0.01, "{at}");
    }
}

/// A decal is paint: what lies on a seam darkens with it, and what it gives
/// off does not.
#[test]
fn a_decal_in_a_corner_darkens_as_the_corner_does_and_its_glow_does_not() {
    let Some(mut gpu) = gpu() else {
        eprintln!("no adapter: skipping");
        return;
    };
    let stage = stage(&mut gpu);
    let mut instances = corner();
    let mut sets = DecalSets3D::default();
    for instance in &mut instances {
        instance.set_decals(sets.number_of(1).expect("room"));
    }
    let draws = [of(&stage.square, &stage.white, 0..2)];
    // A metre of it along the seam, up the wall and out over the floor.
    let size = Vec3::new(1.0, 1.0, 1.0);
    let mut laid = |lighting: Lighting3D, emission, look| {
        let at = Affine3A::from_rotation_translation(
            Quat::from_rotation_x(std::f32::consts::FRAC_PI_4),
            Vec3::ZERO,
        );
        let mut paint = DecalInstance3D::new(at, size, DecalShows3D::Disc).expect("a box");
        (paint.color, paint.emission) = ([0.5, 0.5, 0.5], emission);
        let shot = Shot {
            size: (SIZE, SIZE),
            view: at_the_wall(1.0),
            lighting,
            instances: &instances,
            draws: &draws,
            particles: ParticleDraws3D::NONE,
            skins: &[],
            decals: Decals3D {
                decals: &[paint],
                pictures: &[],
                sets: sets.masks(),
            },
        };
        gpu.occluded(&shot, look)
    };
    let (off, dark) = (laid(ambient(), 0.0, None), laid(ambient(), 0.0, on()));
    let glow = [None, on()].map(|look| laid(Lighting3D::DARK, 1.0, look));
    let view = ((SIZE, SIZE), at_the_wall(1.0));
    let bare = [None, on()].map(|look| room(&mut gpu, &stage, view, ambient(), &[], look));
    let painted = |at: usize| light(off[at]) < light(bare[0][at]) * 0.6;
    let on_the_paint = (0..off.len()).filter(|at| painted(*at));
    let (mut most, mut seen) = (0.0f32, 0);
    for at in on_the_paint {
        let [whole, left] = [0, 1].map(|i| light(bare[i][at]));
        let want = light(off[at]) * left / whole;
        // A level of each byte's rounding either way.
        assert!((light(dark[at]) - want).abs() < 0.01, "{at}");
        most = most.max(1.0 - left / whole);
        seen += 1;
    }
    assert!(seen > 500 && most > 0.25, "{seen} pixels, {most} at most");
    assert!(glow[0].iter().any(|p| p[1] > 60), "it glows");
    assert_eq!(apart(&glow[0], &glow[1]), 0, "what it gives off");
}
