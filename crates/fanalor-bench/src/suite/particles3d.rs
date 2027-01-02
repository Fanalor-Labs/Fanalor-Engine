//! 3D particles: what a frame pays for its emitters on the CPU — every
//! particle aged, moved and born, then sorted and written for the view.

use std::hint::black_box;

use fanalor_assets::Meshes;
use fanalor_ecs::World;
use fanalor_render::glam::Vec3;
use fanalor_render::render3d::View3D;
use fanalor_scene::particles3d::{self, EmitShape3D, ParticleBlend3D, ParticleFacing3D};
use fanalor_scene::{Curve, DrawList3D, Gradient, ParticleEmitter3D, SceneId, Transform3D};

use super::{Bench, Outcome};
use crate::harness::{iter, measure, Config};

/// Ten emitters of a thousand particles.
const EMITTERS: usize = 10;
const EACH: u32 = 1_000;

/// A frame at 60 Hz.
const FRAME: f32 = 1.0 / 60.0;

pub(super) fn benches() -> Vec<Bench> {
    vec![
        // By alpha: sorted back to front.
        Bench::new("particles3d/advance-write/10x1000", 30.0, |config| {
            advance_write(config, ParticleBlend3D::Alpha, ParticleFacing3D::Camera)
        }),
        // Added, each drawn out along its motion: no order, an axis of its
        // own each.
        Bench::new("particles3d/advance-write-motion/10x1000", 30.0, |config| {
            let facing = ParticleFacing3D::Motion { stretch: 0.05 };
            advance_write(config, ParticleBlend3D::Additive, facing)
        }),
    ]
}

/// A frame's particles: all advanced, then the draw list of a view that
/// sees every emitter.
fn advance_write(config: &Config, blend: ParticleBlend3D, facing: ParticleFacing3D) -> Outcome {
    let mut world = World::new();
    for at in 0..EMITTERS {
        let entity = world.spawn();
        world.insert(entity, SceneId::new());
        world.insert(
            entity,
            Transform3D::from_translation(Vec3::new(at as f32 * 2.0 - 9.0, 0.0, -20.0)),
        );
        world.insert(
            entity,
            ParticleEmitter3D {
                // Lives of two seconds, so born as fast as they die once
                // the first have: some sixteen a frame.
                rate: EACH as f32 * 2.0,
                max_particles: EACH,
                lifetime: (1.5, 2.5),
                acceleration: Vec3::new(0.0, 0.5, 0.0),
                drag: 0.5,
                shape: EmitShape3D::Sphere { radius: 0.3 },
                size_curve: Some(Curve::linear(0.5, 1.0)),
                gradient: Some(Gradient::linear([1.0; 4], [0.2, 0.2, 0.2, 0.1])),
                rotation: (0.0, 6.0),
                angular_velocity: (-1.0, 1.0),
                blend,
                facing,
                ..ParticleEmitter3D::default()
            },
        );
    }
    for _ in 0..180 {
        particles3d::advance(&mut world, FRAME);
    }
    let view = View3D::perspective(Default::default(), 1.2, 16.0 / 9.0, 0.1, None);
    let mut list = DrawList3D::default();
    let mut meshes = Meshes::new();
    list.rebuild(&world, &view, &mut meshes, None, None);
    let written = list.particles.len();
    if list.particle_draws.len() != EMITTERS || written < EMITTERS * EACH as usize * 95 / 100 {
        return Outcome::Failed(format!(
            "{written} particles in {} draws, not {EMITTERS} of some {EACH}",
            list.particle_draws.len()
        ));
    }
    measure(
        config,
        1,
        iter(|| {
            particles3d::advance(&mut world, FRAME);
            list.rebuild(&world, &view, &mut meshes, None, None);
            black_box(list.particles.len())
        }),
    )
    .into()
}
