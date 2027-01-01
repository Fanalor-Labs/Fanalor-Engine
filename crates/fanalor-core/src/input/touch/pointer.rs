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
//! **While a text field is typed in, an on-screen button hears the tap
//! too.** A finger down off the field is the UI's, whose press ends the
//! typing, and steers nothing: no stick, no look. But one down on a
//! button — a rectangle of the map's own that is only held
//! (`ActionMap::button_zones`) — presses it as well, as a mouse button
//! bound to an action is heard wherever the click lands: a chat's close
//! button closes it with one tap, and does so where the game gives the
//! field the focus back each frame (issue #292). The finger is the pointer
//! in the frame it went down, which ends the typing, and the button's from
//! then on, so the next finger has the UI while it is held.
//!
//! The App asks the UI about each finger not yet given an owner
//! ([`Input::has_fingers_to_place`], [`Input::give_fingers_to_ui`]) before `Input::update_actions` chooses
//! owners, and reads the pointer after ([`Input::pointer_finger`]).

use fanalor_render::glam::Vec2;

use super::{Touch, Touches};
use crate::input::Input;

/// What of the UI takes a finger.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TakenBy {
    /// A control under it, or an open list that any press closes: no zone
    /// is given it.
    Control,
    /// A text field typed in elsewhere, its typing ended by the press: an
    /// on-screen button has it too.
    Typing,
}

impl Touches {
    /// The finger that is the UI's pointer: of those no bound zone has —
    /// or, in the frame it went down, one a button shares with it — the
    /// one that went down first and is still on the screen this frame,
    /// lifted in it included, so its lift is seen. A finger with no owner
    /// yet (on a screen of no size) has no zone either.
    fn pointer(&self) -> Option<&Touch> {
        self.list.iter().find(|touch| {
            let zones = touch.owner.is_some_and(|owner| owner.is_a_zones());
            !zones || (touch.began && touch.ui.is_some())
        })
    }
}

impl Input {
    /// Whether a finger waits for an owner that the UI has not taken:
    /// what the UI is asked about before [`Input::update_actions`] gives
    /// owners.
    pub(crate) fn has_fingers_to_place(&self) -> bool {
        self.touches
            .list
            .iter()
            .any(|touch| touch.owner.is_none() && touch.ui.is_none())
    }

    /// Gives the UI each finger no zone has been given yet and the UI has
    /// not taken that `takes`, asked where it went down in pixels, says it
    /// went down on what the UI takes: for its life no bound zone has it,
    /// or only a button's ([`TakenBy`]).
    /// Each finger is asked once and marked where it is in the list, so an
    /// id a platform reuses within a frame (a tap lifted, a thumb down with
    /// the same id) marks only the finger asked about.
    pub(crate) fn give_fingers_to_ui(&mut self, mut takes: impl FnMut(Vec2) -> Option<TakenBy>) {
        for touch in self.touches.list.iter_mut() {
            if touch.owner.is_none() && touch.ui.is_none() {
                touch.ui = takes(touch.start);
            }
        }
    }

    /// The finger the UI follows, if one is: the first down that no bound
    /// zone has. `None` with fingers down means every one is a zone's —
    /// the UI has no pointer while they are.
    pub(crate) fn pointer_finger(&self) -> Option<&Touch> {
        self.touches.pointer()
    }

    /// The fingers the 3D world may be pointed at with
    /// (`app/pointer3d.rs`): those neither a bound zone nor the UI has —
    /// a thumb on a stick steers, and one on a button presses it, but
    /// neither picks what is behind it. A finger with no owner yet is free.
    pub(crate) fn world_fingers(&self) -> impl Iterator<Item = &Touch> {
        self.touches.list.iter().filter(|touch| {
            touch.ui.is_none() && !touch.owner.is_some_and(|owner| owner.is_a_zones())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::TakenBy;
    use crate::input::{
        ActionMap, Binding, Direction, Input, MouseAxis, TouchDir, TouchPhase, TouchZone,
    };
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
        assert!(input.has_fingers_to_place());
        input.give_fingers_to_ui(|_| Some(TakenBy::Control));
        assert!(!input.has_fingers_to_place());
        input.on_touch(1, TouchPhase::Moved, Vec2::new(0.0, 300.0));
        input.update_actions(&map());
        assert_eq!(input.action("move_left").strength(), 0.0);
        assert_eq!(input.pointer_finger().map(|t| t.id), Some(1));
        // Still read by a zone the map does not bind, as every finger is.
        assert!(input.was_binding_pressed(Binding::Touch(TouchZone::Anywhere, TouchDir::Hold)));
    }

    #[test]
    fn a_finger_off_a_field_typed_in_is_heard_by_a_button_and_by_no_stick() {
        let area = |left| TouchZone::Area {
            left,
            top: 0,
            width: 10,
            height: 100,
        };
        // A button over the stick's half, and a zone both held and slid in.
        let (jump, both) = (area(0), area(90));
        let mut map = map();
        map.bind("jump", Binding::Touch(jump, TouchDir::Hold));
        map.bind("aim", Binding::Touch(both, TouchDir::Hold));
        map.bind(
            "look",
            Binding::TouchDrag {
                zone: both,
                axis: MouseAxis::X,
                direction: Direction::Positive,
                scale: 1.0,
            },
        );
        // A quarter of the screen is no button anyone sees.
        map.bind(
            "fire",
            Binding::Touch(TouchZone::BottomRight, TouchDir::Hold),
        );
        for (x, y, heard) in [
            (60.0, 300.0, true),
            (300.0, 300.0, false),
            (1150.0, 300.0, false),
            (800.0, 500.0, false),
        ] {
            let mut input = input();
            input.on_touch(1, TouchPhase::Started, Vec2::new(x, y));
            input.give_fingers_to_ui(|_| Some(TakenBy::Typing));
            input.on_touch(1, TouchPhase::Moved, Vec2::new(x - 50.0, y));
            input.update_actions(&map);
            assert_eq!(input.action("jump").pressed(), heard, "down at {x}");
            for other in ["move_left", "aim", "look", "fire"] {
                assert_eq!(input.action(other).strength(), 0.0, "{other} at {x}");
            }
            assert_eq!(input.pointer_finger().map(|t| t.id), Some(1), "the UI's");
            assert_eq!(input.world_fingers().count(), 0);
            // Held on, the button's alone: the next finger has the UI.
            input.end_frame();
            input.on_touch(2, TouchPhase::Started, Vec2::new(900.0, 100.0));
            input.give_fingers_to_ui(|_| Some(TakenBy::Control));
            input.update_actions(&map);
            let pointer = if heard { 2 } else { 1 };
            assert_eq!(input.pointer_finger().map(|t| t.id), Some(pointer));
        }
    }

    #[test]
    fn an_id_reused_in_one_frame_marks_only_the_finger_asked_about() {
        let mut input = input();
        // A tap on a button at (900, 100), lifted, then a thumb on the
        // stick: both id 0, in one frame.
        let button = Vec2::new(900.0, 100.0);
        input.on_touch(0, TouchPhase::Started, button);
        input.on_touch(0, TouchPhase::Ended, button);
        input.on_touch(0, TouchPhase::Started, Vec2::new(300.0, 300.0));
        let mut asked = 0;
        input.give_fingers_to_ui(|start| {
            asked += 1;
            (start == button).then_some(TakenBy::Control)
        });
        assert_eq!(asked, 2);
        input.on_touch(0, TouchPhase::Moved, Vec2::new(200.0, 300.0));
        input.update_actions(&map());
        assert_eq!(input.action("move_left").strength(), 1.0, "the stick's");
        let pointer = input.pointer_finger().expect("the tap");
        assert_eq!(pointer.start, button);
        assert!(pointer.ended);
        // Asked again, a finger already taken or placed is not.
        input.give_fingers_to_ui(|_| panic!("every finger is placed"));
    }
}
