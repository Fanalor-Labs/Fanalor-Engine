//! A skin: how many parents up its joint paths start, and each joint by
//! path — found, or held with the mesh because nothing answers to it. A
//! skin past the palette's joints says so: it is drawn unbent.

use fanalor_core::egui::{self, Color32, RichText, Ui};
use fanalor_ecs::{Entity, World};
use fanalor_render::render3d::{SkinRefused, MAX_JOINTS};
use fanalor_scene::keyframes::target::resolve;
use fanalor_scene::skin3d::skin_root;
use fanalor_scene::Skin3D;

/// What the inspector shows of a skin besides its fields: whether its root
/// is there, and which joints it finds.
pub(super) struct SkinStatus {
    root: Option<String>,
    found: Vec<bool>,
}

impl SkinStatus {
    /// `entity`'s skin as `world` answers it now.
    pub(super) fn of(world: &World, entity: Entity, skin: &Skin3D) -> Self {
        let root = skin_root(world, entity, skin);
        Self {
            root: root.map(|r| {
                world
                    .get::<fanalor_scene::Name>(r)
                    .map_or_else(|| format!("{r:?}"), |n| n.as_str().to_owned())
            }),
            found: skin
                .joints
                .iter()
                .map(|path| root.and_then(|r| resolve(world, r, path)).is_some())
                .collect(),
        }
    }
}

/// The root's depth, editable; the joints, listed with what they find.
pub(super) fn show(ui: &mut Ui, skin: &mut Skin3D, status: &SkinStatus) -> Option<&'static str> {
    ui.label(RichText::new(Skin3D::NAME).strong())
        .on_hover_text(
            "bends this entity's mesh by its joints: entities named by path from the root",
        );
    let mut claim = None;
    egui::Grid::new("skin3d").num_columns(2).show(ui, |ui| {
        ui.label("root")
            .on_hover_text("how many parents up the joint paths start; 0 is this entity");
        // Unbounded: a range would rewrite a deeper root merely shown.
        if ui.add(egui::DragValue::new(&mut skin.root)).changed() {
            claim = Some("Set skin root");
        }
        ui.end_row();
        ui.label("");
        match &status.root {
            Some(name) => ui.label(format!("paths from \"{name}\"")),
            None => ui.colored_label(Color32::YELLOW, "the hierarchy is not that deep"),
        };
        ui.end_row();
    });
    if skin.joints.len() > MAX_JOINTS {
        let why = SkinRefused::TooManyJoints {
            joints: skin.joints.len(),
        };
        ui.colored_label(Color32::YELLOW, format!("drawn unbent: {why}"));
    }
    let missing = status.found.iter().filter(|f| !**f).count();
    let title = match missing {
        0 => format!("{} joints", skin.joints.len()),
        n => format!("{} joints, {n} not found", skin.joints.len()),
    };
    egui::CollapsingHeader::new(title)
        .id_salt("skin3d_joints")
        .show(ui, |ui| {
            for (i, path) in skin.joints.iter().enumerate() {
                if status.found.get(i).copied().unwrap_or(false) {
                    ui.label(path);
                } else {
                    ui.colored_label(Color32::YELLOW, path).on_hover_text(
                        "nothing answers to this path: its vertices stay with the mesh",
                    );
                }
            }
        });
    claim
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shown(skin: &mut Skin3D) -> Option<&'static str> {
        let status = SkinStatus {
            root: None,
            found: vec![false; skin.joints.len()],
        };
        let ctx = egui::Context::default();
        let mut claim = None;
        let _ = ctx.run_ui(egui::RawInput::default(), |ui| {
            claim = show(ui, skin, &status);
        });
        claim
    }

    #[test]
    fn showing_a_skin_edits_nothing_however_deep_its_root() {
        let mut skin = Skin3D {
            root: 100,
            joints: vec!["Hip".into()],
            inverse_binds: Vec::new(),
        };
        let before = skin.clone();
        assert_eq!(shown(&mut skin), None, "no edit claimed");
        assert_eq!(skin, before);
    }
}
