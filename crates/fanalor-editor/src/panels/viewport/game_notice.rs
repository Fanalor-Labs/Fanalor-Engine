//! Why the game's last rebuild did not replace the running one, said over
//! the scene: where the person looks after saving a change, not only in
//! the Game menu (#244). Failing that, how much disk the games replaced
//! hold until a restart, once that is a lot.

use fanalor_core::egui::{self, Ui};

use crate::editor::Editor;

/// What the notice leaves free along the view's right edge: the game
/// view's exposure readout (140 points from the edge) and the 3D view's
/// axis widget (about 100) are drawn there.
const RIGHT_CLEAR: f32 = 150.0;

/// The narrowest the notice is drawn: in a view narrower than this and
/// [`RIGHT_CLEAR`], the Game menu says it alone.
const MIN_WIDTH: f32 = 120.0;

/// Its distance from the view's top and left edges.
const MARGIN: f32 = 6.0;

/// The last rebuild's failure along the top left of the view, wrapped
/// short of the corner the view's own readouts use, the whole reason on
/// hover and in the Game menu. Nothing while a build runs — it may yet
/// take. With no failure, what replaced games hold on disk, once past
/// the editor's threshold for saying so.
pub(super) fn show(editor: &Editor, ui: &mut Ui, scene: &egui::Response) {
    if editor.game.reload.building() {
        return;
    }
    let failure = editor.game.reload.failure();
    let retired = editor.game.retired.notice();
    let (text, color) = match (failure, &retired) {
        (Some(failure), _) => (failure.headline, egui::Color32::LIGHT_RED),
        (None, Some(retired)) => (retired.as_str(), egui::Color32::LIGHT_YELLOW),
        (None, None) => return,
    };
    let Some(area) = area(scene.rect) else {
        return;
    };
    ui.scope_builder(
        egui::UiBuilder::new()
            .max_rect(area)
            .layout(egui::Layout::top_down(egui::Align::Min)),
        |ui| {
            let notice = ui.add(
                egui::Label::new(
                    egui::RichText::new(text)
                        .color(color)
                        .background_color(egui::Color32::from_black_alpha(160)),
                )
                .wrap()
                .selectable(false),
            );
            if let Some(failure) = failure {
                notice.on_hover_ui(|ui| {
                    ui.label(&failure.details);
                });
            }
        },
    );
}

/// Where the notice may be drawn in a view at `view`: its top left, short
/// of [`RIGHT_CLEAR`]; `None` in a view too narrow for it.
fn area(view: egui::Rect) -> Option<egui::Rect> {
    let left = view.left() + MARGIN;
    let right = view.right() - RIGHT_CLEAR;
    (right - left >= MIN_WIDTH).then(|| {
        egui::Rect::from_min_max(
            egui::pos2(left, view.top() + MARGIN),
            egui::pos2(right, view.bottom() - MARGIN),
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_notice_keeps_clear_of_the_view_s_top_right_corner() {
        let view = egui::Rect::from_min_size(egui::pos2(10.0, 20.0), egui::vec2(800.0, 600.0));
        let area = area(view).expect("room enough");
        assert_eq!(area.left_top(), egui::pos2(16.0, 26.0));
        // The exposure readout starts 140 points from the right edge.
        assert!(area.right() <= view.right() - 140.0, "{area:?}");
        // The axis widget's disc reaches 14 + 2 × (34 + 8 + 2) points in.
        let axis = 14.0
            + 2.0 * (crate::view3d::axis_widget::RADIUS + crate::view3d::axis_widget::TIP + 2.0);
        assert!(area.right() <= view.right() - axis, "{area:?}");
        let narrow = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(200.0, 600.0));
        assert_eq!(super::area(narrow), None, "no room: the Game menu says it");
    }
}
