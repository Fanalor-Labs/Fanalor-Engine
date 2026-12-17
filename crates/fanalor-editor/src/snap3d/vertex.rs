//! V held in the 3D view: a drag from one of the selection's vertices
//! that lands it on another mesh's — Unity's vertex snapping.
//!
//! A press with V held picks the selection's vertex nearest the pointer,
//! within [`VERTEX_REACH`] points: that vertex anchors the drag, which
//! moves the selection by where the anchor goes. Each frame the nearest
//! vertex of another drawn mesh within the same reach of the pointer is
//! the target and the anchor lands on it exactly; with none near, the
//! anchor follows the pointer across the view's plane through it, as the
//! move gizmo's centre does. Skinned meshes by their bind pose.

use fanalor_assets::Meshes;
use fanalor_ecs::{Entity, World};
use fanalor_render::glam::{Vec2, Vec3};
use fanalor_scene::mesh_ray::{nearest_vertex, NearVertex3D};

use super::{box_corners, drawn, Among, Drawn3D};
use crate::gizmo::screen3d::Screen3D;

/// How near the pointer a vertex must land to be taken, points: Unity's
/// pick radius, and the 2D gizmo's grab margin's order.
pub const VERTEX_REACH: f32 = 12.0;

/// What the undo history calls a drag snapped vertex to vertex.
pub const LABEL: &str = "Snap to vertex";

/// The vertex of the meshes of `group` (and what hangs under them) that
/// lands nearest `at` (points in the view) within [`VERTEX_REACH`]: what
/// a V drag of the group holds.
pub fn anchor(
    world: &World,
    meshes: &Meshes,
    group: &[Entity],
    screen: &Screen3D,
    at: Vec2,
) -> Option<Vec3> {
    nearest(&drawn(world, meshes, Among::Inside(group)), screen, at)
}

/// The vertex of any drawn mesh but `group`'s that lands nearest `at`
/// within [`VERTEX_REACH`]: where a V drag of the group lands its anchor.
pub fn target(
    world: &World,
    meshes: &Meshes,
    group: &[Entity],
    screen: &Screen3D,
    at: Vec2,
) -> Option<Vec3> {
    nearest(&drawn(world, meshes, Among::Outside(group)), screen, at)
}

/// The vertex of `meshes` nearest `at` on `screen` within
/// [`VERTEX_REACH`], ties to the nearer the eye. A mesh whose box lands
/// wholly further than the reach from `at` is not looked into.
fn nearest(meshes: &[Drawn3D<'_>], screen: &Screen3D, at: Vec2) -> Option<Vec3> {
    let project = |p: Vec3| {
        let depth = screen.view.depth(p);
        (depth > 0.0)
            .then(|| screen.project(p))
            .flatten()
            .map(|s| (s, depth))
    };
    let mut best: Option<NearVertex3D> = None;
    for drawn in meshes {
        let corners = box_corners(&drawn.placed.world_bounds()).map(&project);
        if corners.iter().all(Option::is_some) {
            let points = corners.iter().flatten().map(|(s, _)| *s);
            let (lo, hi) = points.fold(
                (Vec2::splat(f32::INFINITY), Vec2::splat(f32::NEG_INFINITY)),
                |(lo, hi), s| (lo.min(s), hi.max(s)),
            );
            let reach = Vec2::splat(VERTEX_REACH);
            if at.cmplt(lo - reach).any() || at.cmpgt(hi + reach).any() {
                continue;
            }
        }
        if let Some(near) = nearest_vertex(&drawn.placed, project, at, VERTEX_REACH) {
            if best.is_none_or(|best| near.nearer_than(&best)) {
                best = Some(near);
            }
        }
    }
    best.map(|near| near.position)
}
