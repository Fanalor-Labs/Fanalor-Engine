//! Going a level in and out of prefab mode: a prefab opened over the open
//! document, which is set aside, and the document put back under it.

use fanalor_assets::AssetPath;
use fanalor_core::UiFrame;
use fanalor_render::glam::Vec2;

use super::{swap, Parked};
use crate::editor::Editor;
use crate::scene_file;
use crate::selection::Selection;
use crate::undo::SceneView;
use crate::view3d::camera::ViewportCamera3D;

/// Opens the prefab at `path` over the open document, which is set aside
/// with its history, selection and camera. Refused — the document left as
/// it was — for a path that is not a scene file, is not there, will not
/// read, or is already open in this stack.
pub(crate) fn enter(
    editor: &mut Editor,
    frame: &mut UiFrame<'_>,
    path: &AssetPath,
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
    if let Err(e) = swap::open_prefab(frame.world, &editor.registry, frame.prefabs, &file) {
        swap::put_back(frame.world, &editor.registry, &scene);
        frame.reset_physics();
        frame.resolve_scene_assets();
        return Err(format!("could not open {}: {e}", path.as_str()));
    }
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
    });
    // The prefab opens in its own view, as a scene would — remembered
    // under the prefab's own path, so a toggle in prefab mode is the
    // prefab's and never the scene's — the 3D camera at the origin where
    // its root is, as the 2D one is.
    let assets = frame.textures.root().to_path_buf();
    editor.views.opened(Some(&path), frame.world, &assets);
    editor.view3d.camera = ViewportCamera3D::default();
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
