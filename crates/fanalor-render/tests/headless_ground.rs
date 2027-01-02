//! The engine's ground of layers (`assets/materials/ground.wgsl`), in pixels:
//! each of eight where its weight is 1, two where they meet, each by its own
//! tiling and normal map; and, asked for, what reading only the layers that are
//! there saves.

mod common;

use common::custom::*;
use common::surface::*;
use common::*;
use fanalor_render::glam::{Affine3A, Quat, Vec3};
use fanalor_render::material::Uniform;
use fanalor_render::render3d::{
    CustomShading, CustomSlot, Lighting3D, Look3D, Mesh3D, StandardSurface, SurfaceLighting,
    SurfaceMaterial3D, View3D,
};
use fanalor_render::texture::{LayeredTexture, TextureUse};

const GROUND: &str = include_str!("../../../assets/materials/ground.wgsl");

/// Layer `i`'s colour, no two alike.
fn colour(i: u32) -> [u8; 3] {
    let i = i as u8;
    [20 * i + 10, 255 - 20 * i, (i % 3) * 120]
}

/// The ground's shading for `[albedo, normals, weights]` layers.
fn ground(
    source: &str,
    [albedo, normals, weights]: [u32; 3],
    tiling: [f32; 8],
    lighting: SurfaceLighting,
) -> CustomShading {
    let names: Vec<String> = (0..8).map(|i| format!("tiling_{i}")).collect();
    let mut uniforms: Vec<(&str, Uniform)> = names
        .iter()
        .zip(tiling)
        .map(|(name, tiling)| (name.as_str(), Uniform::Float(tiling)))
        .collect();
    uniforms.push(("normal_scale", Uniform::Float(1.0)));
    let slots = [
        CustomSlot::layers("albedo", albedo),
        CustomSlot::layers("normals", normals),
        CustomSlot::layers("weights", weights),
    ];
    shading_of(source, &uniforms, &slots, lighting)
}

fn material(
    gpu: &mut Gpu,
    custom: &CustomShading,
    [albedo, normals, weights]: [Option<&LayeredTexture>; 3],
) -> SurfaceMaterial3D {
    use fanalor_render::render3d::{CustomImage, SurfaceTextures};
    let textures = SurfaceTextures {
        custom: [
            albedo.map(CustomImage::Layers),
            normals.map(CustomImage::Layers),
            weights.map(CustomImage::Layers),
            None,
        ],
        ..SurfaceTextures::NONE
    };
    gpu.renderer
        .custom_surface_material(&StandardSurface::UNLIT, &textures, Some(custom))
}

/// A picture `size` large filled by one square of `material`.
fn filled(gpu: &mut Gpu, size: (u32, u32), material: &SurfaceMaterial3D) -> Vec<[u8; 4]> {
    let square = Mesh3D::new(&gpu.device, &gpu.queue, "square", &square(0.5)).expect("a square");
    let (width, height) = (size.0 as f32, size.1 as f32);
    picture_at(
        gpu,
        size,
        View3D::orthographic(Affine3A::IDENTITY, height * 0.5, width / height, 0.1, 10.0),
        Lighting3D::DARK,
        &[Draw {
            mesh: &square,
            material,
            instances: vec![scaled(
                Vec3::new(0.0, 0.0, -5.0),
                Quat::IDENTITY,
                Vec3::new(width, height, 1.0),
                WHITE,
            )],
        }],
        0.0,
        &Look3D::NEUTRAL,
    )
}

/// The side of the pictures here: more pixels than any texture has texels, so
/// what is read is the picture itself.
const SIDE: u32 = 64;

/// `count` pixels across the middle of a picture [`SIDE`] square of
/// `material`, the middle of as many bands.
fn across(gpu: &mut Gpu, count: u32, material: &SurfaceMaterial3D) -> Vec<[u8; 4]> {
    let pixels = filled(gpu, (SIDE, SIDE), material);
    let middle = (SIDE * (SIDE / 2)) as usize;
    (0..count)
        .map(|band| pixels[middle + ((2 * band + 1) * SIDE / (2 * count)) as usize])
        .collect()
}

/// Flat layers of `colours`.
fn flat(gpu: &Gpu, read_as: TextureUse, colours: &[[u8; 3]]) -> LayeredTexture {
    let pixels: Vec<Vec<u8>> = colours
        .iter()
        .map(|[r, g, b]| [*r, *g, *b, 255].repeat(16))
        .collect();
    layered(gpu, read_as, (4, 4), &pixels)
}

/// Two pictures of weights, or one, `side` square: `of(layer, x)` of each.
fn weights(gpu: &Gpu, pictures: u32, side: u32, of: impl Fn(u32, u32) -> u8) -> LayeredTexture {
    let pixels: Vec<Vec<u8>> = (0..pictures)
        .map(|picture| {
            (0..side * side)
                .flat_map(|i| {
                    let of = &of;
                    (0..4).map(move |channel| of(picture * 4 + channel, i % side))
                })
                .collect()
        })
        .collect();
    layered(gpu, TextureUse::Data, (side, side), &pixels)
}

#[test]
fn each_of_eight_layers_is_its_own_colour_where_its_weight_is_one() {
    let Some(mut gpu) = gpu() else {
        eprintln!("no adapter: skipping");
        return;
    };
    let mut worst = 0;
    for layers in [4u32, 8] {
        let colours: Vec<[u8; 3]> = (0..layers).map(colour).collect();
        let albedo = flat(&gpu, TextureUse::Color, &colours);
        let each = |layer, x| if x / 4 == layer { 255 } else { 0 };
        let painted = weights(&gpu, layers / 4, layers * 4, each);
        let custom = ground(
            GROUND,
            [layers, 0, layers / 4],
            [1.0; 8],
            SurfaceLighting::Unlit,
        );
        let made = material(&mut gpu, &custom, [Some(&albedo), None, Some(&painted)]);
        let pixels = across(&mut gpu, layers, &made);
        for (i, p) in pixels.iter().enumerate() {
            let want = colour(i as u32);
            let off = (0..3).map(|c| p[c].abs_diff(want[c])).max();
            worst = worst.max(off.expect("three"));
            assert!(
                within(*p, want, 2),
                "layer {i} of {layers}: {p:?}, not {want:?}"
            );
        }
    }
    println!("at most {worst} of 255 off");
    assert_eq!(gpu.renderer.context().uncaptured_errors(), 0);
}

#[test]
fn two_layers_meet_in_linear_light_and_where_none_is_the_first_shows() {
    let Some(mut gpu) = gpu() else {
        eprintln!("no adapter: skipping");
        return;
    };
    let albedo = flat(
        &gpu,
        TextureUse::Color,
        &[
            [10, 200, 30],
            [240, 240, 240],
            [0; 3],
            [0; 3],
            [20, 20, 220],
        ],
    );
    // Halves of the last two, a quarter of them both, and nothing at all.
    let painted = weights(&gpu, 2, 12, |layer, x| match (layer, x / 4) {
        (1 | 4, 0) => 128,
        (1 | 4, 1) => 64,
        _ => 0,
    });
    let custom = ground(GROUND, [5, 0, 2], [1.0; 8], SurfaceLighting::Unlit);
    let made = material(&mut gpu, &custom, [Some(&albedo), None, Some(&painted)]);
    let pixels = across(&mut gpu, 3, &made);
    let half = |a: u8, b: u8| encode((decode(a) + decode(b)) * 0.5);
    let met = [half(240, 20), half(240, 20), half(240, 220)];
    assert!(within(pixels[0], met, 2), "{pixels:?}, not {met:?}");
    assert!(within(pixels[1], met, 2), "a part of the whole: {pixels:?}");
    assert!(within(pixels[2], [10, 200, 30], 1), "{pixels:?}");
}

#[test]
fn each_layer_repeats_and_bends_the_light_by_its_own() {
    let Some(mut gpu) = gpu() else {
        eprintln!("no adapter: skipping");
        return;
    };
    // Left half black, right half white.
    let halves = [0, 0, 255, 255].map(|v| [v, v, v, 255]).concat().repeat(4);
    let albedo = layered(&gpu, TextureUse::Color, (4, 4), &[halves.clone(), halves]);
    for (layer, bands) in [(0, 1), (1, 2)] {
        let painted = weights(&gpu, 1, 4, |l, _| if l == layer { 255 } else { 0 });
        let tiling = std::array::from_fn(|i| (i + 1) as f32);
        let custom = ground(GROUND, [2, 0, 1], tiling, SurfaceLighting::Unlit);
        let made = material(&mut gpu, &custom, [Some(&albedo), None, Some(&painted)]);
        let pixels = across(&mut gpu, 16, &made);
        // Away from the edges, where the filter mixes the two.
        for x in (0..16).filter(|x| (x * bands) % 8 > 1 && (x * bands) % 8 < 6) {
            let white = (x * bands * 2 / 16) % 2 == 1;
            let want = if white { 255 } else { 0 };
            assert!(
                within(pixels[x], [want; 3], 2),
                "layer {layer} at {x}: {pixels:?}"
            );
        }
    }

    // The second layer's normal leans along the tangent; the third has none.
    let normals = flat(
        &gpu,
        TextureUse::Normal,
        &[[128, 128, 255], [218, 128, 218]],
    );
    let albedo = flat(&gpu, TextureUse::Color, &[[255; 3]; 3]);
    let shown = GROUND.replace(
        "    return s;",
        "    s.base_color = s.normal * 0.5 + 0.5;\n    return s;",
    );
    let painted = weights(&gpu, 1, 12, |l, x| if l == x / 4 { 255 } else { 0 });
    let custom = ground(&shown, [3, 2, 1], [1.0; 8], SurfaceLighting::Unlit);
    let parts = [Some(&albedo), Some(&normals), Some(&painted)];
    let made = material(&mut gpu, &custom, parts);
    let pixels = across(&mut gpu, 3, &made);
    let straight = [encode(0.5), encode(0.5), 255];
    let lean = std::f32::consts::FRAC_1_SQRT_2 * 0.5 + 0.5;
    let leaning = [encode(lean), encode(0.5), encode(lean)];
    assert!(within(pixels[0], straight, 2), "{pixels:?}, {straight:?}");
    assert!(within(pixels[1], leaning, 2), "{pixels:?}, {leaning:?}");
    assert!(within(pixels[2], straight, 2), "{pixels:?}, {straight:?}");
}

/// The best of twelve frames filled with `material`, in milliseconds, its
/// pixels read back.
fn time(gpu: &mut Gpu, material: &SurfaceMaterial3D) -> f64 {
    let frame = |_| {
        let from = std::time::Instant::now();
        filled(gpu, (960, 540), material);
        from.elapsed().as_secs_f64() * 1e3
    };
    (0..12).map(frame).fold(f64::INFINITY, f64::min)
}

/// `cargo test --release -p fanalor-render --test headless_ground -- --ignored
/// --nocapture`, and the same under `WGPU_BACKEND=gl`.
#[test]
#[ignore = "a measurement: what reading only the layers that are there saves"]
fn what_skipping_a_layer_of_no_weight_saves() {
    let Some(mut gpu) = gpu() else {
        eprintln!("no adapter: skipping");
        return;
    };
    let noise = |seed: u32| -> Vec<u8> {
        (0..256 * 256u32)
            .flat_map(|i| {
                let v = (i.wrapping_add(seed).wrapping_mul(2_654_435_761) >> 24) as u8;
                [v, v ^ 90, v / 2 + 60, 255]
            })
            .collect()
    };
    let pictures: Vec<Vec<u8>> = (0..8).map(noise).collect();
    let albedo = layered(&gpu, TextureUse::Color, (256, 256), &pictures);
    let normals = layered(&gpu, TextureUse::Normal, (256, 256), &pictures);
    let all = GROUND.replace("if amount[i] < 0.5 / 255.0 {", "if false {");
    assert_ne!(all, GROUND);
    let plain = unlit(&mut gpu.renderer);
    let floor = time(&mut gpu, &plain);
    println!("the frame with a plain square: {floor:.1} ms");
    for there in [1u32, 2, 4, 8] {
        let painted = weights(&gpu, 2, 8, |layer, x| {
            // `there` of the eight, others in each column.
            if (layer + 8 - x) % 8 < there {
                (255 / there) as u8
            } else {
                0
            }
        });
        let parts = [Some(&albedo), Some(&normals), Some(&painted)];
        let [skipped, read] = [GROUND, all.as_str()].map(|source| {
            let custom = ground(source, [8, 8, 2], [8.0; 8], SurfaceLighting::Unlit);
            let made = material(&mut gpu, &custom, parts);
            time(&mut gpu, &made) - floor
        });
        println!("{there} of 8 layers there: {skipped:.1} ms skipping, {read:.1} ms reading all");
    }
}
