//! The HUD size row: a slider whose value is the UI's scale, applied as it
//! moves and kept as [`UiSettings`].

use fanalor_scene::UiSlider;

use super::rows::say;
use super::{labels, OptionsScreen};
use crate::app::Tick;
use crate::options::UiSettings;

impl OptionsScreen {
    /// The slider moved: its value becomes the UI's scale from the next
    /// frame on — the screen itself redrawn at it. A value
    /// `UiControls::set_scale` refuses (a prefab whose slider runs past its
    /// range) is said and the scale stays; the row shows what holds.
    pub(super) fn take_hud_size(&mut self, tick: &mut Tick<'_>) {
        let Some(slider) = self.hud_size.filter(|&e| tick.ui.changed(e)) else {
            return;
        };
        let Some(value) = tick.world.get::<UiSlider>(slider).map(|s| s.value) else {
            return;
        };
        tick.ui.set_scale(value);
        self.ui = UiSettings::current(tick);
    }

    /// The row as the scale now is.
    pub(super) fn show_hud_size(&self, tick: &mut Tick<'_>) {
        let world = &mut *tick.world;
        if let Some(slider) = self.hud_size.and_then(|e| world.get_mut::<UiSlider>(e)) {
            slider.set(self.ui.scale);
        }
        say(world, self.hud_size_label, &labels::hud_size(self.ui.scale));
    }
}
