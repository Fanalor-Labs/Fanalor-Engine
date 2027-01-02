//! The sections of what an entity draws or lights in the 3D world: its
//! mesh, its skin and the mesh's material file, a sprite, a UI panel, an
//! emitter, a decal, a directional, point or spot light, an environment.

use fanalor_core::egui::{self, Ui};
use fanalor_core::UiFrame;
use fanalor_ecs::Entity;
use fanalor_scene::{
    Decal3D, DirectionalLight3D, Environment3D, MeshInstance3D, ParticleEmitter3D, PointLight3D,
    Skin3D, SpotLight3D, Sprite3D, UiPanel3D,
};

use super::super::{
    decal3d, directional_light3d, environment3d, mesh_instance3d, mixed, particles3d,
    point_light3d, skin3d, spot_light3d, sprite3d, surface_material, ui_panel3d,
};
use super::gate;
use crate::editor::Editor;
use crate::multi_edit::MultiEdit;

/// Every 3D drawing section `entity` has; what to call the edit one of
/// them is in the middle of, if any.
pub(super) fn show(
    editor: &mut Editor,
    ui: &mut Ui,
    frame: &mut UiFrame<'_>,
    entity: Entity,
    multi: &mut MultiEdit,
) -> Option<&'static str> {
    let mut claim = None;
    let root = frame.textures.root().to_path_buf();
    let units = editor.light_units.get(&root);
    let mut material = None;
    if let Some(instance) = gate(
        frame.world.get_mut::<MeshInstance3D>(entity),
        multi,
        MeshInstance3D::NAME,
    ) {
        ui.separator();
        mixed::marker(ui, multi, &[MeshInstance3D::NAME]);
        claim = claim.or(mesh_instance3d::show(ui, instance, &root));
        material.clone_from(&instance.material);
    }
    let status = frame
        .world
        .get::<Skin3D>(entity)
        .map(|skin| skin3d::SkinStatus::of(frame.world, entity, skin));
    if let (Some(skin), Some(status)) = (
        gate(frame.world.get_mut::<Skin3D>(entity), multi, Skin3D::NAME),
        &status,
    ) {
        ui.separator();
        mixed::marker(ui, multi, &[Skin3D::NAME]);
        claim = claim.or(skin3d::show(ui, skin, status));
    }
    // The material's file, once the component is let go: its fields edit
    // the file every mesh naming it shares, and the preview draws through
    // the frame.
    if let Some(path) = &material {
        egui::CollapsingHeader::new("surface material")
            .default_open(true)
            .show(ui, |ui| {
                surface_material::show(ui, frame, &mut editor.surface_doc, path, units);
            });
    }
    if let Some(sprite) = gate(
        frame.world.get_mut::<Sprite3D>(entity),
        multi,
        Sprite3D::NAME,
    ) {
        ui.separator();
        mixed::marker(ui, multi, &[Sprite3D::NAME]);
        claim = claim.or(sprite3d::show(ui, sprite));
    }
    if let Some(panel) = gate(
        frame.world.get_mut::<UiPanel3D>(entity),
        multi,
        UiPanel3D::NAME,
    ) {
        ui.separator();
        mixed::marker(ui, multi, &[UiPanel3D::NAME]);
        claim = claim.or(ui_panel3d::show(ui, panel));
    }
    if let Some(emitter) = gate(
        frame.world.get_mut::<ParticleEmitter3D>(entity),
        multi,
        ParticleEmitter3D::NAME,
    ) {
        ui.separator();
        mixed::marker(ui, multi, &[ParticleEmitter3D::NAME]);
        let (edited, preset) = particles3d::show(ui, emitter, frame.atlases);
        claim = claim.or(edited);
        if let Some(preset) = preset {
            // Each from its own emitter, as a 2D preset is applied.
            for each in multi.all().collect::<Vec<_>>() {
                if particles3d::apply_preset(frame.world, each, preset) {
                    claim = Some("Apply particle preset");
                }
            }
            multi.done_for_each(ParticleEmitter3D::NAME);
        }
    }
    if let Some(decal) = gate(frame.world.get_mut::<Decal3D>(entity), multi, Decal3D::NAME) {
        ui.separator();
        mixed::marker(ui, multi, &[Decal3D::NAME]);
        let fields = mixed::Fields::of(multi, Decal3D::NAME);
        claim = claim.or(decal3d::show(ui, decal, fields));
    }
    if let Some(light) = gate(
        frame.world.get_mut::<DirectionalLight3D>(entity),
        multi,
        DirectionalLight3D::NAME,
    ) {
        ui.separator();
        mixed::marker(ui, multi, &[DirectionalLight3D::NAME]);
        let fields = mixed::Fields::of(multi, DirectionalLight3D::NAME);
        claim = claim.or(directional_light3d::show(ui, light, units, fields));
    }
    if let Some(light) = gate(
        frame.world.get_mut::<PointLight3D>(entity),
        multi,
        PointLight3D::NAME,
    ) {
        ui.separator();
        mixed::marker(ui, multi, &[PointLight3D::NAME]);
        let fields = mixed::Fields::of(multi, PointLight3D::NAME);
        claim = claim.or(point_light3d::show(ui, light, units, fields));
    }
    if let Some(light) = gate(
        frame.world.get_mut::<SpotLight3D>(entity),
        multi,
        SpotLight3D::NAME,
    ) {
        ui.separator();
        mixed::marker(ui, multi, &[SpotLight3D::NAME]);
        let fields = mixed::Fields::of(multi, SpotLight3D::NAME);
        claim = claim.or(spot_light3d::show(ui, light, units, fields));
    }
    if let Some(environment) = gate(
        frame.world.get_mut::<Environment3D>(entity),
        multi,
        Environment3D::NAME,
    ) {
        ui.separator();
        mixed::marker(ui, multi, &[Environment3D::NAME]);
        claim = claim.or(environment3d::show(ui, entity, environment, units));
    }
    claim
}
