//! Soft particles on a headless device: fading over their last metres
//! before what is opaque behind them, by the depth ambient occlusion is made
//! from, and drawn as ever where there is none.

mod common;

use common::occlusion::*;
use common::*;
use fanalor_render::glam::{Affine3A, Quat, Vec3};
use fanalor_render::render3d::{
    AmbientOcclusion3D, Decals3D, Lighting3D, Mesh3D, ParticleBlend3D, ParticleDraw3D,
    ParticleDraws3D, ParticleInstance3D, View3D,
};
use fanalor_render::wgpu;

const BLACK: [f32; 4] = [0.0, 0.0, 0.0, 1.0];
const SIZES: [(u32, u32); 2] = [(64, 64), (101, 37)];

/// A white square `half` metres to a side, facing +Z, fading over `soft`.
fn puff(at: Vec3, half: f32, soft: f32) -> ParticleInstance3D {
    ParticleInstance3D {
        position: at.to_array(),
        right: [half, 0.0, 0.0],
        up: [0.0, half, 0.0],
        flags: ParticleInstance3D::soft(soft),
        color: [1.0; 4],
        uv: ParticleInstance3D::WHOLE,
    }
}

/// `puffs` before a black wall at z 0 and over a black floor.
fn smoke(
    gpu: &mut Gpu,
    (size, view): ((u32, u32), View3D),
    (puffs, blend): (&[ParticleInstance3D], ParticleBlend3D),
    look: Option<AmbientOcclusion3D>,
) -> Vec<[u8; 4]> {
    let quad = Mesh3D::new(&gpu.device, &gpu.queue, "square", &square(1.0)).expect("a mesh");
    let black = unlit(&mut gpu.renderer);
    let white: wgpu::BindGroup = gpu.renderer.white_bind_group().clone();
    let instances = corner().map(|mut at| {
        at.tint = BLACK;
        at
    });
    let shot = Shot {
        size,
        view,
        lighting: Lighting3D::DARK,
        instances: &instances,
        draws: &[of(&quad, &black, 0..2)],
        particles: ParticleDraws3D {
            instances: puffs,
            draws: &[ParticleDraw3D {
                texture: &white,
                blend,
                instances: 0..puffs.len() as u32,
                before: 1,
            }],
        },
        skins: &[],
        decals: Decals3D::NONE,
    };
    gpu.occluded(&shot, look)
}

fn middle(picture: &[[u8; 4]], (width, height): (u32, u32)) -> f32 {
    light(picture[(height / 2 * width + width / 2) as usize])
}

#[test]
fn a_soft_particle_fades_as_it_nears_the_wall() {
    let Some(mut gpu) = gpu() else {
        eprintln!("no adapter: skipping");
        return;
    };
    let eye = Affine3A::from_translation(Vec3::new(0.0, 1.5, 4.0));
    for samples in [1, 4] {
        gpu.renderer.set_msaa(samples);
        for size in SIZES {
            let aspect = size.0 as f32 / size.1 as f32;
            for view in [
                at_the_wall(aspect),
                View3D::orthographic(eye, 2.0, aspect, 0.0, 20.0),
            ] {
                for blend in [ParticleBlend3D::Alpha, ParticleBlend3D::Additive] {
                    for (before, soft, want) in [
                        (0.1, 0.5, 0.2),
                        (0.25, 0.5, 0.5),
                        (0.5, 0.5, 1.0),
                        (2.0, 0.5, 1.0),
                        (0.5, 2.0, 0.25),
                        (0.01, 0.0, 1.0),
                    ] {
                        let puffs = [puff(Vec3::new(0.0, 1.5, before), 0.5, soft)];
                        // Of the depth alone, and of the occlusion too.
                        for intensity in [0.0, 1.0] {
                            let look = Some(AmbientOcclusion3D::new(0.5, intensity));
                            let picture = smoke(&mut gpu, (size, view), (&puffs, blend), look);
                            let got = middle(&picture, size);
                            assert!(
                                (got - want).abs() < 0.01,
                                "{before} m before, over {soft}: {got}, not {want} \
                                 ({samples}, {size:?}, {blend:?})"
                            );
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn a_soft_particle_through_the_floor_has_no_edge_there() {
    let Some(mut gpu) = gpu() else {
        eprintln!("no adapter: skipping");
        return;
    };
    let (size, view) = ((256, 256), at_the_wall(1.0));
    let look = Some(AmbientOcclusion3D::default());
    // A metre tall, half in the floor, 3.2 metres from the eye.
    let mut steepest = |soft| {
        let puffs = [puff(Vec3::new(0.0, 0.0, 0.8), 0.5, soft)];
        let picture = smoke(
            &mut gpu,
            (size, view),
            (&puffs, ParticleBlend3D::Alpha),
            look,
        );
        // Below its top edge.
        let column: Vec<f32> = (202..256).map(|y| light(picture[y * 256 + 128])).collect();
        assert_eq!((column[0], column[53]), (1.0, 0.0), "{soft}");
        let steps = column.windows(2).map(|w| (w[1] - w[0]).abs());
        steps.fold(0.0, f32::max)
    };
    let (hard, soft) = (steepest(0.0), steepest(0.5));
    println!("the steepest step: {hard:.3} hard, {soft:.3} soft");
    assert!(hard > 0.99 && soft < 0.15);
}

#[test]
fn a_soft_particle_is_hard_where_nothing_draws_the_depth() {
    let Some(mut gpu) = gpu() else {
        eprintln!("no adapter: skipping");
        return;
    };
    let view = ((64, 64), at_the_wall(1.0));
    let at = Vec3::new(0.0, 1.5, 0.1);
    let mut drawn = |soft, look| {
        let puffs = [puff(at, 0.5, soft)];
        smoke(&mut gpu, view, (&puffs, ParticleBlend3D::Alpha), look)
    };
    let on = Some(AmbientOcclusion3D::default());
    let hard = drawn(0.0, None);
    assert_eq!(drawn(0.5, None), hard);
    assert_ne!(drawn(0.5, on), hard);
    assert_eq!(drawn(0.5, None), hard, "off again");
    // Nothing behind it: all of it.
    let puffs = [puff(at, 0.5, 0.5)];
    let away = View3D::perspective(
        Affine3A::from_rotation_translation(
            Quat::from_rotation_y(std::f32::consts::PI),
            Vec3::new(0.0, 1.5, -3.0),
        ),
        1.0,
        1.0,
        0.1,
        None,
    );
    let sky = smoke(
        &mut gpu,
        ((64, 64), away),
        (&puffs, ParticleBlend3D::Alpha),
        on,
    );
    assert_eq!(middle(&sky, (64, 64)), 1.0);
}

/// A view with an end: the sky is not a surface at it.
#[test]
fn a_soft_particle_near_the_far_plane_is_whole_against_the_sky() {
    let Some(mut gpu) = gpu() else {
        eprintln!("no adapter: skipping");
        return;
    };
    let eye = Affine3A::from_rotation_translation(
        Quat::from_rotation_y(std::f32::consts::PI),
        Vec3::new(0.0, 1.5, 1.0),
    );
    let puffs = [puff(Vec3::new(0.0, 1.5, 10.9), 4.0, 0.5)];
    for view in [
        View3D::orthographic(eye, 2.0, 1.0, 0.0, 10.0),
        View3D::perspective(eye, 1.0, 1.0, 0.1, Some(10.0)),
    ] {
        let look = Some(AmbientOcclusion3D::default());
        let shot = (&puffs[..], ParticleBlend3D::Alpha);
        let sky = smoke(&mut gpu, ((64, 64), view), shot, look);
        assert_eq!(middle(&sky, (64, 64)), 1.0);
    }
}
