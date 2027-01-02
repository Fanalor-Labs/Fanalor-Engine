//! What a frame draws of its emitters: the particles, and a draw each.

use std::ops::Range;

use serde::{Deserialize, Serialize};

use super::ParticleInstance3D;

/// How a particle goes over what is behind it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum ParticleBlend3D {
    /// Covers what is behind by its alpha: smoke, dust, leaves. Drawn back
    /// to front.
    #[default]
    Alpha,
    /// Adds its light to what is behind: fire, sparks, magic. The same in
    /// any order, and brighter the more there are.
    Additive,
}

/// One emitter's draw: every particle of `instances`, in order.
#[derive(Debug, Clone)]
pub struct ParticleDraw3D<'a> {
    /// The picture each quad shows a part of: a
    /// [`ParticlePicture3D`](super::ParticlePicture3D)'s, or any other bound
    /// against [`Renderer::texture_layout`](crate::Renderer::texture_layout);
    /// the white one
    /// ([`Renderer::white_bind_group`](crate::Renderer::white_bind_group))
    /// for particles with none.
    pub texture: &'a wgpu::BindGroup,
    /// How they blend.
    pub blend: ParticleBlend3D,
    /// Which of [`ParticleDraws3D::instances`] it draws.
    pub instances: Range<u32>,
    /// Which of [`Scene3D::draws`](super::super::Scene3D::draws) it is
    /// drawn just before: where it sorts among the blended, their count to
    /// be drawn last. One before an opaque draw is drawn after every
    /// opaque one, as particles write no depth to be hidden by.
    pub before: u32,
}

/// Every emitter's particles in a frame.
#[derive(Debug, Clone, Copy, Default)]
pub struct ParticleDraws3D<'a> {
    /// The particles, an emitter's after another's.
    pub instances: &'a [ParticleInstance3D],
    /// The draws over them, by [`before`](ParticleDraw3D::before), those
    /// before the same draw in the order drawn.
    pub draws: &'a [ParticleDraw3D<'a>],
}

impl ParticleDraws3D<'_> {
    /// No particle.
    pub const NONE: Self = Self {
        instances: &[],
        draws: &[],
    };
}
