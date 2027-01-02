//! An open dropdown list, which has the input while it is open.

use fanalor_ecs::World;

use super::roots::Frame;
use super::{UiControls, UiInput};
use crate::ui::UiDropdown;

impl UiControls {
    /// Gives the frame's input to the open list, if there is one; whether
    /// it took it. The pointer on the list's root, as it moves, highlights an
    /// item — one lying still over the list leaves the highlight where the
    /// keys put it, as Godot's popup does — and a click picks it, a click anywhere else closes the list unchanged —
    /// the dropdown's own box included, as a second click on a closed one
    /// opened it, and a press on another root (off the panel the list is
    /// on) too; up and down move the highlight, accept picks it, cancel
    /// closes the list.
    pub(super) fn list_input(
        &mut self,
        world: &mut World,
        frame: &Frame<'_>,
        input: &UiInput,
    ) -> bool {
        let Some(owner) = self.open_list else {
            return false;
        };
        let Some((root, layout, pointer)) = frame.root_with(owner) else {
            self.close_list(world, owner);
            return false;
        };
        let Some(rect) = layout.rect(owner) else {
            self.close_list(world, owner);
            return false;
        };
        let Some(dropdown) = world.get_mut::<UiDropdown>(owner) else {
            self.open_list = None;
            return false;
        };
        if !dropdown.open {
            // Closed from outside — a tick, or the options changed.
            self.open_list = None;
            return false;
        }
        // The list has the pointers: nothing else is hovered or held.
        for state in &mut self.roots {
            state.hovered = None;
            state.pressed = None;
        }
        self.state(root).hovered = Some(owner);
        let list = dropdown.list(rect, layout.screen());
        let row = list.and_then(|list| pointer.position.and_then(|at| list.row_at(at)));
        let moved = self
            .list_pointer
            .is_some_and(|last| pointer.position.is_some_and(|at| at != last));
        self.list_pointer = pointer.position.or(self.list_pointer);
        if let Some(row) = row.filter(|_| moved || pointer.went_down) {
            dropdown.highlighted =
                (dropdown.first + row).min(dropdown.options.len().saturating_sub(1));
        }
        let mut close = false;
        let mut changed = false;
        if pointer.went_down {
            match row {
                Some(_) => changed = dropdown.pick(),
                None => dropdown.open = false,
            }
            close = true;
        } else if frame.any_press() {
            dropdown.open = false;
            close = true;
        }
        let navigation = input.navigation;
        if !close {
            if let Some(direction) = navigation.direction {
                if direction.y > 0.0 {
                    dropdown.step(1);
                } else if direction.y < 0.0 {
                    dropdown.step(-1);
                }
            }
            if navigation.accept {
                changed = dropdown.pick();
                close = true;
            } else if navigation.cancel {
                dropdown.open = false;
                close = true;
                self.cancelled = true;
            }
        }
        if close {
            self.open_list = None;
            self.focused = Some(owner);
        }
        if changed {
            self.mark(owner, true, false);
        }
        true
    }
}
