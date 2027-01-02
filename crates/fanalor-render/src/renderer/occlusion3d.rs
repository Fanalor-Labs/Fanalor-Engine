//! The renderer's ambient occlusion: whether its 3D shots have it, and what
//! it looks like.

use super::Renderer;
use crate::render3d::{AmbientOcclusion3D, Pass3D};

impl Renderer {
    /// Darkens corners and contacts in every 3D shot drawn from now on, as
    /// `look` says, by what the sky's and the ambient's light does not reach;
    /// `None`, the default, off (`default.render.ron`'s `ambient_occlusion`).
    ///
    /// The opaque surfaces are then drawn once more each shot, for their
    /// depth, which particles fade near too
    /// ([`ParticleInstance3D::soft`](crate::render3d::ParticleInstance3D::soft)).
    /// Off, neither that nor any texture for it is made. It may change from
    /// one frame to the next.
    pub fn set_ambient_occlusion(&mut self, look: Option<AmbientOcclusion3D>) {
        self.state3d.ambient_occlusion = look;
    }

    /// The ambient occlusion 3D shots are drawn with: see
    /// [`set_ambient_occlusion`](Self::set_ambient_occlusion).
    pub fn ambient_occlusion(&self) -> Option<AmbientOcclusion3D> {
        self.state3d.ambient_occlusion
    }

    /// How many 3D shots the ambient occlusion was drawn for since the
    /// device or the samples last changed: for a test, or a readout. None
    /// while it is off.
    pub fn occlusions_drawn_3d(&self) -> u64 {
        self.state3d
            .pass
            .as_ref()
            .map_or(0, Pass3D::occlusions_drawn)
    }

    /// How many of the kept 3D targets hold textures for it.
    pub fn kept_occlusions_3d(&self) -> usize {
        let targets = self.state3d.targets.iter();
        targets
            .filter(|(targets, _)| targets.ambient_occlusion().is_some())
            .count()
    }
}
