//! A model's import settings, on an instance's root: the scale, the
//! colliders to make, whether node names make colliders, the materials
//! used instead of the file's, which of its animations loop — edited
//! as a draft, saved beside the model, and every instance re-synced.
//!
//! **The draft follows the disk**: it remembers when the settings file and
//! the model were last changed as it read them, and reads them again when
//! either changes — untouched, it becomes the new file; edited, it keeps
//! the edits and says the file moved under them. Save is not an undo
//! entry (`crate::instance::reimport`). The clips' events in the same file
//! are the Timeline's, never the draft's ([`events`]).

mod events;

use std::path::Path;
use std::time::SystemTime;

use fanalor_assets::fanalor_gltf::Limits;
use fanalor_assets::{AnimationLabel, AssetPath, ModelColliders, ModelImport};
use fanalor_core::egui::{self, DragValue, RichText, Ui};
use fanalor_core::UiFrame;

use super::path_field::{self, PathEdit};
use crate::editor::Editor;

/// What the section is editing for one model: the settings as typed, as
/// last read or saved, and the file's material names. Kept in egui's
/// per-id storage, keyed by the model, so selecting another instance of
/// it shows the same draft.
#[derive(Debug, Clone)]
struct Draft {
    settings: ModelImport,
    saved: ModelImport,
    materials: Vec<String>,
    /// The file's animations, as the settings name them.
    animations: Vec<String>,
    /// How many colliders the file's node names make when read.
    from_names: usize,
    /// Why the settings file or the model would not read, if either did
    /// not; what a save lost; that the file changed under an edit.
    problem: Option<String>,
    /// The settings file's and the model's modification times as read.
    stamp: Stamp,
}

/// When the settings file and the model were last changed, where known.
type Stamp = [Option<SystemTime>; 2];

/// The [`Stamp`] of `model`'s files under `root` now.
fn stamp(root: &Path, model: &AssetPath) -> Stamp {
    let modified = |path: &AssetPath| {
        std::fs::metadata(root.join(path.as_str()))
            .and_then(|m| m.modified())
            .ok()
    };
    [modified(&ModelImport::path_for(model)), modified(model)]
}

impl Draft {
    /// The settings and material names of `model`, read from disk.
    fn read(frame: &UiFrame<'_>, model: &AssetPath) -> Self {
        let root = frame.prefabs.root();
        let stamp = stamp(root, model);
        let mut problems = Vec::new();
        let saved = ModelImport::read(root, model).unwrap_or_else(|e| {
            problems.push(format!("{}: {e}", ModelImport::path_for(model).as_str()));
            ModelImport::default()
        });
        let (materials, animations, from_names) =
            match fanalor_assets::read_outline(root, model, &Limits::DEFAULT) {
                Ok(outline) => (
                    outline.materials.iter().flatten().cloned().collect(),
                    outline
                        .animations
                        .iter()
                        .enumerate()
                        .map(|(i, name)| AnimationLabel::setting_name(i, name.as_deref()))
                        .collect(),
                    fanalor_scene::model::colliders_from_names(&outline),
                ),
                Err(e) => {
                    problems.push(format!("{}: {e}", model.as_str()));
                    (Vec::new(), Vec::new(), 0)
                }
            };
        Self {
            settings: saved.clone(),
            saved,
            materials,
            animations,
            from_names,
            problem: (!problems.is_empty()).then(|| problems.join("; ")),
            stamp,
        }
    }

    /// The draft for `model` as it stands on disk: `self` when neither file
    /// changed since it was read, else read again — keeping its edits, if
    /// it has any, and saying the file changed under them.
    fn follow_disk(self, frame: &UiFrame<'_>, model: &AssetPath) -> Self {
        if stamp(frame.prefabs.root(), model) == self.stamp {
            return self;
        }
        let fresh = Self::read(frame, model);
        if self.settings == self.saved {
            return fresh;
        }
        // The Timeline writing events is not a change under an edit here.
        let moved = events::differ_besides(&self.saved, &fresh.saved);
        let problem = if moved {
            Some(fresh.problem.clone().unwrap_or_else(|| {
                "the settings changed on disk while edited here: Save writes these over them, \
                 Discard takes the file's"
                    .to_owned()
            }))
        } else {
            fresh.problem.clone()
        };
        Self {
            problem,
            settings: events::of_disk(self.settings, &fresh.saved),
            ..fresh
        }
    }
}

/// The section for the model at `model`.
pub(super) fn show(editor: &mut Editor, ui: &mut Ui, frame: &mut UiFrame<'_>, model: &AssetPath) {
    let id = egui::Id::new(("model-import", model.as_str()));
    let mut draft = match ui.ctx().data(|d| d.get_temp::<Draft>(id)) {
        Some(draft) => draft.follow_disk(frame, model),
        None => Draft::read(frame, model),
    };

    ui.label(RichText::new("Import settings").strong())
        .on_hover_text(format!(
            "{}: how every instance of the model is made",
            ModelImport::path_for(model).as_str()
        ));
    if let Some(problem) = &draft.problem {
        ui.colored_label(ui.visuals().warn_fg_color, problem);
    }
    ui.horizontal(|ui| {
        ui.label("Scale");
        ui.add(
            DragValue::new(&mut draft.settings.scale)
                .speed(0.01)
                .range(0.0001..=10_000.0),
        )
        .on_hover_text("the model's top nodes multiplied by it: 0.01 for centimetres");
    });
    ui.horizontal(|ui| {
        ui.label("Colliders");
        egui::ComboBox::from_id_salt("model_colliders")
            .selected_text(draft.settings.colliders.label())
            .show_ui(ui, |ui| {
                for choice in ModelColliders::ALL {
                    ui.selectable_value(&mut draft.settings.colliders, choice, choice.label());
                }
            })
            .response
            .on_hover_text(
                "for every node not named for collision, and no mesh whose own UCX_ meshes \
                 stand for it; made by the 3D physics",
            );
    });
    ui.horizontal(|ui| {
        ui.checkbox(&mut draft.settings.collision_names, "Collision names")
            .on_hover_text(
                "nodes named Wall-col, -convcol, -colonly, -convcolonly, UCX_, UBX_, USP_ or \
                 UCP_ make their own colliders; off, they are plain nodes, drawn",
            );
        let said = if draft.settings.collision_names {
            format!("{} colliders from names", draft.from_names)
        } else {
            "names read as plain nodes".to_owned()
        };
        ui.label(RichText::new(said).weak());
    });
    if draft.materials.is_empty() {
        ui.label(RichText::new("no named materials to replace").weak());
    }
    for name in draft.materials.clone() {
        ui.push_id(&name, |ui| {
            ui.label(format!("Material {name}"));
            let committed = draft
                .settings
                .materials
                .get(&name)
                .map(|p| p.as_str().to_owned())
                .unwrap_or_default();
            match path_field::show(ui, "material", "the file's own", &committed) {
                Some(PathEdit::Set(path)) => {
                    draft.settings.materials.insert(name.clone(), path);
                }
                Some(PathEdit::Cleared) => {
                    draft.settings.materials.remove(&name);
                }
                None => {}
            }
        });
    }

    animations_ui(ui, &mut draft);

    let changed = draft.settings != draft.saved;
    ui.horizontal(|ui| {
        if ui
            .add_enabled(changed, egui::Button::new("Save import settings"))
            .on_hover_text(
                "written beside the model; every instance follows, keeping its overrides",
            )
            .clicked()
        {
            match events::save(frame.prefabs.root(), model, &draft.settings) {
                Ok(written) => {
                    draft.settings = written.clone();
                    draft.saved = written;
                    draft.stamp = stamp(frame.prefabs.root(), model);
                    let report = crate::instance::reimport(editor, frame, model);
                    draft.problem = lost_said(&report.lost);
                }
                Err(e) => {
                    log::error!(
                        "could not save the import settings of {}: {e}",
                        model.as_str()
                    );
                    draft.problem = Some(e);
                }
            }
        }
        if ui
            .add_enabled(changed, egui::Button::new("Discard"))
            .clicked()
        {
            draft.settings = draft.saved.clone();
        }
    });
    ui.ctx().data_mut(|d| d.insert_temp(id, draft));
}

/// A loop switch for each of the model's animations (Unity's "Loop
/// Time"): a clip read out of a model loops when its settings say so.
fn animations_ui(ui: &mut Ui, draft: &mut Draft) {
    for name in draft.animations.clone() {
        let mut looping = draft.settings.looping.contains(&name);
        let response = ui
            .checkbox(&mut looping, format!("Animation {name} loops"))
            .on_hover_text("its clip starts over at its end instead of holding the last pose");
        if response.changed() {
            if looping {
                draft.settings.looping.insert(name);
            } else {
                draft.settings.looping.remove(&name);
            }
        }
    }
}

/// What a save's re-sync lost, in words for the section — `None` for
/// nothing. Each is in the log too, by the sync.
fn lost_said(lost: &[fanalor_scene::prefab::LostOverride]) -> Option<String> {
    if lost.is_empty() {
        return None;
    }
    let parts: Vec<String> = lost
        .iter()
        .map(|l| {
            format!(
                "{} ({})",
                l.name.as_deref().unwrap_or("a part"),
                l.components.join(", ")
            )
        })
        .collect();
    Some(format!(
        "overrides lost with parts the model no longer has: {}",
        parts.join("; ")
    ))
}
