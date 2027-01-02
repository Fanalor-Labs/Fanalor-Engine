//! The state of every control — which is hovered, held and focused — and
//! what happened to each this frame.

mod drag;
mod focus;
mod hit;
mod input;
mod list;
mod navigate;
mod reads;
mod roots;
mod scale;
mod screen;
mod scrolling;
mod show;
mod tips;

use std::collections::HashSet;
use std::sync::Arc;

use fanalor_assets::Fonts;
use fanalor_ecs::{Entity, World};
use fanalor_render::glam::Vec2;

use super::layout::UiLayout;
use super::scroll::UiScroll;
use super::tabs;
use super::text_field::{ClipboardInput, TextInput};
use super::theme::{self, UiTheme};

pub use focus::is_control;
pub use roots::PanelInput;

use roots::{Frame, RootState};

/// The pointer this frame, in points from the top-left of the screen.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Pointer {
    /// `None` when the cursor is outside the window or unknown.
    pub position: Option<Vec2>,
    /// Whether the primary button went down this frame.
    pub went_down: bool,
    /// Whether the primary button came up this frame.
    pub went_up: bool,
    /// Wheel lines this frame: positive is up, and right.
    pub scroll: Vec2,
    /// Shift held: a click in a text field extends its selection.
    pub extend: bool,
}

/// Keyboard and gamepad navigation this frame.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Navigation {
    /// The direction asked for, screen space (y down), or `None`.
    pub direction: Option<Vec2>,
    /// Press the focused control.
    pub accept: bool,
    /// Back out: closes an open dropdown list (`ui_cancel`).
    pub cancel: bool,
}

/// Everything the controls are told in one frame.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct UiInput {
    /// The pointer's position and buttons.
    pub pointer: Pointer,
    /// Keyboard and gamepad navigation.
    pub navigation: Navigation,
    /// Typing, for the focused text field.
    pub text: TextInput,
    /// Seconds since the last update, which a tooltip's delay counts.
    pub delta: f32,
}

/// Which control is hovered, held and focused, and which were clicked,
/// changed or submitted this frame. One per game; the loop updates it
/// before the tick reads it.
///
/// One pointer per root (stage 179b): the screen's HUD and each
/// [`UiPanel3D`](super::UiPanel3D) a frame gives
/// ([`update_with_panels`](Self::update_with_panels)) has its own hover,
/// press and drag, and its own tooltip counting; the focus — where the
/// keyboard types — and an open dropdown's list are one, wherever they
/// are.
///
/// A control is an element with a [`UiButton`](super::UiButton) (a
/// [`UiToggle`](super::UiToggle), a [`UiTab`](super::UiTab) and a
/// [`UiDropdown`](super::UiDropdown) are one too), a
/// [`UiSlider`](super::UiSlider) or a [`UiTextField`](super::UiTextField).
/// They share one focus, moved by the pointers and by the navigation, as Godot's viewport keeps one focus owner for every
/// `Control`. It also holds the [`UiTheme`] the controls take and the
/// game's [`scale`](Self::scale) of the whole UI.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct UiControls {
    /// Each root's pointer: what it hovers and holds, its tooltip's count.
    roots: Vec<RootState>,
    focused: Option<Entity>,
    clicked: Vec<Entity>,
    changed: Vec<Entity>,
    submitted: Vec<Entity>,
    /// The focus the last update brought into view: a focus moved since,
    /// by the navigation or by [`focus`](Self::focus), is scrolled to.
    revealed: Option<Entity>,
    /// The dropdown whose list is open.
    open_list: Option<Entity>,
    /// Where the pointer last was while it was: a still one leaves the
    /// highlight to the keys.
    list_pointer: Option<Vec2>,
    /// Whether this frame's cancel closed a list.
    cancelled: bool,
    /// Whether this frame's press was the controls': on a control, or
    /// anywhere while a list was open or a field typed in.
    took_press: bool,
    theme: Option<Arc<UiTheme>>,
    /// The elements the theme has been written into.
    styled: HashSet<Entity>,
    /// The buttons whose face the last update wrote into their sprite:
    /// one not among them draws its face at rest ([`mesh::batch`]).
    ///
    /// [`mesh::batch`]: super::mesh::batch
    faced: HashSet<Entity>,
    /// The game's multiplier on every UI point: its "HUD size".
    scale: scale::Scale,
    /// The screen the loop lays this frame's UI out on.
    screen: screen::Screen,
}

impl UiControls {
    /// Moves the focus to `control` — where a menu opening puts it, so the
    /// keyboard has somewhere to start.
    pub fn focus(&mut self, control: Option<Entity>) {
        self.focused = control;
    }

    /// Makes `theme` the look of every control that keeps none of its own,
    /// from the next update: every element is styled again. `None` stops
    /// theming new elements; those already styled keep the last look.
    pub fn set_theme(&mut self, theme: Option<UiTheme>) {
        self.theme = theme.map(Arc::new);
        self.styled.clear();
    }

    /// The theme controls take, if one is set.
    pub fn theme(&self) -> Option<&UiTheme> {
        self.theme.as_deref()
    }

    /// Updates every control on the screen for one frame: the theme,
    /// hover, press, drag, click, focus, the wheel, typing, an open list,
    /// tabs, tooltips — then what each shows. A HUD alone:
    /// [`update_with_panels`](Self::update_with_panels) with none.
    ///
    /// `fonts` measures text fields — where a click puts the caret, how far
    /// the text scrolls — and may be `None`, which puts the caret at the end.
    pub fn update(
        &mut self,
        world: &mut World,
        layout: &UiLayout,
        fonts: Option<&Fonts>,
        input: &UiInput,
    ) {
        self.update_with_panels(world, layout, &[], fonts, input);
    }

    /// Updates every control for one frame, on the screen laid out as
    /// `screen` with `input`'s pointer, and on each panel of `panels` with
    /// its own: each root's hover, press and drag by its pointer; a press
    /// on a control anywhere moves the one focus to it, a press on none
    /// anywhere ends the typing; the navigation moves the focus within the
    /// root it is on, and typing goes to the focused field wherever it is.
    ///
    /// A panel not given this frame lets go of what its pointer held and
    /// hovered, and a focus or an open list on it is dropped: give every
    /// panel a pointer is on, and every one of [`roots`](Self::roots) and
    /// of the focus and the open list, each frame.
    pub fn update_with_panels(
        &mut self,
        world: &mut World,
        screen: &UiLayout,
        panels: &[PanelInput<'_>],
        fonts: Option<&Fonts>,
        input: &UiInput,
    ) {
        self.run(world, screen, panels, fonts, input, None);
    }

    /// [`update_with_panels`](Self::update_with_panels) with the frame's
    /// clipboard keys: copy, cut and paste in the focused field, each in
    /// its place among `input`'s typing.
    pub fn update_with_clipboard(
        &mut self,
        world: &mut World,
        screen: &UiLayout,
        panels: &[PanelInput<'_>],
        fonts: Option<&Fonts>,
        input: &UiInput,
        clipboard: ClipboardInput<'_>,
    ) {
        self.run(world, screen, panels, fonts, input, Some(clipboard));
    }

    /// One frame of the controls, with the clipboard's keys or without.
    fn run(
        &mut self,
        world: &mut World,
        screen: &UiLayout,
        panels: &[PanelInput<'_>],
        fonts: Option<&Fonts>,
        input: &UiInput,
        clipboard: Option<ClipboardInput<'_>>,
    ) {
        self.clicked.clear();
        self.changed.clear();
        self.submitted.clear();
        self.cancelled = false;
        if let Some(theme) = self.theme.clone() {
            theme::apply(world, &theme, &mut self.styled);
        }
        let frame = Frame::new(screen, input.pointer, panels);
        self.keep_live(world, &frame);
        // Taken before anything scrolls: the layouts are of these offsets.
        let reaches: Vec<(Entity, Vec2)> = frame
            .roots()
            .flat_map(|(_, layout, _)| scrolling::reaches(world, layout))
            .collect();

        // A press while a list is open or a field typed in is the
        // controls' wherever it lands: it closes the list, ends the typing.
        let every =
            frame.any_press() && (self.open_list.is_some() || self.editing(world).is_some());
        let landed = !self.list_input(world, &frame, input)
            && self.input(world, &frame, fonts, input, clipboard);
        self.took_press = every || landed;
        tabs::apply(world);
        if self.focused != self.revealed {
            if let Some(focused) = self.focused {
                if let Some(layout) = frame.layout_of(focused) {
                    scrolling::reveal(world, layout, focused);
                }
            }
            self.revealed = self.focused;
        }
        for (entity, reach) in reaches {
            if let Some(scroll) = world.get_mut::<UiScroll>(entity) {
                scroll.clamp(reach);
            }
        }
        self.tips(world, &frame, input);
        self.show(world, &frame, fonts);
    }

    /// A frame the controls do not run — a game paused, or not on its
    /// screen: it clicked, changed, submitted and cancelled nothing, and
    /// nothing is hovered or held on any root, so a press from before is not carried
    /// into the frame they run again. The faces written, the focus, an
    /// open list and the theme are kept.
    pub fn idle(&mut self) {
        self.clicked.clear();
        self.changed.clear();
        self.submitted.clear();
        self.cancelled = false;
        self.took_press = false;
        for state in &mut self.roots {
            state.hovered = None;
            state.pressed = None;
        }
    }

    pub(super) fn mark(&mut self, control: Entity, changed: bool, submitted: bool) {
        if changed && !self.changed.contains(&control) {
            self.changed.push(control);
        }
        if submitted && !self.submitted.contains(&control) {
            self.submitted.push(control);
        }
    }
}

#[cfg(test)]
mod tests;
