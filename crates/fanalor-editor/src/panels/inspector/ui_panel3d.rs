//! A UI panel in the 3D world: its size in metres, its pixels a metre —
//! the texture its UI is drawn into — how its quad is drawn and whether
//! the pointer reaches its controls.

use fanalor_core::egui::{self, RichText, Ui};
use fanalor_scene::{SpriteAlpha3D, UiPanel3D};

/// Every field of `panel`; what to call the edit in progress, if any.
pub(super) fn show(ui: &mut Ui, panel: &mut UiPanel3D) -> Option<&'static str> {
    ui.label(RichText::new(UiPanel3D::NAME).strong())
        .on_hover_text(
            "the UI rects under it laid out on its points and drawn into a texture of its own, \
         shown on a quad facing its +Z",
        );
    let mut claim = None;
    egui::Grid::new("ui_panel3d").num_columns(2).show(ui, |ui| {
        ui.label("size").on_hover_text("width and height in metres");
        ui.horizontal(|ui| {
            for value in [&mut panel.size.x, &mut panel.size.y] {
                let drag = egui::DragValue::new(value)
                    .speed(0.01)
                    .range(0.01..=1000.0)
                    .suffix(" m");
                if ui.add(drag).changed() {
                    claim = claim.or(Some("Set panel size"));
                }
            }
        });
        ui.end_row();

        ui.label("pixels a metre")
            .on_hover_text("its UI's points a metre: 400 makes a 1 m panel 400 points across");
        let drag = egui::DragValue::new(&mut panel.pixels_per_metre)
            .speed(1.0)
            .range(1.0..=10_000.0);
        if ui.add(drag).changed() {
            claim = claim.or(Some("Set panel density"));
        }
        ui.end_row();

        ui.label("texture");
        ui.label(match panel.picture() {
            Some(p) => match p.shrunk_from {
                Some(asked) => format!(
                    "{} × {} px, shrunk from {} × {} (at most {} a side)",
                    p.pixels.x,
                    p.pixels.y,
                    asked.x,
                    asked.y,
                    UiPanel3D::MAX_PIXELS
                ),
                None => format!("{} × {} px", p.pixels.x, p.pixels.y),
            },
            None => "none: not drawn".to_owned(),
        });
        ui.end_row();

        ui.label("alpha").on_hover_text(
            "blend: antialiased text, sorted by depth; mask: cut out, casts a shadow",
        );
        ui.horizontal(|ui| {
            let masked = matches!(panel.alpha, SpriteAlpha3D::Mask(_));
            if ui.selectable_label(!masked, "blend").clicked() && masked {
                panel.alpha = SpriteAlpha3D::Blend;
                claim = Some("Set panel alpha");
            }
            if ui.selectable_label(masked, "mask").clicked() && !masked {
                panel.alpha = SpriteAlpha3D::DEFAULT;
                claim = Some("Set panel alpha");
            }
            if let SpriteAlpha3D::Mask(cutoff) = &mut panel.alpha {
                if ui
                    .add(egui::Slider::new(cutoff, 0.0..=1.0).text("cutoff"))
                    .changed()
                {
                    claim = claim.or(Some("Set panel alpha cutoff"));
                }
            }
        });
        ui.end_row();

        ui.label("drawn");
        ui.horizontal(|ui| {
            if ui
                .checkbox(&mut panel.unlit, "unlit")
                .on_hover_text("its own colours; off, lit by the scene's lights")
                .changed()
            {
                claim = claim.or(Some("Set panel unlit"));
            }
            if ui
                .checkbox(&mut panel.double_sided, "double-sided")
                .on_hover_text("its back shows it mirrored")
                .changed()
            {
                claim = claim.or(Some("Set panel double-sided"));
            }
        });
        ui.end_row();

        ui.label("pointer");
        if ui
            .checkbox(&mut panel.interactive, "interactive")
            .on_hover_text(
                "its controls hovered, pressed and typed in through the pointer's ray; \
                 off, a sign the pointer passes through",
            )
            .changed()
        {
            claim = claim.or(Some("Set panel interactive"));
        }
        ui.end_row();
    });
    claim
}
