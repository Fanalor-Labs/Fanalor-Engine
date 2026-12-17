//! An instance's overrides over the bridge: written over its prefab
//! (`prefab_apply`) or taken back to it (`prefab_revert`), as the
//! inspector's buttons do — each one undo entry.

use fanalor_bridge::Command;
use fanalor_core::UiFrame;
use fanalor_scene::{prefab, PrefabInstance, PrefabPart};
use serde_json::{json, Value};

use crate::editor::Editor;

/// Applies `prefab_apply` or `prefab_revert`.
pub(super) fn apply(
    editor: &mut Editor,
    frame: &mut UiFrame<'_>,
    command: &Command,
) -> Result<Value, String> {
    match command {
        Command::PrefabApply { entity } => {
            let found =
                fanalor_scene::edit::find(frame.world, entity).map_err(|e| e.to_string())?;
            let root = prefab::instance_root(frame.world, found)
                .ok_or_else(|| format!("{entity} is not part of a prefab instance"))?;
            let source = frame
                .world
                .get::<PrefabInstance>(root)
                .map(|link| link.source.clone())
                .ok_or_else(|| format!("{entity} is not part of a prefab instance"))?;
            crate::instance::apply(editor, frame, root)?;
            Ok(json!({ "applied": source.as_str() }))
        }
        Command::PrefabRevert { entity, component } => {
            let found =
                fanalor_scene::edit::find(frame.world, entity).map_err(|e| e.to_string())?;
            match component {
                Some(name) => {
                    let overrides_it = frame
                        .world
                        .get::<PrefabPart>(found)
                        .is_some_and(|part| part.overridden.contains(name));
                    if !overrides_it {
                        return Err(format!("{entity} does not override {name}"));
                    }
                    crate::instance::revert(editor, frame, found, Some(name))?;
                }
                None => {
                    let root = prefab::instance_root(frame.world, found)
                        .filter(|&root| root == found)
                        .ok_or_else(|| {
                            format!(
                                "{entity} is not an instance's root: name a component to revert \
                                 one of its overrides"
                            )
                        })?;
                    crate::instance::revert_instance(editor, frame, root)?;
                }
            }
            let overrides: Vec<String> = frame
                .world
                .get::<PrefabPart>(found)
                .map(|part| part.overridden.iter().cloned().collect())
                .unwrap_or_default();
            Ok(json!({ "overrides": overrides }))
        }
        _ => Err("not an override command".into()),
    }
}
