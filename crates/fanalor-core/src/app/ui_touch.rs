//! Fingers the UI takes: one that goes down on a control — or anywhere
//! while a dropdown's list is open — is the UI's, not a touch zone's under
//! it, asked before the zones are given the frame's new fingers
//! (`input/touch/pointer.rs` has the rule and why).

use super::ui_input::Run;
use super::App;
use fanalor_scene::UiLayout;

impl App {
    /// Gives the UI every finger not yet given an owner that went down on
    /// what its controls take, on this frame's HUD screen as
    /// [`update_ui_controls`](Self::update_ui_controls) lays it out — so a
    /// button over a stick presses and does not steer, whichever zone is
    /// under it. While the controls do not run (the editor authoring, a
    /// screen with no area) they take no finger: the zones have them.
    ///
    /// After the frame's game screen is set and before
    /// `Input::update_actions` chooses owners. Laid out only in a frame a
    /// finger went down in.
    pub(super) fn give_ui_its_fingers(&mut self) {
        if self.input.fingers_to_place().next().is_none() || self.ui_controls_run() != Run::Yes {
            return;
        }
        let scale = self.hud.scale();
        let layout = UiLayout::from_world(&self.world, self.hud.points());
        let taken: Vec<u64> = self
            .input
            .fingers_to_place()
            .filter(|&(_, start)| {
                let at = start / scale;
                at.is_finite() && self.ui_controls.takes_press_at(&self.world, &layout, at)
            })
            .map(|(id, _)| id)
            .collect();
        for id in taken {
            self.input.give_finger_to_ui(id);
        }
    }
}
