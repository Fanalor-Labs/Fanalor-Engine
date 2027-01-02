//! The dropdowns: what they list, in the current language, and a size or a
//! language picked carried out.

use fanalor_scene::{UiButton, UiDropdown};

use super::{display, labels, OptionsScreen};
use crate::app::Tick;
use crate::graphics::GraphicsQuality;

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

    /// The language picked on its row: the game speaks it from now on,
    /// and it is kept.
    pub(super) fn pick_language(&mut self, tick: &mut Tick<'_>, index: usize) {
        let Some((language, _)) = self.languages.get(index) else {
            return;
        };
        if language != tick.locale.language() {
            tick.locale.set_language(language);
        }
        self.settings.language = Some(language.clone());
    }

    /// The dropdowns' lists: the modes, the sizes, the graphics' qualities and
    /// the languages, as
    /// words in the current language — written again whenever it changes.
    /// Where the size is not the game's (the web) the resolution row says
    /// so and takes no clicks.
    pub(super) fn fill_dropdowns(&mut self, tick: &mut Tick<'_>) {
        let locale = &*tick.locale;
        self.dropdowns_in = locale.language().to_owned();
        let world = &mut *tick.world;
        if let Some(dropdown) = self
            .display_mode
            .and_then(|e| world.get_mut::<UiDropdown>(e))
        {
            dropdown.options = self
                .modes
                .iter()
                .map(|&m| labels::mode(locale, m))
                .collect();
        }
        if let Some(dropdown) = self.quality.and_then(|e| world.get_mut::<UiDropdown>(e)) {
            dropdown.options = GraphicsQuality::ALL
                .iter()
                .map(|&q| labels::quality(locale, q))
                .collect();
        }
        if let Some(dropdown) = self.language.and_then(|e| world.get_mut::<UiDropdown>(e)) {
            dropdown.options = self
                .languages
                .iter()
                .map(|(_, name)| name.clone())
                .collect();
        }
        let Some(row) = self.resolution else {
            return;
        };
        let fixed = self.resolutions.is_empty();
        if let Some(dropdown) = world.get_mut::<UiDropdown>(row) {
            dropdown.options = if fixed {
                vec![labels::size_set_by_page(locale)]
            } else {
                self.resolutions.iter().map(|&s| labels::size(s)).collect()
            };
        }
        if let Some(button) = world.get_mut::<UiButton>(row) {
            button.disabled = fixed;
        }
    }
}
