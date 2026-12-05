//! Where a 3D joint's anchor is: the one rule the solver, the gizmos and
//! the editor's grab share.

use fanalor_render::glam::Vec3;

use super::Joint3D;
use crate::Transform3D;

impl Joint3D {
    /// Where `anchor`, in the space of a body placed at `transform`, is in
    /// the world: turned with the body and moved with it, **not scaled** —
    /// 2D's rule: a body's scale sizes what is drawn and its collider, and
    /// a hinge stays where it was put however the model is stretched.
    pub fn anchor_in_world(transform: &Transform3D, anchor: Vec3) -> Vec3 {
        transform.translation + transform.rotation.normalize() * anchor
    }

    /// The anchor, in the space of a body placed at `transform`, that is at
    /// `point` in the world: [`anchor_in_world`](Self::anchor_in_world)
    /// undone.
    pub fn anchor_on(transform: &Transform3D, point: Vec3) -> Vec3 {
        transform.rotation.normalize().inverse() * (point - transform.translation)
    }
}
