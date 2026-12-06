//! A 3D sprite: its image or atlas frame, colour, size, billboard, alpha
//! and lighting.

use fanalor_core::egui::{self, RichText, Ui};
use fanalor_scene::{Billboard3D, Sprite3D, SpriteAlpha3D};

use super::path_field::{self, PathEdit};

/// Every field of `sprite`; what to call the edit in progress, if any.
pub(super) fn show(ui: &mut Ui, sprite: &mut Sprite3D) -> Option<&'static str> {
    ui.label(RichText::new(Sprite3D::NAME).strong())
        .on_hover_text(
            "a texture or atlas frame as a quad in the 3D pass, sized by its texels and pixel size",
        );
    let mut claim = None;
    egui::Grid::new("sprite3d").num_columns(2).show(ui, |ui| {
        ui.label("texture");
        let committed = sprite
            .texture
            .as_ref()
            .map(|p| p.as_str().to_owned())
            .unwrap_or_default();
        match path_field::show(ui, "sprite3d_texture", "sprites/tree.png", &committed) {
            Some(PathEdit::Set(path)) => {
                sprite.texture = Some(path);
                claim = Some("Set texture");
            }
            Some(PathEdit::Cleared) if sprite.texture.is_some() => {
                sprite.texture = None;
                claim = Some("Clear texture");
            }
            _ => {}
        }
        ui.end_row();

        ui.label("atlas")
            .on_hover_text("an .atlas.ron the frame is cut from; none draws the whole texture");
        let committed = sprite
            .atlas
            .as_ref()
            .map(|p| p.as_str().to_owned())
            .unwrap_or_default();
        match path_field::show(ui, "sprite3d_atlas", "sprites/hero.atlas.ron", &committed) {
            Some(PathEdit::Set(path)) => {
                sprite.atlas = Some(path);
                claim = Some("Set atlas");
            }
            Some(PathEdit::Cleared) if sprite.atlas.is_some() => {
                sprite.atlas = None;
                claim = Some("Clear atlas");
            }
            _ => {}
        }
        ui.end_row();

        ui.label("frame");
        if ui
            .add_enabled(
                sprite.atlas.is_some(),
                egui::DragValue::new(&mut sprite.frame),
            )
            .changed()
        {
            claim = claim.or(Some("Set frame"));
        }
        ui.end_row();

        ui.label("colour");
        let popup = ui.auto_id_with("popup");
        let response = crate::panels::colour_edit::rgba(ui, &mut sprite.color);
        if egui::Popup::is_id_open(ui.ctx(), popup) || response.changed() {
            claim = claim.or(Some("Set colour"));
        }
        ui.end_row();

        ui.label("pixel size")
            .on_hover_text("metres per texel: 0.01 makes a 64-texel frame 0.64 m");
        if ui
            .add(
                egui::DragValue::new(&mut sprite.pixel_size)
                    .speed(0.0005)
                    .range(0.0001..=100.0)
                    .max_decimals(4),
            )
            .changed()
        {
            claim = claim.or(Some("Set pixel size"));
        }
        ui.end_row();

        ui.label("billboard");
        egui::ComboBox::from_id_salt("sprite3d_billboard")
            .selected_text(sprite.billboard.label())
            .show_ui(ui, |ui| {
                for mode in Billboard3D::ALL {
                    let chosen = sprite.billboard == mode;
                    if ui.selectable_label(chosen, mode.label()).clicked() && !chosen {
                        sprite.billboard = mode;
                        claim = Some("Set billboard");
                    }
                }
            });
        ui.end_row();

        ui.label("alpha").on_hover_text(
            "mask: cut out under the cutoff, casts a shadow; blend: sorted by depth, casts none",
        );
        ui.horizontal(|ui| {
            let masked = matches!(sprite.alpha, SpriteAlpha3D::Mask(_));
            if ui.selectable_label(masked, "mask").clicked() && !masked {
                sprite.alpha = SpriteAlpha3D::DEFAULT;
                claim = Some("Set alpha");
            }
            if ui.selectable_label(!masked, "blend").clicked() && masked {
                sprite.alpha = SpriteAlpha3D::Blend;
                claim = Some("Set alpha");
            }
            if let SpriteAlpha3D::Mask(cutoff) = &mut sprite.alpha {
                if ui
                    .add(egui::Slider::new(cutoff, 0.0..=1.0).text("cutoff"))
                    .changed()
                {
                    claim = claim.or(Some("Set alpha cutoff"));
                }
            }
        });
        ui.end_row();

        ui.label("drawn");
        ui.horizontal(|ui| {
            if ui
                .checkbox(&mut sprite.shaded, "shaded")
                .on_hover_text("lit by the scene's lights and shadows")
                .changed()
            {
                claim = claim.or(Some("Set shaded"));
            }
            if ui
                .checkbox(&mut sprite.double_sided, "double-sided")
                .changed()
            {
                claim = claim.or(Some("Set double-sided"));
            }
            let masked = matches!(sprite.alpha, SpriteAlpha3D::Mask(_));
            if ui
                .add_enabled(
                    masked,
                    egui::Checkbox::new(&mut sprite.cast_shadows, "cast shadows"),
                )
                .on_hover_text("a masked sprite casts its cut-out; a blended one never casts")
                .changed()
            {
                claim = claim.or(Some("Set cast shadows"));
            }
        });
        ui.end_row();
    });
    claim
}
