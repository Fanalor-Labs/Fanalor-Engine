//! The frame's pointer, navigation and typing when no list has them:
//! hover, press, drag, click, the wheel — and what clicks do.

use fanalor_assets::Fonts;
use fanalor_ecs::World;
use fanalor_render::glam::Vec2;

use super::{hit, scrolling, UiControls, UiInput};
use crate::text::Text;
use crate::ui::button::UiButton;
use crate::ui::layout::UiLayout;
use crate::ui::text_field::{view, UiTextField};
use crate::ui::toggle::UiToggle;
use crate::ui::{tabs, UiDropdown, UiTab};

impl UiControls {
    /// The frame's input when no list has it: hover, press, drag, click,
    /// the wheel, the navigation, typing — and what clicks do to toggles,
    /// tabs and dropdowns.
    pub(super) fn input(
        &mut self,
        world: &mut World,
        layout: &UiLayout,
        fonts: Option<&Fonts>,
        input: &UiInput,
    ) {
        let pointer = input.pointer;
        self.hovered = pointer
            .position
            .and_then(|at| hit::control_at(world, layout, at));
        if pointer.went_down {
            self.pressed = self.hovered;
            if self.hovered.is_some() {
                self.focused = self.hovered;
            } else if self.editing(world).is_some() {
                // A click off a text field ends typing in it.
                self.focused = None;
            }
        }
        if let (Some(held), Some(at)) = (self.pressed, pointer.position) {
            self.drag(world, layout, fonts, held, at, pointer);
        }
        if pointer.went_up {
            if let Some(control) = self.pressed.take() {
                if self.hovered == Some(control) && world.get::<UiButton>(control).is_some() {
                    self.clicked.push(control);
                }
            }
        }
        if pointer.scroll != Vec2::ZERO {
            if let Some(at) = pointer.position {
                scrolling::wheel(world, layout, at, pointer.scroll);
            }
        }

        self.navigate(world, layout, input.navigation);
        if let Some(field) = self.editing(world) {
            // Measured as the field's text is drawn, so the arrows step in
            // visual order through mixed-direction text.
            let style = world.get::<Text>(field).cloned();
            let measure = |content: &str| -> Option<Vec<f32>> {
                view::stops(style.as_ref()?, content, fonts?)
            };
            let edited = world
                .get_mut::<UiTextField>(field)
                .map(|f| f.take_measured(&input.text, &measure))
                .unwrap_or_default();
            self.mark(field, edited.changed, edited.submitted);
        }
        for control in self.clicked.clone() {
            if let Some(dropdown) = world.get_mut::<UiDropdown>(control) {
                dropdown.open_list();
                if dropdown.open {
                    self.open_list = Some(control);
                }
                continue;
            }
            if world.get::<UiTab>(control).is_some() {
                if let Some(container) = tabs::select(world, control) {
                    self.mark(container, true, false);
                }
                continue;
            }
            if let Some(toggle) = world.get_mut::<UiToggle>(control) {
                toggle.on = !toggle.on;
                self.changed.push(control);
            }
        }
    }
}
