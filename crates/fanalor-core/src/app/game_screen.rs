//! The game's screen: where its cursor is read and its HUD is laid out.
//!
//! Standalone it is the window. In the editor it is the area the game view
//! covers while the game plays, as Unity's Game view is the game's
//! `Screen`: the editor names it every frame it plays
//! ([`UiFrame::give_game_screen`]), and until its next frame the game reads
//! that area's size as its screen and the cursor in that area's pixels.
//!
//! The mapping: the cursor's window pixels into egui's points, less the
//! view's corner, scaled by pixels-per-point back into the pixels of the
//! target the view shows. A cursor outside the view, or over something egui
//! draws above it, is on no point of the screen.
//!
//! [`UiFrame::give_game_screen`]: crate::UiFrame::give_game_screen

use fanalor_render::glam::Vec2;

use super::App;
use crate::input::CURSOR_OUTSIDE;

/// The editor's game view: where it is, what draws it, and at what scale.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct GameArea {
    /// Its rectangle, in points.
    rect: egui::Rect,
    /// The egui layer it is drawn on.
    layer: egui::LayerId,
    /// Physical pixels a point.
    pixels_per_point: f32,
}

impl GameArea {
    /// The view at `rect`, points at `pixels_per_point`, drawn on `layer`.
    /// `None` for an empty or non-finite area, which is no screen; a scale
    /// that is not a positive number is taken as one.
    pub(crate) fn new(
        rect: egui::Rect,
        layer: egui::LayerId,
        pixels_per_point: f32,
    ) -> Option<Self> {
        let usable = rect.min.x.is_finite()
            && rect.min.y.is_finite()
            && rect.max.x.is_finite()
            && rect.max.y.is_finite()
            && rect.is_positive();
        let pixels_per_point = if pixels_per_point.is_finite() && pixels_per_point > 0.0 {
            pixels_per_point
        } else {
            1.0
        };
        usable.then_some(Self {
            rect,
            layer,
            pixels_per_point,
        })
    }

    /// The egui layer the view is drawn on.
    pub(crate) fn layer(&self) -> egui::LayerId {
        self.layer
    }

    /// Physical pixels a point.
    pub(crate) fn pixels_per_point(&self) -> f32 {
        self.pixels_per_point
    }

    /// Whether `at`, in points, is over the view.
    pub(crate) fn contains(&self, at: egui::Pos2) -> bool {
        self.rect.contains(at)
    }

    /// The screen's size in pixels: the view's points at its scale, whole
    /// pixels down, as the editor sizes the target the view shows.
    pub(crate) fn size(&self) -> Vec2 {
        let size = self.rect.size() * self.pixels_per_point;
        Vec2::new(size.x, size.y).floor()
    }

    /// Where the cursor at `window`, the window's physical pixels, is on
    /// the screen, in its pixels; `None` outside the view.
    pub(crate) fn cursor(&self, window: Vec2) -> Option<Vec2> {
        let at = egui::pos2(window.x, window.y) / self.pixels_per_point;
        if !self.contains(at) {
            return None;
        }
        let local = (at - self.rect.min) * self.pixels_per_point;
        Some(Vec2::new(local.x, local.y))
    }
}

impl App {
    /// The game's screen for this frame, before anything reads the input:
    /// the editor's game view while it plays, else the window, else a
    /// headless run's. On the game view the cursor is placed where it is
    /// now, without counting it as movement: Play started, or the view
    /// moved, under a still cursor.
    pub(super) fn set_game_screen(&mut self) {
        if let Some(area) = self.game_pointer.area() {
            self.input.set_screen(area.size());
            let layer_at = self.layer_at_cursor();
            match self.game_pointer.screen_cursor(layer_at).flatten() {
                Some(at) if at != self.input.cursor_position() => self.input.place_cursor(at),
                Some(_) => {}
                None if self.input.cursor_position() != CURSOR_OUTSIDE => {
                    self.input.on_cursor_outside();
                }
                None => {}
            }
        } else if let Some(window) = self.window.as_ref() {
            let size = window.inner_size();
            self.input.set_screen(fanalor_render::glam::Vec2::new(
                size.width as f32,
                size.height as f32,
            ));
        } else if let Some(screen) = self.headless_screen {
            self.input.set_screen(screen);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The view at 100..500 × 25..300 points, two pixels a point: a target
    /// of 800 × 550 pixels.
    fn view() -> GameArea {
        GameArea::new(
            egui::Rect::from_min_max(egui::pos2(100.0, 25.0), egui::pos2(500.0, 300.0)),
            egui::LayerId::background(),
            2.0,
        )
        .expect("a view")
    }

    #[test]
    fn a_window_pixel_maps_into_the_targets_pixels() {
        let view = view();
        assert_eq!(view.size(), Vec2::new(800.0, 550.0));
        assert_eq!(
            view.cursor(Vec2::new(500.0, 300.0)),
            Some(Vec2::new(300.0, 250.0))
        );
        assert_eq!(view.cursor(Vec2::new(200.0, 50.0)), Some(Vec2::ZERO));
        assert_eq!(
            view.cursor(Vec2::new(1000.0, 600.0)),
            Some(Vec2::new(800.0, 550.0))
        );
    }

    #[test]
    fn outside_the_view_is_no_point_of_the_screen() {
        let view = view();
        for outside in [
            Vec2::new(100.0, 300.0),
            Vec2::new(1200.0, 300.0),
            Vec2::new(500.0, 20.0),
            Vec2::new(500.0, 900.0),
        ] {
            assert_eq!(view.cursor(outside), None, "{outside}");
        }
    }

    #[test]
    fn an_empty_or_broken_view_is_no_screen_and_a_broken_scale_is_one() {
        let layer = egui::LayerId::background();
        let thin = egui::Rect::from_min_max(egui::pos2(10.0, 10.0), egui::pos2(10.0, 900.0));
        assert_eq!(GameArea::new(thin, layer, 1.0), None);
        let nan = egui::Rect::from_min_max(egui::pos2(f32::NAN, 0.0), egui::pos2(9.0, 9.0));
        assert_eq!(GameArea::new(nan, layer, 1.0), None);
        let whole = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(640.0, 360.0));
        for scale in [0.0, -2.0, f32::NAN, f32::INFINITY] {
            let area = GameArea::new(whole, layer, scale).expect("a view");
            assert_eq!(area.pixels_per_point(), 1.0);
            assert_eq!(area.size(), Vec2::new(640.0, 360.0));
        }
    }
}
