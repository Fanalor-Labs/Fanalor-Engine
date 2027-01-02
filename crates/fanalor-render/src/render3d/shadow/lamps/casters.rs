//! What casts into each of a view's lamp tiles.

use std::ops::Range;

use crate::render3d::instance::Instance3D;
use crate::render3d::scene::MeshDraw3D;

/// The casters of a [`LampShadows3D`](super::LampShadows3D): every caster
/// instance of every tile, the instanced draws over them, and which of the
/// draws each tile makes. Only the tiles drawn this frame are uploaded.
#[derive(Debug, Clone)]
pub struct LampCasters3D<'a> {
    /// The casters' instances: one seen by two tiles is in both.
    pub instances: &'a [Instance3D],
    /// The draws over them; each names a range of `instances`.
    pub draws: &'a [MeshDraw3D<'a>],
    /// Which of `draws` each of
    /// [`LampShadows3D::tiles`](super::LampShadows3D::tiles) draws, in its
    /// order; a tile past the end draws none.
    pub tiles: &'a [Range<u32>],
}

impl LampCasters3D<'_> {
    /// Nothing casts.
    pub const NONE: LampCasters3D<'static> = LampCasters3D {
        instances: &[],
        draws: &[],
        tiles: &[],
    };

    /// The draws of tile `at`; none, said, for a range `draws` has not.
    pub(super) fn of_tile(&self, at: usize) -> &[MeshDraw3D<'_>] {
        let range = self.tiles.get(at).cloned().unwrap_or(0..0);
        self.draws
            .get(range.start as usize..range.end as usize)
            .unwrap_or_else(|| {
                log::error!(
                    "lamp tile {at} names caster draws {range:?} of {}; skipped (a draw list bug)",
                    self.draws.len()
                );
                &[]
            })
    }

    /// The instances `draw` names; none, said, for a range they have not.
    pub(super) fn instances_of(&self, draw: &MeshDraw3D<'_>) -> &[Instance3D] {
        let run = &draw.instances;
        self.instances
            .get(run.start as usize..run.end as usize)
            .unwrap_or_else(|| {
                log::error!(
                    "a lamp's caster draw names instances {run:?} of {}; skipped (a draw list \
                     bug)",
                    self.instances.len()
                );
                &[]
            })
    }
}
