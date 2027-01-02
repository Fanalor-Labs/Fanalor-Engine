//! A surface material's own textures holding layers, in pixels: each layer
//! read by its number whatever their count, beside materials that hold
//! pictures or nothing; each with its own smaller levels; and a slot given
//! the other kind white.

mod common;

use common::custom::*;
use common::surface::*;
use common::*;
use fanalor_render::glam::{Quat, Vec3};
use fanalor_render::render3d::{
    CustomImage, CustomShading, CustomSlot, Lighting3D, Mesh3D, StandardSurface, SurfaceLighting,
    SurfaceMaterial3D, SurfaceTextures,
};
use fanalor_render::texture::{DecodedImage, LayeredTexture, TextureError, TextureUse};

/// The counts GL takes for something else — one layer a plain texture, six a
/// cube, twelve an array of them — and their neighbours.
const COUNTS: [u32; 7] = [1, 2, 5, 6, 7, 8, 12];

/// Layer `i`'s colour, no two alike.
fn colour(i: u32) -> [u8; 4] {
    let i = i as u8;
    [20 * i + 10, 255 - 20 * i, (i % 3) * 120, 255]
}

/// Layers of `count` flat colours, each `size`.
fn colours(gpu: &Gpu, count: u32, read_as: TextureUse, size: (u32, u32)) -> LayeredTexture {
    let pixels: Vec<Vec<u8>> = (0..count)
        .map(|i| colour(i).repeat((size.0 * size.1) as usize))
        .collect();
    layered(gpu, read_as, size, &pixels)
}

/// Unlit, its square's width in as many bands as `picks` has layers, each
/// that layer of its texture.
fn bands(layers: u32, picks: &str, bands: u32) -> CustomShading {
    let source = format!(
        "fn surface(in: SurfaceInput) -> Surface {{\n    var s = standard_surface(in);\n    let band = i32(in.uv.x * {bands}.0);\n    s.base_color = textureSampleGrad(own, surface_sampler, in.uv, {picks}, vec2<f32>(0.0), vec2<f32>(0.0)).rgb;\n    return s;\n}}\n"
    );
    let slots = [CustomSlot::layers("own", layers)];
    shading_of(&source, &[], &slots, SurfaceLighting::Unlit)
}

fn material(
    gpu: &mut Gpu,
    custom: &CustomShading,
    textures: &SurfaceTextures<'_>,
) -> SurfaceMaterial3D {
    gpu.renderer
        .custom_surface_material(&StandardSurface::UNLIT, textures, Some(custom))
}

#[test]
fn each_layer_is_read_as_its_own_whatever_their_count() {
    let Some(mut gpu) = gpu() else {
        eprintln!("no adapter: skipping");
        return;
    };
    for count in COUNTS {
        // Square, as GL's cubes are, and not.
        for size in [(1, 1), (4, 4), (4, 2)] {
            for read_as in [TextureUse::Color, TextureUse::Data] {
                let layers = colours(&gpu, count, read_as, size);
                assert_eq!(layers.layers(), count);
                let custom = bands(count, "band", count);
                let made = material(&mut gpu, &custom, &with_layers(&[&layers]));
                let pixels = row(&mut gpu, count, &made, (0.0, 1.0), 0.0);
                for (i, p) in pixels.iter().enumerate() {
                    // A colour comes back as the byte it was; data is a
                    // number in linear light, encoded on its way out.
                    let want = colour(i as u32).map(|byte| match read_as {
                        TextureUse::Data => encode(f32::from(byte) / 255.0),
                        _ => byte,
                    });
                    assert!(
                        within(*p, [want[0], want[1], want[2]], 1),
                        "layer {i} of {count}, {size:?}, {read_as:?}: {p:?}, not {want:?}"
                    );
                }
            }
        }
    }
    assert_eq!(gpu.renderer.context().uncaptured_errors(), 0);
}

#[test]
fn the_shader_counts_the_layers_it_was_given_and_the_last_is_past_the_last() {
    let Some(mut gpu) = gpu() else {
        eprintln!("no adapter: skipping");
        return;
    };
    for count in [1, 6, 7] {
        let layers = colours(&gpu, count, TextureUse::Color, (2, 2));
        let last = colour(count - 1);
        for picks in ["i32(own_layers) - 1", "i32(own_layers)", "100"] {
            let custom = bands(count, picks, 1);
            let made = material(&mut gpu, &custom, &with_layers(&[&layers]));
            let p = row(&mut gpu, 1, &made, (0.0, 1.0), 0.0)[0];
            assert!(
                within(p, [last[0], last[1], last[2]], 1),
                "{picks} of {count}: {p:?}, not {last:?}"
            );
        }
    }
}

#[test]
fn materials_of_layers_pictures_and_nothing_draw_in_one_frame() {
    let Some(mut gpu) = gpu() else {
        eprintln!("no adapter: skipping");
        return;
    };
    let plain = unlit(&mut gpu.renderer);
    let layers = colours(&gpu, 3, TextureUse::Color, (2, 2));
    let first = material(&mut gpu, &bands(3, "band", 4), &with_layers(&[&layers]));
    let picture_of = |colour: [u8; 4]| strip(&gpu, &[colour]);
    let (a, b) = (picture_of([200, 40, 0, 255]), picture_of([0, 40, 200, 255]));
    let pictures = shading(
        "fn surface(in: SurfaceInput) -> Surface {\n    var s = standard_surface(in);\n    s.base_color = select(textureSample(a, surface_sampler, in.uv), textureSample(b, surface_sampler, in.uv), in.uv.x > 0.5).rgb;\n    return s;\n}\n",
        &[],
        &["a", "b"],
        SurfaceLighting::Unlit,
    );
    let colour_space = fanalor_render::render3d::TextureSpace::Color;
    let second = material(
        &mut gpu,
        &pictures,
        &with_custom(&[(&a, colour_space), (&b, colour_space)]),
    );
    // Layers in another slot: a third layout of the group.
    let mixed = shading_of(
        "fn surface(in: SurfaceInput) -> Surface {\n    var s = standard_surface(in);\n    s.base_color = textureSample(a, surface_sampler, in.uv).rgb + textureSample(own, surface_sampler, in.uv, 2).rgb;\n    return s;\n}\n",
        &[],
        &[CustomSlot::picture("a"), CustomSlot::layers("own", 3)],
        SurfaceLighting::Unlit,
    );
    let mut images = with_custom(&[(&b, colour_space)]);
    images.custom[1] = Some(CustomImage::Layers(&layers));
    let third = material(&mut gpu, &mixed, &images);
    // A 4-pixel square each, 16 pixels across.
    let square = Mesh3D::new(&gpu.device, &gpu.queue, "square", &square(0.5)).expect("a square");
    let drawn: Vec<Draw<'_>> = [&plain, &first, &second, &third]
        .iter()
        .enumerate()
        .map(|(i, &material)| Draw {
            mesh: &square,
            material,
            instances: vec![scaled(
                Vec3::new(i as f32 * 4.0 - 6.0, 0.0, -5.0),
                Quat::IDENTITY,
                Vec3::new(4.0, 1.0, 1.0),
                WHITE,
            )],
        })
        .collect();
    let view = columns_view(16);
    let pixels = picture(&mut gpu, (16, 1), view, Lighting3D::DARK, &drawn);
    let sum = |a: u8, b: u8| encode(decode(a) + decode(b));
    let (blue, two) = ([0, 40, 200, 255], colour(2));
    for (x, p) in pixels.iter().enumerate() {
        let want = match (x / 4, x % 4) {
            (0, _) => [255; 4],
            (1, band) => colour((band as u32).min(2)),
            (2, 0 | 1) => [200, 40, 0, 255],
            (2, _) => blue,
            _ => std::array::from_fn(|c| sum(blue[c], two[c])),
        };
        assert!(
            within(*p, [want[0], want[1], want[2]], 1),
            "pixel {x}: {p:?}, not {want:?}"
        );
    }
    assert_eq!(gpu.renderer.context().uncaptured_errors(), 0);
}

#[test]
fn a_slot_with_nothing_or_the_other_kind_in_it_is_white() {
    let Some(mut gpu) = gpu() else {
        eprintln!("no adapter: skipping");
        return;
    };
    let red = strip(&gpu, &[[255, 0, 0, 255]]);
    let layers = colours(&gpu, 2, TextureUse::Color, (2, 2));
    let reads_layers = bands(2, "band", 2);
    let reads_one = shading(
        "fn surface(in: SurfaceInput) -> Surface {\n    var s = standard_surface(in);\n    s.base_color = textureSample(own, surface_sampler, in.uv).rgb;\n    return s;\n}\n",
        &[],
        &["own"],
        SurfaceLighting::Unlit,
    );
    let picture = SurfaceTextures {
        custom: [Some(CustomImage::color(&red)), None, None, None],
        ..SurfaceTextures::NONE
    };
    for (custom, textures) in [
        (&reads_layers, SurfaceTextures::NONE),
        (&reads_layers, picture),
        (&reads_one, with_layers(&[&layers])),
    ] {
        let made = material(&mut gpu, custom, &textures);
        let pixels = row(&mut gpu, 2, &made, (0.0, 1.0), 0.0);
        assert!(pixels.iter().all(|p| within(*p, [255; 3], 0)), "{pixels:?}");
        let layouts = gpu.renderer.surface_layouts().clone();
        let surface = StandardSurface::UNLIT;
        assert!(made.is_current(&layouts, &surface, &textures, Some(custom)));
    }
    assert_eq!(gpu.renderer.context().uncaptured_errors(), 0);
}

/// Each layer's smaller levels are of its own picture: seen from so far that
/// a texel is a whole one, it is that picture's mean and nothing of its
/// neighbour's.
#[test]
fn a_layer_seen_from_far_is_the_mean_of_its_own_picture() {
    let Some(mut gpu) = gpu() else {
        eprintln!("no adapter: skipping");
        return;
    };
    let checker = |a: u8, b: u8| -> Vec<u8> {
        (0..64u32)
            .flat_map(|i| {
                let v = if (i % 8 + i / 8) % 2 == 0 { a } else { b };
                [v, v, v, 255]
            })
            .collect()
    };
    let pairs = [(0, 255), (40, 90), (200, 210)];
    let pixels: Vec<Vec<u8>> = pairs.iter().map(|&(a, b)| checker(a, b)).collect();
    let layers = layered(&gpu, TextureUse::Color, (8, 8), &pixels);
    // Three pixels, each across eight of the texture's whole.
    let far = shading_of(
        "fn surface(in: SurfaceInput) -> Surface {\n    var s = standard_surface(in);\n    s.base_color = textureSample(own, surface_sampler, in.uv * 24.0, i32(in.uv.x * 3.0)).rgb;\n    return s;\n}\n",
        &[],
        &[CustomSlot::layers("own", 3)],
        SurfaceLighting::Unlit,
    );
    let made = material(&mut gpu, &far, &with_layers(&[&layers]));
    let got = row(&mut gpu, 3, &made, (0.0, 1.0), 0.0);
    for (p, (a, b)) in got.iter().zip(pairs) {
        let mean = encode((decode(a) + decode(b)) / 2.0);
        assert!(within(*p, [mean; 3], 1), "{a} and {b}: {p:?}, not {mean}");
    }
}

#[test]
fn a_layer_written_again_makes_its_material_stale() {
    let Some(mut gpu) = gpu() else {
        eprintln!("no adapter: skipping");
        return;
    };
    let mut layers = colours(&gpu, 6, TextureUse::Color, (1, 1));
    let custom = bands(6, "band", 6);
    let made = material(&mut gpu, &custom, &with_layers(&[&layers]));
    let layouts = gpu.renderer.surface_layouts().clone();
    let current = |made: &SurfaceMaterial3D, layers: &LayeredTexture| {
        let textures = with_layers(&[layers]);
        made.is_current(&layouts, &StandardSurface::UNLIT, &textures, Some(&custom))
    };
    assert!(current(&made, &layers));
    let texel = |rgba: [u8; 4]| DecodedImage {
        rgba: rgba.to_vec(),
        width: 1,
        height: 1,
    };
    let black = texel([0, 0, 0, 255]);
    layers
        .write(&gpu.queue, 5, &black, &[])
        .expect("the last, and the one GL needs after it");
    assert!(!current(&made, &layers), "another picture in its last");
    let made = material(&mut gpu, &custom, &with_layers(&[&layers]));
    let pixels = row(&mut gpu, 6, &made, (0.0, 1.0), 0.0);
    assert!(within(pixels[5], [0; 3], 0), "{:?}", pixels[5]);
    let kept = colour(4);
    assert!(within(pixels[4], [kept[0], kept[1], kept[2]], 1));
}

#[test]
fn what_does_not_fit_is_refused() {
    let Some(gpu) = gpu() else {
        eprintln!("no adapter: skipping");
        return;
    };
    let new =
        |size, layers| LayeredTexture::new(&gpu.device, "refused", TextureUse::Color, size, layers);
    assert!(matches!(
        new((2, 2), 0),
        Err(TextureError::Layers { layers: 0, .. })
    ));
    assert!(matches!(
        new((2, 2), 257),
        Err(TextureError::Layers { max: 256, .. })
    ));
    assert!(matches!(new((0, 2), 1), Err(TextureError::Size { .. })));
    let mut two = new((2, 2), 2).expect("made");
    let image = |width, height| DecodedImage {
        rgba: vec![9; (width * height * 4) as usize],
        width,
        height,
    };
    let write = |two: &mut LayeredTexture, layer, image: &DecodedImage, levels: &[DecodedImage]| {
        two.write(&gpu.queue, layer, image, levels)
    };
    let one = [image(1, 1)];
    assert!(write(&mut two, 1, &image(2, 2), &one).is_ok());
    assert!(
        write(&mut two, 2, &image(2, 2), &one).is_err(),
        "no such layer"
    );
    assert!(
        write(&mut two, 0, &image(4, 4), &one).is_err(),
        "another size"
    );
    assert!(
        write(&mut two, 0, &image(2, 2), &[]).is_err(),
        "a level short"
    );
    let mut short = image(2, 2);
    short.rgba.pop();
    assert!(write(&mut two, 0, &short, &one).is_err(), "a byte short");
}
