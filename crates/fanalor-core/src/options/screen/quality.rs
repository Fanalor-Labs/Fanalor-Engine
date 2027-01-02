//! The graphics quality row: the three levels, and the row hidden in a game
//! that draws nothing in 3D, where none of them would show.

use fanalor_ecs::Entity;
use fanalor_scene::UiHidden;

use super::{rows, OptionsConfig, OptionsScreen};
use crate::app::Tick;
use crate::graphics::GraphicsQuality;
use crate::prefab_parts::Parts;

/// The part the row is found by.
const PART: &str = "Graphics quality";

/// The row, if the prefab has one ([`rows::optional_dropdown`]): hidden
/// where `config` says so, or, left to the engine, in a game that has had no
/// 3D camera in its world yet.
pub(super) fn row(tick: &mut Tick<'_>, parts: &Parts, config: &OptionsConfig) -> Option<Entity> {
    let row = rows::optional_dropdown(tick.world, parts, PART)?;
    if !config.quality.unwrap_or_else(|| tick.graphics.draws_3d()) {
        tick.world.insert(row, UiHidden);
    }
    Some(row)
}

impl OptionsScreen {
    /// The level picked on its row: what 3D is drawn at from this frame on,
    /// and kept.
    pub(super) fn pick_quality(&mut self, tick: &mut Tick<'_>, index: usize) {
        if let Some(&quality) = GraphicsQuality::ALL.get(index) {
            tick.graphics.set_quality(quality);
            self.settings.quality = Some(quality);
        }
    }
}

/// Where `quality` is in the row's list.
pub(super) fn index_of(quality: GraphicsQuality) -> usize {
    GraphicsQuality::ALL
        .iter()
        .position(|&level| level == quality)
        .unwrap_or(0)
}
