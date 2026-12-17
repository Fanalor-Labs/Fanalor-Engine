//! Going a level in and out of prefab mode: a prefab opened over the open
//! document, which is set aside — in isolation or in context — and the
//! document put back under it.

use fanalor_assets::AssetPath;
use fanalor_core::UiFrame;
use fanalor_render::glam::Vec2;

use fanalor_ecs::{Entity, World};
use fanalor_scene::format::entity_with_id;
use fanalor_scene::SceneId;

use super::context::{Anchor, InContext};
use super::{swap, Parked};
use crate::editor::Editor;
use crate::scene_file;
use crate::selection::Selection;
use crate::undo::SceneView;
use crate::view3d::camera::ViewportCamera3D;
use crate::view3d::dimension::Dimension;

/// Opens the prefab at `path` over the open document, which is set aside
/// with its history, selection and camera. Refused — the document left as
/// it was — for a path that is not a scene file, is not there, will not
/// read, or is already open in this stack.
pub(crate) fn enter(
    editor: &mut Editor,
    frame: &mut UiFrame<'_>,
    path: &AssetPath,
) -> Result<(), String> {
    enter_at(editor, frame, path, None)
}

/// Opens the prefab the instance whose root or part has the id `part`
/// belongs to, in context: as [`enter`], and the document set aside drawn
/// around it at half strength, where the instance stood, the 3D view's
/// camera seeing it as it was seen. Refused, nothing changed, for an
/// entity of no instance or of a model's (not edited here), and for an
/// instance that is not 3D. While playing, play stops first, as for
/// [`enter`], and the instance is found again in the scene play restored:
/// it stands where it was edited, not where play moved it.
pub(crate) fn enter_in_context(
    editor: &mut Editor,
    frame: &mut UiFrame<'_>,
    part: SceneId,
) -> Result<AssetPath, String> {
    // Asked of the world as it is first, so a refusal stops nothing.
    in_context_of(frame.world, part)?;
    editor.stop_play(frame);
    let (path, anchor) =
        in_context_of(frame.world, part).map_err(|e| format!("{e} once play stopped"))?;
    enter_at(editor, frame, &path, Some(&anchor))?;
    Ok(path)
}

/// The prefab the instance with the id `part` is of, and where it stands
/// in `world`; or why it has no context to open.
fn in_context_of(world: &World, part: SceneId) -> Result<(AssetPath, Anchor), String> {
    let entity: Entity =
        entity_with_id(world, part).ok_or("the instance to open in context is gone")?;
    let path = super::source_of(world, entity)
        .ok_or("in context opens a prefab from one of its instances")?;
    if fanalor_scene::model::is_model(&path) {
        return Err(format!(
            "{} is a model, which its exporter writes: make a variant of it to edit",
            path.as_str()
        ));
    }
    Ok((path, Anchor::of(world, entity)?))
}

/// [`enter`], in context of `anchor` when one is given.
fn enter_at(
    editor: &mut Editor,
    frame: &mut UiFrame<'_>,
    path: &AssetPath,
    anchor: Option<&Anchor>,
) -> Result<(), String> {
    let path = scene_file::scene_path(path.as_str())?;
    let open = std::iter::once(&editor.document)
        .chain(editor.prefab_mode.stack.iter().map(|p| &p.document))
        .any(|document| document.path() == Some(&path));
    if open {
        return Err(format!("{} is open already", path.as_str()));
    }
    let file = scene_file::file_of(frame, &path);
    if !file.is_file() {
        return Err(format!("there is no prefab at {}", path.as_str()));
    }
    editor.stop_play(frame);

    // What this frame did so far is the document's, closed into its own
    // history before both are set aside.
    let selected = editor.selection.ids(frame.world);
    editor.history.end_frame(SceneView {
        world: frame.world,
        registry: &editor.registry,
        selected: selected.clone(),
    });
    let scene = swap::set_aside(frame.world, &editor.registry)?;
    // The prefab first: the scene around it stands so the instance's root
    // lands on the root it opened with.
    let opened = swap::open_prefab(frame.world, &editor.registry, frame.prefabs, &file)
        .map_err(|e| format!("could not open {}: {e}", path.as_str()))
        .and_then(|()| {
            anchor
                .map(|anchor| {
                    let placement = anchor.placement(frame.world);
                    InContext::open(frame, &scene, anchor, placement)
                })
                .transpose()
        });
    let context = match opened {
        Ok(context) => context,
        Err(e) => {
            swap::put_back(frame.world, &editor.registry, &scene);
            frame.reset_physics();
            frame.resolve_scene_assets();
            return Err(e);
        }
    };
    frame.reset_physics();
    frame.resolve_scene_assets();

    let camera = *frame.camera;
    // A prefab's root is saved at the origin, so that is where it is.
    frame.camera.position = Vec2::ZERO;
    frame.camera.rotation = 0.0;
    editor.prefab_mode.stack.push(Parked {
        scene,
        document: std::mem::take(&mut editor.document),
        history: std::mem::take(&mut editor.history),
        selected,
        camera,
        view: editor.views.dimension(),
        camera3d: editor.view3d.camera,
        context: std::mem::replace(&mut editor.prefab_mode.context, context),
    });
    // The prefab opens in its own view, as a scene would — remembered
    // under the prefab's own path, so a toggle in prefab mode is the
    // prefab's and never the scene's — the 3D camera at the origin where
    // its root is, as the 2D one is. In context it is the 3D view, its
    // camera seeing the scene around the prefab as the scene's view saw it.
    // The 3D view in context is for now, not remembered as the prefab's.
    let assets = frame.textures.root().to_path_buf();
    editor.views.opened(Some(&path), frame.world, &assets);
    editor.view3d.camera = match &editor.prefab_mode.context {
        Some(context) => {
            editor.views.set(Dimension::D3, None, &assets);
            context.camera(&editor.view3d.camera)
        }
        None => ViewportCamera3D::default(),
    };
    editor.history.skip_frame();
    editor
        .document
        .replaced(Some(path.clone()), &editor.history);
    editor.selection.clear();
    drop_held_tools(editor);
    log::info!("editing prefab {}", path.as_str());
    Ok(())
}

/// Puts the document under the prefab back, its instances following the
/// prefab as it was last saved. Unsaved changes to the prefab are dropped:
/// the caller asked about them first. Answers the prefab left.
pub(crate) fn leave(editor: &mut Editor, frame: &mut UiFrame<'_>) -> Result<AssetPath, String> {
    if !editor.prefab_mode.is_active() {
        return Err("no prefab is open".to_owned());
    }
    editor.stop_play(frame);
    let parked = editor
        .prefab_mode
        .stack
        .pop()
        .expect("checked to be active just above");
    let left = editor
        .document
        .path()
        .cloned()
        .expect("a prefab is opened from its file, so it has one");

    // The scene drawn around the prefab goes; the one around the document
    // returned to, if it was opened in context, is drawn again.
    if let Some(context) = std::mem::replace(&mut editor.prefab_mode.context, parked.context) {
        context.close(frame);
    }
    swap::put_back(frame.world, &editor.registry, &parked.scene);
    let report = swap::follow(frame.world, &editor.registry, frame.prefabs, &left);
    frame.reset_physics();
    frame.resolve_scene_assets();

    // Its history is gone with it, as Unity's is on leaving Prefab Mode.
    editor.history = parked.history;
    editor.history.skip_frame();
    editor.document = parked.document;
    editor.selection = Selection::from_ids(frame.world, &parked.selected);
    drop_held_tools(editor);
    // Where it was, at the viewport's shape now.
    let mut camera = parked.camera;
    camera.aspect = frame.camera.aspect;
    *frame.camera = camera;
    let assets = frame.textures.root().to_path_buf();
    editor.views.set(parked.view, None, &assets);
    editor.view3d.camera = parked.camera3d;
    log::info!(
        "back in {} from {}: {} instance component(s) followed it",
        editor.document.name(),
        left.as_str(),
        report.changed + report.spawned + report.despawned
    );
    Ok(left)
}

/// Lets go of every drag that names an entity of the world just replaced,
/// or of a view no longer shown: the gizmo's, a shape handle's, the
/// marquees, a paint stroke and the 3D view's pick in flight.
pub(crate) fn drop_held_tools(editor: &mut Editor) {
    drop_held_2d_tools(editor);
    editor.tools3d.cancel();
    editor.gizmo.cancel_3d_drag();
}

/// Lets go of the 2D view's drags alone — the gizmo's, a shape handle's,
/// the marquee and a paint stroke — while the 3D view has the viewport.
pub(crate) fn drop_held_2d_tools(editor: &mut Editor) {
    editor.gizmo.cancel_2d_drag();
    editor.shape.cancel_drag();
    editor.marquee.cancel();
    editor.paint.cancel_stroke();
}
