//! Ambient occlusion: corners and contacts darker where the sky's light does
//! not reach, made from the depth of what the camera sees.
//!
//! The opaque surfaces' depth is drawn first, one sample a pixel
//! ([`depth_pass`]), the occlusion made from it at half the size and blurred
//! ([`pass`]), and the lit surface reads it into its ambient alone. Soft
//! particles read the same depth. With it off none of this is made: no pass,
//! no texture, no pipeline.

mod depth_pass;
mod pass;
mod settings;
mod targets;
mod uniform;

pub(super) use pass::{depth_sampler, unfiltered, OcclusionPass};
pub use settings::AmbientOcclusion3D;
pub(super) use targets::OcclusionTargets;
pub(super) use uniform::OcclusionGpu;
