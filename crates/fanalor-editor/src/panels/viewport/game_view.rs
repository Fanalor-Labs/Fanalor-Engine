//! The game view: the scene's camera looking at the scene, and nothing
//! else — no navigation, no tools, no handles and no drop target — and,
//! while playing, the game's screen: the cursor read on it, the mouse's
//! buttons and wheel over it handed to the game, and the game's cursor
//! (`play_cursor.rs`).

use fanalor_core::egui::{self, Ui};
use fanalor_core::UiFrame;

use crate::editor::Editor;

/// Draws the game's frame into the viewport, with what it cannot show said
/// over it.
pub(super) fn show(
    editor: &mut Editor,
    ui: &mut Ui,
    frame: &mut UiFrame<'_>,
    scene: &egui::Response,
) {
    // With a 3D camera the game view is the game's whole frame,
    // both dimensions composited, from the next frame; otherwise
    // the 2D camera frames it.
    let whole = frame.show_game_frame();
    if !whole && !editor.view.show_game_camera(frame.world, frame.camera) {
        no_camera(ui, scene);
    }
    if let Some(exposure) = frame.exposure_3d() {
        exposure_readout(ui, scene, &exposure.label());
    }
    let playing = editor.play.state() == crate::play::PlayState::Playing;
    // The view is the playing game's screen: its cursor, clicks and wheel
    // are the game's too, its HUD's controls run on it, and a click is how
    // a game asks for the cursor below.
    if playing {
        frame.give_game_screen(scene.rect, ui.layer_id(), ui.ctx().pixels_per_point());
        if let Some(shown) = editor.view.shown() {
            editor.view.set_shown(crate::view::Shown {
                game_screen: true,
                ..shown
            });
        }
    }
    super::play_cursor::update(playing, ui, frame, scene);
}

/// Says the game view has nothing to show, over the frame it cannot draw.
///
/// The last framing stays on screen underneath rather than being blacked out:
/// it is the more useful of the two pictures while the author works out which
/// camera to add or enable, and the words are what say it is not the game's.
/// Unity writes the same sentence into its Game view for the same reason.
fn no_camera(ui: &mut Ui, scene: &egui::Response) {
    ui.put(
        scene.rect,
        egui::Label::new(
            egui::RichText::new("No active camera")
                .heading()
                .color(egui::Color32::WHITE)
                .background_color(egui::Color32::from_black_alpha(160)),
        )
        .selectable(false),
    );
}

/// The game's 3D camera's exposure, small in the view's top-right corner:
/// a manual EV100 as set, an automatic one as it adapts.
fn exposure_readout(ui: &mut Ui, scene: &egui::Response, label: &str) {
    let corner = egui::Rect::from_min_size(
        scene.rect.right_top() + egui::vec2(-140.0, 6.0),
        egui::vec2(134.0, 18.0),
    );
    ui.put(
        corner,
        egui::Label::new(
            egui::RichText::new(label)
                .small()
                .monospace()
                .color(egui::Color32::WHITE)
                .background_color(egui::Color32::from_black_alpha(140)),
        )
        .selectable(false),
    );
}
