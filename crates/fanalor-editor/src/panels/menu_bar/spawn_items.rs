//! The Scene menu's spawn buttons: one per kind of entity, each one undo
//! entry. The 2D ones are listed here; the 3D ones are the hierarchy's
//! Create ▸ 3D list, drawn from the same table ([`crate::panels::create3d`]).

use fanalor_core::egui::Ui;
use fanalor_core::UiFrame;
use fanalor_render::glam::Vec2;

use crate::editor::Editor;
use crate::panels::create3d;
use crate::spawn;
use crate::spawn::items3d::Item3D;

pub(super) fn show(editor: &mut Editor, ui: &mut Ui, frame: &mut UiFrame<'_>) {
    if ui.button("Spawn sprite").clicked() {
        spawn::record(editor, frame, "Spawn sprite", |frame| {
            spawn::sprite(frame, "Sprite", Vec2::ZERO)
        });
        ui.close();
    }
    if ui.button("Spawn tilemap").clicked() {
        spawn::record(editor, frame, "Spawn tilemap", |frame| {
            spawn::tilemap(frame, "Tilemap", Vec2::ZERO)
        });
        ui.close();
    }
    if ui.button("Spawn text").clicked() {
        spawn::record(editor, frame, "Spawn text", |frame| {
            spawn::text(frame, "Text", Vec2::ZERO, None)
        });
        ui.close();
    }
    if ui.button("Spawn HUD text").clicked() {
        spawn::record(editor, frame, "Spawn HUD text", |frame| {
            spawn::hud_text(frame, "HUD text")
        });
        ui.close();
    }
    if ui.button("Spawn HUD panel").clicked() {
        spawn::record(editor, frame, "Spawn HUD panel", |frame| {
            spawn::hud_panel(frame, "HUD panel")
        });
        ui.close();
    }
    if ui.button("Spawn HUD column").clicked() {
        spawn::record(editor, frame, "Spawn HUD column", |frame| {
            spawn::hud_column(frame, "HUD column")
        });
        ui.close();
    }
    if ui.button("Spawn HUD button").clicked() {
        spawn::record_all(editor, frame, "Spawn HUD button", |frame, _| {
            spawn::hud_button(frame, "HUD button")
        });
        ui.close();
    }
    if ui.button("Spawn HUD toggle").clicked() {
        spawn::record_all(editor, frame, "Spawn HUD toggle", |frame, _| {
            spawn::hud_toggle(frame, "HUD toggle")
        });
        ui.close();
    }
    if ui.button("Spawn HUD slider").clicked() {
        spawn::record_all(editor, frame, "Spawn HUD slider", |frame, _| {
            spawn::hud_slider(frame, "HUD slider")
        });
        ui.close();
    }
    if ui.button("Spawn HUD text field").clicked() {
        spawn::record(editor, frame, "Spawn HUD text field", |frame| {
            spawn::hud_text_field(frame, "HUD text field")
        });
        ui.close();
    }
    if ui.button("Spawn HUD dropdown").clicked() {
        spawn::record(editor, frame, "Spawn HUD dropdown", |frame| {
            spawn::hud_dropdown(frame, "HUD dropdown")
        });
        ui.close();
    }
    if ui.button("Spawn HUD tabs").clicked() {
        spawn::record_all(editor, frame, "Spawn HUD tabs", |frame, _| {
            spawn::hud_tabs(frame, "HUD tabs")
        });
        ui.close();
    }
    if ui.button("Spawn HUD scroll list").clicked() {
        spawn::record(editor, frame, "Spawn HUD scroll list", |frame| {
            spawn::hud_scroll_list(frame, "HUD scroll list")
        });
        ui.close();
    }
    if ui.button("Spawn particles").clicked() {
        spawn::record(editor, frame, "Spawn particles", |frame| {
            spawn::particles(frame, "Particles", Vec2::ZERO)
        });
        ui.close();
    }
    for (label, name, make) in [
        (
            "Spawn line",
            "Line",
            spawn::line as fn(&mut UiFrame<'_>, &str, Vec2) -> fanalor_ecs::Entity,
        ),
        ("Spawn polygon", "Polygon", spawn::polygon),
        ("Spawn trail", "Trail", spawn::trail),
        (
            "Spawn skinned sprite",
            "Skinned sprite",
            spawn::skinned_sprite,
        ),
    ] {
        if ui.button(label).clicked() {
            spawn::record(editor, frame, label, |frame| make(frame, name, Vec2::ZERO));
            ui.close();
        }
    }
    if ui.button("Spawn skeleton").clicked() {
        spawn::record_all(editor, frame, "Spawn skeleton", |frame, _| {
            spawn::skeleton(frame, "Skeleton", Vec2::ZERO)
        });
        ui.close();
    }
    if ui.button("Spawn light").clicked() {
        spawn::record(editor, frame, "Spawn light", |frame| {
            spawn::light(frame, "Light", Vec2::ZERO)
        });
        ui.close();
    }
    if ui.button("Spawn global light").clicked() {
        spawn::record(editor, frame, "Spawn global light", |frame| {
            spawn::global_light(frame, "Global light")
        });
        ui.close();
    }
    if ui.button("Spawn camera").clicked() {
        spawn::record(editor, frame, "Spawn camera", |frame| {
            spawn::camera(frame, "Camera", Vec2::ZERO)
        });
        ui.close();
    }
    if let Some(item) = spawn_3d(ui) {
        create3d::record(editor, frame, item);
    }
}

/// The Spawn 3D submenu: the hierarchy's Create ▸ 3D list; the item
/// picked.
fn spawn_3d(ui: &mut Ui) -> Option<Item3D> {
    ui.menu_button("Spawn 3D", create3d::buttons)
        .inner
        .flatten()
}

#[cfg(test)]
mod tests {
    use fanalor_core::egui::epaint::Shape;
    use fanalor_core::egui::{
        Context, Event, Modifiers, PointerButton, Pos2, RawInput, Rect, Vec2,
    };

    use super::*;

    /// The texts a frame painted, and where.
    fn texts(shapes: impl IntoIterator<Item = Shape>, out: &mut Vec<(String, Pos2)>) {
        for shape in shapes {
            match shape {
                Shape::Text(text) => out.push((text.galley.text().to_owned(), text.pos)),
                Shape::Vec(inner) => texts(inner, out),
                _ => {}
            }
        }
    }

    fn frame(ctx: &Context, events: Vec<Event>) -> Vec<(String, Pos2)> {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(800.0, 600.0))),
            events,
            ..RawInput::default()
        };
        let output = ctx.run_ui(input, |ui| {
            assert_eq!(spawn_3d(ui), None, "nothing was picked");
        });
        let mut out = Vec::new();
        texts(output.shapes.into_iter().map(|s| s.shape), &mut out);
        out
    }

    #[test]
    fn spawn_3d_opens_the_create_3d_list() {
        let ctx = Context::default();
        let closed = frame(&ctx, Vec::new());
        let labels: Vec<&str> = closed.iter().map(|(text, _)| text.as_str()).collect();
        assert_eq!(labels, ["Spawn 3D"], "closed, only the submenu's button");

        // A click on it, pressed and released a frame apart.
        let at = closed[0].1 + Vec2::new(4.0, 4.0);
        let press = |pressed| Event::PointerButton {
            pos: at,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        frame(&ctx, vec![Event::PointerMoved(at), press(true)]);
        frame(&ctx, vec![press(false)]);
        let open = frame(&ctx, Vec::new());

        let drawn: Vec<&str> = open.iter().map(|(text, _)| text.as_str()).collect();
        let table: Vec<&str> = Item3D::all()
            .filter(|item| !item.is_particles())
            .map(Item3D::label)
            .chain([create3d::PARTICLES])
            .collect();
        assert_eq!(table.len(), 14);
        for label in &table {
            assert!(drawn.contains(label), "{label} in {drawn:?}");
        }
    }
}
