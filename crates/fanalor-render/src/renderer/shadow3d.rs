//! The 3D shadow map as the renderer offers it: its size within what the
//! device can make, and the last one drawn, for a reader.

use super::Renderer;
use crate::render3d::ShadowMap3D;

impl Renderer {
    /// The shadow map side drawn for `asked` (`default.render.ron`'s
    /// `shadow_resolution`): `asked`, within the device's
    /// `max_texture_dimension_2d` — 2048 guaranteed on WebGL2 — the cut
    /// said once a size. What the scene side fits its cascades to, so the
    /// texels it snaps to are the map's.
    pub fn shadow_resolution(&mut self, asked: u32) -> u32 {
        let limit = self.ctx.device().limits().max_texture_dimension_2d;
        let drawn = asked.clamp(1, limit.max(1));
        if drawn != asked && self.state3d.shadow_warned.insert(asked) {
            log::warn!(
                "a {asked}² shadow map is past this device's {limit}² texture limit; drawn at \
                 {drawn}²"
            );
        }
        drawn
    }

    /// How many tiles of the point and spot lights' shadows have been drawn
    /// since the 3D pass was made — with the first 3D shot, and again when
    /// the format or the samples it draws change. A tile is drawn only when
    /// what it would hold is not in the map already, so two frames of a
    /// still scene differ by none: for a test, or a readout.
    pub fn lamp_tiles_drawn_3d(&self) -> u64 {
        self.state3d
            .pass
            .as_ref()
            .map_or(0, |pass| pass.lamp_tiles_drawn())
    }

    /// The shadow map the last 3D shot's shadows were drawn into, while
    /// it is kept: a `Depth32Float` array, one layer per cascade and, with a
    /// point or spot light casting, the last for their tiles, standard
    /// depth (0 toward the light). For a test or a debug view to read.
    pub fn shadow_map_3d(&self) -> Option<&ShadowMap3D> {
        self.state3d
            .pass
            .as_ref()
            .and_then(|pass| pass.shadow_map())
    }
}
