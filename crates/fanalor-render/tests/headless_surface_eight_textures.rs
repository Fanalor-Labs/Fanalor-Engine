//! A surface material with more than four textures of its own, in pixels:
//! each of the eight read by its name, beside materials that name four or
//! none and bind no more than those did.

mod common;

use common::custom::*;
use common::surface::*;
use common::*;
use fanalor_render::glam::{Quat, Vec3};
use fanalor_render::render3d::{
    CustomImage, CustomShading, Lighting3D, Mesh3D, StandardSurface, SurfaceLighting,
    SurfaceMaterial3D, SurfaceTextures, TextureSpace, MAX_CUSTOM_TEXTURES,
};
use fanalor_render::Texture;

const NAMES: [&str; MAX_CUSTOM_TEXTURES] = ["t0", "t1", "t2", "t3", "t4", "t5", "t6", "t7"];

/// One flat colour a slot, no two alike.
const COLOURS: [[u8; 4]; MAX_CUSTOM_TEXTURES] = [
    [255, 0, 0, 255],
    [0, 255, 0, 255],
    [0, 0, 255, 255],
    [255, 255, 0, 255],
    [255, 0, 255, 255],
    [0, 255, 255, 255],
    [255, 128, 0, 255],
    [40, 90, 200, 255],
];

/// Unlit, its square's width in `count` bands, each its own texture's.
fn bands(count: usize) -> CustomShading {
    let samples: String = (0..count)
        .map(|i| {
            format!(
                "    s.base_color += textureSample(t{i}, surface_sampler, in.uv).rgb * f32(i32(in.uv.x * {count}.0) == {i});\n"
            )
        })
        .collect();
    let source = format!(
        "fn surface(in: SurfaceInput) -> Surface {{\n    var s = standard_surface(in);\n    s.base_color = vec3<f32>(0.0);\n{samples}    return s;\n}}\n"
    );
    shading(&source, &[], &NAMES[..count], SurfaceLighting::Unlit)
}

/// `images` split as a material takes them: its first four, then the rest.
fn split<'a>(images: &[CustomImage<'a>]) -> (SurfaceTextures<'a>, Vec<Option<CustomImage<'a>>>) {
    let first = std::array::from_fn(|i| images.get(i).copied());
    let more = images.iter().skip(4).copied().map(Some).collect();
    let textures = SurfaceTextures {
        custom: first,
        ..SurfaceTextures::NONE
    };
    (textures, more)
}

fn material(
    gpu: &mut Gpu,
    custom: &CustomShading,
    images: &[CustomImage<'_>],
) -> SurfaceMaterial3D {
    let (first, more) = split(images);
    gpu.renderer.custom_surface_material_with_more(
        &StandardSurface::UNLIT,
        &first,
        &more,
        Some(custom),
    )
}

#[test]
fn each_of_eight_textures_is_read_as_its_own() {
    let Some(mut gpu) = gpu() else {
        eprintln!("no adapter: skipping");
        return;
    };
    let textures: Vec<Texture> = COLOURS.iter().map(|&c| strip(&gpu, &[c])).collect();
    let images: Vec<CustomImage<'_>> = textures
        .iter()
        .map(|texture| CustomImage {
            texture,
            space: TextureSpace::Color,
        })
        .collect();
    let custom = bands(8);
    let eight = material(&mut gpu, &custom, &images);
    let pixels = row(&mut gpu, 8, &eight, (0.0, 1.0), 0.0);
    for (slot, (p, c)) in pixels.iter().zip(COLOURS).enumerate() {
        assert!(
            within(*p, [c[0], c[1], c[2]], 1),
            "slot {slot}: {p:?}, {c:?}"
        );
    }
    // The eighth as numbers: its bytes, not decoded from sRGB.
    let mut data = images.clone();
    data[7].space = TextureSpace::Data;
    let eight = material(&mut gpu, &custom, &data);
    let last = row(&mut gpu, 8, &eight, (0.0, 1.0), 0.0)[7];
    let raw = |byte: u8| encode(f32::from(byte) / 255.0);
    assert!(within(last, [raw(40), raw(90), raw(200)], 1), "{last:?}");
    // One with no image is white, as a standard slot left empty is.
    let eight = material(&mut gpu, &custom, &images[..7]);
    let last = row(&mut gpu, 8, &eight, (0.0, 1.0), 0.0)[7];
    assert!(within(last, [255; 3], 0), "{last:?}");
}

#[test]
fn a_material_of_four_binds_four_and_draws_beside_one_of_eight() {
    let Some(mut gpu) = gpu() else {
        eprintln!("no adapter: skipping");
        return;
    };
    let textures: Vec<Texture> = COLOURS.iter().map(|&c| strip(&gpu, &[c])).collect();
    let images: Vec<CustomImage<'_>> = textures
        .iter()
        .map(|texture| CustomImage {
            texture,
            space: TextureSpace::Color,
        })
        .collect();
    let plain = unlit(&mut gpu.renderer);
    let four = material(&mut gpu, &bands(4), &images[..4]);
    let eight = material(&mut gpu, &bands(8), &images);
    // Five is the first past them, and takes the larger group.
    let five = material(&mut gpu, &bands(5), &images[..5]);
    let more = [&plain, &four, &five, &eight].map(|m| m.more_views().len());
    assert_eq!(more, [0, 0, 4, 4]);
    // One frame of the four, one 8-pixel square each, the larger group
    // between two of the smaller: 32 pixels across.
    let square = Mesh3D::new(&gpu.device, &gpu.queue, "square", &square(0.5)).expect("a square");
    let drawn: Vec<Draw<'_>> = [&plain, &eight, &four, &five]
        .iter()
        .enumerate()
        .map(|(i, &material)| Draw {
            mesh: &square,
            material,
            instances: vec![scaled(
                Vec3::new(i as f32 * 8.0 - 12.0, 0.0, -5.0),
                Quat::IDENTITY,
                Vec3::new(8.0, 1.0, 1.0),
                WHITE,
            )],
        })
        .collect();
    let pixels = picture(
        &mut gpu,
        (32, 1),
        columns_view(32),
        Lighting3D::DARK,
        &drawn,
    );
    for (x, p) in pixels.iter().enumerate() {
        let column = x % 8;
        let want = match x / 8 {
            0 => [255; 4],
            1 => COLOURS[column],
            2 => COLOURS[(2 * column + 1) * 4 / 16],
            _ => COLOURS[(2 * column + 1) * 5 / 16],
        };
        assert!(
            within(*p, [want[0], want[1], want[2]], 1),
            "pixel {x}: {p:?}, {want:?}"
        );
    }
}

#[test]
fn a_change_of_the_eighth_image_makes_the_material_stale() {
    let Some(mut gpu) = gpu() else {
        eprintln!("no adapter: skipping");
        return;
    };
    let old = strip(&gpu, &[COLOURS[0]]);
    let new = strip(&gpu, &[COLOURS[1]]);
    let custom = bands(8);
    let images = |last| {
        let image = |texture| CustomImage {
            texture,
            space: TextureSpace::Color,
        };
        let mut images = vec![image(&old); 8];
        images[7] = image(last);
        images
    };
    let made = material(&mut gpu, &custom, &images(&old));
    let layouts = gpu.renderer.surface_layouts().clone();
    let current = |last| {
        let images = images(last);
        let (first, more) = split(&images);
        made.is_current_with_more(
            &layouts,
            &StandardSurface::UNLIT,
            &first,
            &more,
            Some(&custom),
        )
    };
    assert!(current(&old));
    assert!(!current(&new), "the eighth is another image");
}
