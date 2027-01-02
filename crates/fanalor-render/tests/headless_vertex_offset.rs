//! A surface material's `vertex_offset()` in pixels (#259): it moves a
//! mesh the same in every pass that draws it — the colour, the shadow
//! map, the editor's ID pass — reads its uniforms, the time and what it is
//! handed, and a material without it, or with one of zero, draws the
//! standard's pixels exactly.

mod common;

use common::custom::*;
use common::shadows::*;
use common::surface::{save, WHITE};
use common::*;
use fanalor_render::glam::{Quat, UVec2, Vec2, Vec3};
use fanalor_render::material::Uniform;
use fanalor_render::render3d::{
    CustomImage, CustomSlot, IdScene3D, Mesh3D, MeshDraw3D, PickWindow, StandardSurface,
    SurfaceLighting, SurfaceMaterial3D, SurfaceTextures, TextureSpace, Winding, PICK_NONE,
};
use fanalor_render::texture::TextureUse;

/// The standard surface, then the hook.
const STANDARD: &str =
    "fn surface(in: SurfaceInput) -> Surface {\n    return standard_surface(in);\n}\n";

/// A surface drawing the standard block, moved by `offset` — a WGSL
/// expression of `in` and `material`.
fn moved(offset: &str) -> String {
    format!(
        "{STANDARD}\nfn vertex_offset(in: VertexInput) -> vec3<f32> {{\n    return {offset};\n}}\n"
    )
}

/// A lit custom material of `source`, its `shift` uniform `shift`.
fn lit(gpu: &mut Gpu, source: &str, shift: f32) -> SurfaceMaterial3D {
    let custom = shading(
        source,
        &[("shift", Uniform::Float(shift))],
        &[],
        SurfaceLighting::Lit,
    );
    gpu.renderer.custom_surface_material(
        &StandardSurface::DEFAULT,
        &SurfaceTextures::NONE,
        Some(&custom),
    )
}

/// The top-down shadow scene of `headless_shadows3d`: a 20 m ground, and a
/// unit cube 3 m up over `x` drawn through `material`, the sun casting it
/// along −X.
fn cube_and_shadow(gpu: &mut Gpu, x: f32, material: &SurfaceMaterial3D) -> Vec<[u8; 4]> {
    let plane = Mesh3D::new(&gpu.device, &gpu.queue, "plane", &square(1.0)).expect("a mesh");
    let cube = Mesh3D::new(&gpu.device, &gpu.queue, "cube", &cube()).expect("a mesh");
    let ground_material = white(&mut gpu.renderer);
    let direction = Vec3::new(-0.5, -1.0, 0.0).normalize();
    let view = top_down(CENTER_X, 0.0, 10.0, HALF);
    let lighting = sun(direction, &view, Some(one_cascade()), 1024);
    let bodies = [
        Body {
            mesh: &plane,
            material: &ground_material,
            instances: vec![ground(Vec3::ZERO, 20.0)],
            casts: true,
        },
        Body {
            mesh: &cube,
            material,
            instances: vec![instance(Vec3::new(x, 3.0, 0.0), Quat::IDENTITY, 1.0, WHITE)],
            casts: true,
        },
    ];
    shot(gpu, SIZE, view, lighting, &bodies)
}

/// How many pixels of `a` and `b` differ.
fn differing(a: &[[u8; 4]], b: &[[u8; 4]]) -> usize {
    a.iter().zip(b).filter(|(a, b)| a != b).count()
}

#[test]
fn a_moved_cube_and_its_shadow_are_the_cube_drawn_where_it_was_moved_to() {
    let Some(mut gpu) = gpu() else {
        eprintln!("skipped: no adapter");
        return;
    };
    let standard = white(&mut gpu.renderer);
    let there = cube_and_shadow(&mut gpu, 0.0, &standard);
    let here = cube_and_shadow(&mut gpu, -1.0, &standard);
    assert!(
        differing(&there, &here) > 1000,
        "a metre apart, the cube and its shadow move"
    );
    // Placed at −1, moved a metre along +X by a uniform the vertex stage
    // reads: the colour pass and the shadow map both see it at 0, pixel
    // for pixel — a shadow left behind, or a cube moved without its
    // shadow, would differ by hundreds.
    let shifted = lit(&mut gpu, &moved("vec3<f32>(material.shift, 0.0, 0.0)"), 1.0);
    let moved = cube_and_shadow(&mut gpu, -1.0, &shifted);
    save("vertex_offset_shadow", SIZE, SIZE, &moved);
    assert_eq!(
        differing(&moved, &there),
        0,
        "drawn and cast where it was moved to"
    );
}

#[test]
fn a_zero_offset_draws_the_standard_s_pixels_exactly() {
    let Some(mut gpu) = gpu() else {
        eprintln!("skipped: no adapter");
        return;
    };
    let standard = white(&mut gpu.renderer);
    let still = lit(&mut gpu, STANDARD, 0.0);
    let zero = lit(&mut gpu, &moved("vec3<f32>(material.shift, 0.0, 0.0)"), 0.0);
    let want = cube_and_shadow(&mut gpu, -0.75, &standard);
    for material in [&still, &zero] {
        let got = cube_and_shadow(&mut gpu, -0.75, material);
        assert_eq!(differing(&got, &want), 0);
    }
}

/// Which of `pixels` are drawn (not the black clear).
fn covered(pixels: &[[u8; 4]]) -> Vec<usize> {
    pixels
        .iter()
        .enumerate()
        .filter(|(_, p)| p[0] > 0)
        .map(|(x, _)| x)
        .collect()
}

/// An unlit white custom material of `source`, its `speed` uniform
/// `speed`.
fn unlit_moved(gpu: &mut Gpu, source: &str, speed: f32) -> SurfaceMaterial3D {
    let custom = shading(
        source,
        &[("speed", Uniform::Float(speed))],
        &[],
        SurfaceLighting::Unlit,
    );
    gpu.renderer.custom_surface_material(
        &StandardSurface::UNLIT,
        &SurfaceTextures::NONE,
        Some(&custom),
    )
}

#[test]
fn the_hook_reads_the_time_its_uniforms_and_where_the_vertex_is() {
    let Some(mut gpu) = gpu() else {
        eprintln!("skipped: no adapter");
        return;
    };
    // Eight 1 m columns, pixel x's centre at x − 3.5; a square 2 m wide
    // (a quarter of 8) at 0 covers columns 3 and 4.
    let plain = unlit_moved(&mut gpu, STANDARD, 0.0);
    assert_eq!(covered(&row(&mut gpu, 8, &plain, (0.0, 0.25), 0.0)), [3, 4]);
    // Half a metre a second: 2 m at 4 s, and the hour wraps.
    let timed = unlit_moved(
        &mut gpu,
        &moved("vec3<f32>(material.speed * in.time, 0.0, 0.0)"),
        0.5,
    );
    for (time, want) in [
        (0.0, [3, 4]),
        (4.0, [5, 6]),
        (3604.0, [5, 6]),
        (-0.0, [3, 4]),
    ] {
        assert_eq!(
            covered(&row(&mut gpu, 8, &timed, (0.0, 0.25), time)),
            want,
            "at {time} s"
        );
    }
    // From its instance's origin, doubled: 4 m wide about the origin,
    // wherever the square is.
    let doubled = unlit_moved(&mut gpu, &moved("in.world - in.origin"), 0.0);
    assert_eq!(
        covered(&row(&mut gpu, 8, &doubled, (0.0, 0.25), 0.0)),
        [2, 3, 4, 5]
    );
    assert_eq!(
        covered(&row(&mut gpu, 8, &doubled, (-1.0, 0.25), 0.0)),
        [1, 2, 3, 4]
    );
    // Its place in the mesh — ±0.5 — added to a 3 m square's: 4 m.
    let local = unlit_moved(&mut gpu, &moved("in.local"), 0.0);
    assert_eq!(
        covered(&row(&mut gpu, 8, &local, (0.0, 0.375), 0.0)),
        [2, 3, 4, 5]
    );
    // Along its normal (+Z, a metre toward the view, unseen) and by its
    // UV: its left edge (u 0) a metre right, its right edge (u 1) two —
    // from −1..1 to 0..3.
    let uv = unlit_moved(
        &mut gpu,
        &moved("vec3<f32>(in.normal.z + in.uv.x, 0.0, in.normal.z)"),
        0.0,
    );
    assert_eq!(covered(&row(&mut gpu, 8, &uv, (0.0, 0.25), 0.0)), [4, 5, 6]);
}

#[test]
fn the_id_pass_picks_a_moved_mesh_where_it_was_moved_to() {
    let Some(mut gpu) = gpu() else {
        eprintln!("skipped: no adapter");
        return;
    };
    // Moved 3 m right by its uniform.
    let moved_material = unlit_moved(&mut gpu, &moved("vec3<f32>(material.speed, 0.0, 0.0)"), 3.0);
    picked_in_the_middle(&mut gpu, &moved_material);
}

#[test]
fn the_hook_reads_a_layer_of_the_fourth_texture_in_every_pass() {
    let Some(mut gpu) = gpu() else {
        eprintln!("skipped: no adapter");
        return;
    };
    let pixels = [[0, 0, 0, 255], [255; 4]].map(|texel| texel.to_vec());
    let full = layered(&gpu, TextureUse::Data, (1, 1), &pixels);
    let push = |metres: &str| {
        shading_of(
            &moved(&format!(
                "vec3<f32>(textureSampleLevel(push, surface_sampler, in.uv, 1, 0.0).r * {metres}, 0.0, 0.0)"
            )),
            &[],
            &[
                CustomSlot::picture("b1"),
                CustomSlot::picture("b2"),
                CustomSlot::picture("b3"),
                CustomSlot::layers("push", 2),
            ],
            SurfaceLighting::Unlit,
        )
    };
    let textures = SurfaceTextures {
        custom: [None, None, None, Some(CustomImage::Layers(&full))],
        ..SurfaceTextures::NONE
    };
    let mut material = |metres| {
        gpu.renderer.custom_surface_material(
            &StandardSurface::UNLIT,
            &textures,
            Some(&push(metres)),
        )
    };
    let (two, three) = (material("2.0"), material("3.0"));
    assert_eq!(covered(&row(&mut gpu, 8, &two, (0.0, 0.25), 0.0)), [5, 6]);
    picked_in_the_middle(&mut gpu, &three);
}

/// A cube 3 m ahead and 3 m left, out of the 60° view's middle, drawn
/// with a material moving it 3 m right: picked at the centre.
fn picked_in_the_middle(gpu: &mut Gpu, moved_material: &SurfaceMaterial3D) {
    let mesh = Mesh3D::new(&gpu.device, &gpu.queue, "cube", &cube()).expect("a cube");
    let view = looking_down_minus_z(60.0, None);
    let instances = [instance(
        Vec3::new(-3.0, 0.0, -3.0),
        Quat::IDENTITY,
        1.0,
        RED,
    )];
    let draws = [MeshDraw3D {
        mesh: &mesh,
        material: moved_material,
        instances: 0..1,
        winding: Winding::CounterClockwise,
        skin: None,
    }];
    let scene = IdScene3D {
        view,
        instances: &instances,
        ids: &[7],
        draws: &draws,
        time: 0.0,
        skins: &[],
    };
    let window = PickWindow::new(Vec2::new(32.0, 32.0), UVec2::splat(64)).expect("inside");
    assert!(gpu.renderer.pick_3d(&scene, window, 1), "not busy");
    let mut answer = None;
    for _ in 0..100 {
        gpu.renderer
            .context()
            .poll(fanalor_render::wgpu::PollType::wait_indefinitely())
            .expect("the device answers");
        if let Some(pixels) = gpu.renderer.picked_3d() {
            answer = Some(pixels.expect("the readback maps"));
            break;
        }
    }
    let pixels = answer.expect("the pick came back");
    let (_, texel) = pixels.nearest().expect("something under the centre");
    assert_eq!(texel.id, 7, "the moved cube");
    assert_ne!(texel.id, PICK_NONE);
}

#[test]
fn the_hook_samples_the_material_s_own_texture_in_the_vertex_stage() {
    let Some(mut gpu) = gpu() else {
        eprintln!("skipped: no adapter");
        return;
    };
    // A data texel of 255 — 1.0 — doubled: 2 m along +X.
    let full = common::surface::strip(&gpu, &[[255, 255, 255, 255]]);
    let custom = shading(
        &moved(
            "vec3<f32>(textureSampleLevel(push, surface_sampler, in.uv, 0.0).r * 2.0, 0.0, 0.0)",
        ),
        &[],
        &["push"],
        SurfaceLighting::Unlit,
    );
    let material = gpu.renderer.custom_surface_material(
        &StandardSurface::UNLIT,
        &with_custom(&[(&full, TextureSpace::Data)]),
        Some(&custom),
    );
    assert_eq!(
        covered(&row(&mut gpu, 8, &material, (0.0, 0.25), 0.0)),
        [5, 6]
    );
}

#[test]
fn the_hook_reads_the_standard_block_and_textures_in_the_vertex_stage() {
    let Some(mut gpu) = gpu() else {
        eprintln!("skipped: no adapter");
        return;
    };
    // The base colour's white texel (1.0) times the roughness (0.5) times
    // the normal scale (4.0): 2 m along +X. Without the standard
    // block and textures in the vertex stage the GPU refuses the pipeline
    // and the standard draws the square where it was, at [3, 4].
    let white = common::surface::strip(&gpu, &[[255, 255, 255, 255]]);
    let custom = shading(
        &moved(
            "vec3<f32>(textureSampleLevel(base_color_texture, surface_sampler, in.uv, 0.0).r \
             * standard.factors.y * standard.factors.z, 0.0, 0.0)",
        ),
        &[],
        &[],
        SurfaceLighting::Unlit,
    );
    let standard = StandardSurface {
        roughness: 0.5,
        normal_scale: 4.0,
        ..StandardSurface::UNLIT
    };
    let textures = SurfaceTextures {
        base_color: Some(&white),
        ..SurfaceTextures::NONE
    };
    let material = gpu
        .renderer
        .custom_surface_material(&standard, &textures, Some(&custom));
    assert_eq!(
        covered(&row(&mut gpu, 8, &material, (0.0, 0.25), 0.0)),
        [5, 6]
    );
}
