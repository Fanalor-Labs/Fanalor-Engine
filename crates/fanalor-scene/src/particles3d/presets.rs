//! 3D emitters to start from: fire, smoke, dust and sparks.
//!
//! What an editor offers under Create, and a starting point for a game's
//! code, sized for a campfire a metre across. None names an image: each is
//! drawn with the soft round dot an emitter with no texture draws.

use std::f32::consts::{PI, TAU};

use fanalor_render::glam::Vec3;

use super::{EmitShape3D, ParticleBlend3D, ParticleEmitter3D, ParticleFacing3D};
use crate::curve::{Curve, CurveKey};
use crate::gradient::{Gradient, GradientKey};
use crate::keyframes::Ease;

/// A starting point for a 3D emitter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Preset3D {
    /// A flame a metre high that gives its own light.
    Fire,
    /// Grey puffs that rise, spread and thin out, lit by the sun.
    Smoke,
    /// A haze of pale specks hanging in a room's air, lit by the sun.
    Dust,
    /// Hot streaks thrown up that fall and burn out.
    Sparks,
}

impl Preset3D {
    /// Every preset, as an editor lists them.
    pub const ALL: [Self; 4] = [Self::Fire, Self::Smoke, Self::Dust, Self::Sparks];

    /// What an editor calls it.
    pub fn label(self) -> &'static str {
        match self {
            Self::Fire => "fire",
            Self::Smoke => "smoke",
            Self::Dust => "dust",
            Self::Sparks => "sparks",
        }
    }

    /// What it makes, for an editor's tooltip.
    pub fn about(self) -> &'static str {
        match self {
            Self::Fire => "a flame a metre high that gives its own light",
            Self::Smoke => "grey puffs that rise, spread and thin out, lit by the sun",
            Self::Dust => "pale specks hanging in the air, lit by the sun",
            Self::Sparks => "hot streaks thrown up that fall and burn out",
        }
    }

    /// An emitter as this preset starts it.
    pub fn emitter(self) -> ParticleEmitter3D {
        match self {
            Self::Fire => fire(),
            Self::Smoke => smoke(),
            Self::Dust => dust(),
            Self::Sparks => sparks(),
        }
    }

    /// `base` with this preset's motion and look: its texture, flipbook,
    /// space and one-shot flag kept, its live particles gone.
    pub fn apply(self, base: &ParticleEmitter3D) -> ParticleEmitter3D {
        ParticleEmitter3D {
            texture: base.texture.clone(),
            flipbook: base.flipbook.clone(),
            world_space: base.world_space,
            one_shot: base.one_shot,
            ..self.emitter()
        }
    }
}

fn fire() -> ParticleEmitter3D {
    ParticleEmitter3D {
        rate: 70.0,
        max_particles: 128,
        lifetime: (0.6, 1.2),
        speed: (0.8, 1.7),
        spread: 0.3,
        acceleration: Vec3::new(0.0, 1.0, 0.0),
        drag: 0.6,
        shape: EmitShape3D::Ring {
            inner: 0.0,
            outer: 0.18,
        },
        size: (0.5, 0.1),
        size_curve: Some(Curve::new(vec![
            CurveKey {
                ease: Ease::EaseOut,
                ..CurveKey::new(0.0, 0.4)
            },
            CurveKey::new(0.25, 1.0),
        ])),
        // Yellow-white at the root, orange, a dark red at the tip: past 1,
        // so a camera's bloom takes it. Added together they go brighter,
        // so each is faint.
        gradient: Some(Gradient::new(vec![
            GradientKey::new(0.0, [2.0, 1.0, 0.3, 0.0]),
            GradientKey::new(0.12, [2.0, 0.85, 0.2, 0.3]),
            GradientKey::new(0.5, [1.6, 0.42, 0.06, 0.28]),
            GradientKey::new(1.0, [0.6, 0.06, 0.01, 0.0]),
        ])),
        blend: ParticleBlend3D::Additive,
        ..ParticleEmitter3D::default()
    }
}

fn smoke() -> ParticleEmitter3D {
    let grey = |a: f32| [0.34, 0.34, 0.36, a];
    ParticleEmitter3D {
        rate: 14.0,
        max_particles: 128,
        lifetime: (3.0, 4.5),
        speed: (0.5, 0.9),
        spread: 0.4,
        // A breath of wind beside the rise.
        acceleration: Vec3::new(0.12, 0.25, 0.0),
        drag: 0.5,
        shape: EmitShape3D::Sphere { radius: 0.15 },
        size: (0.5, 1.9),
        gradient: Some(Gradient::new(vec![
            GradientKey::new(0.0, grey(0.0)),
            GradientKey::new(0.12, grey(0.45)),
            GradientKey::new(0.5, grey(0.25)),
            GradientKey::new(1.0, grey(0.0)),
        ])),
        rotation: (0.0, TAU),
        angular_velocity: (-0.4, 0.4),
        lit: true,
        soft: 0.5,
        ..ParticleEmitter3D::default()
    }
}

fn dust() -> ParticleEmitter3D {
    let pale = |a: f32| [0.85, 0.8, 0.7, a];
    ParticleEmitter3D {
        rate: 25.0,
        max_particles: 256,
        lifetime: (5.0, 8.0),
        speed: (0.02, 0.1),
        spread: TAU,
        acceleration: Vec3::new(0.0, -0.01, 0.0),
        shape: EmitShape3D::Box {
            half_extents: Vec3::new(2.0, 1.0, 2.0),
        },
        size: (0.02, 0.02),
        gradient: Some(Gradient::new(vec![
            GradientKey::new(0.0, pale(0.0)),
            GradientKey::new(0.25, pale(0.7)),
            GradientKey::new(0.75, pale(0.7)),
            GradientKey::new(1.0, pale(0.0)),
        ])),
        lit: true,
        ..ParticleEmitter3D::default()
    }
}

fn sparks() -> ParticleEmitter3D {
    ParticleEmitter3D {
        rate: 40.0,
        max_particles: 256,
        lifetime: (0.5, 1.2),
        speed: (2.0, 4.5),
        spread: PI / 3.0,
        acceleration: Vec3::new(0.0, -9.81, 0.0),
        drag: 0.4,
        size: (0.035, 0.015),
        gradient: Some(Gradient::new(vec![
            GradientKey::new(0.0, [4.0, 3.0, 1.5, 1.0]),
            GradientKey::new(0.4, [3.0, 1.2, 0.25, 1.0]),
            GradientKey::new(1.0, [0.8, 0.1, 0.02, 0.0]),
        ])),
        facing: ParticleFacing3D::Motion { stretch: 0.04 },
        blend: ParticleBlend3D::Additive,
        ..ParticleEmitter3D::default()
    }
}

#[cfg(test)]
mod tests {
    use fanalor_assets::AssetPath;

    use super::*;

    #[test]
    fn a_preset_keeps_what_says_where_and_with_what_it_draws() {
        let base = ParticleEmitter3D {
            texture: AssetPath::new("fx/puff.png").ok(),
            world_space: false,
            one_shot: true,
            ..ParticleEmitter3D::default()
        };
        for preset in Preset3D::ALL {
            let made = preset.apply(&base);
            assert_eq!(made.texture, base.texture);
            assert!(!made.world_space && made.one_shot);
            assert_eq!(made.rate, preset.emitter().rate, "{preset:?}'s motion");
            assert!(
                preset.emitter().texture.is_none(),
                "{preset:?} needs no file"
            );
            // Room for all it keeps alive: the rate never waits.
            let alive = made.rate * made.lifetime.1;
            assert!(alive <= made.max_particles as f32, "{preset:?}: {alive}");
        }
    }
}
