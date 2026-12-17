//! The two snaps a 3D drag takes while it is held: a V drag's anchor onto
//! the vertex under the pointer while V is held, and the move gizmo's
//! centre with Ctrl+Shift onto the surface under it. Each frame either
//! answers the change outright; when neither does — no vertex near, no
//! surface under, the keys let go — the drag's own handle moves it as
//! without them, and holding the keys again snaps again.

use fanalor_ecs::{Entity, World};
use fanalor_render::glam::{Quat, Vec2, Vec3};
use fanalor_scene::camera3d::Ray3D;
use fanalor_scene::Transform3D;

use super::{group_corners, surface, vertex, SnapTo3D};
use crate::euler_hint::EulerHints;
use crate::gizmo::change3d::Change3D;
use crate::gizmo::drag3d::Drag3D;
use crate::gizmo::grip3d::{Basis3D, Grip3D};
use crate::gizmo::handle3d::{GizmoFrame3D, Handle3D, HandlePivot, HandleSpace};
use crate::gizmo::held3d::{Carried3D, Held3D};
use crate::gizmo::screen3d::Screen3D;
use crate::selection::Selection;
use crate::tool::Tool;

/// The snap keys held this frame.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SnapKeys {
    /// V: a drag begun on a vertex lands it on the vertex under the
    /// pointer.
    pub vertex: bool,
    /// Ctrl+Shift: the move gizmo's centre sets what it carries on the
    /// surface under the pointer.
    pub surface: bool,
}

/// The change `held` makes this frame by a 3D snap, the pointer at
/// `pointer` (points in the view) under `ray`, with `keys` held: a V
/// drag's anchor onto the nearest other mesh's vertex, or — with
/// Ctrl+Shift on the move gizmo's centre — the carried set on the drawn
/// surface under the ray, aligned when the snap menu says. `None` when
/// neither snaps.
pub fn change(
    held: &Held3D,
    world: &World,
    snap: &SnapTo3D<'_>,
    screen: &Screen3D,
    (pointer, ray): (Vec2, &Ray3D),
    keys: SnapKeys,
) -> Option<Change3D> {
    let meshes = snap.meshes?;
    let starts = held.starts();
    let group: Vec<Entity> = starts.iter().map(|(e, _)| *e).collect();
    if let (Some(anchor), true) = (held.anchor, keys.vertex) {
        if let Some(target) = vertex::target(world, meshes, &group, screen, pointer) {
            return Some(Change3D::Move(target - anchor));
        }
    }
    let centre = held.drag.tool == Tool::Translate && held.drag.handle == Handle3D::Screen;
    if !(keys.surface && centre) {
        return None;
    }
    let hit = surface::under(world, meshes, &group, ray)?;
    let corners = group_corners(world, Some(meshes), &starts);
    let up = held.primary_start().rotation * Vec3::Y;
    surface::placement(&corners, up, &hit, snap.grid.align)
}

/// A V drag of `selection` begun by a press at `press` (points in the
/// view): held by the selection's vertex nearest the press, moving every
/// carried entity across the view's plane through that vertex until a
/// target is near. `None` with no vertex of the selection within reach,
/// when the press is the gizmo's or the view's as usual.
pub fn grab_vertex(
    world: &World,
    selection: &Selection,
    snap: &SnapTo3D<'_>,
    screen: &Screen3D,
    press: Vec2,
    hints: &mut EulerHints,
) -> Option<Held3D> {
    let meshes = snap.meshes?;
    let group = selection.tops(world);
    let anchor = vertex::anchor(world, meshes, &group, screen, press)?;
    let mut held = hold(world, selection, screen, Some(anchor), press, hints)?;
    held.anchor = Some(anchor);
    Some(held)
}

/// A move of what `selection` carries across the view's plane through
/// `origin` — the primary's when `None` — grabbed at `press` (points in
/// the view): the move gizmo's centre, wherever it is drawn. `None` with
/// nothing to carry or a press whose ray misses the plane.
pub fn hold(
    world: &World,
    selection: &Selection,
    screen: &Screen3D,
    origin: Option<Vec3>,
    press: Vec2,
    hints: &mut EulerHints,
) -> Option<Held3D> {
    let carried = Carried3D::of(
        world,
        selection,
        Tool::Translate,
        HandleSpace::Global,
        HandlePivot::Pivot,
    )?;
    let origin = origin.unwrap_or(carried.frame.origin);
    let grip = Grip3D {
        tool: Tool::Translate,
        handle: Handle3D::Screen,
        frame: GizmoFrame3D {
            origin,
            rotation: Quat::IDENTITY,
        },
        space: HandleSpace::Global,
        basis: Basis3D::of(screen, origin)?,
        start_scale: world
            .get::<Transform3D>(carried.primary_entity)
            .map_or(carried.primary.scale, |local| local.scale),
    };
    let drag = Drag3D::begin(grip, screen.ray(press)?)?;
    Some(Held3D::new(
        drag,
        carried.primary_entity,
        carried.entities,
        world,
        hints,
    ))
}

/// The selection's vertex a V press at `at` would hold, for the view to
/// mark while V is down: `None` with none within reach.
pub fn vertex_under(
    world: &World,
    selection: &Selection,
    snap: &SnapTo3D<'_>,
    screen: &Screen3D,
    at: Vec2,
) -> Option<Vec3> {
    let meshes = snap.meshes?;
    let group = selection.tops(world);
    vertex::anchor(world, meshes, &group, screen, at)
}
