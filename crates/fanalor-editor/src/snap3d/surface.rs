//! Ctrl+Shift while dragging the move gizmo's centre in the 3D view: what
//! is dragged sits on the drawn surface under the pointer — Unity's
//! surface snapping, Unreal's with its "rotate to surface normal" as the
//! snap menu's **Align to normal**.
//!
//! The pointer's ray is met with every drawn mesh but the selection's
//! ([`fanalor_scene::mesh_ray::ray`]), nearest first; the hit triangle's
//! normal says which way is out. The selection's box — every drawn box
//! under its tops, where the drag found them — is set on the hit point:
//! its side facing the surface (its bottom on a floor) on the surface's
//! plane there, its middle over the point. Aligned, it is first turned
//! about that middle so the primary's up is the normal.
//!
//! On the CPU and in the frame it is asked, rather than through the ID
//! pass's pick a frame or two later: a drag that moved only when an
//! answer came back would trail the pointer and flicker between the view
//! plane and the surface, and the normal needs the triangle the CPU ray
//! finds anyway.

use fanalor_assets::Meshes;
use fanalor_ecs::{Entity, World};
use fanalor_render::glam::{Quat, Vec3};
use fanalor_render::render3d::Aabb3;
use fanalor_scene::camera3d::Ray3D;
use fanalor_scene::mesh_ray;

use super::{drawn, Among};
use crate::gizmo::change3d::Change3D;

/// How far the pointer's ray looks for a surface, metres.
pub const SURFACE_REACH: f32 = 10_000.0;

/// A drawn surface under the pointer.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SurfaceHit {
    /// The mesh instance met.
    pub entity: Entity,
    /// The point met, in the world.
    pub point: Vec3,
    /// The met triangle's normal, facing the pointer's side.
    pub normal: Vec3,
}

/// The nearest drawn surface `ray` meets within [`SURFACE_REACH`], the
/// meshes of `left_out` and what hangs under them aside; `None` over
/// nothing.
pub fn under(
    world: &World,
    meshes: &Meshes,
    left_out: &[Entity],
    ray: &Ray3D,
) -> Option<SurfaceHit> {
    drawn(world, meshes, Among::Outside(left_out))
        .iter()
        .filter_map(|drawn| {
            mesh_ray::ray(&drawn.placed, ray, SURFACE_REACH).map(|hit| (drawn.entity, hit))
        })
        .min_by(|(_, a), (_, b)| a.distance.total_cmp(&b.distance))
        .map(|(entity, hit)| SurfaceHit {
            entity,
            point: hit.point,
            normal: hit.normal,
        })
}

/// The placement that sets a group whose drawn corners are `corners` on
/// `hit`: turned about its box's middle so `up` (the primary's) is the
/// normal when `align`, then moved so its extreme toward the surface lies
/// on the surface's plane at the hit point and its middle over the point.
/// `None` for no corners or numbers that are not.
pub fn placement(corners: &[Vec3], up: Vec3, hit: &SurfaceHit, align: bool) -> Option<Change3D> {
    let normal = hit.normal.try_normalize()?;
    let middle = Aabb3::from_points(corners.iter().copied())?.center();
    let turn = match (align, up.try_normalize()) {
        (true, Some(up)) => Quat::from_rotation_arc(up, normal),
        _ => Quat::IDENTITY,
    };
    // How far the box reaches toward the surface from its middle, turned.
    let reach = corners
        .iter()
        .map(|&c| (turn * (c - middle)).dot(normal))
        .reduce(f32::min)?;
    let to = hit.point - normal * reach;
    (to.is_finite() && turn.is_finite()).then_some(Change3D::Place {
        pivot: middle,
        turn,
        to,
    })
}
