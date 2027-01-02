//! One 3D particle, and what an emitter holds of them between frames.

use fanalor_render::glam::{Affine3A, Vec3};

use crate::particles::births::Births;
use crate::particles::over_life;
use crate::particles::rng::Rng;

/// One particle of a [`ParticleEmitter3D`](super::ParticleEmitter3D).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Particle3D {
    /// In the world for a world-space emitter, in the emitter's space
    /// otherwise.
    pub position: Vec3,
    /// Metres per second, in the space `position` is in.
    pub velocity: Vec3,
    /// Seconds since it was born.
    pub age: f32,
    /// Seconds it lives; it dies when `age` reaches it.
    pub lifetime: f32,
    /// Its angle in its quad's plane, in radians, counter-clockwise as
    /// seen.
    pub rotation: f32,
    /// Radians per second its angle turns by.
    pub spin: f32,
}

impl Particle3D {
    /// How far through its life, `0` at birth to `1` at death.
    pub fn progress(&self) -> f32 {
        over_life::progress(self.age, self.lifetime)
    }
}

/// An emitter's live particles, the births it owes, the generator picking
/// every random value and where the emitter was.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Particles3D {
    pub(crate) particles: Vec<Particle3D>,
    pub(crate) births: Births,
    pub(crate) rng: Option<Rng>,
    /// Where the emitter was at the last step's end; `None` before the
    /// first, and after a teleport.
    pub(crate) pose: Option<Affine3A>,
}
