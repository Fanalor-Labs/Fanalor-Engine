//! The mouse's buttons and wheel over the editor's game view, while playing.
//!
//! egui is handed every window event first and keeps the pointer's over
//! any of its panels — the game view is one — so a playing game never saw
//! a click: a game that holds the cursor on a click (mouse look) could not
//! get it in the editor, and one that fires on a click could not fire.
//! Unity's Game view passes them on. The editor names the game view's area
//! each frame it plays it ([`UiFrame::give_game_pointer`]); until its next
//! frame, a button pressed or the wheel turned over that area — or
//! anywhere while the game view holds the cursor — reaches the game's
//! input as well as egui. A button the game holds reaches it when it comes
//! up, wherever that is, so a press dragged out of the view is not left
//! held.
//!
//! The cursor's position is not passed on: the game would read it in the
//! window's pixels, not the view's.
//!
//! [`UiFrame::give_game_pointer`]: crate::UiFrame::give_game_pointer

use fanalor_render::glam::Vec2;
use winit::event::{ElementState, WindowEvent};

use crate::input::Input;

/// Where the game has the pointer, as the editor last said, and where the
/// cursor is over the window.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct GamePointer {
    /// The game view, in the window's physical pixels: its two corners.
    area: Option<(Vec2, Vec2)>,
    /// The cursor over the window, physical pixels; `None` outside it.
    cursor: Option<Vec2>,
}

/// What a pointer event does, as far as the game is concerned.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Edge {
    /// A button went down.
    Press,
    /// A button came up.
    Release,
    /// The wheel turned.
    Wheel,
}

impl GamePointer {
    /// A UI frame starts: the area is the game's only if this frame names
    /// it again.
    pub(crate) fn begin_frame(&mut self) {
        self.area = None;
    }

    /// The game view covers `min`..`max`, physical pixels, until the next
    /// UI frame. An empty or non-finite area gives the game nothing.
    pub(crate) fn give(&mut self, min: Vec2, max: Vec2) {
        let usable = min.is_finite() && max.is_finite() && min.x < max.x && min.y < max.y;
        self.area = usable.then_some((min, max));
    }

    /// Follows the cursor over the window, whoever the event goes to.
    pub(crate) fn track(&mut self, event: &WindowEvent) {
        match event {
            WindowEvent::CursorMoved { position, .. } => {
                self.cursor = Some(Vec2::new(position.x as f32, position.y as f32));
            }
            WindowEvent::CursorLeft { .. } => self.cursor = None,
            _ => {}
        }
    }

    /// Whether `event`, which egui took, is the game's as well: `captured`,
    /// the game view holds the cursor; `input`, the game's, which says
    /// whether it holds a button coming up.
    pub(crate) fn is_games(&self, event: &WindowEvent, captured: bool, input: &Input) -> bool {
        let (edge, held) = match event {
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                ..
            } => (Edge::Press, false),
            WindowEvent::MouseInput {
                state: ElementState::Released,
                button,
                ..
            } => (Edge::Release, input.is_mouse_button_down(*button)),
            WindowEvent::MouseWheel { .. } => (Edge::Wheel, false),
            _ => return false,
        };
        reaches(edge, self.over(), captured, held)
    }

    /// Whether the cursor is over the game view.
    fn over(&self) -> bool {
        match (self.area, self.cursor) {
            (Some((min, max)), Some(at)) => {
                at.x >= min.x && at.y >= min.y && at.x < max.x && at.y < max.y
            }
            _ => false,
        }
    }
}

/// Whether an `edge` reaches the game: a press or a turn of the wheel over
/// the game view or while it holds the cursor; a release of a button the
/// game holds, anywhere.
fn reaches(edge: Edge, over: bool, captured: bool, held: bool) -> bool {
    match edge {
        Edge::Press | Edge::Wheel => over || captured,
        Edge::Release => held,
    }
}

#[cfg(test)]
mod tests {
    use winit::dpi::PhysicalPosition;
    use winit::event::{DeviceId, MouseButton};

    use super::*;

    fn moved(x: f64, y: f64) -> WindowEvent {
        WindowEvent::CursorMoved {
            device_id: DeviceId::dummy(),
            position: PhysicalPosition::new(x, y),
        }
    }

    fn button(state: ElementState) -> WindowEvent {
        WindowEvent::MouseInput {
            device_id: DeviceId::dummy(),
            state,
            button: MouseButton::Left,
        }
    }

    fn pointer() -> GamePointer {
        let mut pointer = GamePointer::default();
        pointer.give(Vec2::new(200.0, 50.0), Vec2::new(1000.0, 600.0));
        pointer
    }

    #[test]
    fn a_press_over_the_game_view_is_the_game_s_and_one_beside_it_is_not() {
        let input = Input::default();
        let mut pointer = pointer();
        pointer.track(&moved(500.0, 300.0));
        assert!(pointer.is_games(&button(ElementState::Pressed), false, &input));
        pointer.track(&moved(100.0, 300.0));
        assert!(!pointer.is_games(&button(ElementState::Pressed), false, &input));
        // Held by the game view, the cursor's clicks are all the game's.
        assert!(pointer.is_games(&button(ElementState::Pressed), true, &input));
        pointer.track(&WindowEvent::CursorLeft {
            device_id: DeviceId::dummy(),
        });
        assert!(!pointer.is_games(&button(ElementState::Pressed), false, &input));
    }

    #[test]
    fn a_release_reaches_the_game_wherever_it_holds_the_button() {
        let mut input = Input::default();
        let mut pointer = pointer();
        pointer.track(&moved(100.0, 300.0));
        assert!(
            !pointer.is_games(&button(ElementState::Released), false, &input),
            "not a button the game holds"
        );
        input.on_mouse_button(MouseButton::Left, true);
        assert!(
            pointer.is_games(&button(ElementState::Released), false, &input),
            "dragged out of the view, it is not left held"
        );
    }

    #[test]
    fn the_area_lasts_one_frame_and_an_empty_one_gives_nothing() {
        let input = Input::default();
        let mut pointer = pointer();
        pointer.track(&moved(500.0, 300.0));
        pointer.begin_frame();
        assert!(
            !pointer.is_games(&button(ElementState::Pressed), false, &input),
            "a frame that names no game view: not playing, or another view"
        );
        pointer.give(Vec2::new(10.0, 10.0), Vec2::new(10.0, 900.0));
        assert!(!pointer.is_games(&button(ElementState::Pressed), false, &input));
        pointer.give(Vec2::splat(f32::NAN), Vec2::splat(900.0));
        assert!(!pointer.is_games(&button(ElementState::Pressed), false, &input));
    }

    #[test]
    fn only_buttons_and_the_wheel_are_handed_over() {
        assert!(reaches(Edge::Wheel, true, false, false));
        assert!(!reaches(Edge::Wheel, false, false, false));
        let pointer = pointer();
        assert!(!pointer.is_games(&moved(500.0, 300.0), true, &Input::default()));
    }
}
