//! A model's animations as clips: `hero.glb#Animation0`,
//! `hero.glb#Animation/Walk` — read out of the glTF file and played as any
//! `.anim.ron` is, by an [`AnimationPlayer`](super::AnimationPlayer) on the
//! model's instance root.
//!
//! Each channel becomes a track over the node's entity, named by its path
//! from the model's root (`Import/Body/Arm`: the import record the model's
//! prefab puts above the file's top nodes, then the nodes' names) — so
//! every instance of the model plays the one clip onto its own entities,
//! as every 2D clip does. How the keys are made from glTF's three
//! interpolations is [`convert`]'s.
//!
//! A clip's events are the game's, not the file's: they live in the
//! model's import settings by animation name
//! ([`ModelImport::events`](fanalor_assets::ModelImport::events)), Unity's
//! place for an imported clip's events.
//!
//! The file is read once for all its animations, and again when it, a
//! buffer it read, or its import settings change; what it holds that is
//! left out is said once a read — a reload says only what it had not
//! said.

mod convert;
#[cfg(test)]
mod tests;

use std::collections::{HashMap, HashSet};
use std::path::Path;

use fanalor_assets::fanalor_gltf::Limits;
use fanalor_assets::{AnimationLabel, AssetPath, ModelImport};

use super::clip::AnimationClip;
use crate::ron_store::Importer;

use convert::clip_of;
pub(crate) use convert::node_paths;
pub use convert::{CUBIC_TOLERANCE, MAX_KEYS, MAX_PIECES};

/// Reads clips out of glTF models, keeping each file's until it changes.
#[derive(Debug, Default)]
pub struct ModelClips {
    /// Each model read: its animations' names and clips, or why not.
    files: HashMap<AssetPath, Imported>,
    /// The files beside each model it named — its buffers, read or
    /// missing — kept across a re-read, so the one that was missing
    /// reloads it on arrival.
    dependencies: HashMap<AssetPath, Vec<AssetPath>>,
    /// Dependencies named since the last
    /// [`take_new_dependencies`](Importer::take_new_dependencies).
    new_dependencies: Vec<AssetPath>,
    /// Each model's warnings already said.
    warned: HashMap<AssetPath, HashSet<String>>,
    /// The caps a model is read under: [`Limits::DEFAULT`] unless
    /// [`set_limits`](Self::set_limits) raised them, as `Models` is.
    limits: Limits,
}

/// One model's animations, as read.
#[derive(Debug, Clone)]
struct Imported {
    names: Vec<Option<String>>,
    clips: Result<Vec<AnimationClip>, String>,
}

impl ModelClips {
    /// Holds every model read from now on to `limits` — the caps its
    /// meshes are read under, so a model let in by raised caps has its
    /// animations too.
    pub fn set_limits(&mut self, limits: Limits) {
        self.limits = limits;
    }

    /// The caps a model is read under.
    pub fn limits(&self) -> &Limits {
        &self.limits
    }

    /// The path of each of `model`'s animations, as a player names it (by
    /// name where it can be, [`AnimationLabel::of`]) — for a menu. Empty
    /// for a model none of whose animations has been read yet.
    pub fn animations_of(&self, model: &AssetPath) -> Vec<AssetPath> {
        self.files.get(model).map_or_else(Vec::new, |imported| {
            (0..imported.names.len())
                .map(|i| AnimationLabel::of(model, i, &imported.names))
                .collect()
        })
    }

    /// The model a clip read out of one comes from, and what that model's
    /// import settings call its animation ([`AnimationLabel::setting_name`]:
    /// where its looping and its events are kept). `None` for a path that
    /// names no model's animation, or one not read yet or not in its model.
    pub fn setting_name(&self, path: &AssetPath) -> Option<(AssetPath, String)> {
        let (model, label) = AnimationLabel::split(path)?;
        let names = &self.files.get(&model)?.names;
        let index = label.find(names)?;
        let name = AnimationLabel::setting_name(index, names[index].as_deref());
        Some((model, name))
    }

    /// [`animations_of`](Self::animations_of), reading `model` under
    /// `root` first if none of its animations has been read — for a menu
    /// shown before anything plays. Empty for a model that will not read
    /// (said once) or has no animations.
    pub fn read_animations_of(&mut self, root: &Path, model: &AssetPath) -> Vec<AssetPath> {
        if !self.files.contains_key(model) {
            let imported = self.import(root, model);
            if let Err(reason) = &imported.clips {
                if self
                    .warned
                    .entry(model.clone())
                    .or_default()
                    .insert(reason.clone())
                {
                    log::warn!("{reason}");
                }
            }
            self.files.insert(model.clone(), imported);
        }
        self.animations_of(model)
    }

    /// Reads `model` under `root` and makes its clips.
    fn import(&mut self, root: &Path, model: &AssetPath) -> Imported {
        let read = fanalor_assets::read_animations(root, model, self.limits());
        let list = self.dependencies.entry(model.clone()).or_default();
        list.clear();
        for file in read.dependencies {
            if !list.contains(&file) {
                list.push(file.clone());
            }
            if !self.new_dependencies.contains(&file) {
                self.new_dependencies.push(file);
            }
        }
        let file = match read.result {
            Ok(file) => file,
            Err(reason) => {
                return Imported {
                    names: Vec::new(),
                    clips: Err(format!("model {} is refused: {reason}", model.as_str())),
                }
            }
        };
        let mut warnings = file.warnings;
        let settings = ModelImport::read(root, model).unwrap_or_else(|e| {
            // Said once, as the file's other warnings: not on every read.
            warnings.push(format!(
                "{}: {e}; its animations play with the default settings",
                ModelImport::path_for(model).as_str()
            ));
            ModelImport::default()
        });
        let paths = node_paths(&file.outline, settings.collision_names);
        let mut unknown = 0;
        let mut capped = false;
        let mut rough = false;
        let mut budget = MAX_KEYS;
        let mut named = HashSet::new();
        let clips = file
            .animations
            .iter()
            .enumerate()
            .map(|(index, animation)| {
                let setting = AnimationLabel::setting_name(index, animation.name.as_deref());
                let looping = settings.looping.contains(&setting);
                let made = clip_of(animation, &paths, looping, &mut budget);
                unknown += made.unknown;
                capped |= made.capped;
                rough |= made.rough;
                let mut clip = made.clip;
                // Checked with the clip, when the store reads it.
                clip.events = settings.events.get(&setting).cloned().unwrap_or_default();
                named.insert(setting);
                clip
            })
            .collect();
        for name in settings.events.keys().filter(|name| !named.contains(*name)) {
            warnings.push(format!(
                "{} has events for an animation `{name}` the model does not have; they fire \
                 nowhere",
                ModelImport::path_for(model).as_str()
            ));
        }
        if unknown > 0 {
            warnings.push(format!(
                "animation channels on nodes a clip cannot name — outside the model's scene, \
                 named as a sibling or a sibling's mesh part (`Cube 1`) is, or with a `/` — are \
                 left out ({unknown}×)"
            ));
        }
        if rough {
            warnings.push(format!(
                "cubic curves bending too sharply to follow within {CUBIC_TOLERANCE} in \
                 {MAX_PIECES} pieces a segment are keyed as closely as that allows"
            ));
        }
        if capped {
            warnings.push(format!(
                "cubic curves past {MAX_KEYS} keys are kept to their own keys, unsmoothed"
            ));
        }
        let said = self.warned.entry(model.clone()).or_default();
        for line in warnings {
            if said.insert(line.clone()) {
                log::warn!("model {}: {line}", model.as_str());
            }
        }
        Imported {
            names: file.outline.animations,
            clips: Ok(clips),
        }
    }
}

impl Importer<AnimationClip> for ModelClips {
    fn claims(path: &AssetPath) -> bool {
        AnimationLabel::is_animation(path)
    }

    fn source(path: &AssetPath) -> Option<AssetPath> {
        AnimationLabel::split(path).map(|(file, _)| file)
    }

    fn read(&mut self, root: &Path, path: &AssetPath) -> Result<AnimationClip, String> {
        let (model, label) = AnimationLabel::split(path)
            .ok_or_else(|| format!("{} names no model's animation", path.as_str()))?;
        if !self.files.contains_key(&model) {
            let imported = self.import(root, &model);
            self.files.insert(model.clone(), imported);
        }
        let imported = &self.files[&model];
        let clips = imported.clips.as_ref().map_err(Clone::clone)?;
        let index = label.find(&imported.names).ok_or_else(|| {
            let names: Vec<String> = imported
                .names
                .iter()
                .enumerate()
                .map(|(i, n)| AnimationLabel::setting_name(i, n.as_deref()))
                .collect();
            format!(
                "model {} has no animation {label}; it has {}",
                model.as_str(),
                if names.is_empty() {
                    "none".to_owned()
                } else {
                    names.join(", ")
                }
            )
        })?;
        Ok(clips[index].clone())
    }

    fn changed(&mut self, file: &AssetPath) -> Vec<AssetPath> {
        let settings_of = ModelImport::model_of(file);
        let sources: Vec<AssetPath> = self
            .files
            .keys()
            .filter(|model| {
                *model == file
                    || settings_of.as_ref() == Some(*model)
                    || self
                        .dependencies
                        .get(*model)
                        .is_some_and(|files| files.contains(file))
            })
            .cloned()
            .collect();
        for model in &sources {
            self.files.remove(model);
        }
        sources
    }

    fn take_new_dependencies(&mut self) -> Vec<AssetPath> {
        std::mem::take(&mut self.new_dependencies)
    }
}
