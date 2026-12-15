//! What a node named for collision makes of its mesh
//! ([`crate::model::collision_name`]): its triangles or its hull per
//! primitive, or one shape fitted to the mesh's bounds.
//!
//! A fitted shape is sized from the bounds the file's `POSITION` accessors
//! declare ([`PrimitiveOutline::bounds`]): a model's prefab is built from
//! its outline, without a vertex, as 149's mesh colliders are. glTF
//! requires those bounds, so they are the box `Meshes::bounds_of` gives
//! once the mesh is read.

use fanalor_assets::fanalor_gltf::{MeshOutline, Outline, PrimitiveOutline};
use fanalor_render::glam::Vec3;

use crate::model::collision_name::CollisionKind;
use crate::model::NodeNames;
use crate::{Collider3D, ColliderShape3D};

/// What a named node's mesh collides as.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Plan {
    /// Each primitive's triangles (`convex` false) or hull, on the record
    /// that would draw it.
    PerPrimitive {
        /// The hull instead of the triangles.
        convex: bool,
    },
    /// One shape on the node's own record.
    Fitted {
        /// The shape, offset to the bounds' centre.
        collider: Collider3D,
        /// Whether a flat `UBX_` mesh was given [`LEAST_HALF_THICKNESS`].
        thickened: bool,
    },
    /// Each primitive's hull, in place of a fitted shape that cannot be
    /// made: why is said once for the model.
    HullInstead(Unfitted),
}

/// Why a fitted shape became hulls.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Unfitted {
    /// A `UCP_` node wider in x or z than tall in y, as the node's scale
    /// leaves it: our capsule stands along y only.
    Lying,
    /// A mesh whose file declares no bounds for a primitive.
    NoBounds,
}

/// Half the least thickness of a `UBX_` box: a flat mesh — one quad —
/// would make a box with no inside, which a body can tunnel through.
pub(super) const LEAST_HALF_THICKNESS: f32 = 0.005;

/// What `kind` makes of `mesh` on a node of `scale` (its own: the shape
/// is the mesh's, and the physics scales it as it scales the node).
pub(super) fn plan(kind: CollisionKind, mesh: &MeshOutline, scale: Vec3) -> Plan {
    let fitted = match kind {
        CollisionKind::Triangles | CollisionKind::TrianglesOnly => {
            return Plan::PerPrimitive { convex: false }
        }
        CollisionKind::Hull | CollisionKind::HullOnly => {
            return Plan::PerPrimitive { convex: true }
        }
        CollisionKind::Box | CollisionKind::Sphere | CollisionKind::Capsule => kind,
    };
    let Some([min, max]) = bounds(&mesh.primitives) else {
        return Plan::HullInstead(Unfitted::NoBounds);
    };
    let (min, max) = (Vec3::from_array(min), Vec3::from_array(max));
    let (centre, half) = ((min + max) / 2.0, (max - min) / 2.0);
    let mut thickened = false;
    let shape = match fitted {
        // Round the bounds' corners, as Unreal's sphere bounds every
        // vertex.
        CollisionKind::Sphere => ColliderShape3D::Sphere {
            radius: half.length(),
        },
        CollisionKind::Capsule => {
            let radius = half.x.max(half.z);
            // As the physics scales a capsule: its radius by the larger of
            // x and z, its height by y.
            let scale = scale.abs();
            if radius * scale.x.max(scale.z) > half.y * scale.y {
                return Plan::HullInstead(Unfitted::Lying);
            }
            ColliderShape3D::Capsule {
                half_height: half.y,
                radius,
            }
        }
        _ => {
            thickened = half.min_element() < LEAST_HALF_THICKNESS;
            ColliderShape3D::Box {
                half_extents: half.max(Vec3::splat(LEAST_HALF_THICKNESS)),
            }
        }
    };
    Plan::Fitted {
        collider: Collider3D::new(shape).with_offset(centre),
        thickened,
    }
}

/// The box round every primitive's declared bounds: `None` for a mesh
/// with no primitive, or one whose primitive declares none.
fn bounds(primitives: &[PrimitiveOutline]) -> Option<[[f32; 3]; 2]> {
    let mut all = primitives.iter().map(|p| p.bounds);
    let mut out = all.next()??;
    for bounds in all {
        let [min, max] = bounds?;
        for k in 0..3 {
            out[0][k] = out[0][k].min(min[k]);
            out[1][k] = out[1][k].max(max[k]);
        }
    }
    Some(out)
}

/// How many colliders `outline`'s node names make when read (the import
/// settings' `collision_names`): what the inspector's import section says.
/// Only nodes in the scene's tree count, as only they are built; a node
/// named for collision with no mesh makes none.
pub fn colliders_from_names(outline: &Outline) -> usize {
    let names = NodeNames::of(outline, true);
    outline
        .nodes
        .iter()
        .zip(&names.collision)
        .filter_map(|(node, kind)| {
            let mesh = outline.meshes.get(node.mesh?)?;
            Some(match plan((*kind)?, mesh, Vec3::from_array(node.scale)) {
                Plan::Fitted { .. } => 1,
                Plan::PerPrimitive { .. } | Plan::HullInstead(_) => mesh.primitives.len(),
            })
        })
        .sum()
}
