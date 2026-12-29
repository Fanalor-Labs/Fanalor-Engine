//! The window's input method: on while a text field is typed in, and told
//! when what is typed there is hidden.

use fanalor_ecs::{Entity, World};
use fanalor_scene::UiHiddenText;
use winit::window::{ImePurpose, Window};

/// Whether an input method is kept out of a hidden field, as Windows' own
/// password boxes keep it: its candidate window shows what is composed.
///
/// Not elsewhere. macOS combines a dead key and its letter only through the
/// input method, so an accent could not be typed; Wayland is told the text
/// is a password and leaves the rest to the input method, as GTK does; X11
/// has no way to tell it.
const KEPT_OUT: bool = cfg!(windows);

/// What the window was last told of its input method.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Ime {
    allowed: bool,
    purpose: ImePurpose,
    /// The field typed in.
    field: Option<Entity>,
}

impl Ime {
    /// What `editing`, the field typed in if there is one, asks for.
    ///
    /// Only while typing: a game's keys are its own otherwise, and on some
    /// platforms an input method swallows them.
    fn of(world: &World, editing: Option<Entity>) -> Self {
        let hidden = editing.is_some_and(|field| world.get::<UiHiddenText>(field).is_some());
        Self {
            allowed: editing.is_some() && !(hidden && KEPT_OUT),
            purpose: if hidden {
                ImePurpose::Password
            } else {
                ImePurpose::Normal
            },
            field: editing,
        }
    }

    /// Whether the input method is to start over for `now`: what it was
    /// composing in a hidden field would go on in the next, and show there.
    fn starts_over(self, now: Self) -> bool {
        let hidden = self.purpose == ImePurpose::Password;
        hidden && self.allowed && now.allowed && self.field != now.field
    }

    /// Tells `window` what the field typed in asks for, when it changes.
    pub(super) fn follow(&mut self, window: &Window, world: &World, editing: Option<Entity>) {
        let now = Self::of(world, editing);
        // The purpose first: Wayland sends it as it turns the input on.
        if now.purpose != self.purpose {
            window.set_ime_purpose(now.purpose);
        }
        if self.starts_over(now) {
            // Off and on is the one way winit has to drop a composition.
            window.set_ime_allowed(false);
            window.set_ime_allowed(true);
        } else if now.allowed != self.allowed {
            window.set_ime_allowed(now.allowed);
            // Its keyboard is on the screen, and winit leaves it to the app.
            #[cfg(target_os = "android")]
            crate::start::show_keyboard(now.allowed);
        }
        *self = now;
    }
}

#[cfg(test)]
mod tests {
    use fanalor_scene::UiTextField;

    use super::*;

    #[test]
    fn a_hidden_field_is_a_password_to_the_input_method() {
        let mut world = World::new();
        let field = world.spawn();
        world.insert(field, UiTextField::default());
        assert_eq!(Ime::of(&world, None), Ime::default(), "off by default");

        let plain = Ime::of(&world, Some(field));
        assert!(plain.allowed);
        assert_eq!(plain.purpose, ImePurpose::Normal);

        world.insert(field, UiHiddenText::default());
        let hidden = Ime::of(&world, Some(field));
        assert_eq!(hidden.purpose, ImePurpose::Password);
        assert_eq!(hidden.allowed, !cfg!(windows));
        assert_eq!(Ime::of(&world, None), Ime::default(), "not once it is left");
    }

    #[test]
    fn what_a_hidden_field_was_composing_does_not_go_on_in_the_next() {
        let mut world = World::new();
        let [name, password] = [(); 2].map(|()| world.spawn());
        world.insert(password, UiHiddenText::default());
        let [at_name, at_password] = [name, password].map(|field| Ime::of(&world, Some(field)));
        // Where no input method is let into it, there is none to restart.
        assert_eq!(at_password.starts_over(at_name), at_password.allowed);
        assert!(!at_password.starts_over(at_password), "typing on");
        assert!(!at_password.starts_over(Ime::default()), "turned off");
        assert!(!at_name.starts_over(at_password), "nothing to hide");
        // Shown by its button, it is the same field and goes on.
        world.remove::<UiHiddenText>(password);
        assert!(!at_password.starts_over(Ime::of(&world, Some(password))));
    }
}
