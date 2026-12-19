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
//! A 3D instance can be opened **in context** instead ([`context`], stage
//! 182): the document set aside is drawn around the prefab at half
//! strength, where the instance stood, through a side world of its own —
//! seen, never picked, edited or saved — and the prefab bar toggles it
//! off and on.
//!
//! Every way in or out that a panel asks for is queued and taken at the
//! start of the next frame, by [`crate::scene_dialogs::show`]: a panel
//! drawing an entity must not have the world replaced under it mid-draw.

mod context;
mod levels;
mod swap;

use fanalor_assets::AssetPath;
use fanalor_core::MergedWorld3D;
use fanalor_ecs::{Entity, World};
use fanalor_render::View2D;
use fanalor_scene::format::SceneFile;
use fanalor_scene::{prefab, PrefabInstance, SceneId};

pub(crate) use levels::{drop_held_2d_tools, enter, enter_in_context, leave};
pub(crate) use swap::cycle_through;

use crate::document::SceneDocument;
use crate::editor::Editor;
use crate::undo::History;
use crate::view3d::camera::ViewportCamera3D;
use crate::view3d::dimension::Dimension;
use context::{InContext, SideWorldHost};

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
    /// The scene drawn around this document, when it was itself a prefab
    /// opened in context: shown again when Back returns to it.
    context: Option<InContext>,
}

/// What a panel asked prefab mode to do, taken next frame.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Pending {
    /// Open this prefab over whatever is open.
    Edit(AssetPath),
    /// Open the prefab of the instance whose root or part has this id, in
    /// context: the open document drawn around it.
    EditInContext(SceneId),
    /// Return to the document under the prefab, asking to save it first.
    Back,
}

/// The documents set aside, the scene first, and what was asked for.
#[derive(Debug, Default)]
pub(crate) struct PrefabMode {
    stack: Vec<Parked>,
    pending: Option<Pending>,
    /// The document under the prefab being edited, drawn around it: `None`
    /// in isolation.
    context: Option<InContext>,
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
                "{} is a model: change its import settings on an instance's root, \
                 or Create variant to add components to it",
                path.as_str()
            );
            return;
        }
        self.pending = Some(Pending::Edit(path));
    }

    /// Opens the prefab of the instance `part` belongs to next frame, in
    /// context.
    pub(crate) fn request_edit_in_context(&mut self, part: SceneId) {
        self.pending = Some(Pending::EditInContext(part));
    }

    /// Whether the prefab being edited has the document under it drawn
    /// around it — `None` in isolation, `Some(shown)` in context, `false`
    /// while toggled off.
    pub(crate) fn context(&self) -> Option<bool> {
        self.context.as_ref().map(|context| context.shown)
    }

    /// Shows or hides the document drawn around the prefab: the toggle
    /// back to isolation and in again. Refused in isolation, where there is
    /// none to show.
    pub(crate) fn show_context(&mut self, shown: bool) -> Result<(), String> {
        if !self.is_active() {
            return Err("no prefab is open: in context is prefab mode's".to_owned());
        }
        let context = self
            .context
            .as_mut()
            .ok_or("the prefab was opened on its own: there is no context to show")?;
        context.shown = shown;
        Ok(())
    }

    /// What the 3D view merges this frame: the document around the prefab,
    /// while it is shown.
    pub(crate) fn merged(&self) -> Vec<MergedWorld3D> {
        self.context
            .as_ref()
            .and_then(InContext::merged)
            .into_iter()
            .collect()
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
    /// leaving first; logged, because it loses work. The scenes drawn
    /// around a prefab go with them.
    pub(crate) fn abandon(&mut self, host: &mut impl SideWorldHost) {
        if self.is_active() {
            log::warn!(
                "left prefab mode without returning: {} set aside and dropped",
                self.trail().collect::<Vec<_>>().join(", ")
            );
        }
        let contexts = self.stack.drain(..).filter_map(|parked| parked.context);
        for context in contexts.chain(self.context.take()) {
            context.close(host);
        }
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
                "{}{star} (prefab, from {from}) — {}",
                editor.document.name(),
                crate::document::EDITOR
            )
        }
    }
}
