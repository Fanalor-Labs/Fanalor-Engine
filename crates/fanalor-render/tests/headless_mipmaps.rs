//! Surface textures with their smaller levels, in pixels: a tiled floor
//! holds still where it shimmered, what is far is the mean of what it is,
//! the anisotropy keeps what the levels alone would blur, and a picture's
//! own views show no level but the picture.
//!
//! Set `FANALOR_SHOT_DIR` to keep the pictures.

mod common;

use common::surface::*;
use common::*;
use fanalor_render::glam::{Affine3A, Quat, Vec3};
use fanalor_render::render3d::{
    Mesh3D, StandardSurface, SurfaceMaterial3D, SurfaceTextures, UvTransform, View3D,
};
use fanalor_render::texture::{DecodedImage, TextureLevels, TextureUse};
use fanalor_render::{wgpu, Filter, Texture};

const SIDE: u32 = 256;
/// What the eye of [`floor_view`] sees up and down, in degrees.
const SEEN: f32 = 60.0;

fn image(side: u32, texel: impl Fn(u32, u32) -> [u8; 4]) -> DecodedImage {
    DecodedImage {
        rgba: (0..side * side)
            .flat_map(|i| texel(i % side, i / side))
            .collect(),
        width: side,
        height: side,
    }
}

/// Paving, a metre of it at 512 texels: light slabs of several greys, thin
/// dark joints and grain.
fn paving() -> DecodedImage {
    image(512, |x, y| {
        if x % 128 < 6 || y % 128 < 6 {
            return [25, 22, 20, 255];
        }
        let slab = (x / 128 * 7 + y / 128 * 13) % 5;
        let grain = (x.wrapping_mul(2_654_435_761) ^ y.wrapping_mul(40_503)) >> 7 & 31;
        let grey = (150 + slab * 15 + grain) as u8;
        [grey, grey - 8, grey - 20, 255]
    })
}

fn texture(gpu: &Gpu, image: &DecodedImage, uses: &[TextureUse]) -> Texture {
    Texture::from_levels(
        &gpu.device,
        &gpu.queue,
        "picture",
        image,
        &TextureLevels::of_each(image, uses),
        Filter::Linear,
    )
    .expect("a texture")
}

/// The base colour of an unlit surface tiled `tiles` times over its square.
fn tiled(gpu: &mut Gpu, texture: &Texture, tiles: f32) -> SurfaceMaterial3D {
    gpu.renderer.surface_material(
        &tiled_surface(tiles),
        &SurfaceTextures {
            base_color: Some(texture),
            ..SurfaceTextures::NONE
        },
    )
}

fn tiled_surface(tiles: f32) -> StandardSurface {
    StandardSurface {
        uv_transform: UvTransform {
            scale: [tiles; 2],
            ..UvTransform::default()
        },
        ..StandardSurface::UNLIT
    }
}

/// From a standing eye, over the floor to the horizon; turned aside by
/// `pixels` of its [`SIDE`].
fn floor_view(pixels: f32) -> View3D {
    let step = SEEN.to_radians() / SIDE as f32;
    let turn = Quat::from_rotation_y(-pixels * step) * Quat::from_rotation_x(-0.35);
    View3D::perspective(
        Affine3A::from_rotation_translation(turn, Vec3::new(0.0, 1.6, 0.0)),
        SEEN.to_radians(),
        1.0,
        View3D::DEFAULT_NEAR,
        None,
    )
}

/// A floor of 200 m, drawn with `material` from [`floor_view`].
fn floor(gpu: &mut Gpu, material: &SurfaceMaterial3D, pixels: f32) -> Vec<[u8; 4]> {
    let square = Mesh3D::new(&gpu.device, &gpu.queue, "floor", &square(0.5)).expect("a square");
    let flat = Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2);
    picture(
        gpu,
        (SIDE, SIDE),
        floor_view(pixels),
        light(),
        &[Draw {
            mesh: &square,
            material,
            instances: vec![instance(Vec3::ZERO, flat, 200.0, WHITE)],
        }],
    )
}

fn mean_difference(a: &[[u8; 4]], b: &[[u8; 4]]) -> f64 {
    let sum: u64 = a
        .iter()
        .flatten()
        .zip(b.iter().flatten())
        .map(|(a, b)| u64::from(a.abs_diff(*b)))
        .sum();
    sum as f64 / (a.len() * 3) as f64
}

/// The stage's figure: a tenth of a pixel changes the picture less than a
/// fifth of what it did with the picture alone.
#[test]
fn a_tiled_floor_moved_by_a_tenth_of_a_pixel_barely_changes() {
    let Some(mut gpu) = gpu() else {
        eprintln!("no adapter: skipping");
        return;
    };
    let paving = paving();
    let mut moved = |name: &str, uses: &[TextureUse], anisotropy| {
        gpu.renderer.set_anisotropy(anisotropy);
        let texture = texture(&gpu, &paving, uses);
        let material = tiled(&mut gpu, &texture, 200.0);
        let still = floor(&mut gpu, &material, 0.0);
        let moved = floor(&mut gpu, &material, 0.1);
        save(&format!("floor-{name}"), SIDE, SIDE, &still);
        let change = mean_difference(&still, &moved);
        println!("{name}: a tenth of a pixel changes {change:.3}/255");
        change
    };
    let before = moved("one-level", &[], 1);
    let after = moved("levels", &[TextureUse::Color], 4);
    let most = moved("levels-16", &[TextureUse::Color], 16);
    println!(
        "{:.3} of before, {:.3} at 16",
        after / before,
        most / before
    );
    assert!(before > 0.5, "the floor shimmered: {before}");
    assert!(after < before / 5.0, "{after} of {before}");
}

/// A checker too fine to see is half the light it gives off, not half the
/// number it is stored as, and even.
#[test]
fn what_is_far_is_the_mean_of_its_light() {
    let Some(mut gpu) = gpu() else {
        eprintln!("no adapter: skipping");
        return;
    };
    let checker = image(64, |x, y| {
        let c = if (x + y) % 2 == 0 { 255 } else { 0 };
        [c, c, c, 255]
    });
    let texture = texture(&gpu, &checker, &[TextureUse::Color]);
    let material = tiled(&mut gpu, &texture, 64.0);
    let square = Mesh3D::new(&gpu.device, &gpu.queue, "wall", &square(0.5)).expect("a square");
    let pixels = picture(
        &mut gpu,
        (SIZE, SIZE),
        looking_down_minus_z(FOV, None),
        light(),
        &[Draw {
            mesh: &square,
            material: &material,
            instances: vec![wall()],
        }],
    );
    for (x, y) in PROBES {
        let p = pixels[(y * SIZE + x) as usize];
        assert!(within(p, [188; 3], 1), "{p:?} at {x}, {y}");
    }
}

/// Stripes running away from the eye: the floor's lean asks for a small
/// level, which has no stripes left; reading several texels along the lean
/// keeps them.
#[test]
fn anisotropy_keeps_what_the_floor_s_lean_would_blur() {
    let Some(mut gpu) = gpu() else {
        eprintln!("no adapter: skipping");
        return;
    };
    let filters = wgpu::DownlevelFlags::ANISOTROPIC_FILTERING;
    if !gpu.renderer.context().downlevel().contains(filters) {
        eprintln!("the adapter has no anisotropic filter: skipping");
        return;
    }
    let stripes = image(64, |x, _| {
        let c = if x % 16 < 8 { 230 } else { 20 };
        [c, c, c, 255]
    });
    let texture = texture(&gpu, &stripes, &[TextureUse::Color]);
    let mut contrast = Vec::new();
    for anisotropy in [1, 4, 16] {
        gpu.renderer.set_anisotropy(anisotropy);
        let material = tiled(&mut gpu, &texture, 100.0);
        let pixels = floor(&mut gpu, &material, 0.0);
        save(&format!("stripes-{anisotropy}"), SIDE, SIDE, &pixels);
        // A row a good way off, under the horizon.
        let row = &pixels[(SIDE / 4 * SIDE) as usize..][..SIDE as usize];
        let steps: u32 = row
            .windows(2)
            .map(|pair| u32::from(pair[0][0].abs_diff(pair[1][0])))
            .sum();
        contrast.push(steps);
    }
    println!("the row's steps at 1, 4 and 16: {contrast:?}");
    assert!(contrast[1] > contrast[0] * 2, "{contrast:?}");
    assert!(contrast[2] >= contrast[1], "{contrast:?}");
}

#[test]
fn a_material_is_made_again_for_another_anisotropy_or_new_levels() {
    let Some(mut gpu) = gpu() else {
        eprintln!("no adapter: skipping");
        return;
    };
    let paving = paving();
    let mut texture = texture(&gpu, &paving, &[]);
    let surface = tiled_surface(1.0);
    let material = tiled(&mut gpu, &texture, 1.0);
    let current = |gpu: &mut Gpu, material: &SurfaceMaterial3D, texture: &Texture| {
        let textures = SurfaceTextures {
            base_color: Some(texture),
            ..SurfaceTextures::NONE
        };
        let layouts = gpu.renderer.surface_layouts().clone();
        material.is_current(&layouts, &surface, &textures, None)
    };
    assert!(current(&mut gpu, &material, &texture));
    assert_eq!(gpu.renderer.anisotropy(), 4, "the default");
    gpu.renderer.set_anisotropy(0);
    assert_eq!(gpu.renderer.anisotropy(), 1, "0 is none");
    assert!(!current(&mut gpu, &material, &texture));
    gpu.renderer.set_anisotropy(99);
    assert_eq!(gpu.renderer.anisotropy(), 16);

    let material = tiled(&mut gpu, &texture, 1.0);
    assert!(current(&mut gpu, &material, &texture));
    let levels = TextureLevels::of(&paving, TextureUse::Color);
    texture
        .add_levels(&gpu.device, &gpu.queue, "paving", &paving, &levels)
        .expect("its own levels");
    assert!(!current(&mut gpu, &material, &texture));
}

/// One picture asked for as several things has each thing's levels, and
/// until it has them the nearest it does have, in the right space.
#[test]
fn each_use_of_a_picture_samples_its_own_levels() {
    let Some(gpu) = gpu() else {
        eprintln!("no adapter: skipping");
        return;
    };
    let fence = image(16, |x, y| {
        [200, 180, 90, if (x / 2 + y) % 3 == 0 { 255 } else { 0 }]
    });
    let (low, high) = (TextureUse::cut_out(0.2), TextureUse::cut_out(0.5));
    let mut texture = texture(&gpu, &fence, &[low, TextureUse::Data]);
    assert_eq!(
        texture.level_uses().collect::<Vec<_>>(),
        [low, TextureUse::Data]
    );
    let colour = texture.view_for(low).clone();
    let data = texture.view_for(TextureUse::Data).clone();
    assert!(colour != data && &colour != texture.view() && &data != texture.raw_view());
    assert!(!texture.has_levels_for(high));
    assert!(texture.view_for(high) == &colour, "the nearest meanwhile");
    assert!(texture.view_for(TextureUse::Normal) == &data);

    let levels = TextureLevels::of(&fence, high);
    texture
        .add_levels(&gpu.device, &gpu.queue, "fence", &fence, &levels)
        .expect("its own levels");
    assert!(texture.has_levels_for(high) && texture.view_for(high) != &colour);
    assert!(texture.view_for(low) == &colour, "its own stay");
    texture.drop_levels(high);
    assert!(texture.view_for(high) == &colour);

    // Another picture's levels are refused, not drawn.
    let other = TextureLevels::of(&paving(), high);
    assert!(texture
        .add_levels(&gpu.device, &gpu.queue, "fence", &fence, &other)
        .is_err());
    let alone = texture.one_level();
    assert!(alone.view_for(low) == texture.view());
    assert!(alone.view_for(TextureUse::Data) == texture.raw_view());
}
