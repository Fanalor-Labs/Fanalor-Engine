//! End in the 3D view: each selected entity dropped straight down onto
//! what is drawn under it — Unreal's End, Godot's Snap Object to Floor.
//!
//! Each of the selection's tops (what hangs under one moves with it) is
//! boxed in the world — its drawn boxes' corners, the box round them —
//! and that box is swept down against every drawn mesh under its
//! footprint until it first touches one
//! ([`fanalor_scene::mesh_ray::sweep`]). A box, not one ray from its
//! middle: a cube over a ramp comes to rest on its lowest corner, where a
//! ray from the middle would land the middle and sink the downhill side.
//! The selection itself is not a floor: each drops past the others, as
//! each would alone. One with nothing below stays where it is.

use fanalor_assets::Meshes;
use fanalor_ecs::{Entity, World};
use fanalor_render::glam::Vec3;
use fanalor_render::render3d::Aabb3;
use fanalor_scene::mesh_ray::sweep;
use fanalor_scene::{hierarchy, Transform3D};

use super::{drawn, group_corners, Among};
use crate::editor::Editor;
use crate::gizmo::change3d::Change3D;
use crate::gizmo::handle3d::GizmoFrame3D;
use crate::undo::SceneView;

/// How far down End looks for a floor, metres: past it, nothing is below.
pub const FLOOR_REACH: f32 = 10_000.0;

/// What the undo history calls a drop to the floor.
pub const LABEL: &str = "Snap to floor";

/// What a drop to the floor did.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Floored {
    /// The entities moved down, and how far each went, metres.
    pub moved: Vec<(Entity, f32)>,
    /// The entities with nothing drawn below them, left where they were.
    pub nothing_below: Vec<Entity>,
}

impl Floored {
    /// What the view says of it, when anything had nothing below: one
    /// line however many.
    pub fn said(&self) -> Option<String> {
        match (self.nothing_below.len(), self.moved.len()) {
            (0, _) => None,
            (n, 0) => Some(format!(
                "Snap to floor: nothing is drawn below {}; nothing moved",
                if n == 1 { "it" } else { "them" }
            )),
            (n, _) => Some(format!(
                "Snap to floor: nothing is drawn below {n} of the selection; they stay where \
                 they are"
            )),
        }
    }
}

/// End, or the bridge's `snap_3d` `floor`: drops `tops` (the selection's
/// when the view's key asks) to the floor in `world` as one undo entry,
/// and says in the log — the Console — what had nothing below.
pub fn drop_as_edit(
    editor: &mut Editor,
    world: &mut World,
    meshes: &Meshes,
    tops: &[Entity],
) -> Floored {
    let ids: Vec<_> = tops
        .iter()
        .filter_map(|&e| world.get::<fanalor_scene::SceneId>(e).copied())
        .collect();
    let view = SceneView {
        world,
        registry: &editor.registry,
        selected: editor.selection.ids(world),
    };
    editor.history.begin(LABEL, view, ids);
    let floored = drop_to_floor(world, meshes, tops);
    let view = SceneView {
        world,
        registry: &editor.registry,
        selected: editor.selection.ids(world),
    };
    editor.history.commit(view);
    if let Some(said) = floored.said() {
        log::info!("{said}");
    }
    floored
}

/// Drops each of `tops` (the selection's: none under another) straight
/// down onto the meshes `meshes` draws in `world` but the tops' own, until
/// its world box first touches one within [`FLOOR_REACH`]. Each is written
/// in its parent's space, as a gizmo move writes it.
pub fn drop_to_floor(world: &mut World, meshes: &Meshes, tops: &[Entity]) -> Floored {
    let tops: Vec<Entity> = tops
        .iter()
        .copied()
        .filter(|&e| world.get::<Transform3D>(e).is_some())
        .collect();
    let mut floored = Floored::default();
    // Every fall is found before any is written: one top's new place is
    // not another's floor, and neither is in the way of the other.
    let falls: Vec<(Entity, Option<f32>)> = {
        let floors = drawn(world, meshes, Among::Outside(&tops));
        tops.iter()
            .map(|&top| {
                let at = hierarchy::world_transform_3d(world, top);
                let corners = group_corners(world, Some(meshes), &[(top, at)]);
                let fall = Aabb3::from_points(corners).and_then(|b| {
                    floors
                        .iter()
                        .filter_map(|floor| sweep(&floor.placed, &b, Vec3::NEG_Y, FLOOR_REACH))
                        .reduce(f32::min)
                });
                (top, fall)
            })
            .collect()
    };
    for (top, fall) in falls {
        let Some(fall) = fall else {
            floored.nothing_below.push(top);
            continue;
        };
        if write_move(world, top, Vec3::NEG_Y * fall) {
            floored.moved.push((top, fall));
        } else {
            floored.nothing_below.push(top);
        }
    }
    floored
}

/// Moves `entity` by `delta` in the world, written in its parent's space;
/// `false` under a parent collapsed to a point, which has no space to
/// write in.
fn write_move(world: &mut World, entity: Entity, delta: Vec3) -> bool {
    let at = hierarchy::world_transform_3d(world, entity);
    let parent = hierarchy::parent_matrix_3d(world, entity);
    let Some(local) = world.get::<Transform3D>(entity).copied() else {
        return false;
    };
    let frame = GizmoFrame3D {
        origin: at.translation,
        rotation: Default::default(),
    };
    let Some(to) = Change3D::Move(delta).local(&frame, &at, &local, &parent) else {
        return false;
    };
    match world.get_mut::<Transform3D>(entity) {
        Some(transform) => {
            *transform = to;
            true
        }
        None => false,
    }
}
