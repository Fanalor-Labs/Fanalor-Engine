//! Decals in the 3D pass, on a headless device: where they are, what they
//! cover and give off, what is lit over them, and their pictures in the
//! atlas.

mod common;

use common::surface::{encode, light, save};
use common::*;
use fanalor_render::glam::{Affine3A, Mat3, Quat, Vec3};
use fanalor_render::render3d::{
    DecalInstance3D, DecalSets3D, DecalShows3D, Decals3D, Instance3D, Lighting3D, Look3D, Mesh3D,
    MeshDraw3D, Overlay3D, ParticleDraws3D, Scene3D, ShadowCasters3D, StandardSurface,
    SurfaceMaterial3D, SurfaceTextures, View3D, Winding,
};
use fanalor_render::{read_rgba8, Filter, Layer, RenderTarget, Texture};

const SIZE: u32 = 128;

/// Turns a square facing +Z into a floor facing +Y, its top toward −Z.
fn flat() -> Quat {
    Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2)
}

/// From `height` metres straight above the floor, −Z at the top, `half`
/// metres from the middle to each side.
fn from_above(half: f32) -> View3D {
    let eye = Affine3A::from_rotation_translation(flat(), Vec3::new(0.0, 5.0, 0.0));
    View3D::orthographic(eye, half, 1.0, 0.1, 20.0)
}

fn decal(at: Vec3, size: Vec3, shows: DecalShows3D) -> DecalInstance3D {
    DecalInstance3D::new(Affine3A::from_translation(at), size, shows).expect("a box")
}

/// One picture: everything in it takes every decal.
struct Shot<'a> {
    view: View3D,
    lighting: Lighting3D,
    material: &'a SurfaceMaterial3D,
    instances: Vec<Instance3D>,
    decals: &'a [DecalInstance3D],
    pictures: &'a [&'a Texture],
}

impl Shot<'_> {
    fn draw(&self, gpu: &mut Gpu, mesh: &Mesh3D) -> Vec<[u8; 4]> {
        let mut sets = DecalSets3D::default();
        let all = u64::MAX >> (64 - self.decals.len().max(1)) as u32;
        let set = if self.decals.is_empty() {
            0
        } else {
            sets.number_of(all).expect("room")
        };
        let mut instances = self.instances.clone();
        for instance in &mut instances {
            instance.set_decals(set);
        }
        let draws = [MeshDraw3D {
            mesh,
            material: self.material,
            instances: 0..instances.len() as u32,
            winding: Winding::CounterClockwise,
            skin: None,
        }];
        let format = gpu.renderer.context().format();
        let target = RenderTarget::new(&gpu.device, "decals", format, SIZE, SIZE, Filter::Linear);
        let scene = Scene3D {
            view: self.view,
            instances: &instances,
            draws: &draws,
            particles: ParticleDraws3D::NONE,
            decals: Decals3D {
                decals: self.decals,
                pictures: self.pictures,
                sets: sets.masks(),
            },
            clear: CLEAR,
            lighting: self.lighting.clone(),
            time: 0.0,
            casters: ShadowCasters3D::NONE,
            environment: None,
            overlay: Overlay3D::NONE,
            skins: &[],
        };
        gpu.renderer
            .render_3d_into(&target, &scene, &Look3D::NEUTRAL, Layer::EMPTY);
        read_rgba8(gpu.renderer.context(), target.texture(), SIZE, SIZE)
            .expect("the GPU hands the copy back")
            .as_chunks::<4>()
            .0
            .to_vec()
    }
}

fn floor_mesh(gpu: &Gpu) -> Mesh3D {
    Mesh3D::new(&gpu.device, &gpu.queue, "floor", &square(10.0)).expect("a floor")
}

fn floor() -> Vec<Instance3D> {
    vec![instance(Vec3::ZERO, flat(), 1.0, [0.0, 0.0, 0.0, 1.0])]
}

fn at(picture: &[[u8; 4]], x: u32, y: u32) -> [u8; 4] {
    picture[(y * SIZE + x) as usize]
}

/// The acceptance: seen from above, a ring of radius 2 m is within a pixel
/// of its circle, and its line as wide as it says.
#[test]
fn a_ring_is_within_a_pixel_of_its_circle() {
    let Some(mut gpu) = gpu() else {
        eprintln!("no adapter: skipping");
        return;
    };
    let mesh = floor_mesh(&gpu);
    let unlit = unlit(&mut gpu.renderer);
    for (half, width) in [(2.5, 0.25), (8.0, 0.5), (2.1, 0.1)] {
        let ring = decal(
            Vec3::new(0.01, 0.0, 0.02),
            Vec3::new(4.0, 1.0, 4.0),
            DecalShows3D::Ring { width },
        );
        let picture = Shot {
            view: from_above(half),
            lighting: Lighting3D::DARK,
            material: &unlit,
            instances: floor(),
            decals: &[ring],
            pictures: &[],
        }
        .draw(&mut gpu, &mesh);
        save(&format!("ring-{half}"), SIZE, SIZE, &picture);
        let pixel = 2.0 * half / SIZE as f32;
        let mut worst = 0.0_f32;
        for y in 0..SIZE {
            for x in 0..SIZE {
                let on = |i: u32| (i as f32 + 0.5) * pixel - half;
                let r = (on(x) - 0.01).hypot(on(y) - 0.02);
                // How far outside the line, in pixels: less than 0 in it.
                let out = (r - 2.0).max(2.0 - width - r) / pixel;
                let lit = at(&picture, x, y)[0];
                if lit > 0 {
                    worst = worst.max(out);
                }
                if lit < 255 {
                    worst = worst.max(-out);
                }
            }
        }
        // What a pixel half covered is from the edge: half a pixel, and as
        // much again where it is crossed aslant.
        assert!(worst < 1.0, "{half}: {worst} pixels off");
        eprintln!("ring, {pixel} m a pixel: {worst} pixels off at most");
        let lit: f32 = picture
            .iter()
            .map(|p| common::surface::decode(p[0]) * pixel * pixel)
            .sum();
        let wanted = std::f32::consts::PI * (4.0 - (2.0 - width).powi(2));
        assert!((lit / wanted - 1.0).abs() < 0.01, "{lit} m² of {wanted}");
    }
}

/// The acceptance: a decal over a wall's edge is not on the face turned
/// away with `normal_fade` at 1, and is with it at 0.
#[test]
fn a_decal_at_a_wall_s_edge_stays_on_the_face_it_looks_at() {
    let Some(mut gpu) = gpu() else {
        eprintln!("no adapter: skipping");
        return;
    };
    let mesh = Mesh3D::new(&gpu.device, &gpu.queue, "wall", &cube()).expect("a cube");
    let unlit = unlit(&mut gpu.renderer);
    // The corner between +Z, on the left, and +X, on the right.
    let eye = Affine3A::from_rotation_translation(
        Quat::from_rotation_y(std::f32::consts::FRAC_PI_4),
        Vec3::new(3.0, 0.0, 3.0),
    );
    let view = View3D::orthographic(eye, 1.0, 1.0, 0.1, 20.0);
    // On the +Z face, its box past the edge and deep into the cube.
    let onto = Affine3A::from_mat3_translation(
        Mat3::from_cols(Vec3::X, Vec3::Z, Vec3::NEG_Y),
        Vec3::new(0.5, 0.0, 0.5),
    );
    let mut painted =
        DecalInstance3D::new(onto, Vec3::new(0.8, 0.8, 0.8), DecalShows3D::Picture(0))
            .expect("a box");
    painted.color = [1.0, 0.0, 0.0];
    let white = Texture::white(&gpu.device, &gpu.queue);
    let mut sides = |fade: f32| {
        painted.normal_fade = fade;
        let picture = Shot {
            view,
            lighting: Lighting3D::DARK,
            material: &unlit,
            instances: vec![instance(Vec3::ZERO, Quat::IDENTITY, 1.0, GREEN)],
            decals: &[painted],
            pictures: &[&white],
        }
        .draw(&mut gpu, &mesh);
        save(&format!("edge-{fade}"), SIZE, SIZE, &picture);
        let red = |x: std::ops::Range<u32>| {
            (0..SIZE)
                .flat_map(|y| x.clone().map(move |x| (x, y)))
                .filter(|&(x, y)| at(&picture, x, y)[0] > 0)
                .count()
        };
        (red(0..SIZE / 2), red(SIZE / 2..SIZE))
    };
    let (front, side) = sides(0.0);
    assert!(front > 500 && side > 500, "{front} and {side}");
    let (kept, away) = sides(1.0);
    assert_eq!(kept, front, "the face it looks at has all of it");
    assert_eq!(away, 0, "the face turned away has none");
}

/// Laid over the base colour, lit as it: what a surface of the decal's
/// colour would be, to a level.
#[test]
fn a_decal_is_lit_as_the_surface_would_be() {
    let Some(mut gpu) = gpu() else {
        eprintln!("no adapter: skipping");
        return;
    };
    let mesh = floor_mesh(&gpu);
    let of = |gpu: &mut Gpu, base_color, metallic| {
        let surface = StandardSurface {
            base_color,
            metallic,
            emissive: [0.0, 0.2, 0.0],
            ..StandardSurface::DEFAULT
        };
        gpu.renderer
            .surface_material(&surface, &SurfaceTextures::NONE)
    };
    let white = vec![instance(Vec3::ZERO, flat(), 1.0, [1.0; 4])];
    let mut paint = decal(Vec3::ZERO, Vec3::new(4.0, 1.0, 4.0), DecalShows3D::Disc);
    paint.color = [0.6, 0.1, 0.05];
    let metal = of(&mut gpu, [0.1, 0.5, 0.9, 1.0], 1.0);
    let mut shot = Shot {
        view: from_above(1.0),
        lighting: light(),
        material: &metal,
        instances: white.clone(),
        decals: &[paint],
        pictures: &[],
    };
    let covered = shot.draw(&mut gpu, &mesh);
    // Paint covers the metal and its glow: the same as plain paint.
    let plain = gpu.renderer.surface_material(
        &StandardSurface {
            base_color: [0.6, 0.1, 0.05, 1.0],
            metallic: 0.0,
            ..StandardSurface::DEFAULT
        },
        &SurfaceTextures::NONE,
    );
    shot.material = &plain;
    shot.decals = &[];
    let as_it_is = shot.draw(&mut gpu, &mesh);
    for (x, y) in [(64, 64), (40, 70), (80, 30)] {
        let (a, b) = (at(&covered, x, y), at(&as_it_is, x, y));
        assert!((0..3).all(|i| a[i].abs_diff(b[i]) <= 1), "{a:?} {b:?}");
        assert!(a[0] > 60, "lit: {a:?}");
    }
    // At half its opacity, half of each colour.
    paint.opacity = 0.5;
    paint.emission = 0.0;
    let unlit = unlit(&mut gpu.renderer);
    let half = Shot {
        view: from_above(1.0),
        lighting: Lighting3D::DARK,
        material: &unlit,
        instances: white,
        decals: &[paint],
        pictures: &[],
    }
    .draw(&mut gpu, &mesh);
    let wanted = [0.8, 0.55, 0.525].map(encode);
    let got = at(&half, 64, 64);
    assert!((0..3).all(|i| got[i].abs_diff(wanted[i]) <= 1), "{got:?}");
}

#[test]
fn emission_shows_in_the_dark_and_a_later_decal_covers_it() {
    let Some(mut gpu) = gpu() else {
        eprintln!("no adapter: skipping");
        return;
    };
    let mesh = floor_mesh(&gpu);
    let lit = gpu
        .renderer
        .surface_material(&StandardSurface::DEFAULT, &SurfaceTextures::NONE);
    let size = Vec3::new(4.0, 1.0, 4.0);
    let mut glow = decal(Vec3::ZERO, size, DecalShows3D::Disc);
    glow.color = [0.2, 0.4, 0.0];
    let mut shot = |decals: &[DecalInstance3D]| {
        let picture = Shot {
            view: from_above(1.0),
            lighting: Lighting3D::DARK,
            material: &lit,
            instances: floor(),
            decals,
            pictures: &[],
        }
        .draw(&mut gpu, &mesh);
        at(&picture, 64, 64)
    };
    assert_eq!(shot(&[glow])[..3], [0, 0, 0], "no light of its own");
    glow.emission = 2.0;
    let wanted = [0.4, 0.8, 0.0].map(encode);
    let got = shot(&[glow]);
    assert!((0..3).all(|i| got[i].abs_diff(wanted[i]) <= 1), "{got:?}");
    let dull = decal(Vec3::ZERO, size, DecalShows3D::Disc);
    assert_eq!(shot(&[glow, dull])[..3], [0, 0, 0], "covered by the later");
    assert_eq!(shot(&[dull, glow]), got, "over the earlier");
}

/// An unlit surface shows its colour as it is: a decal's, and what it gives
/// off over that.
#[test]
fn emission_shows_on_an_unlit_surface() {
    let Some(mut gpu) = gpu() else {
        eprintln!("no adapter: skipping");
        return;
    };
    let mesh = floor_mesh(&gpu);
    // Its own glow it does not show, with a decal or without.
    let unlit = gpu.renderer.surface_material(
        &StandardSurface {
            emissive: [0.0, 0.0, 1.0],
            ..StandardSurface::UNLIT
        },
        &SurfaceTextures::NONE,
    );
    let size = Vec3::new(4.0, 1.0, 4.0);
    let mut glow = decal(Vec3::ZERO, size, DecalShows3D::Disc);
    glow.color = [0.05, 0.2, 0.0];
    let mut shot = |decals: &[DecalInstance3D]| {
        let picture = Shot {
            view: from_above(1.0),
            lighting: Lighting3D::DARK,
            material: &unlit,
            instances: vec![instance(Vec3::ZERO, flat(), 1.0, [0.4, 0.4, 0.4, 1.0])],
            decals,
            pictures: &[],
        }
        .draw(&mut gpu, &mesh);
        at(&picture, 64, 64)
    };
    for (emission, opacity, wanted) in [
        (0.0, 1.0, [0.05, 0.2, 0.0]),
        (3.0, 1.0, [0.2, 0.8, 0.0]),
        (3.0, 0.5, [0.3, 0.6, 0.2]),
    ] {
        glow.emission = emission;
        glow.opacity = opacity;
        let (got, wanted) = (shot(&[glow]), wanted.map(encode));
        let near = (0..3).all(|i| got[i].abs_diff(wanted[i]) <= 1);
        assert!(near, "{emission}: {got:?} {wanted:?}");
    }
    let dull = decal(Vec3::ZERO, size, DecalShows3D::Disc);
    glow.opacity = 1.0;
    assert_eq!(shot(&[glow, dull])[..3], [255; 3], "covered by the later");
}

/// A decal that reaches nothing, and a mesh told to take none, draw to the
/// bit what a frame with no decal draws.
#[test]
fn what_takes_no_decal_is_the_same_to_the_bit() {
    let Some(mut gpu) = gpu() else {
        eprintln!("no adapter: skipping");
        return;
    };
    let mesh = floor_mesh(&gpu);
    let lit = gpu
        .renderer
        .surface_material(&StandardSurface::DEFAULT, &SurfaceTextures::NONE);
    let mut shot = |decals: &[DecalInstance3D]| {
        Shot {
            view: from_above(1.0),
            lighting: light(),
            material: &lit,
            instances: vec![instance(Vec3::ZERO, flat(), 1.0, [0.5, 0.6, 0.7, 1.0])],
            decals,
            pictures: &[],
        }
        .draw(&mut gpu, &mesh)
    };
    let without = shot(&[]);
    let above = decal(Vec3::new(0.0, 3.0, 0.0), Vec3::ONE, DecalShows3D::Disc);
    let beside = decal(Vec3::new(9.0, 0.0, 0.0), Vec3::ONE, DecalShows3D::Disc);
    assert!(shot(&[above, beside]) == without, "out of their boxes");
    assert!(shot(&[]) == without, "and after them");
}

/// Each corner of the picture in its own colour: seen from above with −Z at
/// the top it is upright, whole, and its neighbours in the atlas are not in
/// it at any distance.
#[test]
fn a_picture_is_upright_and_alone_in_its_cell_at_every_level() {
    let Some(mut gpu) = gpu() else {
        eprintln!("no adapter: skipping");
        return;
    };
    let mesh = floor_mesh(&gpu);
    let unlit = unlit(&mut gpu.renderer);
    const SIDE: u32 = 64;
    let of = |gpu: &Gpu, colour: fn(u32, u32) -> [u8; 4]| {
        let pixels: Vec<u8> = (0..SIDE * SIDE)
            .flat_map(|i| colour(i % SIDE, i / SIDE))
            .collect();
        Texture::from_rgba8(
            &gpu.device,
            &gpu.queue,
            "picture",
            &pixels,
            SIDE,
            SIDE,
            Filter::Nearest,
        )
        .expect("a picture")
    };
    let quarters = of(&gpu, |x, y| match (x < SIDE / 2, y < SIDE / 2) {
        (true, true) => [255, 0, 0, 255],
        (false, true) => [0, 255, 0, 255],
        (true, false) => [0, 0, 255, 255],
        (false, false) => [255, 255, 255, 255],
    });
    let red = of(&gpu, |_, _| [255, 0, 0, 255]);
    let green = of(&gpu, |_, _| [0, 255, 0, 255]);
    let blue = of(&gpu, |_, _| [0, 0, 255, 255]);
    let pictures = [&green, &red, &quarters, &blue];
    let size = Vec3::new(2.0, 1.0, 2.0);
    let shot = |gpu: &mut Gpu, half: f32, which: u32| {
        Shot {
            view: from_above(half),
            lighting: Lighting3D::DARK,
            material: &unlit,
            instances: floor(),
            decals: &[decal(Vec3::ZERO, size, DecalShows3D::Picture(which))],
            pictures: &pictures,
        }
        .draw(gpu, &mesh)
    };
    let whole = shot(&mut gpu, 1.25, 2);
    save("upright", SIZE, SIZE, &whole);
    let quarter = |x, y| at(&whole, x, y)[..3].to_vec();
    assert_eq!(quarter(40, 40), [255, 0, 0], "top left");
    assert_eq!(quarter(90, 40), [0, 255, 0], "top right");
    assert_eq!(quarter(40, 90), [0, 0, 255], "bottom left");
    assert_eq!(quarter(90, 90), [255, 255, 255], "bottom right");
    assert_eq!(quarter(5, 64), [0, 0, 0], "past its box, the floor");
    // From a texel to a pixel, to sixty-four of them: a green one among a
    // red, a blue and a white has no red or blue.
    for half in [1.0, 2.5, 5.0, 9.0, 20.0, 60.0] {
        let far = shot(&mut gpu, half, 0);
        let green = far.iter().filter(|p| p[1] > 0).count();
        assert!(green > 0, "{half}: seen");
        let others = far.iter().filter(|p| p[0] > 0 || p[2] > 0).count();
        assert_eq!(others, 0, "{half}: pixels with a neighbour's colour");
    }
}

/// What is see-through does not darken what is not, and covers nothing:
/// whatever colour it has, and whatever the picture's size is to its cell's.
#[test]
fn a_see_through_picture_has_no_dark_edge() {
    let Some(mut gpu) = gpu() else {
        eprintln!("no adapter: skipping");
        return;
    };
    let mesh = floor_mesh(&gpu);
    let unlit = unlit(&mut gpu.renderer);
    for (side, clear) in [(32, 255), (32, 0), (300, 0), (47, 0)] {
        // White columns between clear ones, and a floor as white: nothing
        // to see but what the filter would darken.
        let pixels: Vec<u8> = (0..side * side)
            .flat_map(|i| match i % side % 4 < 2 {
                true => [255; 4],
                false => [clear, clear, clear, 0],
            })
            .collect();
        let (device, queue) = (&gpu.device, &gpu.queue);
        let grille =
            Texture::from_rgba8(device, queue, "grille", &pixels, side, side, Filter::Linear)
                .expect("a grille");
        for half in [0.4, 3.0, 11.0] {
            let mut shot = |floor: [f32; 4]| {
                Shot {
                    view: from_above(half),
                    lighting: Lighting3D::DARK,
                    material: &unlit,
                    instances: vec![instance(Vec3::ZERO, flat(), 4.0, floor)],
                    decals: &[decal(
                        Vec3::ZERO,
                        Vec3::new(2.0, 1.0, 2.0),
                        DecalShows3D::Picture(0),
                    )],
                    pictures: &[&grille],
                }
                .draw(&mut gpu, &mesh)
            };
            let on_white = shot([1.0; 4]);
            let darkest = on_white.iter().map(|p| p[0].min(p[1]).min(p[2])).min();
            assert!(darkest >= Some(253), "{side} {half}: {darkest:?}");
            let on_black = shot([0.0, 0.0, 0.0, 1.0]);
            assert!(on_black.iter().any(|p| p[0] > 60), "{side} {half}: there");
        }
    }
}

/// What a decal covers, added over the picture, is its area however few
/// pixels that is: far away it fades, and is not drawn out to whole ones.
#[test]
fn a_decal_covers_its_area_near_and_far() {
    let Some(mut gpu) = gpu() else {
        eprintln!("no adapter: skipping");
        return;
    };
    let mesh = floor_mesh(&gpu);
    let unlit = unlit(&mut gpu.renderer);
    let white = Texture::white(&gpu.device, &gpu.queue);
    let size = Vec3::new(0.32, 0.5, 0.64);
    let (a, b) = (size.x * 0.5, size.z * 0.5);
    let pi = std::f32::consts::PI;
    let ring = DecalShows3D::Ring { width: 0.06 };
    for (shows, area) in [
        (DecalShows3D::Picture(0), size.x * size.z),
        (DecalShows3D::Disc, pi * a * b),
        // A line of even width inside an ellipse is its length, nearly.
        (ring, pi * (a * b - (a - 0.06) * (b - 0.06))),
    ] {
        // From 64 pixels across it to a fifth of one.
        for half in [0.35_f32, 1.0, 3.0, 5.0, 8.0, 12.0, 20.0, 30.0, 45.0, 90.0] {
            let pixel = 2.0 * half / SIZE as f32;
            // Wherever it lies among the pixels.
            let places = [(0.0, 0.0), (0.5, 0.5), (0.3, 0.1), (0.25, 0.75)];
            let mut sum = 0.0;
            for (x, z) in places {
                let middle = Vec3::new(x * pixel, 0.0, z * pixel);
                let picture = Shot {
                    view: from_above(half),
                    lighting: Lighting3D::DARK,
                    material: &unlit,
                    instances: vec![instance(Vec3::ZERO, flat(), 40.0, [0.0, 0.0, 0.0, 1.0])],
                    decals: &[decal(middle, size, shows)],
                    pictures: &[&white],
                }
                .draw(&mut gpu, &mesh);
                let covered = picture.iter().map(|p| common::surface::decode(p[0]));
                sum += covered.sum::<f32>() * pixel * pixel;
            }
            let off = sum / places.len() as f32 / area - 1.0;
            eprintln!(
                "{shows:?}, {pixel} m a pixel: {:+.1} % of its area",
                off * 100.0
            );
            assert!(off.abs() < 0.06, "{shows:?} at {pixel} m a pixel: {off}");
        }
    }
}

/// A ring whose line reaches the middle is the disc, its middle too.
#[test]
fn a_ring_as_wide_as_its_radius_is_a_disc() {
    let Some(mut gpu) = gpu() else {
        eprintln!("no adapter: skipping");
        return;
    };
    let mesh = floor_mesh(&gpu);
    let unlit = unlit(&mut gpu.renderer);
    for (half, width) in [(1.5, 1.0), (1.5, 3.0), (40.0, 1.0)] {
        let mut shot = |shows| {
            Shot {
                view: from_above(half),
                lighting: Lighting3D::DARK,
                material: &unlit,
                instances: floor(),
                // In the middle of a pixel.
                decals: &[decal(
                    Vec3::new(half / SIZE as f32, 0.0, half / SIZE as f32),
                    Vec3::new(2.0, 1.0, 2.0),
                    shows,
                )],
                pictures: &[],
            }
            .draw(&mut gpu, &mesh)
        };
        let disc = shot(DecalShows3D::Disc);
        assert!(disc.iter().any(|p| p[0] > 0), "there");
        assert!(shot(DecalShows3D::Ring { width }) == disc, "{half} {width}");
    }
}

/// An ellipse, a turned box and a scaled one are where their box says.
#[test]
fn a_disc_fills_its_box_however_it_is_placed() {
    let Some(mut gpu) = gpu() else {
        eprintln!("no adapter: skipping");
        return;
    };
    let mesh = floor_mesh(&gpu);
    let unlit = unlit(&mut gpu.renderer);
    let turned = Quat::from_rotation_y(0.5);
    for (size, scale) in [
        (Vec3::new(4.0, 1.0, 1.5), Vec3::ONE),
        (Vec3::new(1.0, 1.0, 0.75), Vec3::new(4.0, 0.5, 2.0)),
    ] {
        let placement =
            Affine3A::from_scale_rotation_translation(scale, turned, Vec3::new(0.5, 0.2, -0.25));
        let disc = DecalInstance3D::new(placement, size, DecalShows3D::Disc).expect("a box");
        let half = 3.0;
        let picture = Shot {
            view: from_above(half),
            lighting: Lighting3D::DARK,
            material: &unlit,
            instances: floor(),
            decals: &[disc],
            pictures: &[],
        }
        .draw(&mut gpu, &mesh);
        let pixel = 2.0 * half / SIZE as f32;
        let sides = (size * scale * 0.5)
            .truncate()
            .with_y(size.z * scale.z * 0.5);
        for y in 0..SIZE {
            for x in 0..SIZE {
                let on = |i: u32| (i as f32 + 0.5) * pixel - half;
                let p =
                    turned.inverse() * (Vec3::new(on(x), 0.0, on(y)) - Vec3::new(0.5, 0.0, -0.25));
                let p = fanalor_render::glam::Vec2::new(p.x, p.z);
                // An ellipse a pixel smaller is full, one a pixel larger
                // holds all of it.
                let within = |by: f32| (p / (sides + by)).length() < 1.0;
                let lit = at(&picture, x, y)[0];
                assert!(!within(-pixel) || lit == 255, "{size} ({x}, {y}): {lit}");
                assert!(within(pixel) || lit == 0, "{size} ({x}, {y}): {lit}");
            }
        }
    }
}

/// Twenty pictures half the atlas' first side across are more than fit it
/// whole: smaller, each is there and its own.
#[test]
fn an_atlas_that_fills_up_still_has_every_picture() {
    let Some(mut gpu) = gpu() else {
        eprintln!("no adapter: skipping");
        return;
    };
    let mesh = floor_mesh(&gpu);
    let unlit = unlit(&mut gpu.renderer);
    const SIDE: u32 = 512;
    let colour = |i: u32| [i * 12, 255 - i * 12, (i * 97) % 256].map(|c| c as u8);
    let pictures: Vec<Texture> = (0..20)
        .map(|i| {
            let [r, g, b] = colour(i);
            let pixels = [r, g, b, 255].repeat((SIDE * SIDE) as usize);
            let (device, queue) = (&gpu.device, &gpu.queue);
            Texture::from_rgba8(device, queue, "one", &pixels, SIDE, SIDE, Filter::Linear)
                .expect("a picture")
        })
        .collect();
    let pictures: Vec<&Texture> = pictures.iter().collect();
    for i in 0..20 {
        let shows = DecalShows3D::Picture(i);
        let picture = Shot {
            view: from_above(1.0),
            lighting: Lighting3D::DARK,
            material: &unlit,
            instances: floor(),
            decals: &[decal(Vec3::ZERO, Vec3::new(1.5, 1.0, 1.5), shows)],
            pictures: &pictures,
        }
        .draw(&mut gpu, &mesh);
        let (got, wanted) = (at(&picture, 64, 64), colour(i));
        let near = (0..3).all(|c| got[c].abs_diff(wanted[c]) <= 1);
        assert!(near, "{i}: {got:?} {wanted:?}");
        let filled = picture.iter().filter(|p| p[..3] == got[..3]).count();
        assert!((9000..=9300).contains(&filled), "{i}: {filled} pixels");
    }
}
