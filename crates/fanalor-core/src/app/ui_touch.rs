//! Fingers the UI takes: one that goes down on a control — or anywhere
//! while a dropdown's list is open or a text field is typed in — is the
//! UI's, not a touch zone's under it — though one down off a field is heard
//! by an on-screen button that is an action — asked before the zones are given
//! the frame's new fingers (`input/touch/pointer.rs` has the rule and
//! why).

use super::ui_input::Run;
use super::App;
use crate::input::touch::TakenBy;
use fanalor_scene::UiLayout;

impl App {
    /// Gives the UI every finger not yet given an owner that went down on
    /// what its controls take, on this frame's HUD screen as
    /// [`update_ui_controls`](Self::update_ui_controls) lays it out: a
    /// control, so a button over a stick presses and does not steer; or
    /// anywhere while a list is open or a text field is typed in, so a tap
    /// off a name field ends the typing and steers nothing, though it
    /// presses an on-screen button that is an action. While the
    /// controls do not run (the editor authoring, a screen with no area)
    /// they take no finger: the zones have them.
    ///
    /// After the frame's game screen is set and before
    /// `Input::update_actions` chooses owners. Laid out only in a frame a
    /// finger went down in.
    pub(super) fn give_ui_its_fingers(&mut self) {
        if !self.input.has_fingers_to_place() || self.ui_controls_run() != Run::Yes {
            return;
        }
        let scale = self.hud.scale();
        let layout = UiLayout::from_world(&self.world, self.hud.points());
        let (world, controls) = (&self.world, &self.ui_controls);
        self.input.give_fingers_to_ui(|start| {
            let at = start / scale;
            if !at.is_finite() || !controls.takes_press_at(world, &layout, at) {
                None
            } else if controls.only_typing_takes_press_at(world, &layout, at) {
                Some(TakenBy::Typing)
            } else {
                Some(TakenBy::Control)
            }
        });
    }
}
