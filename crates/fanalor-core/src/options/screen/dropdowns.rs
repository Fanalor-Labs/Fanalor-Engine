//! The display rows' dropdowns: what they list, and a size picked on the
//! resolution row carried out.

use fanalor_scene::{UiButton, UiDropdown};

use super::{display, labels, OptionsScreen};
use crate::app::Tick;

impl OptionsScreen {
    /// The size picked on the resolution row, else the windowed size.
    pub(super) fn chosen_size(&self, tick: &Tick<'_>) -> (u32, u32) {
        self.settings
            .windowed_size
            .unwrap_or_else(|| tick.window.windowed_size())
    }

    pub(super) fn pick_resolution(&mut self, tick: &mut Tick<'_>, index: usize) {
        let Some(&size) = self.resolutions.get(index) else {
            return;
        };
        self.settings.windowed_size = Some(size);
        tick.window.set_size(size.0, size.1);
        if let Some(mode) = display::exclusive_at(tick.window, self.settings.fullscreen, size) {
            self.settings.fullscreen = mode;
            tick.window.set_fullscreen(mode);
        }
        // The exclusive mode offered is the one at the new size.
        self.modes = display::modes(tick.window, size);
        self.fill_dropdowns(tick);
    }

    /// The dropdowns' lists: the modes and the sizes, as words. Where the
    /// size is not the game's (the web) the resolution row says so and
    /// takes no clicks.
    pub(super) fn fill_dropdowns(&self, tick: &mut Tick<'_>) {
        let world = &mut *tick.world;
        if let Some(dropdown) = self
            .display_mode
            .and_then(|e| world.get_mut::<UiDropdown>(e))
        {
            dropdown.options = self.modes.iter().map(|&m| labels::mode(m)).collect();
        }
        let Some(row) = self.resolution else {
            return;
        };
        let fixed = self.resolutions.is_empty();
        if let Some(dropdown) = world.get_mut::<UiDropdown>(row) {
            dropdown.options = if fixed {
                vec![labels::SIZE_SET_BY_PAGE.to_owned()]
            } else {
                self.resolutions.iter().map(|&s| labels::size(s)).collect()
            };
        }
        if let Some(button) = world.get_mut::<UiButton>(row) {
            button.disabled = fixed;
        }
    }
}
