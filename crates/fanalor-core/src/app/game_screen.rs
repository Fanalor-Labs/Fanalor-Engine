//! The game's screen: where its cursor is read and its HUD is laid out.
//!
//! Standalone it is the window. In the editor it is the area the game view
//! covers while the game plays, as Unity's Game view is the game's
//! `Screen`: the editor names it every frame it plays
//! ([`UiFrame::give_game_screen`]), and through the next frame's events and
//! update the game reads that area's size as its screen and the cursor in
//! that area's pixels. An editor naming none gives the game no screen: its
//! cursor is on no point of one.
//!
//! The mapping: the cursor's window pixels into egui's points, less the
//! view's corner, scaled by pixels-per-point back into the pixels of the
//! target the view shows. A cursor outside the view, or over something egui
//! draws above it, is on no point of the screen.
//!
//! [`UiFrame::give_game_screen`]: crate::UiFrame::give_game_screen

use fanalor_render::glam::Vec2;

use super::App;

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
    /// `None` for a non-finite area or one under a whole pixel either way,
    /// which is no screen; a scale that is not a positive number is taken
    /// as one.
    pub(crate) fn new(
        rect: egui::Rect,
        layer: egui::LayerId,
        pixels_per_point: f32,
    ) -> Option<Self> {
        let finite = rect.min.x.is_finite()
            && rect.min.y.is_finite()
            && rect.max.x.is_finite()
            && rect.max.y.is_finite();
        let pixels_per_point = if pixels_per_point.is_finite() && pixels_per_point > 0.0 {
            pixels_per_point
        } else {
            1.0
        };
        let area = Self {
            rect,
            layer,
            pixels_per_point,
        };
        (finite && area.size().cmpge(Vec2::ONE).all()).then_some(area)
    }

    /// The egui layer the view is drawn on.
    pub(crate) fn layer(&self) -> egui::LayerId {
        self.layer
    }

    /// Physical pixels a point.
    pub(crate) fn pixels_per_point(&self) -> f32 {
        self.pixels_per_point
    }

    /// Whether `at`, in points, is over the view: its right and bottom
    /// edges are the next panel's first pixels, not the view's.
    pub(crate) fn contains(&self, at: egui::Pos2) -> bool {
        let rect = self.rect;
        (rect.min.x..rect.max.x).contains(&at.x) && (rect.min.y..rect.max.y).contains(&at.y)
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
    /// headless run's — and the cursor placed on it where it is now,
    /// without counting it as movement: Play started, or the view moved,
    /// under a still cursor.
    ///
    /// And the frame's HUD screen ([`HudScreen`]), from the same size at the
    /// window's scale factor, times the scale a tick last set
    /// (`tick.ui.set_scale`): the one scale the controls hit-test and every
    /// draw of the HUD this frame use.
    ///
    /// [`HudScreen`]: super::hud_screen::HudScreen
    pub(super) fn set_game_screen(&mut self) {
        let scale_factor = self
            .window
            .as_ref()
            .map_or(1.0, |w| w.scale_factor() as f32);
        self.set_game_screen_at(scale_factor);
    }

    /// [`Self::set_game_screen`] at `scale_factor` physical pixels a
    /// logical one; one when it is not a positive number.
    pub(super) fn set_game_screen_at(&mut self, scale_factor: f32) {
        let pixels = self.screen_pixels();
        self.hud = super::hud_screen::HudScreen::new(
            pixels.unwrap_or(Vec2::ZERO),
            &self.ui_scaling,
            scale_factor,
            self.ui_controls.scale(),
        );
        // What a tick reads of it: `tick.ui.screen()`.
        self.ui_controls
            .set_screen(self.hud.points(), self.hud.scale());
        let input_screen = match (self.game_pointer.area(), self.ui.is_some()) {
            // The editor not playing on its game view: the game reads no
            // cursor, and its screen is the window, as it always was.
            (None, true) => self.window.as_ref().map(|window| {
                let size = window.inner_size();
                Vec2::new(size.width as f32, size.height as f32)
            }),
            _ => pixels,
        };
        if let Some(screen) = input_screen {
            self.input.set_screen(screen);
        }
        self.place_game_cursor();
    }

    /// The pixels of the game's screen this frame, and so its HUD's: the
    /// editor's game view while it plays (167's `GameArea::size` — whole
    /// pixels down, as the viewport asks for its target, so the size its
    /// next draw makes it); else, in the editor, the viewport's target the
    /// HUD is authored over, the size its next draw makes it; standalone
    /// the window's surface (its inner size before there is one); else a
    /// headless run's screen. `None` with none of them.
    fn screen_pixels(&self) -> Option<Vec2> {
        if let Some(area) = self.game_pointer.area() {
            return Some(area.size());
        }
        if self.ui.is_some() {
            let (width, height) = self.requested_size;
            return Some(Vec2::new(width as f32, height as f32));
        }
        if let Some(window) = self.window.as_ref() {
            let (width, height) = match self.renderer.as_ref() {
                Some(renderer) => {
                    let config = renderer.context().config();
                    (config.width, config.height)
                }
                None => {
                    let size = window.inner_size();
                    (size.width, size.height)
                }
            };
            return Some(Vec2::new(width as f32, height as f32));
        }
        self.headless_screen
    }

    /// Puts the game's cursor where the window's cursor is on the game's
    /// screen, without counting it as movement — before a move is read on
    /// that screen, so the move counts only how far the cursor went there,
    /// never the jump from where another screen had it. On the editor's
    /// game view it is the view's pixels under the cursor, or none off it;
    /// in an editor giving the game no screen — editing, paused, the scene
    /// view — it is on none. Standalone the window's own moves place it.
    pub(super) fn place_game_cursor(&mut self) {
        let at = match self.game_pointer.area() {
            Some(_) => {
                let layer_at = self.layer_at_cursor();
                self.game_pointer.screen_cursor(layer_at).flatten()
            }
            None if self.ui.is_some() => None,
            None => return,
        };
        match at {
            Some(at) => self.input.place_cursor(at),
            None => self.input.on_cursor_outside(),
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
            view.cursor(Vec2::new(999.0, 599.0)),
            Some(Vec2::new(799.0, 549.0))
        );
        // The view's right and bottom edges are the next panel's first
        // pixels: the screen is 800 × 550, 0..799 × 0..549.
        for edge in [
            Vec2::new(1000.0, 600.0),
            Vec2::new(1000.0, 300.0),
            Vec2::new(500.0, 600.0),
        ] {
            assert_eq!(view.cursor(edge), None, "{edge}");
        }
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
        // Under a pixel wide: a screen of no pixels.
        let sliver = egui::Rect::from_min_max(egui::pos2(10.0, 10.0), egui::pos2(10.4, 900.0));
        assert_eq!(GameArea::new(sliver, layer, 2.0), None);
        let pixel = egui::Rect::from_min_max(egui::pos2(10.0, 10.0), egui::pos2(10.5, 10.5));
        let area = GameArea::new(pixel, layer, 2.0).expect("one pixel is a screen");
        assert_eq!(area.size(), Vec2::ONE);
        let whole = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(640.0, 360.0));
        for scale in [0.0, -2.0, f32::NAN, f32::INFINITY] {
            let area = GameArea::new(whole, layer, scale).expect("a view");
            assert_eq!(area.pixels_per_point(), 1.0);
            assert_eq!(area.size(), Vec2::new(640.0, 360.0));
        }
    }
}
