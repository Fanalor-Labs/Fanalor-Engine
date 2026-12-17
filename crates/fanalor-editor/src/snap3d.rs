//! Snapping in the 3D view to what is drawn (stage 180): onto the surface
//! under the pointer ([`surface`], Ctrl+Shift while dragging the move
//! gizmo's centre), down to the floor ([`floor`], End) and vertex to vertex
//! ([`vertex`], V held) — against the meshes the view draws, as its click
//! picks (146), not colliders, which a level being built may not have yet
//! (Godot's floor snap needs them).
//!
//! Every snap reads the drawn meshes on the CPU through
//! [`fanalor_scene::mesh_ray`]: a mesh instance's triangles as the mesh
//! store holds them (a skinned one in its bind pose; one not loaded as
//! the magenta cube it is drawn as), placed by its entity's world matrix.
//! What is being placed — the selection and everything under it — is
//! left out of what it lands on.

pub mod floor;
pub mod held;
pub mod surface;
#[cfg(test)]
mod tests;
pub mod vertex;

use std::collections::HashSet;

use fanalor_assets::{BuiltinMesh, MeshPath, Meshes};
use fanalor_ecs::{Entity, World};
use fanalor_render::glam::{Affine3A, Vec3};
use fanalor_render::render3d::Aabb3;
use fanalor_scene::mesh_ray::PlacedMesh3D;
use fanalor_scene::{hierarchy, MeshInstance3D, Sprite3D, Transform3D, UiPanel3D};

use crate::snap::Snap;
use crate::view3d::bounds;

/// What a 3D drag snaps by: the grid's settings, and the meshes the view
/// draws — `None` before the first 3D frame, when only the grid snaps.
#[derive(Debug, Clone, Copy)]
pub struct SnapTo3D<'a> {
    /// The grid, the angle and scale steps, and whether a surface snap
    /// aligns.
    pub grid: &'a Snap,
    /// The mesh store the view draws from.
    pub meshes: Option<&'a Meshes>,
}

/// One drawn mesh: its entity, and its triangles where it is drawn.
#[derive(Debug, Clone, Copy)]
pub struct Drawn3D<'a> {
    /// The mesh instance's entity.
    pub entity: Entity,
    /// Its triangles, their box, its world matrix.
    pub placed: PlacedMesh3D<'a>,
}

/// Which drawn meshes [`drawn`] answers, by a group of entities and what
/// hangs under them.
#[derive(Debug, Clone, Copy)]
pub enum Among<'a> {
    /// Every one but the group's: what the group lands on.
    Outside(&'a [Entity]),
    /// The group's alone: what it is made of.
    Inside(&'a [Entity]),
}

/// Every mesh instance of `world` as `meshes` draws it — `among` saying
/// whose. A mesh the store does not hold is drawn as the magenta cube,
/// and met as one.
pub fn drawn<'a>(world: &World, meshes: &'a Meshes, among: Among<'_>) -> Vec<Drawn3D<'a>> {
    let (group, inside) = match among {
        Among::Outside(group) => (group, false),
        Among::Inside(group) => (group, true),
    };
    let group: HashSet<Entity> = group
        .iter()
        .flat_map(|&e| std::iter::once(e).chain(hierarchy::descendants(world, e)))
        .collect();
    let cube = MeshPath::Builtin(BuiltinMesh::Cube);
    world
        .query::<MeshInstance3D>()
        .filter(|(entity, _)| group.contains(entity) == inside)
        .filter_map(|(entity, instance)| {
            let stored = meshes
                .data_of(&instance.mesh)
                .zip(meshes.bounds_of(&instance.mesh));
            let (mesh, bounds) =
                stored.or_else(|| meshes.data_of(&cube).zip(meshes.bounds_of(&cube)))?;
            Some(Drawn3D {
                entity,
                placed: PlacedMesh3D {
                    mesh,
                    bounds,
                    model: hierarchy::world_matrix_3d(world, entity),
                },
            })
        })
        .collect()
}

/// The box `entity` fills about its origin when it draws something — a
/// mesh (its stored bounds, else its stand-in's), a sprite, a UI panel —
/// `None` when it draws nothing.
fn shape_box(world: &World, entity: Entity, meshes: Option<&Meshes>) -> Option<Aabb3> {
    let has_shape = world.get::<MeshInstance3D>(entity).is_some()
        || world.get::<Sprite3D>(entity).is_some()
        || world.get::<UiPanel3D>(entity).is_some();
    has_shape.then(|| {
        bounds::entity_box(world, entity, &|path| {
            meshes.and_then(|meshes| meshes.bounds_of(path))
        })
    })
}

/// The eight corners of `b`.
pub fn box_corners(b: &Aabb3) -> [Vec3; 8] {
    let (lo, hi) = (b.min, b.max);
    [
        Vec3::new(lo.x, lo.y, lo.z),
        Vec3::new(hi.x, lo.y, lo.z),
        Vec3::new(lo.x, hi.y, lo.z),
        Vec3::new(hi.x, hi.y, lo.z),
        Vec3::new(lo.x, lo.y, hi.z),
        Vec3::new(hi.x, lo.y, hi.z),
        Vec3::new(lo.x, hi.y, hi.z),
        Vec3::new(hi.x, hi.y, hi.z),
    ]
}

/// The world corners of everything `tops` draw — each top and what hangs
/// under it, every drawn box's eight corners — with each top at the world
/// matrix given beside it (where a drag found it; its own for where it is)
/// and what hangs under it where it hangs. A matrix, not a transform: a
/// top turned under a parent scaled unevenly is sheared, which a
/// translation, rotation and scale cannot hold. A group that draws
/// nothing is its tops' origins.
pub fn group_corners(
    world: &World,
    meshes: Option<&Meshes>,
    tops: &[(Entity, Affine3A)],
) -> Vec<Vec3> {
    let mut corners = Vec::new();
    for &(top, at) in tops {
        let now = hierarchy::world_matrix_3d(world, top);
        if Transform3D::is_collapsed(&now) {
            continue;
        }
        // What hangs under the top keeps its place relative to it; where
        // it is now, nothing moves — not even by a rounding.
        let moved = if at == now {
            Affine3A::IDENTITY
        } else {
            at * now.inverse()
        };
        for entity in std::iter::once(top).chain(hierarchy::descendants(world, top)) {
            if entity != top && world.get::<Transform3D>(entity).is_none() {
                continue;
            }
            let Some(local) = shape_box(world, entity, meshes) else {
                continue;
            };
            let model = moved * hierarchy::world_matrix_3d(world, entity);
            corners.extend(box_corners(&local).map(|c| model.transform_point3(c)));
        }
    }
    if corners.is_empty() {
        corners.extend(tops.iter().map(|(_, at)| Vec3::from(at.translation)));
    }
    corners.retain(|c| c.is_finite());
    corners
}
