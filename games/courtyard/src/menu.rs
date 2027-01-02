//! The engine's options screen over the game: opened by the HUD's button,
//! with the mouse or a finger, or by the `options` action, Escape or a
//! pad's Start. Alone or in a match the yard goes on under it; this run's
//! player stands still until it closes ([`Pilot::Still`](crate::Pilot)) and
//! its camera too: the right stick and a finger are the screen's.

use fanalor_core::options::{OptionsConfig, OptionsScreen, Outcome};
use fanalor_core::{CursorGrab, KeyCode, Tick};
use fanalor_ecs::{Entity, World};
use fanalor_scene::camera_rig::LookActions;
use fanalor_scene::hierarchy::{despawn_recursive, parent_of};
use fanalor_scene::{Name, UiHidden};

use crate::look;

/// The HUD's button.
pub const BUTTON: &str = "Options Button";

/// The actions the screen offers to rebind, as it names them.
pub const REBINDABLE: [(&str, &str); 6] = [
    ("move_forward", "Walk forward"),
    ("move_back", "Walk back"),
    ("move_left", "Walk left"),
    ("move_right", "Walk right"),
    ("run", "Run"),
    ("tag", "Tag"),
];

/// The screen's root, as its prefab names it.
const ROOT: &str = "Options";

/// The options screen while it shows.
#[derive(Debug, Default)]
pub struct Menu {
    /// Boxed: a run spends its life without.
    screen: Option<Box<OptionsScreen>>,
    /// What turned each camera before it opened.
    looks: Vec<(Entity, LookActions)>,
}

impl Menu {
    /// Whether it is over the game.
    pub fn is_open(&self) -> bool {
        self.screen.is_some()
    }

    /// Takes away a screen the game before this one left open: the editor
    /// reloads a game's code within a play, and what the old game knew of
    /// its screen — the cameras' actions too — went with it.
    pub fn start(world: &mut World) {
        let left: Vec<Entity> = world
            .query::<Name>()
            .filter(|(_, name)| name.as_str() == ROOT)
            .map(|(entity, _)| entity)
            .filter(|&entity| parent_of(world, entity).is_none())
            .collect();
        for &screen in &left {
            despawn_recursive(world, screen);
        }
        if !left.is_empty() {
            look::let_go_lost(world);
        }
    }

    /// One frame of it: opened when asked for, unless `covered` by another
    /// screen. Answers whether this frame's keys and clicks are its own —
    /// the frame that closes it included.
    pub fn update(&mut self, tick: &mut Tick<'_>, covered: bool) -> bool {
        let was_open = self.is_open();
        if let Some(screen) = self.screen.as_mut() {
            if screen.update(tick) == Outcome::Closed {
                self.screen = None;
                look::let_go(tick.world, std::mem::take(&mut self.looks));
            }
        } else if !covered && asked(tick) {
            self.open(tick);
        }
        hide(tick.world, covered || self.is_open());
        was_open || self.is_open()
    }

    fn open(&mut self, tick: &mut Tick<'_>) {
        match OptionsScreen::open(tick, &OptionsConfig::with_actions(&REBINDABLE)) {
            Ok(screen) => {
                self.screen = Some(Box::new(screen));
                self.looks = look::hold(tick.world);
                // A pad's Start may come while a click holds the cursor.
                tick.window.set_cursor_grab(CursorGrab::None);
                tick.window.set_cursor_visible(true);
            }
            Err(error) => log::error!("courtyard: no options screen: {error}"),
        }
    }
}

/// Whether the player asked for the screen this frame. The Escape that
/// lets a held cursor go (`look.rs`) asks for nothing else; the next does.
fn asked(tick: &Tick<'_>) -> bool {
    let lets_go = tick.window.cursor_grab() != CursorGrab::None
        && tick.input.was_key_pressed(KeyCode::Escape);
    let pressed = tick.input.action("options").pressed() && !lets_go;
    pressed || button(tick.world).is_some_and(|button| tick.ui.clicked(button))
}

fn button(world: &World) -> Option<Entity> {
    world
        .query::<Name>()
        .find(|(_, name)| name.as_str() == BUTTON)
        .map(|(entity, _)| entity)
}

/// The HUD's button is there when it does something.
fn hide(world: &mut World, hidden: bool) {
    let Some(button) = button(world) else {
        return;
    };
    if hidden && world.get::<UiHidden>(button).is_none() {
        world.insert(button, UiHidden);
    } else if !hidden {
        world.remove::<UiHidden>(button);
    }
}
