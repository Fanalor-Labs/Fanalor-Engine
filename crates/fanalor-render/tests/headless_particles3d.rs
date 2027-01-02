//! Emitters' particles in the 3D pass, on a headless device: hidden by
//! what stands before them and sorted among the blended, one instanced
//! draw each, the two blends, the soft dot, the light and the fog.

mod common;

use common::*;
use fanalor_render::glam::{Quat, Vec3};
use fanalor_render::render3d::{
    AlphaMode, DirectionalLight, Fog, Instance3D, Lighting3D, Look3D, Mesh3D, MeshDraw3D,
    Overlay3D, ParticleBlend3D, ParticleDraw3D, ParticleDraws3D, ParticleInstance3D, Scene3D,
    ShadowCasters3D, StandardSurface, SurfaceMaterial3D, SurfaceTextures, Winding,
};
use fanalor_render::{read_rgba8, wgpu, Filter, Layer, RenderTarget, Texture};

const SIZE: u32 = 64;
const MIDDLE: usize = (SIZE * SIZE / 2 + SIZE / 2) as usize;
const BLUE: [f32; 4] = [0.0, 0.0, 1.0, 1.0];

/// A square particle facing +Z, `half` metres to a side, in `color`.
fn particle(at: Vec3, half: f32, color: [f32; 4]) -> ParticleInstance3D {
    ParticleInstance3D {
        position: at.to_array(),
        right: [half, 0.0, 0.0],
        up: [0.0, half, 0.0],
        flags: 0,
        color,
        uv: ParticleInstance3D::WHOLE,
    }
}

/// A draw for the tests: its instances, its blend, the draw it is before.
type Emitter<'a> = (&'a [ParticleInstance3D], ParticleBlend3D, u32);

/// What surrounds the particles in a picture.
struct Around<'a> {
    /// Meshes with an instance each, in draw order.
    meshes: &'a [(&'a SurfaceMaterial3D, Instance3D)],
    texture: Option<&'a wgpu::BindGroup>,
    lighting: Lighting3D,
    clear: wgpu::Color,
}

impl Default for Around<'_> {
    fn default() -> Self {
        Self {
            meshes: &[],
            texture: None,
            lighting: Lighting3D::DARK,
            clear: CLEAR,
        }
    }
}

fn shot(gpu: &mut Gpu, around: &Around<'_>, emitters: &[Emitter<'_>]) -> Vec<[u8; 4]> {
    let quad = Mesh3D::new(&gpu.device, &gpu.queue, "square", &square(1.0)).expect("a square");
    let instances: Vec<Instance3D> = around.meshes.iter().map(|(_, i)| *i).collect();
    let draws: Vec<MeshDraw3D<'_>> = around
        .meshes
        .iter()
        .zip(0u32..)
        .map(|((material, _), at)| MeshDraw3D {
            mesh: &quad,
            material,
            instances: at..at + 1,
            winding: Winding::CounterClockwise,
            skin: None,
        })
        .collect();
    let white = gpu.renderer.white_bind_group().clone();
    let mut particles = Vec::new();
    let particle_draws: Vec<ParticleDraw3D<'_>> = emitters
        .iter()
        .map(|&(own, blend, before)| {
            let first = particles.len() as u32;
            particles.extend_from_slice(own);
            ParticleDraw3D {
                texture: around.texture.unwrap_or(&white),
                blend,
                instances: first..particles.len() as u32,
                before,
            }
        })
        .collect();
    let format = gpu.renderer.context().format();
    let target = RenderTarget::new(&gpu.device, "fx", format, SIZE, SIZE, Filter::Linear);
    let scene = Scene3D {
        view: looking_down_minus_z(90.0, None),
        instances: &instances,
        draws: &draws,
        particles: ParticleDraws3D {
            instances: &particles,
            draws: &particle_draws,
        },
        decals: fanalor_render::render3d::Decals3D::NONE,
        clear: around.clear,
        lighting: around.lighting.clone(),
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

/// A mesh square `distance` in front of the eye, filling the view.
fn screen(distance: f32, tint: [f32; 4]) -> Instance3D {
    instance(
        Vec3::new(0.0, 0.0, -distance),
        Quat::IDENTITY,
        distance,
        tint,
    )
}

/// An unlit material blended by its alpha.
fn glass(gpu: &mut Gpu) -> SurfaceMaterial3D {
    gpu.renderer.surface_material(
        &StandardSurface {
            alpha: AlphaMode::Blend,
            ..StandardSurface::UNLIT
        },
        &SurfaceTextures::NONE,
    )
}

/// The sRGB byte of a linear value.
fn srgb(linear: f32) -> f32 {
    let v = if linear <= 0.003_130_8 {
        linear * 12.92
    } else {
        1.055 * linear.powf(1.0 / 2.4) - 0.055
    };
    v * 255.0
}

fn near(got: u8, want: f32, by: f32) -> bool {
    (f32::from(got) - want).abs() <= by
}

#[test]
fn an_emitter_behind_a_wall_is_hidden_and_one_in_front_covers_it() {
    for samples in [1, 4] {
        let Some(mut gpu) = gpu() else {
            eprintln!("no adapter: skipping");
            return;
        };
        gpu.renderer.set_msaa(samples);
        let wall = unlit(&mut gpu.renderer);
        let around = Around {
            meshes: &[(&wall, screen(5.0, GREEN))],
            ..Around::default()
        };
        for blend in [ParticleBlend3D::Alpha, ParticleBlend3D::Additive] {
            let behind = [particle(Vec3::new(0.0, 0.0, -6.0), 1.0, RED)];
            let picture = shot(&mut gpu, &around, &[(&behind, blend, 1)]);
            assert!(
                picture.iter().all(|&p| is_green(p)),
                "{samples} samples, {blend:?}: {:?}",
                picture[MIDDLE]
            );
        }
        let before = [particle(Vec3::new(0.0, 0.0, -4.0), 1.0, RED)];
        let over = shot(&mut gpu, &around, &[(&before, ParticleBlend3D::Alpha, 1)]);
        assert!(is_red(over[MIDDLE]), "{samples}: {:?}", over[MIDDLE]);
        assert!(is_green(over[0]), "no wider than it is");
        let added = shot(
            &mut gpu,
            &around,
            &[(&before, ParticleBlend3D::Additive, 1)],
        );
        assert_eq!(added[MIDDLE][..3], [255, 255, 0], "{samples}: added to");
    }
}

#[test]
fn an_emitter_is_drawn_over_the_glass_behind_it_and_under_the_one_before_it() {
    let Some(mut gpu) = gpu() else {
        eprintln!("no adapter: skipping");
        return;
    };
    let glass = glass(&mut gpu);
    let around = Around {
        meshes: &[
            (&glass, screen(6.0, [0.0, 1.0, 0.0, 0.5])),
            (&glass, screen(2.0, [0.0, 0.0, 1.0, 0.5])),
        ],
        ..Around::default()
    };
    let puff = [particle(Vec3::new(0.0, 0.0, -4.0), 1.0, RED)];
    let between = shot(&mut gpu, &around, &[(&puff, ParticleBlend3D::Alpha, 1)])[MIDDLE];
    // Covers the far pane whole, and half of it shows through the near.
    assert!(near(between[0], srgb(0.5), 2.0), "{between:?}");
    assert!(between[1] == 0 && near(between[2], srgb(0.5), 2.0));
    let nearest = shot(&mut gpu, &around, &[(&puff, ParticleBlend3D::Alpha, 2)])[MIDDLE];
    assert!(is_red(nearest), "drawn last: {nearest:?}");
    // And what comes after an emitter is drawn as though it were not there.
    let none = shot(&mut gpu, &around, &[]);
    let with = shot(&mut gpu, &around, &[(&puff, ParticleBlend3D::Alpha, 0)]);
    assert_eq!(none[0], with[0]);
}

#[test]
fn added_light_is_the_same_in_any_order() {
    let Some(mut gpu) = gpu() else {
        eprintln!("no adapter: skipping");
        return;
    };
    let mut sparks: Vec<ParticleInstance3D> = (0..40)
        .map(|i| {
            let t = i as f32;
            let at = Vec3::new((t * 0.7).sin(), (t * 1.3).cos(), -3.0 - (t * 0.37) % 2.0);
            let mut spark = particle(at, 0.6, [0.02 + 0.001 * t, 0.03, 0.05 - 0.001 * t, 0.8]);
            spark.flags = ParticleInstance3D::ROUND;
            spark
        })
        .collect();
    for clear in [CLEAR, wgpu::Color::TRANSPARENT] {
        let around = Around {
            clear,
            ..Around::default()
        };
        let forward = shot(
            &mut gpu,
            &around,
            &[(&sparks, ParticleBlend3D::Additive, 0)],
        );
        sparks.reverse();
        sparks.rotate_left(13);
        let other = shot(
            &mut gpu,
            &around,
            &[(&sparks, ParticleBlend3D::Additive, 0)],
        );
        for (a, b) in forward.iter().zip(&other) {
            for (a, b) in a.iter().zip(b) {
                assert!(a.abs_diff(*b) <= 1, "{a} {b}");
            }
        }
        assert!(
            forward[MIDDLE][0] > 40 && forward[MIDDLE][3] > 0,
            "shown, over nothing too: {:?}",
            forward[MIDDLE]
        );
    }
    // Alpha is not: the last drawn is on top.
    let pair = [
        particle(Vec3::new(0.0, 0.0, -4.0), 1.0, RED),
        particle(Vec3::new(0.0, 0.0, -3.0), 1.0, BLUE),
    ];
    let around = Around::default();
    let sorted = shot(&mut gpu, &around, &[(&pair, ParticleBlend3D::Alpha, 0)])[MIDDLE];
    assert_eq!(sorted[..3], [0, 0, 255], "the instances' order is drawn");
}

#[test]
fn a_particle_with_no_picture_is_a_soft_round_dot() {
    let Some(mut gpu) = gpu() else {
        eprintln!("no adapter: skipping");
        return;
    };
    // Two metres across at two metres: half the picture wide.
    let mut dot = particle(Vec3::new(0.0, 0.0, -2.0), 1.0, [1.0; 4]);
    dot.flags = ParticleInstance3D::ROUND;
    let picture = shot(
        &mut gpu,
        &Around::default(),
        &[(&[dot], ParticleBlend3D::Alpha, 0)],
    );
    let at = |x: f32, y: f32| {
        // Metres from the dot's middle to the pixel there.
        let px = ((x / 2.0 + 1.0) * 32.0) as u32;
        let py = ((1.0 - y / 2.0) * 32.0) as u32;
        picture[(py * SIZE + px) as usize][0]
    };
    assert!(at(0.0, 0.0) > 250);
    assert!(at(0.97, 0.97) == 0, "nothing in the corner");
    assert!(at(0.5, 0.0) > at(0.8, 0.0) && at(0.8, 0.0) > 0);
    assert!(at(0.0, -0.5).abs_diff(at(0.5, 0.0)) <= 2, "round");
}

#[test]
fn each_particle_shows_its_own_part_of_the_picture_the_right_way_up() {
    let Some(mut gpu) = gpu() else {
        eprintln!("no adapter: skipping");
        return;
    };
    // Red, green over blue, white.
    let pixels = [
        [255, 0, 0, 255],
        [0, 255, 0, 255],
        [0, 0, 255, 255],
        [255, 255, 255, 255],
    ]
    .concat();
    let sheet = Texture::from_rgba8(
        &gpu.device,
        &gpu.queue,
        "sheet",
        &pixels,
        2,
        2,
        Filter::Nearest,
    )
    .expect("four pixels")
    .create_bind_group(&gpu.device, gpu.renderer.texture_layout());
    let around = Around {
        texture: Some(&sheet),
        ..Around::default()
    };
    let whole = [particle(Vec3::new(0.0, 0.0, -2.0), 1.9, [1.0; 4])];
    let picture = shot(&mut gpu, &around, &[(&whole, ParticleBlend3D::Alpha, 0)]);
    let at = |picture: &[[u8; 4]], x: u32, y: u32| picture[(y * SIZE + x) as usize];
    assert!(is_red(at(&picture, 16, 16)), "the top left at the top left");
    assert!(is_green(at(&picture, 48, 16)));
    assert_eq!(at(&picture, 16, 48)[..3], [0, 0, 255]);
    // Two frames in one draw.
    let mut left = particle(Vec3::new(-1.0, 0.0, -2.0), 0.9, [1.0; 4]);
    left.uv = ParticleInstance3D::uv([0.0, 0.0, 0.5, 0.5]);
    let mut right = particle(Vec3::new(1.0, 0.0, -2.0), 0.9, [1.0; 4]);
    right.uv = ParticleInstance3D::uv([0.5, 0.0, 1.0, 0.5]);
    let frames = [left, right];
    let picture = shot(&mut gpu, &around, &[(&frames, ParticleBlend3D::Alpha, 0)]);
    assert!(is_red(at(&picture, 16, 32)) && is_green(at(&picture, 48, 32)));
}

#[test]
fn a_lit_particle_takes_the_sun_s_and_the_ambient_s_light() {
    let Some(mut gpu) = gpu() else {
        eprintln!("no adapter: skipping");
        return;
    };
    let mut puff = particle(Vec3::new(0.0, 0.0, -2.0), 1.5, [0.5, 0.5, 0.5, 1.0]);
    let sun = |direction: Vec3, energy: f32| {
        Lighting3D::sun(
            DirectionalLight {
                direction,
                color: [1.0; 3],
                energy,
            },
            [0.1, 0.1, 0.1],
        )
    };
    let mut reds = |flags: u32, lighting: Lighting3D| {
        puff.flags = flags;
        let around = Around {
            lighting,
            ..Around::default()
        };
        let picture = shot(&mut gpu, &around, &[(&[puff], ParticleBlend3D::Alpha, 0)]);
        // Left of the middle, the middle, right of it.
        [16, 32, 47].map(|x| picture[(32 * SIZE + x) as usize][0])
    };
    let own = reds(0, sun(Vec3::NEG_Z, 2.0));
    assert!(own.iter().all(|&r| near(r, srgb(0.5), 1.5)), "{own:?}");
    let night = reds(ParticleInstance3D::LIT, sun(Vec3::NEG_Z, 0.0));
    assert!(near(night[1], srgb(0.05), 2.0), "ambient alone: {night:?}");
    let day = reds(ParticleInstance3D::LIT, sun(Vec3::NEG_Z, 2.0));
    assert!(day[1] > night[1] + 60, "{day:?} {night:?}");
    // The sun from the left: the left side of the ball is the bright one.
    let side = reds(ParticleInstance3D::LIT, sun(Vec3::X, 2.0));
    assert!(side[0] > side[1] && side[1] > side[2], "{side:?}");
}

#[test]
fn fog_hides_a_far_particle_as_it_does_a_surface() {
    let Some(mut gpu) = gpu() else {
        eprintln!("no adapter: skipping");
        return;
    };
    let mut lighting = Lighting3D::DARK;
    lighting.fog = Some(Fog {
        color: [0.2, 0.4, 0.6],
        density: 0.1,
        height_falloff: 0.0,
        sky_tint: 0.0,
        height: 0.0,
    });
    let wall = unlit(&mut gpu.renderer);
    let tint = [0.8, 0.1, 0.1, 1.0];
    let surface = Around {
        meshes: &[(&wall, screen(5.0, tint))],
        lighting: lighting.clone(),
        ..Around::default()
    };
    let surface = shot(&mut gpu, &surface, &[])[MIDDLE];
    let around = Around {
        lighting,
        ..Around::default()
    };
    let puff = [particle(Vec3::new(0.0, 0.0, -5.0), 5.0, tint)];
    let puffed = shot(&mut gpu, &around, &[(&puff, ParticleBlend3D::Alpha, 0)])[MIDDLE];
    for (a, b) in surface.iter().zip(puffed) {
        assert!(a.abs_diff(b) <= 1, "{surface:?} {puffed:?}");
    }
    // Added light fades, and brings none of the fog's own.
    let flame = [particle(Vec3::new(0.0, 0.0, -5.0), 5.0, RED)];
    let added = shot(&mut gpu, &around, &[(&flame, ParticleBlend3D::Additive, 0)])[MIDDLE];
    assert!(near(added[0], srgb((-0.5f32).exp()), 2.0), "{added:?}");
    assert_eq!(added[1..3], [0, 0]);
}

#[test]
fn a_draw_past_the_particles_is_skipped_and_the_rest_drawn() {
    let Some(mut gpu) = gpu() else {
        eprintln!("no adapter: skipping");
        return;
    };
    let white = gpu.renderer.white_bind_group().clone();
    let only = [particle(Vec3::new(0.0, 0.0, -2.0), 1.0, RED)];
    let draw = |instances| ParticleDraw3D {
        texture: &white,
        blend: ParticleBlend3D::Alpha,
        instances,
        before: 0,
    };
    let draws = [draw(1..3), draw(0..1)];
    let format = gpu.renderer.context().format();
    let target = RenderTarget::new(&gpu.device, "fx", format, SIZE, SIZE, Filter::Linear);
    let scene = Scene3D {
        view: looking_down_minus_z(90.0, None),
        instances: &[],
        draws: &[],
        particles: ParticleDraws3D {
            instances: &only,
            draws: &draws,
        },
        decals: fanalor_render::render3d::Decals3D::NONE,
        clear: CLEAR,
        lighting: Lighting3D::DARK,
        time: 0.0,
        casters: ShadowCasters3D::NONE,
        environment: None,
        overlay: Overlay3D::NONE,
        skins: &[],
    };
    gpu.renderer
        .render_3d_into(&target, &scene, &Look3D::NEUTRAL, Layer::EMPTY);
    let picture = read_rgba8(gpu.renderer.context(), target.texture(), SIZE, SIZE)
        .expect("the GPU hands the copy back");
    assert!(is_red(picture.as_chunks::<4>().0[MIDDLE]));
}
