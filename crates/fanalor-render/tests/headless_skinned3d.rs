//! Skinned meshes on a headless device (stage 155): a two-joint strip
//! drawn bent where the CPU reference puts it, two copies of one mesh each
//! posed by its own palette in one frame, the ID pass picking the strip by
//! its posed pixels and not its rest pose's, and the shadow pass casting
//! it posed.

mod common;

use common::custom::shading_of;
use common::shadows::{shadow_layer, sun};
use common::*;
use fanalor_render::glam::{Affine3A, Quat, UVec2, Vec2, Vec3};
use fanalor_render::render3d::{
    deform, CustomSlot, IdScene3D, Instance3D, JointPalette3D, LampCasters3D, Lighting3D, Look3D,
    Mesh3D, MeshData3D, MeshDraw3D, Overlay3D, PickPixels, PickWindow, Scene3D, ShadowCasters3D,
    ShadowSettings3D, SkinVertex3D, StandardSurface, SurfaceLighting, SurfaceMaterial3D,
    SurfaceTextures, Vertex3D, View3D, Winding, MAX_CASCADES, PICK_NONE, SHADOW_CLEAR,
};
use fanalor_render::{read_rgba8, Filter, Layer, RenderTarget};

const SIZE: u32 = 64;

/// A strip from x = 0 to 2, 0.4 tall, facing +z: joint 0 holds x ≤ 0.5,
/// joint 1 x ≥ 1.5, the two share the vertices at x = 1.
fn strip() -> MeshData3D {
    let shares = [(0.0, 0.0), (0.5, 0.0), (1.0, 0.5), (1.5, 1.0), (2.0, 1.0)];
    let mut mesh = MeshData3D::default();
    for (x, w1) in shares {
        for y in [-0.2, 0.2] {
            mesh.vertices.push(Vertex3D {
                position: [x, y, 0.0],
                normal: [0.0, 0.0, 1.0],
                uv: [0.0; 2],
                tangent: [1.0, 0.0, 0.0, 1.0],
            });
            mesh.skin
                .push(SkinVertex3D::new([0, 1, 0, 0], [1.0 - w1, w1, 0.0, 0.0]));
        }
    }
    for i in 0..4u32 {
        let (a, b, c, d) = (2 * i, 2 * i + 1, 2 * i + 2, 2 * i + 3);
        mesh.indices.extend([a, c, b, b, c, d]);
    }
    mesh
}

/// Joint 1 (bound at x = 1) turned by `angle` about z.
fn bent(angle: f32) -> JointPalette3D {
    let inverse_bind = Affine3A::from_translation(Vec3::new(-1.0, 0.0, 0.0));
    let posed =
        Affine3A::from_rotation_translation(Quat::from_rotation_z(angle), Vec3::new(1.0, 0.0, 0.0));
    JointPalette3D::new(&[Affine3A::IDENTITY, posed * inverse_bind]).expect("two joints")
}

/// The pixel `point` lands on through `view`, in a `SIZE`² picture.
fn pixel(view: &View3D, point: Vec3) -> (i32, i32) {
    let clip = view.view_projection() * point.extend(1.0);
    let ndc = clip / clip.w;
    let x = (ndc.x * 0.5 + 0.5) * SIZE as f32;
    let y = (0.5 - ndc.y * 0.5) * SIZE as f32;
    (x as i32, y as i32)
}

fn draw<'a>(
    mesh: &'a Mesh3D,
    material: &'a SurfaceMaterial3D,
    instance: u32,
    skin: Option<u32>,
) -> MeshDraw3D<'a> {
    MeshDraw3D {
        mesh,
        material,
        instances: instance..instance + 1,
        winding: Winding::CounterClockwise,
        skin,
    }
}

fn picture(
    gpu: &mut Gpu,
    view: View3D,
    instances: &[Instance3D],
    draws: &[MeshDraw3D<'_>],
    skins: &[JointPalette3D],
) -> Vec<[u8; 4]> {
    let format = gpu.renderer.context().format();
    let target = RenderTarget::new(&gpu.device, "skinned", format, SIZE, SIZE, Filter::Linear);
    let scene = Scene3D {
        view,
        instances,
        draws,
        particles: fanalor_render::render3d::ParticleDraws3D::NONE,
        decals: fanalor_render::render3d::Decals3D::NONE,
        skins,
        clear: CLEAR,
        lighting: Lighting3D::DARK,
        time: 0.0,
        casters: ShadowCasters3D::NONE,
        environment: None,
        overlay: Overlay3D::NONE,
    };
    gpu.renderer
        .render_3d_into(&target, &scene, &Look3D::NEUTRAL, Layer::EMPTY);
    read_rgba8(gpu.renderer.context(), target.texture(), SIZE, SIZE)
        .expect("the GPU hands the copy back")
        .as_chunks::<4>()
        .0
        .to_vec()
}

fn at(pixels: &[[u8; 4]], (x, y): (i32, i32)) -> [u8; 4] {
    pixels[y as usize * SIZE as usize + x as usize]
}

#[test]
fn a_skinned_strip_is_drawn_where_the_cpu_reference_bends_it() {
    let Some(mut gpu) = gpu() else {
        eprintln!("no adapter: skipping");
        return;
    };
    let data = strip();
    let mesh = Mesh3D::new(&gpu.device, &gpu.queue, "strip", &data).expect("a skinned mesh");
    assert!(mesh.skin().is_some());
    let material = unlit(&mut gpu.renderer);
    let view = looking_down_minus_z(60.0, None);
    let place = Vec3::new(-1.0, -0.5, -4.0);
    let instances = [instance(place, Quat::IDENTITY, 1.0, RED)];
    let palette = bent(std::f32::consts::FRAC_PI_2);
    // The CPU reference: the tip's middle turned up to (1, 1).
    let posed = deform(&data.vertices, &data.skin, &palette);
    let tip = (posed[8] + posed[9]) * 0.5;
    assert!(tip.abs_diff_eq(Vec3::new(1.0, 1.0, 0.0), 1e-4), "{tip}");
    let skinned = picture(
        &mut gpu,
        view,
        &instances,
        &[draw(&mesh, &material, 0, Some(0))],
        std::slice::from_ref(&palette),
    );
    let posed_tip = pixel(&view, place + tip - Vec3::Y * 0.1);
    let rest_tip = pixel(&view, place + Vec3::new(1.9, 0.0, 0.0));
    let root = pixel(&view, place + Vec3::new(0.2, 0.0, 0.0));
    assert!(is_red(at(&skinned, posed_tip)), "the tip, raised");
    assert!(!is_red(at(&skinned, rest_tip)), "not where it rests");
    assert!(is_red(at(&skinned, root)), "the root, held by joint 0");
    // Drawn rigid (no palette named), it lies where it was bound.
    let rigid = picture(
        &mut gpu,
        view,
        &instances,
        &[draw(&mesh, &material, 0, None)],
        &[],
    );
    assert!(is_red(at(&rigid, rest_tip)));
    assert!(!is_red(at(&rigid, posed_tip)));
}

#[test]
fn each_skin_binds_its_own_palette_in_one_frame() {
    let Some(mut gpu) = gpu() else {
        eprintln!("no adapter: skipping");
        return;
    };
    let data = strip();
    let mesh = Mesh3D::new(&gpu.device, &gpu.queue, "strip", &data).expect("a skinned mesh");
    let material = unlit(&mut gpu.renderer);
    let view = looking_down_minus_z(60.0, None);
    // One strip bent up on the left, a copy bent down on the right.
    let left = Vec3::new(-1.8, 0.0, -4.0);
    let right = Vec3::new(0.2, 0.0, -4.0);
    let instances = [
        instance(left, Quat::IDENTITY, 1.0, RED),
        instance(right, Quat::IDENTITY, 1.0, GREEN),
    ];
    let palettes = [
        bent(std::f32::consts::FRAC_PI_2),
        bent(-std::f32::consts::FRAC_PI_2),
    ];
    let shot = picture(
        &mut gpu,
        view,
        &instances,
        &[
            draw(&mesh, &material, 0, Some(0)),
            draw(&mesh, &material, 1, Some(1)),
        ],
        &palettes,
    );
    assert!(is_red(at(
        &shot,
        pixel(&view, left + Vec3::new(1.0, 0.9, 0.0))
    )));
    assert!(is_green(at(
        &shot,
        pixel(&view, right + Vec3::new(1.0, -0.9, 0.0))
    )));
    assert!(!is_green(at(
        &shot,
        pixel(&view, right + Vec3::new(1.0, 0.9, 0.0))
    )));
    assert_eq!(gpu.renderer.context().uncaptured_errors(), 0);
}

#[test]
fn a_skin_is_posed_through_a_material_with_layers() {
    let Some(mut gpu) = gpu() else {
        eprintln!("no adapter: skipping");
        return;
    };
    let data = strip();
    let mesh = Mesh3D::new(&gpu.device, &gpu.queue, "strip", &data).expect("a skinned mesh");
    // A layer of its texture, white, times the instance's colour.
    let layered = shading_of(
        "fn surface(in: SurfaceInput) -> Surface {
    var s = standard_surface(in);
    s.base_color *= textureSample(layers, surface_sampler, in.uv, 1).rgb;
    return s;
}
",
        &[],
        &[CustomSlot::layers("layers", 2)],
        SurfaceLighting::Unlit,
    );
    let layered = gpu.renderer.custom_surface_material(
        &StandardSurface::UNLIT,
        &SurfaceTextures::NONE,
        Some(&layered),
    );
    let plain = unlit(&mut gpu.renderer);
    let view = looking_down_minus_z(60.0, None);
    let (left, right) = (Vec3::new(-1.8, 0.0, -4.0), Vec3::new(0.2, 0.0, -4.0));
    let instances = [
        instance(left, Quat::IDENTITY, 1.0, RED),
        instance(right, Quat::IDENTITY, 1.0, GREEN),
    ];
    let up = [bent(std::f32::consts::FRAC_PI_2)];
    // The two layouts of group 1 in one frame, one palette bound for both.
    let draws = [
        draw(&mesh, &layered, 0, Some(0)),
        draw(&mesh, &plain, 1, Some(0)),
    ];
    let shot = picture(&mut gpu, view, &instances, &draws, &up);
    let raised = |place| at(&shot, pixel(&view, place + Vec3::new(1.0, 0.9, 0.0)));
    assert!(is_red(raised(left)), "{:?}", raised(left));
    assert!(is_green(raised(right)), "{:?}", raised(right));
    assert_eq!(gpu.renderer.context().uncaptured_errors(), 0);
}

fn pick(gpu: &mut Gpu, scene: &IdScene3D<'_>, pointer: Vec2) -> PickPixels {
    let window = PickWindow::new(pointer, UVec2::splat(SIZE)).expect("inside");
    assert!(gpu.renderer.pick_3d(scene, window, 5));
    for _ in 0..100 {
        gpu.renderer
            .context()
            .poll(wgpu::PollType::wait_indefinitely())
            .expect("the device answers");
        if let Some(answer) = gpu.renderer.picked_3d() {
            return answer.expect("the readback maps");
        }
    }
    panic!("the pick never came back");
}

#[test]
fn the_id_pass_picks_a_skinned_mesh_by_its_posed_pixels() {
    let Some(mut gpu) = gpu() else {
        eprintln!("no adapter: skipping");
        return;
    };
    let data = strip();
    let mesh = Mesh3D::new(&gpu.device, &gpu.queue, "strip", &data).expect("a skinned mesh");
    let material = unlit(&mut gpu.renderer);
    let view = looking_down_minus_z(60.0, None);
    let place = Vec3::new(-1.0, -0.5, -4.0);
    let instances = [instance(place, Quat::IDENTITY, 1.0, RED)];
    let draws = [draw(&mesh, &material, 0, Some(0))];
    let palettes = [bent(std::f32::consts::FRAC_PI_2)];
    let scene = IdScene3D {
        view,
        instances: &instances,
        ids: &[42],
        draws: &draws,
        skins: &palettes,
        time: 0.0,
    };
    let at = |p: (i32, i32)| Vec2::new(p.0 as f32 + 0.5, p.1 as f32 + 0.5);
    let posed = pick(
        &mut gpu,
        &scene,
        at(pixel(&view, place + Vec3::new(1.0, 0.9, 0.0))),
    );
    let (pixel_at, texel) = posed.nearest().expect("the raised tip");
    assert_eq!(texel.id, 42);
    assert!(
        pixel_at.distance(posed.window.pointer) < 1.0,
        "under the pointer"
    );
    let rest = pick(
        &mut gpu,
        &scene,
        at(pixel(&view, place + Vec3::new(1.9, 0.0, 0.0))),
    );
    assert!(
        rest.texels.iter().all(|t| t.id == PICK_NONE),
        "its rest pose is empty"
    );
}

#[test]
fn a_skinned_mesh_casts_its_shadow_posed() {
    let Some(mut gpu) = gpu() else {
        eprintln!("no adapter: skipping");
        return;
    };
    let data = strip();
    let mesh = Mesh3D::new(&gpu.device, &gpu.queue, "strip", &data).expect("a skinned mesh");
    let material = unlit(&mut gpu.renderer);
    let view = looking_down_minus_z(60.0, Some(20.0));
    // A sun straight down the view (−z): the strip's shadow in the map is
    // its silhouette as seen.
    let settings = ShadowSettings3D {
        cascades: 1,
        ..ShadowSettings3D::default()
    };
    let lighting = sun(Vec3::NEG_Z, &view, Some(settings), 256);
    let cascade = lighting.shadow.as_ref().expect("a shadow").cascades[0].view_proj;
    let place = Vec3::new(-1.0, -0.5, -4.0);
    let instances = [instance(place, Quat::IDENTITY, 1.0, RED)];
    let draws = [draw(&mesh, &material, 0, Some(0))];
    let palettes = [bent(std::f32::consts::FRAC_PI_2)];
    let mut cascades: [std::ops::Range<u32>; MAX_CASCADES] = Default::default();
    cascades[0] = 0..1;
    let format = gpu.renderer.context().format();
    let target = RenderTarget::new(&gpu.device, "cast", format, SIZE, SIZE, Filter::Linear);
    let scene = Scene3D {
        view,
        instances: &instances,
        draws: &draws,
        particles: fanalor_render::render3d::ParticleDraws3D::NONE,
        decals: fanalor_render::render3d::Decals3D::NONE,
        skins: &palettes,
        clear: CLEAR,
        lighting,
        time: 0.0,
        casters: ShadowCasters3D {
            instances: &instances,
            draws: &draws,
            cascades,
            lamps: LampCasters3D::NONE,
        },
        environment: None,
        overlay: Overlay3D::NONE,
    };
    gpu.renderer
        .render_3d_into(&target, &scene, &Look3D::NEUTRAL, Layer::EMPTY);
    let map = shadow_layer(&gpu, 0);
    let side = gpu.renderer.shadow_map_3d().expect("drawn").resolution() as usize;
    let texel = |point: Vec3| {
        let clip = cascade * point.extend(1.0);
        let x = ((clip.x * 0.5 + 0.5) * side as f32) as usize;
        let y = ((0.5 - clip.y * 0.5) * side as f32) as usize;
        map[y.min(side - 1) * side + x.min(side - 1)]
    };
    let clear = SHADOW_CLEAR.to_bits();
    assert_ne!(
        texel(place + Vec3::new(1.0, 0.9, 0.0)),
        clear,
        "the raised tip casts"
    );
    assert_eq!(
        texel(place + Vec3::new(1.9, 0.0, 0.0)),
        clear,
        "its rest pose does not"
    );
    assert_eq!(gpu.renderer.context().uncaptured_errors(), 0);
}
