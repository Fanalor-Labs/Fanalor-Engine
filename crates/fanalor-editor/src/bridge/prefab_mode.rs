//! Prefab mode over the bridge: into a prefab — on its own or in context —
//! back to the scene, a variant of one, and one cut from the scene.

use fanalor_assets::AssetPath;
use fanalor_bridge::Command;
use fanalor_core::UiFrame;
use fanalor_scene::SceneId;
use serde_json::{json, Value};

use crate::editor::Editor;
use crate::prefab_mode;

/// Applies `prefab_open`, `prefab_open_in_context`, `prefab_context`,
/// `prefab_close`, `prefab_variant` or `prefab_create`.
pub(super) fn apply(
    editor: &mut Editor,
    frame: &mut UiFrame<'_>,
    command: &Command,
) -> Result<Value, String> {
    match command {
        Command::PrefabOpen { path, entity } => {
            let path = match (path, entity) {
                (Some(path), None) => AssetPath::new(path).map_err(|e| e.to_string())?,
                (None, Some(reference)) => {
                    let entity = fanalor_scene::edit::find(frame.world, reference)
                        .map_err(|e| e.to_string())?;
                    prefab_mode::source_of(frame.world, entity)
                        .ok_or_else(|| format!("{reference} is not part of a prefab instance"))?
                }
                _ => {
                    return Err(
                        "name the prefab's path or an instance's entity, one of the two".into(),
                    )
                }
            };
            prefab_mode::enter(editor, frame, &path)?;
            Ok(json!({
                "editing": path.as_str(),
                "from": editor.prefab_mode.returns_to(),
                "entities": frame.world.query::<SceneId>().count(),
            }))
        }
        Command::PrefabOpenInContext { entity } => {
            let part = fanalor_scene::edit::find(frame.world, entity).map_err(|e| e.to_string())?;
            // By its id: play, stopped first, restores the scene's entities.
            let id = *frame
                .world
                .get::<SceneId>(part)
                .ok_or_else(|| format!("{entity} is not part of the scene"))?;
            let path = prefab_mode::enter_in_context(editor, frame, id)?;
            Ok(json!({
                "editing": path.as_str(),
                "from": editor.prefab_mode.returns_to(),
                "in_context": editor.prefab_mode.context(),
                "entities": frame.world.query::<SceneId>().count(),
            }))
        }
        Command::PrefabContext { shown } => {
            editor.prefab_mode.show_context(*shown)?;
            Ok(json!({ "in_context": editor.prefab_mode.context() }))
        }
        Command::PrefabClose { discard_changes } => {
            if !editor.prefab_mode.is_active() {
                return Err("no prefab is open".into());
            }
            super::unsaved::keep_unsaved(editor, *discard_changes)?;
            let left = prefab_mode::leave(editor, frame)?;
            Ok(json!({
                "left": left.as_str(),
                "scene": editor.document.path().map(AssetPath::as_str),
                "prefab_mode": editor.prefab_mode.is_active(),
                "entities": frame.world.query::<SceneId>().count(),
            }))
        }
        Command::PrefabVariant { path } => {
            let base = AssetPath::new(path).map_err(|e| e.to_string())?;
            let variant = crate::prefab::create_variant(editor, frame, &base)?;
            Ok(json!({ "variant": variant.as_str(), "base": base.as_str() }))
        }
        Command::PrefabCreate { entity } => {
            let root = fanalor_scene::edit::find(frame.world, entity).map_err(|e| e.to_string())?;
            // Create prefab acts on the selection; a refusal leaves the
            // selection as it was, since only a prefab made is an undo entry.
            let before = editor.selection.clone();
            editor.selection.set(Some(root));
            let prefab = crate::prefab::create_from_selection(editor, frame).inspect_err(|_| {
                editor.selection = before;
            })?;
            Ok(json!({
                "prefab": prefab.as_str(),
                "root": fanalor_scene::edit::id_of(frame.world, root),
            }))
        }
        _ => Err("not a prefab mode command".into()),
    }
}
