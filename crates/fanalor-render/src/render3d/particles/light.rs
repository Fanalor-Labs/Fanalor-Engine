//! What lights the particles that are lit: everything far away at once.

use bytemuck::{Pod, Zeroable};
use glam::Vec3;

use crate::render3d::lighting::Lighting3D;
use crate::render3d::sky_light::SkyIrradiance;
use crate::render3d::MAX_DIRECTIONAL;

/// The directional lights and the ambient as nine spherical-harmonic
/// coefficients ([`SkyIrradiance`]), group 2 of a particle pipeline.
///
/// One sum a vertex for all of them, where a surface loops over its
/// lights a pixel: particles cover each other many times over, and a puff
/// of smoke has no hard edge between its lit side and its dark one, which
/// is what nine coefficients cannot hold.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub(super) struct ParticleLight {
    sh: [[f32; 4]; 9],
}

impl ParticleLight {
    /// `lighting`'s directional lights — whatever their layers — and its
    /// ambient, the sky's where a sky gives it. No shadow, and no point or
    /// spot light.
    pub fn new(lighting: &Lighting3D) -> Self {
        let finite = |c: [f32; 3]| c.map(|c| if c.is_finite() { c.max(0.0) } else { 0.0 });
        let mut light = match &lighting.sky_light {
            Some(sky) => sky.irradiance.scaled(sky.energy),
            None => SkyIrradiance::uniform(finite(lighting.ambient)),
        };
        for sun in lighting.directional.iter().take(MAX_DIRECTIONAL) {
            let toward = -sun.direction.normalize_or_zero();
            if toward == Vec3::ZERO || !toward.is_finite() {
                continue;
            }
            light = light.with_directional(toward, finite(sun.color.map(|c| c * sun.energy)));
        }
        Self {
            sh: light.coefficients().map(|[r, g, b]| [r, g, b, 0.0]),
        }
    }
}
