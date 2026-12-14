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

use crate::model::collision_name::{self, CollisionKind};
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
    Fitted(Collider3D),
    /// Each primitive's hull, in place of a fitted shape that cannot be
    /// made: why is said once for the model.
    HullInstead(Unfitted),
}

/// Why a fitted shape became hulls.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Unfitted {
    /// A `UCP_` node longer in x or z than in y: our capsule stands along
    /// y only.
    Lying,
    /// A mesh whose file declares no bounds for a primitive.
    NoBounds,
}

/// What `kind` makes of `mesh`.
pub(super) fn plan(kind: CollisionKind, mesh: &MeshOutline) -> Plan {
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
    let shape = match fitted {
        CollisionKind::Sphere => ColliderShape3D::Sphere {
            radius: half.max_element(),
        },
        CollisionKind::Capsule => {
            let radius = half.x.max(half.z);
            if radius > half.y {
                return Plan::HullInstead(Unfitted::Lying);
            }
            ColliderShape3D::Capsule {
                half_height: half.y,
                radius,
            }
        }
        _ => ColliderShape3D::Box { half_extents: half },
    };
    Plan::Fitted(Collider3D::new(shape).with_offset(centre))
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
/// A node named for collision with no mesh makes none.
pub fn colliders_from_names(outline: &Outline) -> usize {
    outline
        .nodes
        .iter()
        .filter_map(|node| {
            let named = collision_name::parse(node.name.as_deref()?)?;
            let mesh = outline.meshes.get(node.mesh?)?;
            Some(match plan(named.kind, mesh) {
                Plan::Fitted(_) => 1,
                Plan::PerPrimitive { .. } | Plan::HullInstead(_) => mesh.primitives.len(),
            })
        })
        .sum()
}
