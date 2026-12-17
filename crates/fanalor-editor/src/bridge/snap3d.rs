//! The bridge's `snap_3d`: the 3D view's snaps to what is drawn (stage
//! 180) by named points rather than a pointer — End's drop to the floor,
//! a Ctrl+Shift drag of the move gizmo's centre onto a surface, a V drag
//! of one vertex onto another — through the same code as the keys.
//!
//! A point is where the pointer would be: projected through the 3D view's
//! camera onto a nominal 1280 × 720 view, so the vertex snap's 12-point
//! reach means what it means on a screen that size. The entity named is
//! snapped alone, as `drag` drags it; `floor` with none names the
//! selection, as End does.

use fanalor_bridge::Command;
use fanalor_core::UiFrame;
use fanalor_ecs::{Entity, World};
use fanalor_render::glam::{Vec2, Vec3};
use fanalor_scene::edit::find;
use fanalor_scene::hierarchy::descendants;
use fanalor_scene::{SceneId, Transform3D};
use serde_json::{json, Value};

use crate::editor::Editor;
use crate::gizmo::screen3d::Screen3D;
use crate::selection::Selection;
use crate::snap3d::{floor, held, vertex, SnapTo3D};
use crate::undo::SceneView;

/// The view the bridge's points are projected onto, points.
const NOMINAL_VIEW: Vec2 = Vec2::new(1280.0, 720.0);

/// Applies a `snap_3d` command, one undo entry; refuses, changing nothing,
/// a mode it does not know, a point it lacks, or a snap with nothing to
/// land on.
pub(super) fn apply(
    editor: &mut Editor,
    frame: &mut UiFrame<'_>,
    command: &Command,
) -> Result<Value, String> {
    let Command::Snap3D {
        mode,
        entity,
        from,
        to,
    } = command
    else {
        return Err("not a snap_3d command (a bridge bug)".into());
    };
    if !["floor", "surface", "vertex"].contains(&mode.as_str()) {
        return Err(format!("{mode:?} is no 3D snap: floor, surface or vertex"));
    }
    let meshes = frame
        .meshes()
        .ok_or("the 3D view has drawn nothing yet: show it with view_camera_3d first")?;
    let world: &mut World = frame.world;
    let named = match entity {
        Some(name) => {
            let found = find(world, name).map_err(|e| e.to_string())?;
            if world.get::<Transform3D>(found).is_none() {
                return Err(format!("{name} has no 3D transform to snap"));
            }
            Some(found)
        }
        None => None,
    };
    if mode == "floor" {
        let tops = match named {
            Some(entity) => vec![entity],
            None => editor.selection.tops(world),
        };
        if tops.is_empty() {
            return Err("nothing to drop: name an entity or select some".into());
        }
        let floored = floor::drop_as_edit(editor, world, meshes, &tops, Command::label(command));
        return Ok(json!({
            "moved": floored.moved.len(),
            "nothing_below": floored.nothing_below.len(),
            "unwritten": floored.unwritten.len(),
            "said": floored.said(),
        }));
    }
    let target = named.ok_or_else(|| format!("a {mode} snap names the entity it moves"))?;
    let point = |p: &Option<[f32; 3]>, name: &str| {
        p.map(Vec3::from)
            .filter(|p| p.is_finite())
            .ok_or_else(|| format!("a {mode} snap takes `{name}`, three numbers"))
    };
    let screen = Screen3D::new(editor.view3d.view(NOMINAL_VIEW), NOMINAL_VIEW)
        .ok_or("the 3D view's camera shows nothing")?;
    let on_screen = |p: Vec3, name: &str| {
        screen
            .project(p)
            .filter(|_| screen.view.depth(p) > 0.0)
            .ok_or_else(|| format!("`{name}` is behind the 3D view's camera"))
    };
    let mut alone = Selection::default();
    alone.add(target);
    let snap = SnapTo3D {
        grid: &editor.snap,
        meshes: Some(meshes),
    };
    let to = on_screen(point(to, "to")?, "to")?;
    let ray = screen.ray(to).ok_or("no ray under `to`")?;
    let holding = match mode.as_str() {
        "surface" => {
            // Grabbed at its own origin, as the gizmo's centre is.
            let origin = fanalor_scene::hierarchy::world_transform_3d(world, target).translation;
            let press = screen.project(origin).unwrap_or(to);
            held::hold(world, &alone, &screen, None, press, &mut editor.euler_hints)
                .ok_or("its move could not be held")?
        }
        "vertex" => {
            let from = on_screen(point(from, "from")?, "from")?;
            held::grab_vertex(world, &alone, &snap, &screen, from, &mut editor.euler_hints)
                .ok_or_else(|| {
                    format!(
                        "none of its vertices is within {} points of `from`",
                        vertex::VERTEX_REACH
                    )
                })?
        }
        other => return Err(format!("{other:?} is no 3D snap: floor, surface or vertex")),
    };
    let keys = held::SnapKeys {
        vertex: true,
        surface: true,
    };
    let change = held::change(&holding, world, &snap, &screen, (to, &ray), keys).ok_or_else(
        || match mode.as_str() {
            "vertex" => format!(
                "no other mesh's vertex is within {} points of `to`",
                vertex::VERTEX_REACH
            ),
            _ => "no drawn surface under `to`".to_owned(),
        },
    )?;
    let ids = ids_under(world, target);
    let view = SceneView {
        world,
        registry: &editor.registry,
        selected: editor.selection.ids(world),
    };
    editor.history.begin(Command::label(command), view, ids);
    let mut holding = holding;
    let written = holding.apply(world, change, &mut editor.euler_hints);
    let view = SceneView {
        world,
        registry: &editor.registry,
        selected: editor.selection.ids(world),
    };
    editor.history.commit(view);
    if !written {
        return Err("its transform could not be set".into());
    }
    let at = fanalor_scene::hierarchy::world_transform_3d(world, target);
    Ok(json!({
        "translation": at.translation.to_array(),
        "rotation": at.rotation.to_array(),
    }))
}

/// The scene ids of `entity` and everything under it: what a snap of it
/// may change.
fn ids_under(world: &World, entity: Entity) -> Vec<SceneId> {
    std::iter::once(entity)
        .chain(descendants(world, entity))
        .filter_map(|e| world.get::<SceneId>(e).copied())
        .collect()
}
