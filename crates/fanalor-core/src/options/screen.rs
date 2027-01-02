//! The options screen while it is open: spawned from its prefab, kept in
//! step with what the player changes, saved and taken away when closed.

mod config;
mod display;
mod dropdowns;
mod hud_size;
mod labels;
mod language;
mod open;
mod quality;
mod rows;
mod show;
mod words;

pub use config::{OptionsConfig, OptionsError, Outcome};

use std::time::Duration;

use fanalor_ecs::Entity;
use fanalor_scene::hierarchy;
use fanalor_scene::{UiDropdown, UiSlider, UiToggle};

use super::settings::Settings;
use crate::app::Tick;
use crate::window::Fullscreen;
use rows::Row;

/// The action that backs out: Escape, or a pad's East, in the default map.
const CANCEL: &str = "ui_cancel";

/// What a row that clashes with another is drawn in.
const CLASH_COLOR: [f32; 4] = [1.0, 0.45, 0.4, 1.0];

/// One action's row of the controls list.
#[derive(Debug)]
struct BindingRow {
    action: String,
    title: String,
    row: Row,
    /// The label's colour as authored, put back once a clash is gone.
    color: [f32; 4],
}

/// One bus's slider.
#[derive(Debug)]
struct VolumeRow {
    bus: String,
    row: Row,
}

/// The options screen, open: the entities it spawned and what they stand
/// for. Hold one while it shows, call [`update`](Self::update) every frame
/// from the per-frame tick, and drop it when that answers
/// [`Outcome::Closed`].
///
/// Every change is carried out as it is made — the window and the HUD's
/// size from the next frame, a volume and the graphics' quality at once, a
/// binding from the next frame — and kept when the screen closes.
#[derive(Debug)]
pub struct OptionsScreen {
    root: Entity,
    /// A dropdown of [`modes`](Self::modes).
    display_mode: Option<Entity>,
    /// A dropdown of [`resolutions`](Self::resolutions).
    resolution: Option<Entity>,
    /// A dropdown of [`languages`](Self::languages), hidden when there are
    /// fewer than two.
    language: Option<Entity>,
    /// A dropdown of [`GraphicsQuality::ALL`](crate::GraphicsQuality::ALL),
    /// hidden where none of them would show.
    quality: Option<Entity>,
    vsync: Option<Entity>,
    vsync_label: Option<Entity>,
    /// A slider whose value is the UI's scale.
    hud_size: Option<Entity>,
    hud_size_label: Option<Entity>,
    reset: Option<Entity>,
    back: Option<Entity>,
    volumes: Vec<VolumeRow>,
    bindings: Vec<BindingRow>,
    resolutions: Vec<(u32, u32)>,
    /// The display modes offered, at the chosen size.
    modes: Vec<Fullscreen>,
    /// The languages offered: each as its table is named, and as it names
    /// itself.
    languages: Vec<(String, String)>,
    /// The language the dropdowns' lists and the prefab's words were last
    /// written in.
    dropdowns_in: String,
    /// The prefab's own words: its title, tabs, buttons and tooltips.
    words: Vec<words::Word>,
    /// What the screen keeps when it closes. Its `ui_scale` is the HUD
    /// size the player chose on the row, or the one kept before, or
    /// `None`: a scale the game set is not the player's to keep.
    settings: Settings,
    /// The HUD size a held drag of its slider points at, applied when the
    /// pointer lets go.
    hud_size_dragged: Option<f32>,
    /// The row whose action takes the next control pressed.
    waiting: Option<usize>,
}

impl OptionsScreen {
    /// The screen's root entity: everything it spawned is under it.
    pub fn root(&self) -> Entity {
        self.root
    }

    /// Whether a row is waiting for the control to bind.
    pub fn is_rebinding(&self) -> bool {
        self.waiting.is_some()
    }

    /// One frame: what the player changed, carried out. Answers
    /// [`Outcome::Closed`] once Back is pressed or the cancel action backs
    /// out — the screen saved and taken away by then.
    pub fn update(&mut self, tick: &mut Tick<'_>) -> Outcome {
        if !tick.world.is_alive(self.root) {
            log::warn!("the options screen was despawned under it; closing");
            return Outcome::Closed;
        }
        if let Some(row) = self.waiting {
            self.take_binding(tick, row);
            return Outcome::Open;
        }
        // A cancel the controls spent closing a dropdown's list, or one
        // pressed while a list is open, is not the screen's.
        let cancel = tick.input.action(CANCEL).pressed()
            && !tick.ui.cancelled()
            && tick.ui.open_list().is_none();
        if clicked(tick, self.back) || cancel {
            self.close(tick);
            return Outcome::Closed;
        }
        if let Some(index) = picked(tick, self.display_mode) {
            if let Some(&mode) = self.modes.get(index) {
                self.settings.fullscreen = mode;
                tick.window.set_fullscreen(mode);
            }
        }
        if let Some(index) = picked(tick, self.resolution) {
            self.pick_resolution(tick, index);
        }
        if let Some(index) = picked(tick, self.quality) {
            self.pick_quality(tick, index);
        }
        if let Some(index) = picked(tick, self.language) {
            self.pick_language(tick, index);
        }
        // Switched on the row, or by the game while the screen is open.
        if tick.locale.language() != self.dropdowns_in {
            self.fill_dropdowns(tick);
            words::show(tick.world, tick.locale, &self.words);
        }
        if let Some(toggle) = self.vsync.filter(|&e| tick.ui.changed(e)) {
            if tick.window.abilities().vsync {
                self.settings.vsync = tick.world.get::<UiToggle>(toggle).is_some_and(|t| t.on);
                tick.window.set_vsync(self.settings.vsync);
            }
        }
        self.take_hud_size(tick);
        for volume in &self.volumes {
            if !tick.ui.changed(volume.row.control) {
                continue;
            }
            let Some(value) = tick
                .world
                .get::<UiSlider>(volume.row.control)
                .map(|s| s.value)
            else {
                continue;
            };
            self.settings.volumes.insert(volume.bus.clone(), value);
            let bus = tick.audio.bus(&volume.bus);
            tick.audio.set_bus_volume(bus, value, Duration::ZERO);
        }
        if let Some(row) = self
            .bindings
            .iter()
            .position(|binding| tick.ui.clicked(binding.row.control))
        {
            self.waiting = Some(row);
        }
        if clicked(tick, self.reset) {
            tick.reset_controls();
        }
        self.show_everything(tick);
        Outcome::Open
    }

    /// Keeps the settings — the HUD size among them — and the controls,
    /// and takes the screen away. A save that fails is logged: the changes
    /// still hold for this run.
    pub fn close(&mut self, tick: &mut Tick<'_>) {
        self.let_go_of_hud_size(tick);
        if let Err(e) = self.settings.save(tick.saves) {
            log::error!("could not keep the options: {e}");
        }
        if let Err(e) = tick.save_controls() {
            log::error!("could not keep the controls: {e}");
        }
        if tick.world.is_alive(self.root) {
            hierarchy::despawn_recursive(tick.world, self.root);
        }
        tick.ui.focus(None);
        self.waiting = None;
    }

    /// The row waiting for a control: the cancel action backs out, anything
    /// else pressed becomes the action's binding of its kind.
    fn take_binding(&mut self, tick: &mut Tick<'_>, index: usize) {
        let Some(row) = self.bindings.get(index) else {
            self.waiting = None;
            return;
        };
        let control = row.row.control;
        if tick.input.action(CANCEL).pressed() {
            self.waiting = None;
        } else if let Some(binding) = tick.input.pressed_binding() {
            tick.actions.assign(&row.action, binding);
            log::info!("{} is now {binding}", row.action);
            self.waiting = None;
        } else {
            return;
        }
        // The press may have moved the focus on; it goes back to the row.
        tick.ui.focus(Some(control));
        self.show_everything(tick);
    }
}

/// The option the dropdown `control` was set to this frame, if it was.
fn picked(tick: &Tick<'_>, control: Option<Entity>) -> Option<usize> {
    let control = control.filter(|&e| tick.ui.changed(e))?;
    tick.world.get::<UiDropdown>(control).map(|d| d.selected)
}

/// Whether `control`, if the screen has it, was clicked this frame.
fn clicked(tick: &Tick<'_>, control: Option<Entity>) -> bool {
    control.is_some_and(|e| tick.ui.clicked(e))
}

#[cfg(test)]
mod tests;

/// The screen's state the tests read.
#[cfg(test)]
impl OptionsScreen {
    fn settings(&self) -> &Settings {
        &self.settings
    }

    fn mode(&self) -> crate::window::Fullscreen {
        self.settings.fullscreen
    }
}
