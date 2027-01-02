//! The frame's pointer, navigation and typing when no list has them:
//! hover, press, drag, click, the wheel — and what clicks do.

use fanalor_assets::Fonts;
use fanalor_ecs::World;
use fanalor_render::glam::Vec2;

use super::roots::Frame;
use super::{hit, scrolling, UiControls, UiInput};
use crate::text::Text;
use crate::ui::button::UiButton;
use crate::ui::root::UiRoot;
use crate::ui::text_field::{hidden_text, privacy::Privacy, view, ClipboardInput, UiTextField};
use crate::ui::toggle::UiToggle;
use crate::ui::{tabs, UiDropdown, UiTab};

impl UiControls {
    /// The frame's input when no list has it: each root's hover, press,
    /// drag, click and wheel by its own pointer; the focus; the
    /// navigation; typing and the clipboard's keys — and what clicks do to
    /// toggles, tabs and dropdowns. Whether a press landed on a control.
    pub(super) fn input(
        &mut self,
        world: &mut World,
        frame: &Frame<'_>,
        fonts: Option<&Fonts>,
        input: &UiInput,
        mut clipboard: Option<ClipboardInput<'_>>,
    ) -> bool {
        // The control a press landed on, on any root, and whether any
        // pointer went down: one physical press is seen by the screen's
        // pointer and by the panel's it is over.
        let mut landed = None;
        let mut pressed = false;
        let mut wheeled = false;
        for (root, layout, pointer) in frame.roots() {
            let hovered = pointer
                .position
                .and_then(|at| hit::control_at(world, layout, at));
            let state = self.state(root);
            state.hovered = hovered;
            if pointer.went_down {
                pressed = true;
                state.pressed = hovered;
                if let Some(control) = hovered {
                    landed = Some((root, control));
                }
            }
            if let (Some(held), Some(at)) = (state.pressed, pointer.position) {
                self.drag(world, layout, fonts, held, at, pointer);
            }
            if pointer.went_up {
                let state = self.state(root);
                if let Some(control) = state.pressed.take() {
                    if state.hovered == Some(control)
                        && world.get::<UiButton>(control).is_some()
                        && !self.clicked.contains(&control)
                    {
                        self.clicked.push(control);
                    }
                }
            }
            // The screen's first: a panel behind a scroll the HUD wheeled
            // is not wheeled too.
            if pointer.scroll != Vec2::ZERO && !wheeled {
                if let Some(at) = pointer.position {
                    wheeled = scrolling::wheel(world, layout, at, pointer.scroll);
                }
            }
        }
        match landed {
            // A panel's control keeps the keyboard only when it is typed
            // in: a button pressed on a sign across the yard is not one
            // the arrows and Enter keep pressing from anywhere.
            Some((UiRoot::Panel(_), control)) if world.get::<UiTextField>(control).is_none() => {
                self.focused = None;
            }
            Some((_, control)) => self.focused = Some(control),
            // A click off a text field ends typing in it.
            None if pressed && self.editing(world).is_some() => self.focused = None,
            None => {}
        }

        // Within the root the focus is on: pad navigation into a panel is
        // not built, and out of one it would jump to the screen's corner.
        let layout = self
            .focused
            .and_then(|focused| frame.layout_of(focused))
            .unwrap_or_else(|| frame.screen());
        self.navigate(world, layout, input.navigation);
        if let Some(field) = self.editing(world) {
            // Measured as the field's text is drawn, so the arrows step in
            // visual order through mixed-direction text.
            let style = world.get::<Text>(field).cloned();
            let sign = hidden_text::sign_of(world, field, style.as_ref(), fonts);
            let measure = |content: &str| -> Option<Vec<f32>> {
                view::stops(style.as_ref()?, &hidden_text::masked(content, sign), fonts?)
            };
            let privacy = Privacy::of(world, field);
            let edited = world
                .get_mut::<UiTextField>(field)
                .map(|f| match clipboard.as_mut() {
                    Some(clipboard) => {
                        f.take_with_clipboard(&input.text, clipboard, privacy, &measure)
                    }
                    None => f.take_private(&input.text, privacy, &measure),
                })
                .unwrap_or_default();
            self.mark(field, edited.changed, edited.submitted);
        }
        for control in self.clicked.clone() {
            if let Some(dropdown) = world.get_mut::<UiDropdown>(control) {
                dropdown.open_list();
                if dropdown.open {
                    self.open_list = Some(control);
                    self.list_pointer = None;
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
        landed.is_some()
    }
}
