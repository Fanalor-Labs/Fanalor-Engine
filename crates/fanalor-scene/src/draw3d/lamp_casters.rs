//! What casts into each of the view's point and spot lights' tiles.

use super::casters::{group_casters, sort_casters};
use super::DrawList3D;
use crate::lighting3d::Gathered3D;

impl DrawList3D {
    /// Nothing casts into any lamp's tile.
    pub(super) fn clear_lamps(&mut self) {
        self.lamp_casters.clear();
        self.lamp_draws.clear();
        self.lamp_tile_draws.clear();
    }

    /// Fills the list's lamp casters for the tiles of `gathered`'s lights
    /// that cast ([`Gathered3D::fit_lamps`]) — each tile's instances that
    /// cast ([`MeshInstance3D::cast_shadows`](crate::MeshInstance3D::cast_shadows),
    /// never a blended one), are on a layer the light lights and may shadow
    /// it ([`LampTile3D::may_shadow`](fanalor_render::render3d::LampTile3D::may_shadow)),
    /// seen by the view or not — grouped as the sun's casters are. One in
    /// two tiles is drawn in both. None cast empties them. Call after
    /// [`rebuild`](Self::rebuild), whose candidates it reads.
    ///
    /// A mesh a lamp does not light does not shade it either, unlike the
    /// sun's: a lamp on its own layer, lighting a stage, is not darkened
    /// by what it was told to leave out.
    pub fn cast_lamps(&mut self, gathered: &Gathered3D) {
        self.clear_lamps();
        let Some(lamps) = &gathered.lighting.lamp_shadows else {
            return;
        };
        self.lamp_tile_draws.resize(lamps.tiles().len(), 0..0);
        for light in lamps.lights() {
            let Some(reach) = gathered.punctual.get(light.light) else {
                continue;
            };
            // Sorted once a light, then each of its tiles takes what it
            // sees of them in that order. The range is each tile's to say
            // too: here it only spares sorting what none will take.
            let range = reach.range * reach.range;
            sort_casters(&self.candidates, &mut self.caster_keys, |c| {
                let bounds = &c.world_bounds;
                let nearest = reach.position.clamp(bounds.min, bounds.max);
                c.light_layers & reach.layers != 0
                    && (nearest - reach.position).length_squared() <= range
            });
            for at in lamps.tiles_of(light) {
                let tile = &lamps.tiles()[at];
                self.lamp_tile_draws[at] = group_casters(
                    &self.candidates,
                    &self.caster_keys,
                    |c| tile.may_shadow(&c.world_bounds),
                    (&mut self.lamp_casters, &mut self.lamp_draws),
                );
            }
        }
    }
}
