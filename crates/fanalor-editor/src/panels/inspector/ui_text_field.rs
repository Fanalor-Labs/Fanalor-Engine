//! A text field's text, placeholder and limit, whether it is hidden, and
//! whether its copies are secret.

use fanalor_core::egui::{self, RichText, TextEdit, Ui};
use fanalor_ecs::{Entity, World};
use fanalor_scene::{UiHiddenText, UiSecretCopy, UiTextField};

/// `hidden` for a field whose text is: a password typed in Play is no more
/// for the screen here than in the game.
pub(super) fn show(ui: &mut Ui, field: &mut UiTextField, hidden: bool) -> Option<&'static str> {
    ui.separator();
    ui.label(RichText::new("Text field").strong())
        .on_hover_text("typed into when focused; its Text is the style");
    let mut claim = None;
    egui::Grid::new("ui_text_field")
        .num_columns(2)
        .show(ui, |ui| {
            ui.label("text");
            let response = ui.add(TextEdit::singleline(&mut field.text).password(hidden));
            if response.has_focus() || response.changed() {
                claim = Some("Edit text field");
            }
            ui.end_row();
            ui.label("placeholder");
            let response = ui.add(TextEdit::singleline(&mut field.placeholder));
            if response.has_focus() || response.changed() {
                claim = claim.or(Some("Edit text field"));
            }
            ui.end_row();
            ui.label("limit")
                .on_hover_text("most characters; off for none");
            let mut limited = field.max_chars.is_some();
            ui.horizontal(|ui| {
                if ui.checkbox(&mut limited, "").changed() {
                    field.max_chars = limited.then_some(field.text.chars().count().max(16));
                    claim = claim.or(Some("Edit text field"));
                }
                if let Some(max) = &mut field.max_chars {
                    let response = ui.add(egui::DragValue::new(max).range(1..=10_000));
                    if response.dragged() || response.has_focus() {
                        claim = claim.or(Some("Edit text field"));
                    }
                }
            });
            ui.end_row();
            ui.label("selection");
            let popup = ui.auto_id_with("popup");
            let response = crate::panels::colour_edit::rgba(ui, &mut field.selection_color);
            if egui::Popup::is_id_open(ui.ctx(), popup) || response.changed() {
                claim = claim.or(Some("Edit text field"));
            }
            ui.end_row();
        });
    claim
}

/// The tick that hides `entity`'s field, and the sign its letters are then
/// drawn as.
pub(super) fn show_hidden(ui: &mut Ui, world: &mut World, entity: Entity) -> Option<&'static str> {
    let mut hidden = world.get::<UiHiddenText>(entity).is_some();
    let mut claim = None;
    ui.horizontal(|ui| {
        let changed = ui
            .checkbox(&mut hidden, "hidden text")
            .on_hover_text(
                "for a password: a sign for each letter, and nothing copied \
                 or cut; the placeholder shows",
            )
            .changed();
        if changed {
            if hidden {
                world.insert(entity, UiHiddenText::default());
            } else {
                world.remove::<UiHiddenText>(entity);
            }
            claim = Some("Hide field text");
        }
        let Some(mark) = world.get_mut::<UiHiddenText>(entity) else {
            return;
        };
        let mut text = mark.sign.to_string();
        let response = ui
            .add(TextEdit::singleline(&mut text).desired_width(20.0))
            .on_hover_text("drawn for each letter: type another to change it");
        if response.changed() {
            // What was typed beside the one there; emptied, it stays.
            if let Some(typed) = text.chars().find(|c| *c != mark.sign) {
                mark.sign = typed;
            }
        }
        if response.has_focus() || response.changed() {
            claim = claim.or(Some("Edit hidden text"));
        }
    });
    claim
}

/// The tick that marks what is copied from `entity`'s field as a secret.
pub(super) fn show_secret(ui: &mut Ui, world: &mut World, entity: Entity) -> Option<&'static str> {
    let mut secret = world.get::<UiSecretCopy>(entity).is_some();
    let changed = ui
        .checkbox(&mut secret, "secret copy")
        .on_hover_text(
            "a copy stays out of the system's clipboard history, \
             where it can be asked; the text still shows. Nothing is copied \
             from a hidden text",
        )
        .changed();
    if !changed {
        return None;
    }
    if secret {
        world.insert(entity, UiSecretCopy);
    } else {
        world.remove::<UiSecretCopy>(entity);
    }
    Some("Mark secret copy")
}
