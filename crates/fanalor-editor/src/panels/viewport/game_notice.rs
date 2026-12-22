//! Why the game's last rebuild did not replace the running one, said over
//! the scene: where the person looks after saving a change, not only in
//! the Game menu (#244).

use fanalor_core::egui::{self, Ui};

use crate::editor::Editor;

/// The last rebuild's failure in one line along the top of the view, the
/// whole reason on hover and in the Game menu; nothing once a build takes.
pub(super) fn show(editor: &Editor, ui: &mut Ui, scene: &egui::Response) {
    let Some(failure) = editor.game.reload.failure() else {
        return;
    };
    let line = egui::Rect::from_min_max(
        scene.rect.left_top() + egui::vec2(6.0, 6.0),
        egui::pos2(scene.rect.right() - 6.0, scene.rect.top() + 24.0),
    );
    ui.put(
        line,
        egui::Label::new(
            egui::RichText::new(failure.headline)
                .color(egui::Color32::LIGHT_RED)
                .background_color(egui::Color32::from_black_alpha(160)),
        )
        .truncate()
        .selectable(false),
    )
    .on_hover_text(failure.details.clone());
}
