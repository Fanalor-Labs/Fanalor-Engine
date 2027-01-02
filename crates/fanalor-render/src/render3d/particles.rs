//! An emitter's particles in the 3D pass: quads facing where the CPU put
//! them, one instanced draw an emitter, among the blended surfaces.
//!
//! The scene side places every particle for the view — its two half axes,
//! colour and frame of the sheet are in its instance
//! ([`ParticleInstance3D`]) — so the shader knows no facing, no curve and
//! no flipbook, and WebGL2 needs nothing it lacks: no storage buffer, no
//! compute, one stream of six attributes. The order within an emitter is
//! the instances'.
//!
//! Drawn as a blended surface is: into the HDR target at the pass's
//! samples, depth tested against what is there and not written, fogged
//! the same.

mod draws;
mod instance;
mod light;
mod picture;
mod pipeline;

pub use draws::{ParticleBlend3D, ParticleDraw3D, ParticleDraws3D};
pub use instance::ParticleInstance3D;
pub use picture::ParticlePicture3D;
pub(super) use pipeline::ParticlePipeline;
