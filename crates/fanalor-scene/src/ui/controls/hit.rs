//! Where a press lands: the usable control under a point, and whether the
//! controls would take a press there at all — what decides, before a
//! finger is given to a touch zone, that it is the UI's instead
//! (decision 170a, "the UI pointer").

use fanalor_ecs::{Entity, World};
use fanalor_render::glam::Vec2;

use super::{focus, UiControls};
use crate::ui::layout::UiLayout;
use crate::ui::UiDropdown;

impl UiControls {
    /// Whether a press at `at`, in points, would be the controls': on a
    /// usable control (a label or a handle counts as the control it is
    /// part of), or anywhere while a dropdown's list is open, where a press
    /// off the list closes it. Elements that are no control — a panel, a
    /// label of nothing, a full-screen container — take no press: a finger
    /// on them is the game's.
    ///
    /// Read on the layout of the frame the press comes in, before
    /// [`update`](Self::update) runs on it.
    pub fn takes_press_at(&self, world: &World, layout: &UiLayout, at: Vec2) -> bool {
        let list_open = self
            .open_list
            .and_then(|owner| world.get::<UiDropdown>(owner))
            .is_some_and(|dropdown| dropdown.open);
        list_open || control_at(world, layout, at).is_some()
    }
}

/// The usable control a pointer at `at` is over: the topmost element
/// there, or the nearest control above it, if it takes input now.
pub(super) fn control_at(world: &World, layout: &UiLayout, at: Vec2) -> Option<Entity> {
    crate::ui::element_at(world, layout, at)
        .and_then(|hit| focus::control_owning(world, hit))
        .filter(|&e| focus::usable(world, layout, e))
}
