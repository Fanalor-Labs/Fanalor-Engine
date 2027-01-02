//! The torch on the east wall: its model, the light that flickers and
//! casts shadows, the flame and its smoke. Nothing of it is code: the
//! flicker is a clip's (`animations/torch.anim.ron`).

use fanalor_render::glam::Vec3;
use fanalor_scene::hierarchy::descendants;
use fanalor_scene::particles3d::presets::Preset3D;
use fanalor_scene::particles3d::EmitShape3D;
use fanalor_scene::{
    AnimationPlayer, LightShadows3D, MeshInstance3D, ParticleEmitter3D, PointLight3D, Transform3D,
};

use super::{path, v, Build};
use crate::layout::*;

/// How much smaller than the presets', a campfire's a metre across, the
/// torch's flame and smoke are.
const FLAME: f32 = 0.55;
const SMOKE: f32 = 0.42;

impl Build<'_> {
    pub(super) fn torch(&mut self) {
        let torch = self.model(
            "models/torch.glb",
            "Torch",
            Transform3D::from_translation(v(TORCH)),
        );
        // The light is over its own cup: the torch is not in its way.
        for part in descendants(&self.app.world, torch) {
            if let Some(mesh) = self.app.world.get_mut::<MeshInstance3D>(part) {
                mesh.cast_shadows = false;
                self.keep(part);
            }
        }
        let flame = v(TORCH_FLAME);
        // Out from the flame and up a little: on the wall, its light would
        // be a white disc the flame does not show against.
        let light = self.entity(
            "Torch Light",
            Transform3D::from_translation(flame + Vec3::new(-0.45, 0.16, 0.0)),
        );
        let world = &mut self.app.world;
        world.insert(
            light,
            PointLight3D {
                color: [1.0, 0.56, 0.24],
                energy: 6.0,
                range: 9.0,
                shadows: Some(LightShadows3D::default()),
                ..PointLight3D::default()
            },
        );
        world.insert(
            light,
            AnimationPlayer::new(path("animations/torch.anim.ron")),
        );

        let fire = Preset3D::Fire.emitter();
        let burning = self.entity("Torch Flame", Transform3D::from_translation(flame));
        self.app.world.insert(
            burning,
            ParticleEmitter3D {
                rate: 60.0,
                max_particles: 64,
                lifetime: (0.4, 0.8),
                speed: scaled(fire.speed, FLAME),
                acceleration: fire.acceleration * FLAME,
                shape: EmitShape3D::Ring {
                    inner: 0.0,
                    outer: 0.05,
                },
                size: scaled(fire.size, FLAME),
                ..fire
            },
        );
        // Lit, so it is pale by day and dark by night, and soft where it
        // meets the wall it rises along.
        let smoke = Preset3D::Smoke.emitter();
        let rising = self.entity(
            "Torch Smoke",
            Transform3D::from_translation(flame + Vec3::new(0.0, 0.35, 0.0)),
        );
        self.app.world.insert(
            rising,
            ParticleEmitter3D {
                rate: 9.0,
                max_particles: 48,
                shape: EmitShape3D::Sphere { radius: 0.05 },
                size: scaled(smoke.size, SMOKE),
                soft: 0.3,
                ..smoke
            },
        );
    }
}

fn scaled((a, b): (f32, f32), by: f32) -> (f32, f32) {
    (a * by, b * by)
}
