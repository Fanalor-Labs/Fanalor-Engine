//! The mouse's buttons and wheel over the editor's game view, while playing.
//!
//! egui is handed every window event first and keeps the pointer's over
//! any of its panels — the game view is one — so a playing game never saw
//! a click: a game that holds the cursor on a click (mouse look) could not
//! get it in the editor, and one that fires on a click could not fire.
//! Unity's Game view passes them on. The editor names the game view's area
//! and the egui layer it is drawn on each frame it plays it
//! ([`UiFrame::give_game_screen`]); until its next frame, a button pressed
//! or the wheel turned over that area — or anywhere while the game view
//! holds the cursor — reaches the game's input as well as egui. Over the
//! area means what egui's own `rect_contains_pointer` means — but for the
//! area's right and bottom edges, the next panel's first pixels: egui's
//! topmost layer under the cursor, asked when the event comes, is the game
//! view's, so a click on a menu, a popup or a window over the view is
//! egui's alone.
//! A button the game holds reaches it when it comes up, wherever that is,
//! so a press dragged out of the view is not left held.
//!
//! The cursor is the game's wherever it is, read on the game's screen
//! (`app/game_screen.rs`): over the view in the view's pixels, elsewhere on
//! no point of it.
//!
//! [`UiFrame::give_game_screen`]: crate::UiFrame::give_game_screen

use fanalor_render::glam::Vec2;
use winit::event::{ElementState, WindowEvent};

use super::game_screen::GameArea;
use crate::input::Input;

/// Where the game has the pointer, as the editor last said, and where the
/// cursor is over the window.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct GamePointer {
    /// The game view, as the editor named it this frame.
    area: Option<GameArea>,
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
    /// The area has served the update after the UI frame that named it:
    /// it is the game's again only if the next UI frame names it, so a
    /// frame that draws no UI — its draw skipped, or the device lost —
    /// leaves the game no screen rather than a stale one.
    pub(crate) fn forget(&mut self) {
        self.area = None;
    }

    /// The game view covers `rect`, points at `pixels_per_point`, drawn on
    /// `layer`, until the next UI frame. An empty or non-finite area gives
    /// the game nothing; a scale that is not a positive number is taken as
    /// one.
    pub(crate) fn give(&mut self, rect: egui::Rect, layer: egui::LayerId, pixels_per_point: f32) {
        self.area = GameArea::new(rect, layer, pixels_per_point);
    }

    /// The game view as the editor last named it: the game's screen while
    /// the editor plays it.
    pub(crate) fn area(&self) -> Option<GameArea> {
        self.area
    }

    /// Where the cursor is in points, for asking egui which layer is
    /// under it: only while there is a game view to be over.
    pub(crate) fn cursor_in_points(&self) -> Option<egui::Pos2> {
        let area = self.area?;
        self.cursor
            .map(|at| egui::pos2(at.x, at.y) / area.pixels_per_point())
    }

    /// Where the cursor is on the game view's screen, in its pixels, while
    /// there is one: `Some(None)` when the cursor is off the view — outside
    /// it, out of the window, or over what egui draws above it (`layer_at`,
    /// egui's topmost layer under the cursor).
    pub(crate) fn screen_cursor(&self, layer_at: Option<egui::LayerId>) -> Option<Option<Vec2>> {
        let area = self.area?;
        Some(
            self.cursor
                .filter(|_| layer_at == Some(area.layer()))
                .and_then(|at| area.cursor(at)),
        )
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
    /// whether it holds a button coming up; `layer_at`, egui's topmost
    /// layer under [`Self::cursor_in_points`].
    pub(crate) fn is_games(
        &self,
        event: &WindowEvent,
        captured: bool,
        input: &Input,
        layer_at: Option<egui::LayerId>,
    ) -> bool {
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
        reaches(edge, self.over(layer_at), captured, held)
    }

    /// Whether the cursor is over the game view and nothing egui draws
    /// above it: `layer_at` is the topmost layer under the cursor.
    fn over(&self, layer_at: Option<egui::LayerId>) -> bool {
        match (self.area, self.cursor_in_points()) {
            (Some(area), Some(at)) => area.contains(at) && layer_at == Some(area.layer()),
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

    /// The layer the game view is drawn on: the central panel's.
    fn view() -> Option<egui::LayerId> {
        Some(egui::LayerId::background())
    }

    /// The game view at 100..500 × 25..300 points, two pixels a point:
    /// 200..1000 × 50..600 in the window's pixels.
    fn pointer() -> GamePointer {
        let mut pointer = GamePointer::default();
        pointer.give(
            egui::Rect::from_min_max(egui::pos2(100.0, 25.0), egui::pos2(500.0, 300.0)),
            egui::LayerId::background(),
            2.0,
        );
        pointer
    }

    #[test]
    fn a_press_over_the_game_view_is_the_game_s_and_one_beside_it_is_not() {
        let input = Input::default();
        let mut pointer = pointer();
        pointer.track(&moved(500.0, 300.0));
        assert_eq!(pointer.cursor_in_points(), Some(egui::pos2(250.0, 150.0)));
        assert!(pointer.is_games(&button(ElementState::Pressed), false, &input, view()));
        pointer.track(&moved(100.0, 300.0));
        assert!(!pointer.is_games(&button(ElementState::Pressed), false, &input, view()));
        // Held by the game view, the cursor's clicks are all the game's.
        assert!(pointer.is_games(&button(ElementState::Pressed), true, &input, None));
        pointer.track(&WindowEvent::CursorLeft {
            device_id: DeviceId::dummy(),
        });
        assert!(!pointer.is_games(&button(ElementState::Pressed), false, &input, view()));
    }

    #[test]
    fn a_press_over_the_game_view_but_on_a_layer_above_it_is_egui_s_alone() {
        let input = Input::default();
        let mut pointer = pointer();
        pointer.track(&moved(500.0, 300.0));
        // A menu's dropdown, a popup or a window drawn over the view.
        let menu = Some(egui::LayerId::new(
            egui::Order::Foreground,
            egui::Id::new("menu"),
        ));
        assert!(!pointer.is_games(&button(ElementState::Pressed), false, &input, menu));
        assert!(!pointer.is_games(&button(ElementState::Pressed), false, &input, None));
        let wheel = WindowEvent::MouseWheel {
            device_id: DeviceId::dummy(),
            delta: winit::event::MouseScrollDelta::LineDelta(0.0, 1.0),
            phase: winit::event::TouchPhase::Moved,
        };
        assert!(!pointer.is_games(&wheel, false, &input, menu));
        assert!(pointer.is_games(&wheel, false, &input, view()));
    }

    #[test]
    fn a_release_reaches_the_game_wherever_it_holds_the_button() {
        let mut input = Input::default();
        let mut pointer = pointer();
        pointer.track(&moved(100.0, 300.0));
        assert!(
            !pointer.is_games(&button(ElementState::Released), false, &input, view()),
            "not a button the game holds"
        );
        input.on_mouse_button(MouseButton::Left, true);
        let menu = Some(egui::LayerId::new(
            egui::Order::Foreground,
            egui::Id::new("menu"),
        ));
        assert!(
            pointer.is_games(&button(ElementState::Released), false, &input, menu),
            "dragged out of the view, onto a menu even, it is not left held"
        );
    }

    #[test]
    fn the_area_lasts_one_frame_and_an_empty_one_gives_nothing() {
        let input = Input::default();
        let mut pointer = pointer();
        pointer.track(&moved(500.0, 300.0));
        pointer.forget();
        assert!(
            !pointer.is_games(&button(ElementState::Pressed), false, &input, view()),
            "a frame that names no game view: not playing, or another view"
        );
        assert_eq!(pointer.cursor_in_points(), None);
        let layer = egui::LayerId::background();
        pointer.give(
            egui::Rect::from_min_max(egui::pos2(10.0, 10.0), egui::pos2(10.0, 900.0)),
            layer,
            1.0,
        );
        assert!(!pointer.is_games(&button(ElementState::Pressed), false, &input, view()));
        pointer.give(
            egui::Rect::from_min_max(egui::pos2(f32::NAN, 0.0), egui::pos2(900.0, 900.0)),
            layer,
            1.0,
        );
        assert!(!pointer.is_games(&button(ElementState::Pressed), false, &input, view()));
        // A scale that is no scale is taken as one pixel a point.
        pointer.give(
            egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(900.0, 900.0)),
            layer,
            0.0,
        );
        assert_eq!(pointer.cursor_in_points(), Some(egui::pos2(500.0, 300.0)));
    }

    #[test]
    fn only_buttons_and_the_wheel_are_handed_over() {
        assert!(reaches(Edge::Wheel, true, false, false));
        assert!(!reaches(Edge::Wheel, false, false, false));
        let pointer = pointer();
        assert!(!pointer.is_games(&moved(500.0, 300.0), true, &Input::default(), view()));
    }
}
