//! The HUD size row: a slider whose value is the UI's scale — stepped by
//! the keyboard or a pad it applies at once, dragged it applies when let
//! go — kept as [`UiSettings`] once the player has chosen one.

use fanalor_scene::UiSlider;

use super::rows::say;
use super::{labels, OptionsScreen};
use crate::app::Tick;
use crate::options::UiSettings;

impl OptionsScreen {
    /// The slider moved. Held by the pointer, it only points at a value:
    /// applying it would grow the panel under the pointer, which would
    /// then point at another value, a frame later another — so the value
    /// waits for the pointer to let go, the label showing it meanwhile.
    /// Not held — a step of the keyboard or a pad, or the release — it is
    /// the UI's scale from the next frame on.
    pub(super) fn take_hud_size(&mut self, tick: &mut Tick<'_>) {
        let Some(slider) = self.hud_size else {
            return;
        };
        if tick.ui.changed(slider) {
            if let Some(value) = tick.world.get::<UiSlider>(slider).map(|s| s.value) {
                self.hud_size_dragged = Some(value);
            }
        }
        if !tick.ui.held(slider) {
            if let Some(value) = self.hud_size_dragged.take() {
                self.choose_hud_size(tick, value);
            }
        }
    }

    /// Applies `value`, the row's, as the UI's scale: to a ten-thousandth,
    /// so a step of 0.05 is kept as `1.15`, not `1.1500001`. A value
    /// `UiControls::set_scale` refuses (a prefab whose slider runs past its
    /// range) is said there, and nothing is chosen.
    fn choose_hud_size(&mut self, tick: &mut Tick<'_>, value: f32) {
        let value = (value * 10_000.0).round() / 10_000.0;
        tick.ui.set_scale(value);
        if tick.ui.scale() == value {
            self.hud_size_chosen = Some(value);
        }
    }

    /// The screen closes: a drag still held is let go of, and a HUD size
    /// the player chose is kept. One they did not touch is left as the
    /// file has it.
    pub(super) fn keep_hud_size(&mut self, tick: &mut Tick<'_>) {
        if let Some(value) = self.hud_size_dragged.take() {
            self.choose_hud_size(tick, value);
        }
        let Some(scale) = self.hud_size_chosen else {
            return;
        };
        let kept = UiSettings {
            scale,
            ..UiSettings::default()
        };
        if let Err(e) = kept.save(tick.saves) {
            log::error!("could not keep the HUD size: {e}");
        }
    }

    /// The row as the scale now is — or as a held drag points: the slider
    /// at it, within its range, and the label saying the slider's value, so
    /// the two never disagree. A scale the game set past the slider's
    /// range shows the slider's end.
    pub(super) fn show_hud_size(&self, tick: &mut Tick<'_>) {
        let value = self.hud_size_dragged.unwrap_or_else(|| tick.ui.scale());
        let world = &mut *tick.world;
        let shown = match self.hud_size.and_then(|e| world.get_mut::<UiSlider>(e)) {
            Some(slider) => {
                slider.set(value);
                slider.value
            }
            None => value,
        };
        say(world, self.hud_size_label, &labels::hud_size(shown));
    }
}
