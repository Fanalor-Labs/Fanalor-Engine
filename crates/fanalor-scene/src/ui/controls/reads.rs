//! What the controls say after an update: this frame's clicks, changes
//! and submissions, and what is hovered, focused, typed in and open.

use fanalor_ecs::{Entity, World};

use super::UiControls;
use crate::ui::text_field::UiTextField;

impl UiControls {
    /// Whether `control` was clicked this frame — by the pointer, or by
    /// accept on the focus. A toggle clicked has flipped.
    pub fn clicked(&self, control: Entity) -> bool {
        self.clicked.contains(&control)
    }

    /// Whether `control`'s value changed this frame: a slider moved, a
    /// toggle flipped, a text field edited, a dropdown's choice picked, a
    /// tabs container's page switched.
    pub fn changed(&self, control: Entity) -> bool {
        self.changed.contains(&control)
    }

    /// Whether Enter was pressed in the text field `control` this frame.
    pub fn submitted(&self, control: Entity) -> bool {
        self.submitted.contains(&control)
    }

    /// Whether a pointer is over `control`: the screen's, or the one on
    /// the panel it is on.
    pub fn hovered(&self, control: Entity) -> bool {
        self.roots
            .iter()
            .any(|state| state.hovered == Some(control))
    }

    /// Whether a pointer holds `control` down: pressed on it and not yet
    /// let go — a slider being dragged. False again on the update that
    /// reads the release, which still moves a slider to where it was let
    /// go.
    pub fn held(&self, control: Entity) -> bool {
        self.roots
            .iter()
            .any(|state| state.pressed == Some(control))
    }

    /// The control holding the focus, if any.
    pub fn focused(&self) -> Option<Entity> {
        self.focused
    }

    /// The text field being typed in, if one has the focus: while there is
    /// one, the loop takes text and IME input, and a game may want its own
    /// keys left alone.
    pub fn editing(&self, world: &World) -> Option<Entity> {
        self.focused
            .filter(|&e| world.get::<UiTextField>(e).is_some())
    }

    /// The dropdown whose list is open, if one is: while it is, the
    /// navigation is the list's.
    pub fn open_list(&self) -> Option<Entity> {
        self.open_list
    }

    /// Whether this frame's cancel was spent closing a dropdown's list — a
    /// screen backing out on cancel should not, this frame.
    pub fn cancelled(&self) -> bool {
        self.cancelled
    }

    /// Whether this frame's press — any pointer's, on any root — was the
    /// controls': it landed on a control, or a list was open or a field
    /// typed in, which a press anywhere closes or ends. A game that also
    /// acts on a raw press (grabbing the cursor for mouse look) leaves
    /// these alone.
    pub fn took_press(&self) -> bool {
        self.took_press
    }

    /// Whether the last update wrote `button`'s face into its sprite. One
    /// it has not — no update ran since it was made, as while a HUD is
    /// authored in the editor — draws its face at rest, its sprite left as
    /// it is.
    pub fn wrote_face(&self, button: Entity) -> bool {
        self.faced.contains(&button)
    }
}
