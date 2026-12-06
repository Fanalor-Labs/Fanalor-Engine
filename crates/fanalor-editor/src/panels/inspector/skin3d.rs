//! A skin: how many parents up its joint paths start, and each joint by
//! path — found, or held with the mesh because nothing answers to it —
//! edited in place, added and removed with its inverse bind. A skin past
//! the palette's joints says so: it is drawn unbent.

use fanalor_core::egui::{self, Color32, RichText, TextEdit, Ui};
use fanalor_ecs::{Entity, World};
use fanalor_render::render3d::{SkinRefused, MAX_JOINTS};
use fanalor_scene::keyframes::target::Children;
use fanalor_scene::skin3d::skin_root;
use fanalor_scene::Skin3D;

use super::active;

/// The bind a joint gets when none is given: the identity, as glTF binds
/// a skin with no inverse bind matrices.
const IDENTITY: [f32; 16] = [
    1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0,
];

/// What the inspector shows of a skin besides its fields: whether its root
/// is there, and which joints it finds.
pub(super) struct SkinStatus {
    root: Option<String>,
    found: Vec<bool>,
}

impl SkinStatus {
    /// `entity`'s skin as `world` answers it now: every path read through
    /// one index of the hierarchy, as the draw list reads them.
    pub(super) fn of(world: &World, entity: Entity, skin: &Skin3D) -> Self {
        let root = skin_root(world, entity, skin);
        let children = root.map(|_| Children::of(world));
        Self {
            root: root.map(|r| {
                world
                    .get::<fanalor_scene::Name>(r)
                    .map_or_else(|| format!("{r:?}"), |n| n.as_str().to_owned())
            }),
            found: skin
                .joints
                .iter()
                .map(|path| {
                    root.zip(children.as_ref())
                        .and_then(|(r, children)| children.resolve(world, r, path))
                        .is_some()
                })
                .collect(),
        }
    }
}

/// A change to a skin's list of joints that a row's button asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum JointEdit {
    /// A joint at the end.
    Add,
    /// The joint at this place.
    Remove(usize),
}

/// Applies `edit` to `skin`, leaving one inverse bind per joint. Before a
/// joint is added the binds are made one per joint — a joint past them
/// bound at the identity and a bind past the joints was unused, so nothing
/// drawn changes — and the new joint binds at the [`IDENTITY`]. A joint
/// removed takes its bind with it; one not in the list is no edit.
fn edit_joints(skin: &mut Skin3D, edit: JointEdit) {
    match edit {
        JointEdit::Add => {
            skin.inverse_binds.resize(skin.joints.len(), IDENTITY);
            skin.joints.push(String::new());
            skin.inverse_binds.push(IDENTITY);
        }
        JointEdit::Remove(at) => {
            if at >= skin.joints.len() {
                return;
            }
            skin.joints.remove(at);
            if at < skin.inverse_binds.len() {
                skin.inverse_binds.remove(at);
            }
        }
    }
}

/// The root's depth and every joint's path, editable; joints added and
/// removed; the inverse binds counted.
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
            claim = claim.or(joint_rows(ui, skin, status));
        });
    claim
}

/// One row per joint — its place, its path, a button taking it out — a
/// button adding one, and the inverse binds counted.
fn joint_rows(ui: &mut Ui, skin: &mut Skin3D, status: &SkinStatus) -> Option<&'static str> {
    let mut claim = None;
    let mut edit = None;
    for (at, path) in skin.joints.iter_mut().enumerate() {
        ui.horizontal(|ui| {
            ui.label(at.to_string())
                .on_hover_text("the mesh's vertices name this joint by its place in the list");
            let found = status.found.get(at).copied().unwrap_or(false);
            let field = TextEdit::singleline(path)
                .hint_text("path from the root")
                .desired_width(160.0)
                .text_color_opt((!found).then_some(Color32::YELLOW));
            // Salted by the place: typing into one row must not edit another.
            let mut response = ui.push_id(("skin3d_joint", at), |ui| ui.add(field)).inner;
            if !found {
                response = response
                    .on_hover_text("nothing answers to this path: its vertices stay with the mesh");
            }
            claim = claim.or(active(&response, "Edit skin joint"));
            if ui
                .small_button("remove")
                .on_hover_text(
                    "the joints after it move up a place, and the vertices naming them follow",
                )
                .clicked()
            {
                edit = Some(JointEdit::Remove(at));
            }
        });
    }
    if ui
        .small_button("add joint")
        .on_hover_text(
            "a joint at the end, bound at the identity; an empty path is the root itself",
        )
        .clicked()
    {
        edit = Some(JointEdit::Add);
    }
    if let Some(edit) = edit {
        edit_joints(skin, edit);
        claim = claim.or(Some("Edit skin joints"));
    }
    let (joints, binds) = (skin.joints.len(), skin.inverse_binds.len());
    if binds == joints {
        ui.weak(format!("{binds} inverse binds"))
    } else {
        ui.colored_label(
            Color32::YELLOW,
            format!(
                "{binds} inverse binds for {joints} joints: a joint past them binds at the \
                 identity, a bind past the joints is unused"
            ),
        )
    }
    .on_hover_text("each joint's bind pose undone: from the model's file, or the identity");
    claim
}

#[cfg(test)]
mod tests;
