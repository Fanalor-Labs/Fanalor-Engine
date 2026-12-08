//! A prefab or a glTF model placed in the open scene from the bridge, as
//! the asset browser's drop places one: an instance linked to its file,
//! one undo entry, selected.

use fanalor_assets::AssetPath;
use fanalor_bridge::{Command, DragPoint};
use fanalor_core::UiFrame;
use fanalor_ecs::{Entity, World};
use fanalor_render::glam::{Vec2, Vec3};
use fanalor_scene::edit::{self, find};
use fanalor_scene::{Placement, SceneId, Transform2D, Transform3D};
use serde_json::{json, Value};

use crate::editor::Editor;
use crate::undo::SceneView;
use crate::view3d::drop::Dropped3D;

/// Places the instance a [`Command::Instantiate`] asks for, as one undo
/// entry selecting its root; a refusal leaves the scene and the history as
/// they were.
pub(super) fn apply(
    editor: &mut Editor,
    frame: &mut UiFrame<'_>,
    command: &Command,
) -> Result<Value, String> {
    let Command::Instantiate { path, at, parent } = command else {
        return Err("not an instantiate".into());
    };
    let path = AssetPath::new(path).map_err(|e| e.to_string())?;
    if Dropped3D::of(&path).is_none() {
        return Err(format!(
            "{} is neither a prefab (a scene file) nor a glTF model",
            path.as_str()
        ));
    }
    if editor.document.path() == Some(&path) {
        return Err("a scene cannot hold an instance of itself".into());
    }
    let parent = parent
        .as_deref()
        .map(|p| find(frame.world, p))
        .transpose()
        .map_err(|e| e.to_string())?;
    let placement = match at {
        None => Placement::AsAuthored,
        Some(DragPoint::D2(point)) => Transform2D::from_translation(Vec2::from(*point)).into(),
        Some(DragPoint::D3(point)) => Transform3D::from_translation(Vec3::from(*point)).into(),
    };

    let view = SceneView {
        world: frame.world,
        registry: &editor.registry,
        selected: editor.selection.ids(frame.world),
    };
    editor.history.begin(command.label(), view, []);
    let placed = crate::spawn::instance(frame, &editor.registry, placement, &path).and_then(
        |(entities, root)| match settle(frame.world, root, at.as_ref(), parent) {
            Ok(root) => Ok((entities, root)),
            Err(e) => {
                for &entity in &entities {
                    frame.world.despawn(entity);
                }
                Err(format!("{}: {e}", path.as_str()))
            }
        },
    );
    let made: Vec<SceneId> = placed
        .as_ref()
        .map(|(entities, _)| {
            entities
                .iter()
                .filter_map(|&e| frame.world.get::<SceneId>(e).copied())
                .collect()
        })
        .unwrap_or_default();
    if let Ok((_, root)) = &placed {
        editor.selection.set(Some(*root));
    }
    let view = SceneView {
        world: frame.world,
        registry: &editor.registry,
        selected: editor.selection.ids(frame.world),
    };
    // A refusal changed nothing; the history drops the no-op entry.
    editor.history.commit_including(view, made);
    let (entities, root) = placed?;
    Ok(json!({
        "root": edit::id_of(frame.world, root),
        "entities": entities.len(),
        "path": path.as_str(),
    }))
}

/// Checks the instance's root against the point it was placed at — a 2D
/// point does not place a 3D root, nor the reverse — and puts it under
/// `parent`. Answers the root.
fn settle(
    world: &mut World,
    root: Option<Entity>,
    at: Option<&DragPoint>,
    parent: Option<Entity>,
) -> Result<Entity, String> {
    let root = root.ok_or("it has no entities")?;
    let is_3d = world.get::<Transform3D>(root).is_some();
    let is_2d = world.get::<Transform2D>(root).is_some();
    match at {
        Some(DragPoint::D2(_)) if is_3d => {
            return Err("it is 3D: place it at [x, y, z]".into());
        }
        Some(DragPoint::D3(_)) if is_2d => {
            return Err("it is 2D: place it at [x, y]".into());
        }
        _ => {}
    }
    if let Some(parent) = parent {
        edit::reparent(world, root, Some(parent)).map_err(|e| e.to_string())?;
    }
    Ok(root)
}
