//! The options screen opened: its prefab spawned, its parts found, its
//! lists filled from the buses and the action map.

use fanalor_assets::AssetPath;
use fanalor_scene::{PrefabInstance, PrefabPart, Text, Transform2D};

use super::super::settings::Settings;
use super::{
    display, labels, language, quality, rows, words, BindingRow, OptionsConfig, OptionsError,
    OptionsScreen, VolumeRow,
};
use crate::app::Tick;
use crate::prefab_parts::Parts;

impl OptionsScreen {
    /// Spawns the screen over whatever is showing, fills its lists, and
    /// gives the keyboard and pad its first control.
    pub fn open(tick: &mut Tick<'_>, config: &OptionsConfig) -> Result<Self, OptionsError> {
        let path = AssetPath::new(&config.prefab)
            .map_err(|_| OptionsError::BadPath(config.prefab.clone()))?;
        let prefab = tick.prefab(&path);
        let instance = tick
            .spawn(prefab, Transform2D::default())
            .map_err(OptionsError::Spawn)?;
        let root = instance
            .root()
            .ok_or_else(|| OptionsError::Empty(config.prefab.clone()))?;
        // The screen is the code's from here on: a prefab sync must not
        // put back the texts and values it writes.
        for &entity in &instance.entities {
            tick.world.remove::<PrefabInstance>(entity);
            tick.world.remove::<PrefabPart>(entity);
        }
        let parts = Parts::of(tick.world, &instance.entities, "options");

        // The HUD size is kept again only if one was kept or the player
        // moves the row: `current` leaves it `None`, as a scale the game
        // set is not the player's to keep (d159).
        let mut settings = Settings::current(tick);
        if tick.saves.dir().is_some() {
            match Settings::load(tick.saves) {
                Ok(Some(kept)) => {
                    settings.windowed_size = kept.windowed_size;
                    settings.ui_scale = kept.ui_scale;
                    // Kept as the player chose it, whatever the game
                    // speaks now (a table gone since, the game's own
                    // switch): the screen records a language only when
                    // the player picks one.
                    settings.language = kept.language;
                    settings.quality = kept.quality;
                }
                Ok(None) => settings.ui_scale = Settings::kept_ui_scale(tick.saves),
                Err(e) => {
                    log::warn!("{e}; the screen starts from the game as it runs");
                    settings.ui_scale = Settings::kept_ui_scale(tick.saves);
                }
            }
        }
        let size = settings
            .windowed_size
            .unwrap_or_else(|| tick.window.windowed_size());
        let resolutions = display::resolutions(tick.window, size);
        let modes = display::modes(tick.window, size);

        let buses = config
            .buses
            .clone()
            .unwrap_or_else(|| tick.audio.buses().names().map(str::to_owned).collect());
        let volumes = match (parts.get("Volumes"), parts.get("Volume row")) {
            (Some(list), Some(template)) => {
                rows::stamp(tick, list, template, "Volume label", "Volume", &buses)
                    .into_iter()
                    .map(|(bus, row)| VolumeRow { bus, row })
                    .collect()
            }
            _ => Vec::new(),
        };

        let actions: Vec<(String, String)> = if config.actions.is_empty() {
            tick.actions
                .names()
                .filter(|name| !name.starts_with("ui_"))
                .map(|name| (name.to_owned(), labels::humanize(name)))
                .collect()
        } else {
            config.actions.clone()
        };
        let names: Vec<String> = actions.iter().map(|(name, _)| name.clone()).collect();
        let bindings = match (parts.get("Bindings"), parts.get("Binding row")) {
            (Some(list), Some(template)) => {
                rows::stamp(tick, list, template, "Binding label", "Binding", &names)
                    .into_iter()
                    .map(|(action, row)| {
                        let title = actions
                            .iter()
                            .find(|(name, _)| *name == action)
                            .map_or_else(|| labels::humanize(&action), |(_, t)| t.clone());
                        let color = row
                            .label
                            .and_then(|e| tick.world.get::<Text>(e))
                            .map_or([1.0; 4], |text| text.color);
                        BindingRow {
                            action,
                            title,
                            row,
                            color,
                        }
                    })
                    .collect()
            }
            _ => Vec::new(),
        };

        let (language, languages) = language::row(tick, &parts);
        let quality = quality::row(tick, &parts, config);
        let rows: Vec<(fanalor_ecs::Entity, &'static str)> = volumes
            .iter()
            .map(|v: &VolumeRow| (v.row.control, words::VOLUME_TIP))
            .chain(
                bindings
                    .iter()
                    .map(|b: &BindingRow| (b.row.control, words::BINDING_TIP)),
            )
            .chain(language.map(|row| (row, words::LANGUAGE_TIP)))
            .chain(quality.map(|row| (row, words::QUALITY_TIP)))
            .collect();
        let words = words::gather(tick.world, &parts, &rows);

        let mut screen = Self {
            root,
            display_mode: parts.get("Display mode"),
            resolution: parts.get("Resolution"),
            language,
            quality,
            vsync: parts.get("VSync"),
            vsync_label: parts.get("VSync label"),
            hud_size: parts.get("HUD size"),
            hud_size_label: parts.get("HUD size label"),
            reset: parts.get("Reset controls"),
            back: parts.get("Back"),
            volumes,
            bindings,
            resolutions,
            modes,
            languages,
            dropdowns_in: String::new(),
            words,
            settings,
            hud_size_dragged: None,
            waiting: None,
        };
        screen.fill_dropdowns(tick);
        words::show(tick.world, tick.locale, &screen.words);
        screen.show_everything(tick);
        tick.ui.focus(screen.display_mode.or(screen.back));
        Ok(screen)
    }
}
