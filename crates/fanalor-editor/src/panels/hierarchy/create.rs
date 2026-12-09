//! The hierarchy's Create menu: 3D entities — an empty, a camera, the
//! built-in meshes.
//!
//! Godot's "Add Node" offers `Node3D` and Unity's hierarchy "Create Empty";
//! this is that, filed under the dimension it is placed in, since a 3D
//! entity is made here and nowhere else until the 3D view (stage 145).

use fanalor_assets::BuiltinMesh;
use fanalor_core::egui::Ui;
use fanalor_core::UiFrame;

use crate::editor::Editor;
use crate::spawn;
use crate::spawn::entities3d::{
    camera_3d, empty_3d, environment_3d, light_3d, mesh_3d, point_light_3d, spot_light_3d,
    sprite_3d, title,
};

/// The menu, and the spawn it was asked for as one undo entry.
pub(super) fn show(editor: &mut Editor, ui: &mut Ui, frame: &mut UiFrame<'_>) {
    ui.menu_button("Create", |ui| {
        ui.menu_button("3D", |ui| {
            let empty = ui
                .button("Empty")
                .on_hover_text("an entity with a Transform3D at the origin, to parent 3D under");
            if empty.clicked() {
                spawn::record(editor, frame, "Create 3D empty", |frame| {
                    empty_3d(frame.world)
                });
                ui.close();
            }
            let camera = ui
                .button("Camera")
                .on_hover_text("a Camera3D 5 m back and 2 m up, looking at the origin");
            if camera.clicked() {
                spawn::record(editor, frame, "Create 3D camera", |frame| {
                    camera_3d(frame.world)
                });
                ui.close();
            }
            let light = ui
                .button("Directional Light")
                .on_hover_text("a DirectionalLight3D shining down from the upper right, ahead");
            if light.clicked() {
                spawn::record(editor, frame, "Create 3D light", |frame| {
                    light_3d(frame.world)
                });
                ui.close();
            }
            let point = ui
                .button("Point Light")
                .on_hover_text("a PointLight3D 2 m up, its reach 5 m");
            if point.clicked() {
                spawn::record(editor, frame, "Create point light", |frame| {
                    point_light_3d(frame.world)
                });
                ui.close();
            }
            let spot = ui
                .button("Spot Light")
                .on_hover_text("a SpotLight3D 3 m up, shining straight down");
            if spot.clicked() {
                spawn::record(editor, frame, "Create spot light", |frame| {
                    spot_light_3d(frame.world)
                });
                ui.close();
            }
            let environment = ui
                .button("Environment")
                .on_hover_text("the world's Environment3D: its ambient, background and fog");
            if environment.clicked() {
                spawn::record(editor, frame, "Create environment", |frame| {
                    environment_3d(frame.world)
                });
                ui.close();
            }
            let sprite = ui
                .button("Sprite")
                .on_hover_text("a Sprite3D 1 m up, turned about Y toward the camera");
            if sprite.clicked() {
                spawn::record(editor, frame, "Create 3D sprite", |frame| {
                    sprite_3d(frame.world)
                });
                ui.close();
            }
            ui.separator();
            for mesh in BuiltinMesh::ALL {
                let button = ui
                    .button(title(mesh))
                    .on_hover_text(format!("a MeshInstance3D of builtin:{}", mesh.name()));
                if button.clicked() {
                    spawn::record(editor, frame, "Create 3D mesh", |frame| {
                        mesh_3d(frame.world, mesh)
                    });
                    ui.close();
                }
            }
        });
    });
}
