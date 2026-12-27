//! The game's controls, fed the frame's pointer, navigation and typing —
//! and the window told to take IME input while a text field has the focus.

use fanalor_render::glam::Vec2;
use fanalor_scene::ui::{ClipboardInput, Navigation, PanelInput, Pointer, UiInput};
use fanalor_scene::UiLayout;
use winit::event::MouseButton;

use super::App;
use crate::input::{ActionMap, Input};

/// The actions that move the focus and press, in [`DEFAULT_INPUT_MAP`]'s
/// names. A map without them simply navigates nothing.
///
/// [`DEFAULT_INPUT_MAP`]: super::DEFAULT_INPUT_MAP
const UP: &str = "ui_up";
const DOWN: &str = "ui_down";
const LEFT: &str = "ui_left";
const RIGHT: &str = "ui_right";
const ACCEPT: &str = "ui_accept";
const CANCEL: &str = "ui_cancel";

impl App {
    /// Updates hover, press, click, focus and typing before the tick reads
    /// them, laid out on the game's screen in points — and on each UI panel
    /// in the world a pointer is on, in its own points, by the pointer the
    /// frame's sampling gave it.
    ///
    /// Laid out on the frame's HUD screen, at the scale the HUD is drawn
    /// at: both set once this frame with the game's screen
    /// (`set_game_screen`) — the window's scale factor, shrunk on a small
    /// screen by the project's `UiScaling`, times the scale a tick set
    /// (`tick.ui.set_scale`) — so a click lands on what is drawn under it
    /// at every size and every HUD size.
    ///
    /// In the editor only on the game view while the game plays — the
    /// game's screen then (`app/game_screen.rs`), its size what the scaling
    /// reads. Otherwise the editor's HUD is
    /// being authored, not played — clicking it selects, it does not press —
    /// or the game is paused, and the controls sit the frame out
    /// ([`UiControls::idle`]): a click from the game view's last frame is not
    /// read again, and a press is not held over the pause. With no window
    /// yet there is no screen to lay the controls out on, unless a headless
    /// run gave one; on one with no area — a headless 0 × 0 screen — they
    /// sit the frame out too.
    ///
    /// [`UiControls::idle`]: fanalor_scene::ui::UiControls::idle
    pub(super) fn update_ui_controls(&mut self, delta: f32) {
        match self.ui_controls_run() {
            Run::Yes => {}
            Run::Idle => {
                self.ui_controls.idle();
                return;
            }
            Run::NoScreen => return,
        }
        let game_view = self.game_pointer.area();
        let scale = self.hud.scale();
        let layout = UiLayout::from_world(&self.world, self.hud.points());
        let mut pointer = pointer_of(&self.input, scale);
        // Off the game view the cursor is on no point of the screen.
        if game_view.is_some() && self.input.cursor_position().cmplt(Vec2::ZERO).any() {
            pointer.position = None;
        }
        let input = UiInput {
            pointer,
            navigation: navigation_of(&self.input, &self.actions),
            text: self.input.typing().text().clone(),
            delta,
        };
        // Each panel a pointer reached, or that keeps what the controls
        // hold, the focus or an open list, with its own pointer (stage
        // 179b, `pointer3d/panels.rs`).
        let panels =
            super::pointer3d::panel_layouts(&self.world, &self.ui_controls, &self.panel_pointers);
        let panel_inputs: Vec<PanelInput<'_>> = panels
            .iter()
            .map(|(panel, layout, pointer)| PanelInput::new(*panel, layout, *pointer))
            .collect();
        self.ui_controls.update_with_clipboard(
            &mut self.world,
            &layout,
            &panel_inputs,
            self.fonts.as_ref(),
            &input,
            ClipboardInput::new(self.input.typing().clipboard(), &mut self.clipboard),
        );
        self.panel_pointers.settle(&self.ui_controls);

        // The IME only while typing: a game's keys are its own otherwise,
        // and on some platforms an IME swallows them. Not in the editor,
        // whose window's IME is egui's.
        let editing = self.ui_controls.editing(&self.world);
        let Some(window) = self.window.as_ref().filter(|_| self.ui.is_none()) else {
            return;
        };
        if editing.is_some() != self.ime_allowed {
            self.ime_allowed = editing.is_some();
            window.set_ime_allowed(self.ime_allowed);
        }
        if let Some(rect) = editing.and_then(|field| layout.rect(field)) {
            // Where the IME puts its candidate window: under the field.
            let at = rect.min * scale;
            let size = rect.size() * scale;
            window.set_ime_cursor_area(
                winit::dpi::PhysicalPosition::new(at.x as f64, at.y as f64),
                winit::dpi::PhysicalSize::new(size.x as f64, size.y as f64),
            );
        }
    }
}

/// Whether the controls run this frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Run {
    /// They run on the frame's HUD screen.
    Yes,
    /// They sit the frame out: the editor's HUD authored, the game paused
    /// in it, or a screen with no area.
    Idle,
    /// There is no screen yet to lay them out on.
    NoScreen,
}

impl App {
    /// Whether the controls run this frame, by the rules
    /// [`update_ui_controls`](Self::update_ui_controls) gives: what a
    /// finger going down is also asked by (`app/ui_touch.rs`).
    pub(super) fn ui_controls_run(&self) -> Run {
        match (self.game_pointer.area(), self.ui.is_some()) {
            (None, true) => return Run::Idle,
            (None, false) if self.window.is_none() && self.headless_screen.is_none() => {
                return Run::NoScreen
            }
            _ => {}
        }
        // A screen with no area — a headless 0 × 0 screen — has no point on
        // it to press: the controls sit the frame out, as while editing. (A
        // minimised window keeps its surface's last size, and the editor's
        // game view gives no area at all, so neither reaches here.)
        if !self.hud.points().cmpgt(Vec2::ZERO).all() {
            return Run::Idle;
        }
        Run::Yes
    }
}

#[cfg(test)]
impl App {
    /// A frame's game screen at `scale_factor`, then its controls: what a
    /// frame's update does in turn, for a test to drive without a window.
    pub(super) fn update_ui_controls_at(&mut self, delta: f32, scale_factor: f32) {
        self.set_game_screen_at(scale_factor);
        self.update_ui_controls(delta);
    }
}

/// The mouse in points, with this frame's left-button edges, the wheel and
/// whether Shift is held — or, while a finger is on the screen, the first
/// finger down that no touch zone has (`input/touch/pointer.rs`): down
/// when it touches, up when it lifts, so a tap is a click. With fingers
/// down and every one a zone's — a thumb on the stick — the pointer is on
/// no point and presses nothing.
pub(super) fn pointer_of(input: &Input, scale: f32) -> Pointer {
    if !input.touches().is_empty() {
        let Some(finger) = input.pointer_finger() else {
            return Pointer::default();
        };
        // Where it went down, the frame it does: where the UI was asked
        // whether it takes the finger (`app/ui_touch.rs`), so a finger on a
        // button's edge that slides off within its first frame still
        // presses it rather than being neither the button's nor the zone's.
        let at = if finger.began {
            finger.start
        } else {
            finger.position
        };
        let position = at / scale;
        return Pointer {
            position: position.is_finite().then_some(position),
            went_down: finger.began,
            went_up: finger.ended,
            scroll: Vec2::ZERO,
            extend: false,
        };
    }
    let position = input.cursor_position() / scale;
    Pointer {
        position: position.is_finite().then_some(position),
        went_down: input.was_mouse_button_pressed(MouseButton::Left),
        went_up: input.was_mouse_button_released(MouseButton::Left),
        scroll: Vec2::new(0.0, input.scroll_delta()),
        extend: input.typing().shift(),
    }
}

/// Which way the `ui_*` actions push the focus this frame, y down.
pub(super) fn navigation_of(input: &Input, actions: &ActionMap) -> Navigation {
    let pressed = |name: &str| actions.contains(name) && input.action(name).pressed();
    let mut direction = Vec2::ZERO;
    if pressed(UP) {
        direction.y -= 1.0;
    }
    if pressed(DOWN) {
        direction.y += 1.0;
    }
    if pressed(LEFT) {
        direction.x -= 1.0;
    }
    if pressed(RIGHT) {
        direction.x += 1.0;
    }
    Navigation {
        direction: (direction != Vec2::ZERO).then_some(direction),
        accept: pressed(ACCEPT),
        cancel: pressed(CANCEL),
    }
}

#[cfg(test)]
mod scale_tests;
#[cfg(test)]
mod touch_tests;

#[cfg(test)]
mod tests {
    use winit::keyboard::KeyCode;

    use super::*;
    use crate::input::Binding;

    fn map() -> ActionMap {
        let mut map = ActionMap::new();
        map.bind(DOWN, Binding::Key(KeyCode::ArrowDown));
        map.bind(ACCEPT, Binding::Key(KeyCode::Enter));
        map
    }

    #[test]
    fn a_ui_action_becomes_a_screen_direction() {
        let mut input = Input::new();
        input.on_key(KeyCode::ArrowDown, true, false);
        input.update_actions(&map());
        let nav = navigation_of(&input, &map());
        assert_eq!(nav.direction, Some(Vec2::Y), "down is +y on screen");
        assert!(!nav.accept);
    }

    #[test]
    fn accept_presses() {
        let mut input = Input::new();
        input.on_key(KeyCode::Enter, true, false);
        input.update_actions(&map());
        assert!(navigation_of(&input, &map()).accept);
    }

    #[test]
    fn a_map_without_ui_actions_navigates_nothing() {
        let input = Input::new();
        let nav = navigation_of(&input, &ActionMap::new());
        assert_eq!(nav, Navigation::default());
    }

    #[test]
    fn a_finger_is_the_pointer_and_a_tap_a_click() {
        let mut input = Input::new();
        input.on_touch(
            4,
            crate::input::TouchPhase::Started,
            Vec2::new(300.0, 150.0),
        );
        let down = pointer_of(&input, 1.5);
        assert_eq!(down.position, Some(Vec2::new(200.0, 100.0)));
        assert!(down.went_down && !down.went_up);
        input.on_touch(4, crate::input::TouchPhase::Ended, Vec2::new(300.0, 150.0));
        assert!(pointer_of(&input, 1.5).went_up);
    }

    #[test]
    fn the_pointer_is_in_points() {
        let mut input = Input::new();
        input.on_cursor_moved(Vec2::new(300.0, 150.0));
        input.on_mouse_button(MouseButton::Left, true);
        let pointer = pointer_of(&input, 1.5);
        assert_eq!(pointer.position, Some(Vec2::new(200.0, 100.0)));
        assert!(pointer.went_down);
    }
}
