//! The UI's pointer among the fingers: the first finger down that no bound
//! zone has — never a stick's, a button area's or a drag's, wherever it
//! slides.
//!
//! A finger is the UI's or a zone's for its life, decided where it went
//! down, before the zones are given it: one down on what the UI takes (a
//! control, or anywhere while a dropdown's list is open) is the UI's even
//! inside a zone, as Unity's `EventSystem`, Unreal's UMG over its virtual
//! joystick and Bevy's UI picking over the world all hit the UI first; one
//! down in a bound zone and on no control is that zone's, and never
//! hovers, presses or lets go of a control; one down in neither is the
//! UI's, so a menu's background still takes a tap off a text field.
//!
//! The App asks the UI about each finger not yet given an owner
//! ([`Input::fingers_to_place`]), marks those it takes
//! ([`Input::give_finger_to_ui`]) before `Input::update_actions` chooses
//! owners, and reads the pointer after ([`Input::pointer_finger`]).

use fanalor_render::glam::Vec2;

use super::{Touch, Touches};
use crate::input::Input;

impl Touches {
    /// The finger that is the UI's pointer: of those no bound zone has, the
    /// one that went down first and is still on the screen this frame —
    /// lifted in it included, so its lift is seen. A finger with no owner
    /// yet (on a screen of no size) has no zone either.
    fn pointer(&self) -> Option<&Touch> {
        self.list
            .iter()
            .find(|touch| !touch.owner.is_some_and(|owner| owner.is_a_zones()))
    }
}

impl Input {
    /// The fingers no zone has been given yet and the UI has not taken,
    /// by id and where each went down in pixels: those the UI is asked
    /// about before [`Input::update_actions`] gives them owners.
    pub(crate) fn fingers_to_place(&self) -> impl Iterator<Item = (u64, Vec2)> + '_ {
        self.touches
            .list
            .iter()
            .filter(|touch| touch.owner.is_none() && !touch.ui)
            .map(|touch| (touch.id, touch.start))
    }

    /// The finger `id`, not yet given an owner, went down on what the UI
    /// takes: no bound zone has it, for its life.
    pub(crate) fn give_finger_to_ui(&mut self, id: u64) {
        if let Some(touch) = self
            .touches
            .list
            .iter_mut()
            .rev()
            .find(|touch| touch.id == id && touch.owner.is_none())
        {
            touch.ui = true;
        }
    }

    /// The finger the UI follows, if one is: the first down that no bound
    /// zone has. `None` with fingers down means every one is a zone's —
    /// the UI has no pointer while they are.
    pub(crate) fn pointer_finger(&self) -> Option<&Touch> {
        self.touches.pointer()
    }
}

#[cfg(test)]
mod tests {
    use crate::input::{ActionMap, Binding, Input, TouchDir, TouchPhase, TouchZone};
    use fanalor_render::glam::Vec2;

    fn map() -> ActionMap {
        let mut map = ActionMap::new();
        map.bind(
            "move_left",
            Binding::Touch(TouchZone::LeftHalf, TouchDir::Left),
        );
        map
    }

    fn input() -> Input {
        let mut input = Input::new();
        input.set_screen(Vec2::new(1200.0, 600.0));
        input
    }

    #[test]
    fn a_zones_finger_is_never_the_pointer_and_the_next_one_is() {
        let mut input = input();
        input.on_touch(1, TouchPhase::Started, Vec2::new(100.0, 300.0));
        input.update_actions(&map());
        assert_eq!(input.pointer_finger(), None, "the stick's");
        input.end_frame();
        input.on_touch(2, TouchPhase::Started, Vec2::new(900.0, 300.0));
        input.update_actions(&map());
        assert_eq!(input.pointer_finger().map(|t| t.id), Some(2));
    }

    #[test]
    fn the_first_finger_down_stays_the_pointer_whatever_its_id() {
        let mut input = input();
        input.on_touch(7, TouchPhase::Started, Vec2::new(900.0, 100.0));
        input.on_touch(3, TouchPhase::Started, Vec2::new(900.0, 500.0));
        input.update_actions(&map());
        assert_eq!(input.pointer_finger().map(|t| t.id), Some(7));
    }

    #[test]
    fn a_finger_the_ui_took_is_in_no_zone() {
        let mut input = input();
        input.on_touch(1, TouchPhase::Started, Vec2::new(100.0, 300.0));
        let placed: Vec<u64> = input.fingers_to_place().map(|(id, _)| id).collect();
        assert_eq!(placed, [1]);
        input.give_finger_to_ui(1);
        assert_eq!(input.fingers_to_place().count(), 0);
        input.on_touch(1, TouchPhase::Moved, Vec2::new(0.0, 300.0));
        input.update_actions(&map());
        assert_eq!(input.action("move_left").strength(), 0.0);
        assert_eq!(input.pointer_finger().map(|t| t.id), Some(1));
        // Still read by a zone the map does not bind, as every finger is.
        assert!(input.was_binding_pressed(Binding::Touch(TouchZone::Anywhere, TouchDir::Hold)));
    }
}
