//! Prefab mode: a prefab opened on its own, as a temporary scene, and the
//! way back to the scene it was opened from.
//!
//! Unity's Prefab Mode, in isolation: the scene is set aside — its world
//! written out, its file, history, selection, cameras and view parked — and the
//! prefab's file is read into the world in its place. Every tool edits it as
//! it would a scene; Save writes the prefab's file. Back puts the scene
//! back, and its instances follow the prefab as it was last saved through
//! stage 64's sync, but for what each overrides. Each document keeps its
//! own undo history, so Ctrl+Z in the prefab never reaches into the scene
//! and the scene's history is where it was on the way back.
//!
//! The modes nest: an instance inside the prefab can be opened in turn, and
//! Back returns one level, as Unity's breadcrumb does.
//!
//! Every way in or out that a panel asks for is queued and taken at the
//! start of the next frame, by [`crate::scene_dialogs::show`]: a panel
//! drawing an entity must not have the world replaced under it mid-draw.

mod levels;
mod swap;

use fanalor_assets::AssetPath;
use fanalor_ecs::{Entity, World};
use fanalor_render::View2D;
use fanalor_scene::format::SceneFile;
use fanalor_scene::{prefab, PrefabInstance, SceneId};

pub(crate) use levels::{drop_held_2d_tools, enter, leave};
pub(crate) use swap::cycle_through;

use crate::document::SceneDocument;
use crate::editor::Editor;
use crate::undo::History;
use crate::view3d::camera::ViewportCamera3D;
use crate::view3d::dimension::Dimension;

/// A document set aside while a prefab is edited over it.
#[derive(Debug)]
struct Parked {
    scene: SceneFile,
    document: SceneDocument,
    history: History,
    selected: Vec<SceneId>,
    camera: View2D,
    /// The view it was shown in, 2D or 3D, and where the 3D view looked
    /// from.
    view: Dimension,
    camera3d: ViewportCamera3D,
}

/// What a panel asked prefab mode to do, taken next frame.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Pending {
    /// Open this prefab over whatever is open.
    Edit(AssetPath),
    /// Return to the document under the prefab, asking to save it first.
    Back,
}

/// The documents set aside, the scene first, and what was asked for.
#[derive(Debug, Default)]
pub(crate) struct PrefabMode {
    stack: Vec<Parked>,
    pending: Option<Pending>,
}

impl PrefabMode {
    /// Whether a prefab is open over a scene.
    pub(crate) fn is_active(&self) -> bool {
        !self.stack.is_empty()
    }

    /// The names of the documents set aside, the scene first: the
    /// breadcrumb's trail up to the prefab being edited.
    pub(crate) fn trail(&self) -> impl Iterator<Item = &str> {
        self.stack.iter().map(|parked| parked.document.name())
    }

    /// What Back returns to, if a prefab is open.
    pub(crate) fn returns_to(&self) -> Option<&str> {
        self.stack.last().map(|parked| parked.document.name())
    }

    /// Opens `path` next frame.
    pub(crate) fn request_edit(&mut self, path: AssetPath) {
        // A model's prefab is made from its file, which only its exporter
        // writes: there is nothing here to edit and save back.
        if fanalor_scene::model::is_model(&path) {
            log::warn!(
                "{} is a model: change its import settings on an instance's root",
                path.as_str()
            );
            return;
        }
        self.pending = Some(Pending::Edit(path));
    }

    /// Returns to the document under the prefab next frame, through "save
    /// changes?".
    pub(crate) fn request_back(&mut self) {
        self.pending = Some(Pending::Back);
    }

    /// What a panel asked for since last frame.
    pub(crate) fn take_pending(&mut self) -> Option<Pending> {
        self.pending.take()
    }

    /// Drops every document set aside, unsaved changes and all. For a scene
    /// replaced wholesale while one was — which every caller avoids by
    /// leaving first; logged, because it loses work.
    pub(crate) fn abandon(&mut self) {
        if self.is_active() {
            log::warn!(
                "left prefab mode without returning: {} set aside and dropped",
                self.trail().collect::<Vec<_>>().join(", ")
            );
        }
        self.stack.clear();
    }
}

/// The prefab an instance's entity belongs to: its instance root's file.
pub(crate) fn source_of(world: &World, entity: Entity) -> Option<AssetPath> {
    let root = prefab::instance_root(world, entity)?;
    world
        .get::<PrefabInstance>(root)
        .map(|link| link.source.clone())
}

/// What the window is called: the scene's title, or in prefab mode the
/// prefab and what it was opened from.
pub(crate) fn title(editor: &Editor) -> String {
    match editor.prefab_mode.returns_to() {
        None => editor.document.title(&editor.history),
        Some(from) => {
            let star = if editor.document.is_dirty(&editor.history) {
                "*"
            } else {
                ""
            };
            format!(
                "{}{star} (prefab, from {from}) — Fanalor Editor",
                editor.document.name()
            )
        }
    }
}
